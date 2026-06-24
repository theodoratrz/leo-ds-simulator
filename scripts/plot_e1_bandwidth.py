import json
import matplotlib.pyplot as plt
import os

MISSED_WINDOWS = [1, 2, 4, 8, 16]

def load_results(path):
    with open(path) as f:
        return json.load(f)

def extract_bandwidth(path):
    data = load_results(path)
    return sum(w["bytes_transferred"] for w in data["windows"])

def plot_bandwidth(output_path):
    results = {mode: [] for mode in ["on", "off", "centralised"]}

    for missed in MISSED_WINDOWS:
        for mode in ["on", "off", "centralised"]:
            if mode == "centralised":
                path = f"data/results/e1_missed{missed}_centralised.json"
            else:
                path = f"data/results/e1_missed{missed}_{mode}.json"
            results[mode].append(extract_bandwidth(path))

    plt.figure(figsize=(10, 6))
    labels = { "on": "Decentralised (pre-computation, blind push)", "off": "Decentralised (in-window negotiation)", "centralised": "Centralised DS" }
    markers = {"on": "o", "off": "s", "centralised": "^"}

    for mode in ["on", "off", "centralised"]:
        plt.plot(MISSED_WINDOWS, results[mode], marker=markers[mode], label=labels[mode], linewidth=2)

    plt.xlabel("Missed LEO windows", fontsize=12)
    plt.ylabel("Total bytes transferred", fontsize=12)
    plt.title("E1 - Bandwidth Overhead", fontsize=14)
    plt.legend(fontsize=11)
    plt.grid(True, alpha=0.3)
    plt.tight_layout()
    os.makedirs("figures", exist_ok=True)
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"Saved plot to {output_path}")

if __name__ == "__main__":
    plot_bandwidth("figures/e1_bandwidth.png")