import json
import os
import sys
import matplotlib.pyplot as plt

DURATIONS = [5000, 10000, 30000, 60000, 90000, 120000, 300000]
MODES = ["short", "normal", "off"]
LABELS = {"short": "Short (0 RTT)", "normal": "Normal (2 RTT)", "off": "Off (3 RTT, no pre-comp)"}
COLORS = {"short": "tab:blue", "normal": "tab:orange", "off": "tab:red"}


def mean_utilisation(path):
    with open(path) as f:
        ws = json.load(f)["windows"]
    return sum(w["window_utilisation"] for w in ws) / len(ws) if ws else 0.0


def main():
    results_dir = sys.argv[1] if len(sys.argv) > 1 else "data/results/e2"
    output = sys.argv[2] if len(sys.argv) > 2 else "figures/e2_window_utilization.png"
    os.makedirs(os.path.dirname(output), exist_ok=True)

    plt.figure(figsize=(10, 6))
    for mode in MODES:
        durs, utils = [], []
        for dur in DURATIONS:
            path = os.path.join(results_dir, f"e2_dur{dur}_{mode}.json")
            if os.path.exists(path):
                durs.append(dur / 1000)
                utils.append(mean_utilisation(path) * 100)
        plt.plot(durs, utils, marker="o", linewidth=2, label=LABELS[mode], color=COLORS[mode])

    plt.xlabel("Window duration (s)")
    plt.ylabel("Window utilisation (%)")
    plt.title("E2 - window utilisation vs delivery mode")
    plt.legend()
    plt.tight_layout()
    plt.savefig(output, dpi=150)
    print(f"wrote {output}")


if __name__ == "__main__":
    main()