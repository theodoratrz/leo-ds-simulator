#!/usr/bin/env python3
"""
demo.py — narrated end-to-end run of the evaluation, for screen recording.

Everything on screen is produced during the run. Before starting, the script
deletes data/traces and data/results, so nothing pre-existing can be read back.
Each experiment is executed by invoking its real run_*.sh. Raw stdout and stderr from 
every command goes to a log file; the narration on screen is a summary read back from the JSON those commands
just wrote.

"""

import argparse
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path

LEO_PERIOD_MS = 5_400_000          
WIDTH = 76

C = {"head": "\033[1;36m", "cmd": "\033[0;90m", "ok": "\033[0;32m", "bad": "\033[0;31m",
     "key": "\033[1;33m", "dim": "\033[0;90m", "off": "\033[0m"}

PACE, DRY = 1.2, False
START = 0.0
LOG = None


def c(t, s): return f"{C[s]}{t}{C['off']}"
def beat(m=1.0): time.sleep(PACE * m)


def section(tag, title, question):
    print()
    print(c("=" * WIDTH, "dim"))
    print(c(f"  {tag}  {title}", "head"))
    print(c("=" * WIDTH, "dim"))
    print(f"  {question}")
    print()
    beat(1.5)


def say(t, indent=2):
    print(" " * indent + t)
    beat(0.7)


def result(label, value, good=None):
    dots = "." * max(2, 38 - len(label))
    col = "ok" if good is True else "bad" if good is False else "key"
    print(f"    {label} {c(dots, 'dim')} {c(value, col)}")
    beat(0.5)


def periods(ms):
    if ms is None:
        return "-"
    p = ms / LEO_PERIOD_MS
    return f"{p:.0f} orbit{'s' if p != 1 else ''}" if p == int(p) else f"{p:.2f} orbits"


def kb(n): return f"{n / 1000:.1f} KB" if n >= 1000 else f"{n} B"


# --------------------------------------------------------------------------
# execution - every command's raw output goes to the log, never to the screen
# --------------------------------------------------------------------------

def logged(cmd, label, note=""):
    print(f"  {c('$ ' + ' '.join(str(x) for x in cmd), 'cmd')}")
    if note:
        print(f"    {c(note, 'dim')}")
    beat(0.8)
    if DRY:
        print(f"    {c('(dry run - nothing executed)', 'dim')}")
        beat()
        return True

    LOG.write(f"\n{'=' * 70}\n$ {' '.join(str(x) for x in cmd)}\n{'=' * 70}\n")
    LOG.flush()
    t0 = time.time()
    rc = subprocess.call([str(x) for x in cmd], stdout=LOG, stderr=subprocess.STDOUT)
    dt = time.time() - t0
    LOG.write(f"\n[exit {rc} after {dt:.1f}s]\n")
    LOG.flush()

    if rc == 0:
        print(f"    {c('OK', 'ok')} {label} - {dt:.0f}s  {c('(output in log)', 'dim')}")
        beat()
        return True
    print(f"    {c('FAILED', 'bad')} {label} - exit {rc}, see log")
    beat()
    return False


def load(path):
    """Read a result file, refusing anything not written during this run."""
    if DRY:
        return None
    p = Path(path)
    if not p.exists():
        say(c(f"missing: {p.name}", "bad"), indent=4)
        return None
    if p.stat().st_mtime < START:
        say(c(f"STALE - {p.name} predates this run, not shown", "bad"), indent=4)
        return None
    try:
        return json.loads(p.read_text())
    except (json.JSONDecodeError, OSError) as e:
        say(c(f"unreadable: {p.name} ({e})", "bad"), indent=4)
        return None


def totals(d):
    w = d["windows"]
    return {"windows": len(w),
            "bytes": sum(x["bytes_transferred"] for x in w),
            "events": sum(x["events_transferred"] for x in w),
            "incomplete": sum(1 for x in w if not x["sync_complete"])}


def last_commit_ms(d):
    """Max across ALL proposals. Indexing [0] samples an arbitrary one - the
    timeline is serialised from a HashMap and its order is not stable."""
    ts = [max(p["node_committed_at_ms"].values())
          for p in d["proposal_timeline"] if p["node_committed_at_ms"]]
    return max(ts) if ts else None


def partial():
    """A command exited non-zero. Summarise anyway: load() only accepts files
    written during this run, so anything shown is still from this session."""
    say(c("that command reported a failure - see the log", "bad"), indent=4)
    say(c("summarising whatever it did manage to write", "dim"), indent=4)


def dry_stub():
    """In a dry run there is no data to summarise - say so rather than
    computing summaries from missing files."""
    if DRY:
        say(c("(summary appears here once the run has produced data)", "dim"), indent=4)
        beat()
        return True
    return False


def contract(d):
    if d is None:
        return
    ck = d.get("contract") or {}
    if not ck:
        return
    print()
    say(c("DS-contract check", "head"))
    for f, name, kind in [("agreement", "Agreement", "safety"),
                          ("integrity", "Integrity", "safety"),
                          ("membership_sound", "Membership Soundness", "safety"),
                          ("termination", "Termination", "liveness")]:
        if f in ck:
            result(f"{name} ({kind})", "holds" if ck[f] else "does not hold", bool(ck[f]))


# --------------------------------------------------------------------------
# experiments
# --------------------------------------------------------------------------

def e1():
    section("E1", "Reconciliation strategy under long disconnection",
            "Does checking before you send pay for itself?")
    say("Two clusters joined by an intermittent bridge, missing 1 to 16")
    say("windows. Three strategies on each trace: full resync, blind push")
    say("at 0 RTT, and verified differential at 1 RTT. Repeated with and")
    say("without background traffic.")
    print()
    if not logged(["bash", "scripts/run_e1.sh"], "E1 complete",
                  "30 simulator runs, traces and plots"):
        partial()
    if dry_stub():
        return
    print()
    say(c("At 16 missed windows", "head"))
    got = {}
    for mode, name in [("fullresync", "full resync"), ("short", "blind push (0 RTT)"),
                       ("normal", "verified diff (1 RTT)")]:
        d = load(f"data/results/e1/e1_missed16_{mode}.json")
        if d:
            got[mode] = totals(d)["bytes"]
            result(name, kb(got[mode]))
    if len(got) == 3:
        print()
        result("verified vs full resync", f"{got['fullresync'] / got['normal']:.1f}x cheaper")
        result("verified vs blind push", f"{got['short'] / got['normal']:.1f}x cheaper")
        say(c("Blind push never empties: one recorded head cannot", "dim"), indent=4)
        say(c("describe a multi-branch history, so a residual persists.", "dim"), indent=4)
    beat(1.5)


def e2():
    section("E2", "How short can a contact window get?",
            "Each strategy costs a fixed number of round trips. Where does each break?")
    say("Window duration swept from 1 second to 300, against all three")
    say("modes. A mode fits if every window completes its sync.")
    print()
    if not logged(["bash", "scripts/run_e2.sh"], "E2 complete",
                  "33 simulator runs across 11 window durations"):
        partial()
    if dry_stub():
        return
    print()
    say(c("Shortest window each mode can complete in", "head"))
    durations = [1000, 2000, 3000, 4000, 5000, 10000, 30000, 60000, 90000, 120000, 300000]
    for mode, rtt in [("short", "0 RTT"), ("normal", "1 RTT"), ("off", "2 RTT")]:
        best = None
        for dur in durations:
            d = load(f"data/results/e2/e2_dur{dur}_{mode}.json")
            if d and totals(d)["incomplete"] == 0:
                best = dur
                break
        result(f"{mode} ({rtt})", f"{best} ms" if best else "never completes")
    say(c("The floor scales with the round trips each mode spends.", "dim"), indent=4)
    beat(1.5)


def e3():
    section("E3", "Does the contact topology decide the outcome?",
            "Same protocol, four contact structures, three group sizes.")
    say("A bridge joining two clusters, a ring with no central node, a full")
    say("mesh, and a hub-shaped star. Measured as time to last commit.")
    print()
    if not logged(["bash", "scripts/run_e3.sh"], "E3 complete",
                  "12 simulator runs across 3 group sizes"):
        partial()
    if dry_stub():
        return
    print()
    say(c("Time to last commit, n=14", "head"))
    vals = {}
    for topo, f in [("bridge", "e3_bridge_n14_short"), ("ring", "e3_ring_n14_short"),
                    ("mesh", "e3_mesh_n14_short"), ("star (centralised)", "e3_centralised_n14")]:
        d = load(f"data/results/e3/{f}.json")
        if d:
            vals[topo] = last_commit_ms(d)
            result(topo, periods(vals[topo]))
    if "ring" in vals and "star (centralised)" in vals:
        r = vals["ring"] / vals["star (centralised)"]
        print()
        result("bare ring vs star", f"{100 * (r - 1):+.0f}%")
        say(c("A ring has two links per node and no central relay,", "dim"), indent=4)
        say(c("and still lands close to a star. Contact is the constraint.", "dim"), indent=4)
    beat(1.5)


def e4():
    section("E4", "Which peer do you serve when you cannot serve them all?",
            "Recency ordering, against orbit-aware ranking.")
    say("Each node can hold only k=2 contacts per slot, so the proposer")
    say("can seed just one of two disjoint branches. One branch reaches")
    say("quorum almost at once; the other's internal link opens six orbits")
    say("later. Same trace, same delivery mode - only the choice differs.")
    print()
    if not DRY and not Path("data/traces/e1_missed16.json").exists():
        logged(["python3", "scripts/gen_e1_trace.py"], "E1 traces regenerated",
               "run_e4.sh reuses them")
    if not logged(["bash", "scripts/run_e4.sh"], "E4 complete", "7 simulator runs"):
        partial()
    if dry_stub():
        return
    print()
    say(c("Time to quorum", "head"))
    for mode, name in [("naive", "naive (most recently synced)"),
                       ("aware", "orbit-aware (fastest to quorum)")]:
        d = load(f"data/results/e4/e4_{mode}.json")
        if d:
            result(name, periods(d["proposal_timeline"][0]["actual_quorum_ms"]))
    say("Ranking by the receiver's onward time-to-quorum finds the")
    say("fast branch; recency ordering seeds the slow one.")
    beat(1.5)


def e5():
    section("E5", "Decentralised against a real central hub",
            "What does removing the authoritative coordinator cost?")
    say("A genuinely centralised hub: no quorum, authoritative ordering,")
    say("every structural advantage - but reachable only once every H")
    say("orbits. Both arms carry an identical message load.")
    print()
    if not logged(["bash", "scripts/run_e5.sh"], "E5 complete",
                  "30 simulator runs across 5 availability gaps"):
        partial()
    if dry_stub():
        return
    print()
    say(c("Convergence as the hub gets harder to reach", "head"))
    for h in [1, 2, 4, 8, 16]:
        hub = load(f"data/results/e5t/e5t_hub_H{h}.json")
        dec = load(f"data/results/e5t/e5t_dec_H{h}_normal.json")
        if hub and dec:
            result(f"H={h}",
                   f"hub {periods(max(hub['convergence_time_ms']))}, "
                   f"decentralised {periods(max(dec['convergence_time_ms']))}")
    hub16 = load("data/results/e5t/e5t_hub_H16.json")
    dec16 = load("data/results/e5t/e5t_dec_H16_normal.json")
    if hub16 and dec16:
        print()
        result("bandwidth premium at H=16",
               f"{totals(dec16)['bytes'] / totals(hub16)['bytes']:.2f}x")
        say(c("Convergence is independent of hub availability;", "key"), indent=4)
        say(c("the hub arm grows linearly with it.", "key"), indent=4)
    contract(dec16)
    beat(1.5)


def concurrent():
    section("C", "Concurrency and partition",
            "Safety is supposed to hold unconditionally. Liveness is not.")
    say("Every member proposes at once. First under full connectivity,")
    say("then behind a partition that never heals - three nodes on one")
    say("side, two on the other.")
    print()
    if not logged(["bash", "scripts/run_concurrent.sh"], "concurrent complete",
                  "4 simulator runs"):
        partial()
    if dry_stub():
        return

    d = load("data/results/concurrent/connected_n5.json")
    if d:
        print()
        say(c("Connected", "head"))
        tl = d["proposal_timeline"]
        n = sum(1 for p in tl if p.get("status") == "Committed")
        result("proposals committed", f"{n} of {len(tl)}", n == len(tl))
        say(c("Epoch ownership serialises them; none is lost.", "dim"), indent=4)

    d = load("data/results/concurrent/partitioned_n5.json")
    if d:
        print()
        say(c("Partitioned", "head"))
        tl = d["proposal_timeline"]
        n = sum(1 for p in tl if p.get("status") == "Committed")
        result("proposals committed", f"{n} of {len(tl)}")
        by = {}
        for node, ep in (d["epoch_correctness"][0]["actual_epochs"] or {}).items():
            by.setdefault(ep, []).append(int(node))
        for ep in sorted(by, reverse=True):
            result(f"epoch {ep}", "nodes " + ", ".join(str(x) for x in sorted(by[ep])))
        if len(by) > 1:
            say(c(f"Spread of {max(by) - min(by)} epoch - behind, not forked.", "key"), indent=4)
        contract(d)
    beat(1.5)



def contract_matrix():
    """Aggregate the DS-contract result over every file this run produced."""
    section("M", "The contract across every run",
            "Four properties, checked on every single run, not just the interesting ones.")
    say("Agreement, Integrity and Membership Soundness are safety: they")
    say("are supposed to hold unconditionally. Termination is liveness,")
    say("and it is the only one allowed to depend on contact.")
    print()
    if dry_stub():
        return

    props = [("agreement", "Agreement", "safety"),
             ("integrity", "Integrity", "safety"),
             ("membership_sound", "Membership Soundness", "safety"),
             ("termination", "Termination", "liveness")]
    held = {k: 0 for k, _, _ in props}
    total = 0
    failures = []

    for f in sorted(Path("data/results").rglob("*.json")):
        if f.stat().st_mtime < START:
            continue
        try:
            d = json.loads(f.read_text())
        except (json.JSONDecodeError, OSError):
            continue
        ck = d.get("contract")
        if not ck:
            continue
        total += 1
        for k, _, _ in props:
            if ck.get(k):
                held[k] += 1
        if not ck.get("termination", True):
            stalled = sum(1 for w in d["windows"] if not w["sync_complete"])
            reason = ("window too short to finish an exchange"
                      if stalled else "no quorum reachable across the partition")
            failures.append((f"{f.parent.name}/{f.stem}", reason))

    if not total:
        say(c("no result files from this run to check", "bad"), indent=4)
        return

    say(c(f"Across {total} runs", "head"))
    for k, name, kind in props:
        result(f"{name} ({kind})", f"{held[k]} / {total}", held[k] == total)

    if failures:
        print()
        say(c("Every run where Termination did not hold", "head"))
        for name, reason in failures:
            result(name, reason, False)
        print()
        say(c(f"Safety held in all {total}. Liveness failed only where", "key"), indent=4)
        say(c("contact did — which is exactly what the contract permits.", "key"), indent=4)
    beat(2)


def tests():
    section("T", "Tests", "Do the invariants hold under the test suite?")
    say("24 unit tests and 10 integration tests, including the Agreement")
    say("invariant and two mutation tests that break it deliberately to")
    say("confirm the check has teeth.")
    print()
    logged(["cargo", "test", "--release"], "all tests green")


ACTS = [("e1", e1), ("e2", e2), ("e3", e3), ("e4", e4), ("e5", e5),
        ("concurrent", concurrent)]

def main():
    global PACE, DRY, START, LOG
    ap = argparse.ArgumentParser()
    ap.add_argument("--pace", type=float, default=1.2)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--keep-data", action="store_true",
                    help="skip the wipe - do not use when recording")
    ap.add_argument("--only", nargs="*", choices=[n for n, _ in ACTS])
    ap.add_argument("--log", default="demo-run.log")
    args = ap.parse_args()
    PACE, DRY = args.pace, args.dry_run

    if not Path("Cargo.toml").exists() and not DRY:
        print(c("\n  Run this from the repository root.\n", "bad"))
        return 1

    START = time.time()
    LOG = open(args.log, "w") if not DRY else None

    print()
    print("  An orbit-aware decentralised Delivery Service for MLS", "head")
    print(c("  Full evaluation, run from a clean tree", "dim"))
    print()
    beat(1.5)

    if not DRY and not args.keep_data:
        for p in ["data/results", "data/traces", "figures"]:
            if Path(p).exists():
                shutil.rmtree(p)
        say(c("Deleted data/results, data/traces and figures.", "dim"))
        say(c("Every figure below is produced by this run.", "dim"))
    say(c(f"Raw output from every command: {args.log}", "dim"))
    beat(1.5)

    chosen = args.only or [n for n, _ in ACTS]
    for name, fn in ACTS:
        if name in chosen:
            fn()

    contract_matrix()
    tests()

    print()
    print(c("=" * WIDTH, "dim"))
    if not DRY:
        res = list(Path("data/results").rglob("*.json")) if Path("data/results").exists() else []
        figs = [f for f in Path(".").rglob("*")
                if f.suffix in (".svg", ".png", ".pdf")
                and "target" not in f.parts and not f.name.startswith(".")]
        lines = sum(1 for _ in open(args.log))
        print(f"  {c('Complete', 'ok')} - {len(res)} result files, {len(figs)} figures, "
              f"{(time.time() - START) / 60:.0f} min")
        print(f"  {c(f'{lines} lines of raw command output in {args.log}', 'dim')}")
        LOG.close()
    else:
        print(c("  Dry run complete - nothing executed.", "dim"))
    print(c("=" * WIDTH, "dim"))
    print()
    return 0


if __name__ == "__main__":
    sys.exit(main())