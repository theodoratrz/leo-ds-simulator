import json
import os

LEO_PERIOD_MS = 5400000
BRIDGE_STAGGER_MS = 150000
RECOVERY_WINDOWS = 4
MISSED_WINDOWS = 1

def gen_bridge_trace(bridge_duration_ms: int) -> list[dict]:
    windows = []
    total_periods = MISSED_WINDOWS + RECOVERY_WINDOWS
    for (a, b) in [(0, 1), (0, 2), (3, 5), (4, 5)]:
        for i in range(total_periods):
            windows.append({"node_a": a, "node_b": b, "start_ms": i * LEO_PERIOD_MS, "duration_ms": bridge_duration_ms})
    for i in range(RECOVERY_WINDOWS):
        base = (MISSED_WINDOWS + i) * LEO_PERIOD_MS
        windows.append({"node_a": 2, "node_b": 3, "start_ms": base, "duration_ms": bridge_duration_ms, "is_bridge": True})
        windows.append({"node_a": 2, "node_b": 5, "start_ms": base + BRIDGE_STAGGER_MS, "duration_ms": bridge_duration_ms, "is_bridge": True})
    return windows

def write(path: str, windows: list[dict]):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(windows, f, indent=2)
    print(f"wrote {path} ({len(windows)} windows)")

if __name__ == "__main__":
    for duration in [1000, 2000, 3000, 4000, 5000, 10000, 30000, 60000, 90000, 120000, 300000]:
        write(f"data/traces/e2_dur{duration}.json", gen_bridge_trace(duration))