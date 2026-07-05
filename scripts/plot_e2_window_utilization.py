import json
import os
import sys
import matplotlib.pyplot as plt
from plot_common import plot_series

DURATIONS = [5000, 10000, 30000, 60000, 90000, 120000, 300000]
MODES = ["short", "normal", "off"]
LABELS = {"short": "Short (0 RTT)", "normal": "Normal (1 RTT)", "off": "Off (2 RTT, no pre-comp)"}
COLORS = {"short": "tab:blue", "normal": "tab:orange", "off": "tab:red"}


def mean_utilisation(path):
    with open(path) as f:
        ws = json.load(f)["windows"]
    return sum(w["window_utilisation"] for w in ws) / len(ws) if ws else 0.0


def main():
    results_dir = sys.argv[1] if len(sys.argv) > 1 else "data/results/e2"
    output = sys.argv[2] if len(sys.argv) > 2 else "figures/e2_window_utilization.png"
    os.makedirs(os.path.dirname(output), exist_ok=True)

    durs = [d / 1000 for d in DURATIONS]
    series = []
    for mode in MODES:
        ys = [mean_utilisation(os.path.join(results_dir, f"e2_dur{d}_{mode}.json")) * 100 for d in DURATIONS]
        series.append({"label": LABELS[mode], "y": ys, "color": COLORS[mode]})

    fig, ax = plt.subplots(figsize=(10, 6))
    plot_series(ax, durs, series)
    ax.set_xlabel("Window duration (s)")
    ax.set_ylabel("Window utilisation (%)")
    ax.set_title("E2 - window utilisation vs delivery mode")
    ax.legend()
    fig.tight_layout()
    fig.savefig(output, dpi=150)
    print(f"wrote {output}")


if __name__ == "__main__":
    main()