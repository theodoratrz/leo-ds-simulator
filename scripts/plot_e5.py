"""
E5 figures — architecture comparison against a centralised hub.

Two variants, each with its own results directory and filename prefix:

  *  single membership operation, no traffic.
      Isolates the architectures on a controlled minimal workload.
  * identical background application traffic
      through BOTH architectures, so the byte comparison is like-for-like and
      reflects sustained messaging load rather than one operation.
"""
import json
import os
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

PERIOD_MS = 5_400_000
HS = [1, 2, 4, 8, 16]

HUB = "#c1440e"
DEC = "#1f6f8b"     # decentralised, Normal 
DEC_SHORT = "#5b2a86"  # decentralised, Short


def convergence_periods(path):
    """Slowest proposal's convergence, in orbital periods; None if absent."""
    try:
        with open(path) as f:
            d = json.load(f)
    except (FileNotFoundError, json.JSONDecodeError):
        return None
    c = d.get("convergence_time_ms", [])
    return (max(c) / PERIOD_MS) if c else 0.0


def total_bytes(path):
    try:
        with open(path) as f:
            d = json.load(f)
    except (FileNotFoundError, json.JSONDecodeError):
        return None
    return sum(w.get("bytes_transferred", 0) for w in d.get("windows", []))


def series(results_dir, prefix):
    """Collect (H, hub, dec-normal, dec-short) over the points on disk."""
    hs, hub_c, dec_c, hub_b, dec_b, short_b = [], [], [], [], [], []
    for h in HS:
        hc = convergence_periods(f"{results_dir}/{prefix}_hub_H{h}.json")
        dc = convergence_periods(f"{results_dir}/{prefix}_dec_H{h}_normal.json")
        hb = total_bytes(f"{results_dir}/{prefix}_hub_H{h}.json")
        db = total_bytes(f"{results_dir}/{prefix}_dec_H{h}_normal.json")
        sb = total_bytes(f"{results_dir}/{prefix}_dec_H{h}_short.json")
        if None in (hc, dc, hb, db):
            continue
        hs.append(h)
        hub_c.append(hc); dec_c.append(dc)
        hub_b.append(hb / 1000.0); dec_b.append(db / 1000.0)
        short_b.append((sb / 1000.0) if sb is not None else float("nan"))
    return hs, hub_c, dec_c, hub_b, dec_b, short_b


def plot_variant(results_dir, prefix, output_path, suptitle):
    hs, hub_c, dec_c, hub_b, dec_b, short_b = series(results_dir, prefix)
    if not hs:
        print(f"no {prefix}_* results in {results_dir} - skipping")
        return

    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(11, 4.2))

    ax1.plot(hs, hub_c, "o-", color=HUB, label="Centralised (true hub)")
    ax1.plot(hs, dec_c, "s-", color=DEC, label="Decentralised ( mode-invariant)")
    ax1.set_xlabel("Hub-pass interval H (LEO periods)")
    ax1.set_ylabel("Convergence (periods)")
    ax1.set_title("Latency: hub-gated vs hub-independent")
    ax1.set_ylim(bottom=0)
    ax1.grid(alpha=0.3)
    ax1.legend()

    ax2.plot(hs, hub_b, "o-", color=HUB, label="Centralised (true hub)")
    ax2.plot(hs, dec_b, "s-", color=DEC, label="Decentralised, verified diff (Normal)")
    ax2.plot(hs, short_b, "d--", color=DEC_SHORT,
             label="Decentralised, blind push (Short)")
    ax2.set_xlabel("Hub-pass interval H (LEO periods)")
    ax2.set_ylabel("Total bytes transferred (KB)")
    ax2.set_title("Cost")
    ax2.set_yscale("log")
    ax2.grid(alpha=0.3)
    ax2.legend()

    fig.suptitle(suptitle, fontsize=12)
    os.makedirs(os.path.dirname(output_path) or ".", exist_ok=True)
    plt.tight_layout(rect=(0, 0, 1, 0.95))
    plt.savefig(output_path, dpi=140)
    plt.close()
    print(f"wrote {output_path}")


def main():
    # optional overrides: plot_e5.py [no_traffic_dir] [traffic_dir]
    plain_dir = sys.argv[1] if len(sys.argv) > 1 else "data/results/e5"
    traffic_dir = sys.argv[2] if len(sys.argv) > 2 else "data/results/e5t"

    plot_variant(
        plain_dir, "e5", "figures/e5_crossover.png",
        "E5 - Architecture comparison (single operation, no background traffic)",
    )
    plot_variant(
        traffic_dir, "e5t", "figures/e5_symmetric.png",
        "E5t - Architecture comparison, symmetric traffic (5 msgs/generator/period)",
    )


if __name__ == "__main__":
    main()