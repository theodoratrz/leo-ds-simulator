import json
import matplotlib.pyplot as plt
import os

MISSED_WINDOWS = [1, 2, 4, 8, 16]
TOTAL_NODES = 6

def load_results(path):
    with open(path) as f:
        return json.load(f)

def extract_metrics(path):
    data = load_results(path)
    if data["proposal_timeline"] and data["proposal_timeline"][0]["node_committed_at_ms"]:
        times = list(data["proposal_timeline"][0]["node_committed_at_ms"].values())
        first_commit = min(times) / 1000
        last_commit = max(times) / 1000
        spread = (max(times) - min(times)) / 1000 if len(times) > 1 else 0
        coverage = len(times) / TOTAL_NODES
        return first_commit, last_commit, spread, coverage
    return 0, 0, 0, 0

def plot_e1(output_path):
    results = {mode: {"first_commit": [], "spread": [], "coverage": [], "last_commit": []} for mode in ["on", "off", "centralised"]}

    for missed in MISSED_WINDOWS:
        for mode in ["on", "off", "centralised"]:
            if mode == "centralised":
                path = f"data/results/e1_missed{missed}_centralised.json"
            else:
                path = f"data/results/e1_missed{missed}_{mode}.json"
            first_commit, last_commit, spread, coverage = extract_metrics(path)
            results[mode]["first_commit"].append(first_commit)
            results[mode]["last_commit"].append(last_commit)
            results[mode]["spread"].append(spread)
            results[mode]["coverage"].append(coverage)
    fig, (ax1, ax2, ax3) = plt.subplots(3, 1, figsize=(10, 14))

    labels = { "on": "Decentralised (pre-computation, blind push)", "off": "Decentralised (in-window negotiation)", "centralised": "Centralised DS" }
    markers = {"on": "o", "off": "s", "centralised": "^"}

    for mode in ["on", "off", "centralised"]:
        ax1.plot(MISSED_WINDOWS, results[mode]["first_commit"], marker=markers[mode], label=labels[mode], linewidth=2)
    ax1.set_xlabel("Missed LEO windows", fontsize=12)
    ax1.set_ylabel("Time to first commit (seconds)", fontsize=12)
    ax1.set_title("E1 - Recovery Latency", fontsize=14)
    ax1.set_ylim(bottom=0)
    ax1.legend(fontsize=11)
    ax1.grid(True, alpha=0.3)

    for mode in ["on", "off", "centralised"]:
        ax2.plot(MISSED_WINDOWS, results[mode]["last_commit"], marker=markers[mode], label=labels[mode], linewidth=2)
    ax2.set_xlabel("Missed LEO windows", fontsize=12)
    ax2.set_ylabel("Time to last commit (seconds)", fontsize=12)
    ax2.set_title("E1 - Full Convergence Time", fontsize=14)
    ax2.set_ylim(bottom=0)
    ax2.legend(fontsize=11)
    ax2.grid(True, alpha=0.3)

    for mode in ["on", "off", "centralised"]:
        ax3.plot(MISSED_WINDOWS, results[mode]["coverage"], marker=markers[mode], label=labels[mode], linewidth=2)
    ax3.set_xlabel("Missed LEO windows", fontsize=12)
    ax3.set_ylabel("Fraction of nodes committed", fontsize=12)
    ax3.set_title("E1 - Node Coverage", fontsize=14)
    ax3.set_ylim(0, 1.1)
    ax3.legend(fontsize=11)
    ax3.grid(True, alpha=0.3)

    plt.tight_layout()
    os.makedirs("figures", exist_ok=True)
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"Saved plot to {output_path}")

if __name__ == "__main__":
    plot_e1("figures/e1_convergence.png")