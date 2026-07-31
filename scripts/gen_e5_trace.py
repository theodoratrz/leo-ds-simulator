"""

One physical constellation, two architecture-constrained views of it:

  * peers view:   client<->client links only, dense
                
                 The decentralised protocol uses these.
  * hub view    client<->hub links only. The hub is
                 visible to the whole cluster once every H periods (a ground-station / relay pass). 
                 The centralised baseline uses these.

The hub-pass model is deliberately GENEROUS to the hub: a single simultaneous pass syncs every client at once. 
A realistic staggered pass (one satellite in view at a time) would only make the centralised arm slower, 
so any crossover we find is a conservative lower bound on where decentralisation starts to win.
"""
import json
import os

LEO_PERIOD_MS = 5_400_000
WINDOW_MS = 90_000
N_CLIENTS = 6         
HS = [1, 2, 4, 8, 16] 
PASSES = 6            


def peers_view(total_periods: int) -> list[dict]:
    """Dense client mesh: every client pair, every period."""
    windows = []
    for i in range(N_CLIENTS):
        for j in range(i + 1, N_CLIENTS):
            for p in range(total_periods):
                windows.append({
                    "node_a": i, "node_b": j,
                    "start_ms": p * LEO_PERIOD_MS,
                    "duration_ms": WINDOW_MS,
                })
    return windows


def hub_view(h: int) -> list[dict]:
    """Hub visible to the whole cluster once every h periods. The proposer
    (client 0) is emitted first at each pass so its upload is sequenced before
    the other clients download in the same pass."""
    hub = N_CLIENTS
    windows = []
    for k in range(1, PASSES + 1):
        t = k * h * LEO_PERIOD_MS
        for client in range(N_CLIENTS):  # client 0 first
            windows.append({
                "node_a": hub, "node_b": client,
                "start_ms": t,
                "duration_ms": WINDOW_MS,
            })
    return windows


def write(path: str, windows: list[dict]):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(windows, f, indent=2)
    print(f"wrote {path} ({len(windows)} windows)")


if __name__ == "__main__":
    for h in HS:
        total_periods = h * PASSES + 2
        write(f"data/traces/e5_peers_H{h}.json", peers_view(total_periods))
        write(f"data/traces/e5_hub_H{h}.json", hub_view(h))
