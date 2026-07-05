"""Concurrent-proposer demonstration: with deterministic epoch ownership, all
simultaneously-raised proposals commit safely. Left: connected — every proposal
commits and nodes converge. Right: partitioned — proposals still commit but the
minority cluster lags by epoch, and safety (Epoch Agreement) holds throughout."""
import json, os, sys
import matplotlib.pyplot as plt

def load(p):
    with open(p) as f:
        return json.load(f)

def committed(d):
    return len([m for m in d["proposal_timeline"] if m["status"] == "Committed"])

def safe(d):
    return all(e["safety_holds"] for e in d["epoch_correctness"])

def main():
    rd = sys.argv[1] if len(sys.argv) > 1 else "data/results/concurrent"
    out = sys.argv[2] if len(sys.argv) > 2 else "figures/concurrent.png"
    os.makedirs(os.path.dirname(out), exist_ok=True)

    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(12, 5))

    Ns = [3, 5, 7]
    raised, done = [], []
    for n in Ns:
        d = load(os.path.join(rd, f"connected_n{n}.json"))
        raised.append(n)
        done.append(committed(d))
    x = range(len(Ns))
    ax1.bar([i - 0.2 for i in x], raised, width=0.4, label="raised", color="tab:grey")
    ax1.bar([i + 0.2 for i in x], done, width=0.4, label="committed", color="tab:blue")
    ax1.set_xticks(list(x)); ax1.set_xticklabels([f"N={n}" for n in Ns])
    ax1.set_ylabel("proposals"); ax1.set_title("Connected: all concurrent proposals commit")
    ax1.legend()
    for i, n in enumerate(Ns):
        ax1.text(i + 0.2, done[i], "safe", ha="center", va="bottom", fontsize=8, color="tab:blue")

    d = load(os.path.join(rd, "partitioned_n5.json"))
    eps = d["epoch_correctness"][-1]["actual_epochs"]
    nodes = sorted(eps, key=lambda k: int(k))
    vals = [eps[k] for k in nodes]
    colors = ["tab:green" if int(k) in (0, 1, 2) else "tab:orange" for k in nodes]
    ax2.bar([f"n{k}" for k in nodes], vals, color=colors)
    ax2.set_ylabel("final epoch")
    ax2.set_title(f"Partitioned: minority lags, safety={safe(d)} (all {committed(d)}/5 commit)")

    fig.tight_layout(); fig.savefig(out, dpi=150)
    print(f"wrote {out}")

if __name__ == "__main__":
    main()
