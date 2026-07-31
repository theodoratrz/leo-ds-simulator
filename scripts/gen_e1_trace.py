import json
import os

LEO_PERIOD_MS = 5400000
BRIDGE_DURATION_MS = 90000
BRIDGE_STAGGER_MS = 150000
RECOVERY_WINDOWS = 4
# Trailing intra-cluster-only periods after the last bridge window, so a straggler that receives 
# the commit in the final bridge window still has an intra-cluster
#  slot to relay it onward before the trace ends. Without this, a far-side node
# (e.g. one linked only through its cluster peer) can be left
# one hop short purely from where the trace happens to stop

DRAIN_PERIODS = 6

def gen_bridge_trace(missed_windows: int) -> list[dict]:
    windows = []

    # intra-cluster always-on 
    total_periods = missed_windows + RECOVERY_WINDOWS + DRAIN_PERIODS
    for (a, b) in [(0, 1), (0, 2), (3, 5), (4, 5)]:
        for i in range(total_periods):
            windows.append({"node_a": a, "node_b": b, "start_ms": i * LEO_PERIOD_MS, "duration_ms": BRIDGE_DURATION_MS})

    # bridge windows
    for i in range(RECOVERY_WINDOWS):
        base = (missed_windows + i) * LEO_PERIOD_MS
        windows.append({"node_a": 2, "node_b": 3, "start_ms": base, "duration_ms": BRIDGE_DURATION_MS, "is_bridge": True})
        windows.append({"node_a": 2, "node_b": 5, "start_ms": base + BRIDGE_STAGGER_MS, "duration_ms": BRIDGE_DURATION_MS, "is_bridge": True})
    return windows

def gen_centralised_trace(missed_windows: int) -> list[dict]:
    windows = []
    total_periods = missed_windows + RECOVERY_WINDOWS

    # star only: node 0 contacts all others every period
    for i in range(total_periods):
        base = i * LEO_PERIOD_MS
        for peer in [1, 2, 3, 4, 5]:
            windows.append({"node_a": 0, "node_b": peer, "start_ms": base, "duration_ms": BRIDGE_DURATION_MS})

    return windows

def write(path: str, windows: list[dict]):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(windows, f, indent=2)
    print(f"wrote {path} ({len(windows)} windows)")

if __name__ == "__main__":
    # E1 sweeps disconnection duration (missed windows) on the bridged two cluster topology.
    # Both E1 arms: resource-aware (short) and naive full-resync run on the SAME trace.
    # they differ only in catch-up strategy, not connectivity. The architecture comparison is now E5's job.
    for missed in [1, 2, 4, 8, 16]:
        write(f"data/traces/e1_missed{missed}.json", gen_bridge_trace(missed))