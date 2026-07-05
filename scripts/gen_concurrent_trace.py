"""Traces for the concurrent-proposer scenario (every node raises a distinct Add
at once). Two variants:
  - connected: every pair contacts each orbit, so all proposals propagate fast.
  - partitioned: clusters {0,1,2} and {3,4} with an intermittent (2,3) bridge, so
    the minority cluster lags — used to show it stays behind, never divergent.
"""
import json, sys, itertools

P, DUR = 5400000, 90000


def connected(n, orbits):
    w = []
    for i in range(orbits):
        for a, b in itertools.combinations(range(n), 2):
            w.append({"node_a": a, "node_b": b, "start_ms": i * P, "duration_ms": DUR, "is_bridge": False})
    return w


def partitioned(orbits):
    A, B = [0, 1, 2], [3, 4]
    w = []
    for i in range(orbits):
        for a, b in itertools.combinations(A, 2):
            w.append({"node_a": a, "node_b": b, "start_ms": i * P, "duration_ms": DUR, "is_bridge": False})
        for a, b in itertools.combinations(B, 2):
            w.append({"node_a": a, "node_b": b, "start_ms": i * P, "duration_ms": DUR, "is_bridge": False})
        if i % 4 == 0:
            w.append({"node_a": 2, "node_b": 3, "start_ms": i * P, "duration_ms": DUR, "is_bridge": True})
    return w


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "connected"
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 5
    orbits = int(sys.argv[3]) if len(sys.argv) > 3 else 20
    if mode == "partitioned":
        w = partitioned(orbits)
        path = "data/traces/concurrent_part_n5.json"
    else:
        w = connected(n, orbits)
        path = f"data/traces/concurrent_n{n}.json"
    json.dump(w, open(path, "w"))
    print(f"wrote {path} ({len(w)} windows)")
