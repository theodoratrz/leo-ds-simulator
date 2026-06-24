import json
import matplotlib.pyplot as plt
import os
import sys

DURATIONS = [5000, 10000, 30000, 60000, 90000, 120000, 300000]
MODES = ["short", "normal", "off"]
LABELS = {"short": "Short (0 RTT)", "normal": "Normal (2 RTT)", "off": "Off (3 RTT, no pre-comp)"}
COLORS = {"short": "tab:blue", "normal": "tab:orange", "off": "tab:red"}

def load(path):
    with open(path) as f:
        return json.load(f)

def first_commit_ms(data):
    timeline = data.get("proposal_timeline", [])
    times = [
        min(m["node_committed_at_ms"].values())
        for m in timeline
        if m["node_committed_at_ms"]
    ]
    return min(times) if times else None

def collect(results_dir):
    data = {mode: {} for mode in MODES}
    for dur in DURATIONS:
        for mode in MODES:
            path = os.path.join(results_dir, f"e2_dur{dur}_{mode}.json")
            if os.path.exists(path):
                data[mode][dur] = load(path)
    return data

def plot(results_dir, output_path):
    data = collect(results_dir)
    fig, axes = plt.subplots(2, 2, figsize=(12, 8))
    ax_util, ax_bytes, ax_sync, ax_commit = axes.flatten()

    for mode in MODES:
        durs, utils, byts, sync_rates, commits = [], [], [], [], []
        for dur in DURATIONS:
            d = data[mode].get(dur)
            if d is None:
                continue
            ws = d["windows"]
            durs.append(dur / 1000)
            utils.append(sum(w["window_utilisation"] for w in ws) / len(ws) if ws else 0.0)
            byts.append(sum(w["bytes_transferred"] for w in ws if w["is_bridge"]))
            sync_rates.append(sum(w["sync_complete"] for w in ws) / len(ws) if ws else 0.0)
            t = first_commit_ms(d)
            commits.append(t / 1000 if t else None)

        label = LABELS[mode]
        color = COLORS[mode]
        ax_util.plot(durs, utils, marker='o', label=label, color=color)
        ax_bytes.plot(durs, byts, marker='o', label=label, color=color)
        ax_sync.plot(durs, sync_rates, marker='o', label=label, color=color)
        commit_durs = [d for d, c in zip(durs, commits) if c is not None]
        commit_vals = [c for c in commits if c is not None]
        ax_commit.plot(commit_durs, commit_vals, marker='o', label=label, color=color)

    ax_util.set_title("Window Utilisation")
    ax_util.set_xlabel("Window duration (s)")
    ax_util.set_ylabel("Fraction used for data")
    ax_util.legend()

    ax_bytes.set_title("Bytes Transferred")
    ax_bytes.set_xlabel("Window duration (s)")
    ax_bytes.set_ylabel("Bytes (bridge windows only)")
    ax_bytes.legend()

    ax_sync.set_title("Sync Completion Rate")
    ax_sync.set_xlabel("Window duration (s)")
    ax_sync.set_ylabel("Fraction of windows completed")
    ax_sync.legend()

    ax_commit.set_title("Time to First Commit")
    ax_commit.set_xlabel("Window duration (s)")
    ax_commit.set_ylabel("Time (s)")
    ax_commit.legend()

    fig.suptitle("E2 – Window Utilisation and Delivery Mode Selection", fontsize=13)
    plt.tight_layout()
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"wrote {output_path}")

if __name__ == "__main__":
    results_dir = sys.argv[1] if len(sys.argv) > 1 else "data/results/e2"
    output_path = sys.argv[2] if len(sys.argv) > 2 else "data/figures/e2.png"
    os.makedirs(os.path.dirname(output_path), exist_ok=True)
    plot(results_dir, output_path)