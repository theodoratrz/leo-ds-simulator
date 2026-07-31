"""
E1 figures.

Two distinct results, one script:

  * plain E1 
      Bandwidth vs disconnection duration, resource-aware vs naive full-resync.
      Only bandwidth is plotted: first-commit, last-commit and coverage are identical across 
      the two arms because commit timing is dictated by the
      contact schedule (when the bridge opens), not by the catch-up strategy.

  * E1t traffic 
      Same bridged missed-window setup, but each cluster emits background application traffic 
      every slot (rate below), so the reconciliation backlog grows with absence. 
      The resource-aware saving then widens with disconnection duration, the cost-scales-with-absence result.
"""
import json
import os
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

MISSED_WINDOWS = [1, 2, 4, 8, 16]
TRAFFIC_RATE = 5  # messages per generator per slot in the E1t runs (for the caption)

NORMAL = "#1f6f8b"  # verified differential (1 RTT)
SHORT = "#5b2a86"   # blind-push differential (0 RTT)
NAIVE = "#c1440e"   # naive full-resync
RATIO = "#5b2a86"


def total_bytes(path):
    """Sum of bytes across all windows, or None if the file is absent/unreadable."""
    try:
        with open(path) as f:
            d = json.load(f)
    except (FileNotFoundError, json.JSONDecodeError):
        return None
    return sum(w.get("bytes_transferred", 0) for w in d.get("windows", []))


def series(results_dir, prefix):
    """Return (missed, normal_kb, short_kb, naive_kb) over the points on disk.
    Normal is the verified differential (headline); Short is the blind-push
    differential; fullresync is the naive ceiling."""
    missed, normal, short, naive = [], [], [], []
    for m in MISSED_WINDOWS:
        v = total_bytes(f"{results_dir}/{prefix}_missed{m}_normal.json")
        a = total_bytes(f"{results_dir}/{prefix}_missed{m}_short.json")
        n = total_bytes(f"{results_dir}/{prefix}_missed{m}_fullresync.json")
        if a is None or n is None:
            continue
        missed.append(m)
        normal.append((v / 1000.0) if v is not None else float("nan"))
        short.append(a / 1000.0)
        naive.append(n / 1000.0)
    return missed, normal, short, naive


# ----- Figure 1: plain E1, bandwidth only --------------------

def plot_plain_e1(output_path="figures/e1.png", results_dir="data/results/e1"):
    missed, normal, short, naive = series(results_dir, "e1")
    if not missed:
        print(f"no plain-E1 results in {results_dir} - skipping")
        return

    fig, ax = plt.subplots(figsize=(6.4, 4.4))
    ax.plot(missed, naive, "^-", color=NAIVE, label="Naive (full resync)")
    ax.plot(missed, short, "s-", color=SHORT, label="Differential, blind push (Short, 0 RTT)")
    ax.plot(missed, normal, "o-", color=NORMAL, label="Differential, verified (Normal, 1 RTT)")
    ax.set_xlabel("Missed LEO windows (disconnection duration)")
    ax.set_ylabel("Total bytes transferred (KB)")
    ax.set_title("E1 - Catch-up bandwidth vs disconnection duration")
    ax.set_ylim(bottom=0)
    ax.grid(True, alpha=0.3)
    ax.legend()
    ax.text(0.5, -0.22,
            "Commit timing and node coverage are identical across arms "
            "(bridge-scheduled, not strategy-dependent); only bandwidth differs.",
            transform=ax.transAxes, ha="center", va="top", fontsize=8, color="0.35")

    os.makedirs(os.path.dirname(output_path), exist_ok=True)
    plt.tight_layout()
    plt.savefig(output_path, dpi=150, bbox_inches="tight")
    plt.close()
    print(f"saved {output_path}")


# ----- Figure 2: E1t traffic: cost + widening ratio --
def plot_traffic_e1(output_path="figures/e1_traffic.png", results_dir="data/results/e1t"):
    missed, normal, short, naive = series(results_dir, "e1t")
    if not missed:
        print(f"no E1t traffic results in {results_dir} - skipping")
        return

    ratio = [n / v for v, n in zip(normal, naive)]

    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(11, 4.2))

    ax1.plot(missed, naive, "^-", color=NAIVE, label="Naive (full resync)")
    ax1.plot(missed, short, "s-", color=SHORT, label="Differential, blind push (Short, 0 RTT)")
    ax1.plot(missed, normal, "o-", color=NORMAL, label="Differential, verified (Normal, 1 RTT)")
    ax1.set_xlabel("Missed LEO windows (disconnection duration)")
    ax1.set_ylabel("Total bytes transferred (KB)")
    ax1.set_title("Catch-up cost vs absence")
    ax1.set_ylim(bottom=0)
    ax1.grid(True, alpha=0.3)
    ax1.legend()

    ax2.plot(missed, ratio, "o-", color=RATIO)
    ax2.set_xlabel("Missed LEO windows (disconnection duration)")
    ax2.set_ylabel("Naive / verified differential (x)")
    ax2.set_title("Differential saving widens with absence")
    ax2.grid(True, alpha=0.3)

    fig.suptitle(
        f"E1t - Background traffic ({TRAFFIC_RATE} msgs/generator/slot)",
        fontsize=12,
    )
    os.makedirs(os.path.dirname(output_path), exist_ok=True)
    plt.tight_layout(rect=(0, 0, 1, 0.96))
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"saved {output_path}")


if __name__ == "__main__":
    plain_dir = sys.argv[1] if len(sys.argv) > 1 else "data/results/e1"
    traffic_dir = sys.argv[2] if len(sys.argv) > 2 else "data/results/e1t"
    plot_plain_e1(results_dir=plain_dir)
    plot_traffic_e1(results_dir=traffic_dir)