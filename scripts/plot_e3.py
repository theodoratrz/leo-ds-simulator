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

def collect(results_dir):
    data = {topo: {} for topo in TOPOLOGIES}
    for n in NODE_COUNTS:
        for topo in TOPOLOGIES:
            for mode in ["short", "centralised"]:
                path = os.path.join(results_dir, f"e3_{topo}_n{n}_{mode}.json")
                if os.path.exists(path):
                    data[topo][(n, mode)] = load(path)
    return data

def plot(results_dir, output_path):
    data = collect(results_dir)
    fig, (ax_conv, ax_bytes) = plt.subplots(1, 2, figsize=(12, 5))

    for topo in TOPOLOGIES:
        color = COLORS[topo]
        marker = MARKERS[topo]
        for mode, linestyle in [("short", "-"), ("centralised", "--")]:
            ns, convs, byts = [], [], []
            for n in NODE_COUNTS:
                d = data[topo].get((n, mode))
                if d is None:
                    continue
                ns.append(n)
                convs.append(last_commit_s(d))
                byts.append(sum(w["bytes_transferred"] for w in d["windows"]))
            label = f"{topo.capitalize()} ({'decentralised' if mode == 'short' else 'centralised'})"
            conv_ns = [n for n, c in zip(ns, convs) if c is not None]
            conv_vals = [c for c in convs if c is not None]
            ax_conv.plot(conv_ns, conv_vals, marker=marker, linestyle=linestyle, label=label, color=color)
            ax_bytes.plot(ns, byts, marker=marker, linestyle=linestyle, label=label, color=color)

    ax_conv.set_title("Convergence Time (last commit)")
    ax_conv.set_xlabel("Node count")
    ax_conv.set_ylabel("Time (s)")
    ax_conv.set_ylim(bottom=0)
    ax_conv.legend(fontsize=8)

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
    output_path = sys.argv[2] if len(sys.argv) > 2 else "data/figures/e3.png"
    os.makedirs(os.path.dirname(output_path), exist_ok=True)
    plot(results_dir, output_path)