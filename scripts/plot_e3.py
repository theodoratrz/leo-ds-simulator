import json
import matplotlib.pyplot as plt
import os
import sys

NODE_COUNTS = [6, 10, 14]
TOPOLOGIES = ["bridge", "ring", "mesh"]
COLORS = {"bridge": "tab:red", "ring": "tab:orange", "mesh": "tab:blue"}
MARKERS = {"bridge": "s", "ring": "^", "mesh": "o"}

def load(path):
    with open(path) as f:
        return json.load(f)

def last_commit_s(data):
    tl = data.get("proposal_timeline", [])
    times = [max(m["node_committed_at_ms"].values()) for m in tl if m["node_committed_at_ms"]]
    return max(times) / 1000 if times else None

def completion_rate(data, n):
    tl = data.get("proposal_timeline", [])
    committed = sum(1 for m in tl if m["status"] == "Committed")
    return committed / (n - 1) if n > 1 else 1.0

def collect(results_dir):
    data = {topo: {} for topo in TOPOLOGIES}
    baseline = {}
    for n in NODE_COUNTS:
        for topo in TOPOLOGIES:
            path = os.path.join(results_dir, f"e3_{topo}_n{n}_short.json")
            if os.path.exists(path):
                data[topo][n] = load(path)
        path = os.path.join(results_dir, f"e3_centralised_n{n}.json")
        if os.path.exists(path):
            baseline[n] = load(path)
    return data, baseline

def plot(results_dir, output_path):
    data, baseline = collect(results_dir)
    fig, (ax_rate, ax_bytes) = plt.subplots(1, 2, figsize=(12, 5))

    for topo in TOPOLOGIES:
        ns, rates, byts = [], [], []
        for n in NODE_COUNTS:
            d = data[topo].get(n)
            if d is None:
                continue
            ns.append(n)
            rates.append(last_commit_s(d) / 5400)
            byts.append(sum(w["bytes_transferred"] for w in d["windows"]))
        label = f"{topo.capitalize()} (decentralised)"
        ax_rate.plot(ns, rates, marker=MARKERS[topo], linestyle="-", label=label, color=COLORS[topo])
        ax_bytes.plot(ns, byts, marker=MARKERS[topo], linestyle="-", label=label, color=COLORS[topo])

    ns, rates, byts = [], [], []
    for n in NODE_COUNTS:
        d = baseline.get(n)
        if d is None:
            continue
        ns.append(n)
        rates.append(last_commit_s(d) / 5400)
        byts.append(sum(w["bytes_transferred"] for w in d["windows"]))
    ax_rate.plot(ns, rates, marker="D", linestyle="--", label="Centralised DS (star)", color="tab:green")
    ax_bytes.plot(ns, byts, marker="D", linestyle="--", label="Centralised DS (star)", color="tab:green")

    ax_rate.set_title("Time to Last Commit")
    ax_rate.set_xlabel("Node count")
    ax_rate.set_ylabel("Orbits")
    ax_rate.legend(fontsize=8)

    ax_bytes.set_title("Total Bytes Transferred")
    ax_bytes.set_xlabel("Node count")
    ax_bytes.set_ylabel("Bytes")
    ax_bytes.legend(fontsize=8)

    fig.suptitle("E3 – Scaling across Topologies", fontsize=13)
    plt.tight_layout()
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"wrote {output_path}")

if __name__ == "__main__":
    results_dir = sys.argv[1] if len(sys.argv) > 1 else "data/results/e3"
    output_path = sys.argv[2] if len(sys.argv) > 2 else "figures/e3.png"
    os.makedirs(os.path.dirname(output_path), exist_ok=True)
    plot(results_dir, output_path)