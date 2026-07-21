import json
import matplotlib.pyplot as plt
import os
import sys
from plot_common import plot_series

DURATIONS = [1000, 2000, 3000, 4000, 5000, 10000, 30000, 60000, 90000, 120000, 300000]
MODES = ["short", "normal", "off"]
LABELS = {"short": "Short (0 RTT)", "normal": "Normal (1 RTT)", "off": "Off (2 RTT, no pre-comp)"}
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

    durs = [d / 1000 for d in DURATIONS]
    util_series, byte_series, sync_series = [], [], []
    for mode in MODES:
        utils, byts, syncs = [], [], []
        for dur in DURATIONS:
            d = data[mode].get(dur)
            ws = d["windows"] if d else []
            utils.append(sum(w["window_utilisation"] for w in ws) / len(ws) if ws else 0.0)
            byts.append(sum(w["bytes_transferred"] for w in ws if w["is_bridge"]))
            syncs.append(sum(w["sync_complete"] for w in ws) / len(ws) if ws else 0.0)
        base = {"label": LABELS[mode], "color": COLORS[mode], "short": mode.capitalize()}
        util_series.append({**base, "y": utils})
        byte_series.append({**base, "y": byts})
        sync_series.append({**base, "y": syncs})

    # panels where modes can coincide (e.g. Normal and Off transfer identical
    # bytes): plot_series layers them and names the coincident set
    plot_series(ax_util, durs, util_series)
    plot_series(ax_bytes, durs, byte_series)
    plot_series(ax_sync, durs, sync_series)

    # first-commit time filters out non-committing points, so x differs per mode
    for mode in MODES:
        commit_durs, commit_vals = [], []
        for dur in DURATIONS:
            d = data[mode].get(dur)
            t = first_commit_ms(d) if d else None
            if t is not None:
                commit_durs.append(dur / 1000)
                commit_vals.append(t / 1000)
        ax_commit.plot(commit_durs, commit_vals, marker="o", label=LABELS[mode], color=COLORS[mode])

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
    output_path = sys.argv[2] if len(sys.argv) > 2 else "figures/e2.png"
    os.makedirs(os.path.dirname(output_path), exist_ok=True)
    plot(results_dir, output_path)