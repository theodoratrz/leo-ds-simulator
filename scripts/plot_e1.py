import json
import glob
import os

import matplotlib.pyplot as plt
from plot_common import plot_series

MISSED_WINDOWS = [1, 2, 4, 8, 16]
TOTAL_NODES = 6
MODES = ["short", "centralised"]
LABELS = {
    "short": "Decentralised (Orbit)",
    "centralised": "Centralised DS",
    "normal": "Normal (1 RTT)",
    "off": "Off (2 RTT)",
}
MARKERS = {"short": "s", "centralised": "^", "normal": "o", "off": "x"}
COLORS = {"short": "tab:blue", "centralised": "tab:orange",
          "normal": "tab:green", "off": "tab:red"}
SHORT = {"short": "Orbit", "centralised": "Central", "normal": "Normal", "off": "Off"}


def load(path):
    with open(path) as f:
        return json.load(f)


def proposal_metrics(path):
    """Trace-time and accumulated-latency summary of the first proposal."""
    data = load(path)
    timeline = data.get("proposal_timeline", [])
    bandwidth = sum(w["bytes_transferred"] for w in data["windows"])
    spilled = sum(1 for w in data["windows"] if not w["sync_complete"])
    if timeline and timeline[0]["node_committed_at_ms"]:
        p = timeline[0]
        commit_times = list(p["node_committed_at_ms"].values())
        acc = list(p.get("accumulated_latency_ms", {}).values())
        return {
            "first_commit": min(commit_times) / 1000,
            "last_commit": max(commit_times) / 1000,
            "spread": (max(commit_times) - min(commit_times)) / 1000,
            "coverage": len(commit_times) / TOTAL_NODES,
            "acc_latency": (max(acc) / 1000) if acc else 0.0,
            "bandwidth": bandwidth,
            "spilled": spilled,
            "committed": True,
        }
    return {
        # not committed: break the latency line rather than plotting a
        # misleading zero (failure is shown in coverage / spilled panels)
        "first_commit": 0, "last_commit": 0, "spread": 0, "coverage": 0,
        "acc_latency": float("nan"), "bandwidth": bandwidth, "spilled": spilled,
        "committed": False,
    }


# ----- Figure 1: partition duration sweep (trace time) -----------------------

def plot_missed_windows(output_path):
    results = {m: {k: [] for k in
                   ("first_commit", "last_commit", "coverage", "bandwidth")}
               for m in MODES}
    for missed in MISSED_WINDOWS:
        for mode in MODES:
            path = f"data/results/e1/e1_missed{missed}_{mode}.json"
            if not os.path.exists(path):
                continue
            m = proposal_metrics(path)
            for k in results[mode]:
                results[mode][k].append(m[k])

    fig, axes = plt.subplots(2, 2, figsize=(12, 9))
    (ax_first, ax_last), (ax_cov, ax_bw) = axes

    for ax, key in [(ax_first, "first_commit"), (ax_last, "last_commit"),
                    (ax_cov, "coverage"), (ax_bw, "bandwidth")]:
        series = [{"label": LABELS[m], "y": results[m][key],
                   "color": COLORS[m], "marker": MARKERS[m], "short": SHORT[m]}
                  for m in MODES if results[m]["last_commit"]]
        plot_series(ax, MISSED_WINDOWS, series)

    for ax, title, ylabel in [
        (ax_first, "Time to First Commit", "Time (s)"),
        (ax_last, "Full Convergence (last commit)", "Time (s)"),
        (ax_cov, "Node Coverage", "Fraction committed"),
        (ax_bw, "Total Bandwidth", "Bytes transferred"),
    ]:
        ax.set_title(title)
        ax.set_xlabel("Missed LEO windows")
        ax.set_ylabel(ylabel)
        ax.set_ylim(bottom=0)
        ax.grid(True, alpha=0.3)
        ax.legend()
    ax_cov.set_ylim(0, 1.1)

    fig.suptitle("E1 - Partition Recovery vs Missed Windows (latency = 0)", fontsize=14)
    plt.tight_layout()
    os.makedirs("figures", exist_ok=True)
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"saved {output_path}")


# ----- Figure 2: latency sweep (the accumulated-latency result) --------------

def plot_latency_sweep(output_path):
    files = glob.glob("data/results/e1_lat/*.json")
    if not files:
        print("no latency-sweep results (run scripts/run_e1_latency.sh) - skipping")
        return

    lats, modes = set(), set()
    for f in files:
        name = os.path.basename(f).replace(".json", "")
        _, mode, lat = name.split("_")
        modes.add(mode)
        lats.add(int(lat[3:]))
    lats = sorted(lats)
    modes = [m for m in ("short", "normal", "off", "centralised") if m in modes]

    data = {m: {"acc": [], "spilled": [], "coverage": []} for m in modes}
    for mode in modes:
        for lat in lats:
            path = f"data/results/e1_lat/m4_{mode}_lat{lat}.json"
            if not os.path.exists(path):
                for k in data[mode]:
                    data[mode][k].append(float("nan"))
                continue
            m = proposal_metrics(path)
            data[mode]["acc"].append(m["acc_latency"])
            data[mode]["spilled"].append(m["spilled"])
            data[mode]["coverage"].append(m["coverage"])

    lat_s = [l / 1000 for l in lats]
    fig, (ax_acc, ax_spill, ax_cov) = plt.subplots(1, 3, figsize=(16, 5))

    for ax, key in [(ax_acc, "acc"), (ax_spill, "spilled"), (ax_cov, "coverage")]:
        series = [{"label": LABELS[m], "y": data[m][key],
                   "color": COLORS[m], "marker": MARKERS[m], "short": SHORT[m]} for m in modes]
        plot_series(ax, lat_s, series)

    ax_acc.set_title("Accumulated Protocol Latency\n(hop cost x distance to quorum)")
    ax_acc.set_ylabel("Accumulated latency (s)")
    ax_spill.set_title("Spilled Windows\n(negotiation didn't fit)")
    ax_spill.set_ylabel("Windows spilled")
    ax_cov.set_title("Node Coverage\n(did quorum complete?)")
    ax_cov.set_ylabel("Fraction committed")
    ax_cov.set_ylim(-0.05, 1.1)

    for ax in (ax_acc, ax_spill):
        ax.set_ylim(bottom=0)
    for ax in (ax_acc, ax_spill, ax_cov):
        ax.set_xlabel("Per-hop propagation latency (s)")
        ax.grid(True, alpha=0.3)
        ax.legend()

    fig.suptitle("E1 - Latency Sweep (fixed partition, missed = 4)", fontsize=14)
    plt.tight_layout()
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"saved {output_path}")


if __name__ == "__main__":
    plot_missed_windows("figures/e1.png")
    plot_latency_sweep("figures/e1_latency.png")
