"""
E5 per-period bytes: the blind-push residual made visible.

One panel: bytes transferred per orbital period for the decentralised arm at
H=1 (single membership operation, no background traffic), Short vs Normal.

Normal (verified differential) drops to zero once the group converges: the Merkle roots match and 
every subsequent contact short-circuits. Short(blind-push differential) plateaus permanently: 
each node records a single per-peer head, one head cannot cover a multi-tip DAG frontier, so the
pre-computed differential never empties and the same residual events are re-sent on every contact, indefinitely, with no DAG growth.
"""
import json
import os
import sys
from collections import defaultdict

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

PERIOD_MS = 5_400_000
NORMAL = "#1f6f8b"
SHORT = "#5b2a86"


def per_period_bytes(path):
    try:
        with open(path) as f:
            d = json.load(f)
    except (FileNotFoundError, json.JSONDecodeError):
        return None
    per = defaultdict(int)
    for w in d.get("windows", []):
        per[w["start_ms"] // PERIOD_MS] += w.get("bytes_transferred", 0)
    if not per:
        return None
    periods = range(0, max(per) + 1)
    return [per[p] / 1000.0 for p in periods]


def main():
    results_dir = sys.argv[1] if len(sys.argv) > 1 else "data/results/e5"
    short = per_period_bytes(f"{results_dir}/e5_dec_H1_short.json")
    normal = per_period_bytes(f"{results_dir}/e5_dec_H1_normal.json")
    if short is None or normal is None:
        print(f"missing e5_dec_H1_short/normal in {results_dir} - skipping")
        return

    fig, ax = plt.subplots(figsize=(6.4, 4.2))
    xs = list(range(1, len(short) + 1))
    xn = list(range(1, len(normal) + 1))
    ax.plot(xs, short, "s-", color=SHORT,
            label="Blind push (Short): residual never empties")
    ax.plot(xn, normal, "o-", color=NORMAL,
            label="Verified (Normal): zero after convergence")
    ax.set_xlabel("Orbital period")
    ax.set_ylabel("Bytes transferred per period (KB)")
    ax.set_title("E5 (H=1) - Per-period cost after the group has converged")
    ax.set_ylim(bottom=0)
    ax.grid(True, alpha=0.3)
    ax.legend()
    ax.text(0.5, -0.20,
            "Single membership operation; the DAG stops growing after period 2. "
            "Short's plateau is the single-head residual re-sent every contact.",
            transform=ax.transAxes, ha="center", va="top", fontsize=8, color="0.35")

    os.makedirs("figures", exist_ok=True)
    out = "figures/e5_perperiod.png"
    plt.tight_layout()
    plt.savefig(out, dpi=150, bbox_inches="tight")
    plt.close()
    print(f"saved {out}")


if __name__ == "__main__":
    main()
