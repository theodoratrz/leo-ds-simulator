import json
import os

LEO_PERIOD_MS = 5400000
BRIDGE_DURATION_MS = 90000
BRIDGE_STAGGER_MS = 150000
RECOVERY_WINDOWS = 4
MISSED_WINDOWS = 1

def gen_bridge_trace(n: int) -> list[dict]:
    windows = []
    total_periods = MISSED_WINDOWS + RECOVERY_WINDOWS
    mid = n // 2
    # intra-cluster pairs
    cluster_a = list(range(mid))
    cluster_b = list(range(mid, n))
    for cluster in [cluster_a, cluster_b]:
        for i in range(len(cluster)):
            for j in range(i + 1, len(cluster)):
                for p in range(total_periods):
                    windows.append({"node_a": cluster[i], "node_b": cluster[j], "start_ms": p * LEO_PERIOD_MS, "duration_ms": BRIDGE_DURATION_MS})
    # bridge links
    for i in range(RECOVERY_WINDOWS):
        base = (MISSED_WINDOWS + i) * LEO_PERIOD_MS
        windows.append({"node_a": mid - 1, "node_b": mid, "start_ms": base, "duration_ms": BRIDGE_DURATION_MS, "is_bridge": True})
        windows.append({"node_a": mid - 1, "node_b": n - 1, "start_ms": base + BRIDGE_STAGGER_MS, "duration_ms": BRIDGE_DURATION_MS, "is_bridge": True})
    return windows

def gen_ring_trace(n: int) -> list[dict]:
    windows = []
    total_periods = MISSED_WINDOWS + RECOVERY_WINDOWS
    for i in range(n):
        j = (i + 1) % n
        for p in range(total_periods):
            windows.append({"node_a": i, "node_b": j, "start_ms": p * LEO_PERIOD_MS, "duration_ms": BRIDGE_DURATION_MS})
    return windows

def gen_mesh_trace(n: int) -> list[dict]:
    windows = []
    total_periods = MISSED_WINDOWS + RECOVERY_WINDOWS
    for i in range(n):
        for j in range(i + 1, n):
            for p in range(total_periods):
                windows.append({"node_a": i, "node_b": j, "start_ms": p * LEO_PERIOD_MS, "duration_ms": BRIDGE_DURATION_MS})
    return windows

def gen_centralised_trace(n: int) -> list[dict]:
    windows = []
    total_periods = MISSED_WINDOWS + RECOVERY_WINDOWS
    for p in range(total_periods):
        base = p * LEO_PERIOD_MS
        for peer in range(1, n):
            windows.append({"node_a": 0, "node_b": peer, "start_ms": base, "duration_ms": BRIDGE_DURATION_MS})
    return windows

def write(path: str, windows: list[dict]):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(windows, f, indent=2)
    print(f"wrote {path} ({len(windows)} windows)")

if __name__ == "__main__":
    for n in [6, 10, 14]:
        write(f"data/traces/e3_bridge_n{n}.json", gen_bridge_trace(n))
        write(f"data/traces/e3_ring_n{n}.json", gen_ring_trace(n))
        write(f"data/traces/e3_mesh_n{n}.json", gen_mesh_trace(n))
        write(f"data/traces/e3_centralised_n{n}.json", gen_centralised_trace(n))