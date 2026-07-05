"""
E4 trace — orbit-aware PEER SELECTION under terminal contention.

5 nodes, quorum = 3, terminal budget K = 2 per node.

The proposer (node 0) seeds ONE of two disconnected 2-node branches at orbit 0.
Each branch needs both its entry contacts, so with K = 2 the proposer commits to
exactly one branch (carrying its own vote):

    SLOW branch {1,2}: entries (0,1),(0,2); the internal link (1,2) only opens
        many orbits later -> quorum {0,1,2} completes late.
    FAST branch {3,4}: entries (0,3),(0,4); the internal link (3,4) opens the
        next orbit -> quorum {0,3,4} completes almost immediately.

Branches share no nodes/links and the proposer's links exist only at orbit 0, so
a seeded branch is self-contained. Contention-aware quorum time rates the fast
entries best; naive orders by recency (tied -> lowest id) and seeds the slow
branch. Ids place the slow branch lowest on purpose.

From RECONNECT_ORBIT (well after both branches have reached quorum) the proposer
rejoins both branches, so the commit propagates to every node and the epoch
completes across the full membership (coverage 5/5). Reconnection is strictly
later than either branch's quorum, so it changes only final coverage, never the
quorum latency the ablation measures.
"""
import json
import os

P = 5400000
DUR = 90000
TOTAL_ORBITS = 14
SLOW_LINK_ORBIT = 6    # (1,2) opens here -> naive waits this long
RECONNECT_ORBIT = 8    # after both branches have (or would have) reached quorum

SLOW = [1, 2]
FAST = [3, 4]


def win(a, b, t):
    return {"node_a": a, "node_b": b, "start_ms": t, "duration_ms": DUR, "is_bridge": False}


def gen():
    w = []
    # orbit 0: proposer offers both branches; K=2 seeds exactly one
    for peer in [SLOW[0], SLOW[1], FAST[0], FAST[1]]:
        w.append(win(0, peer, 0))

    # fast branch internal link every orbit from orbit 1
    for i in range(1, TOTAL_ORBITS):
        w.append(win(FAST[0], FAST[1], i * P))

    # slow branch internal link only opens late
    for i in range(SLOW_LINK_ORBIT, TOTAL_ORBITS):
        w.append(win(SLOW[0], SLOW[1], i * P))

    # Reconnection phase: once quorum has been reached (or would have been, on
    # the slow branch), rejoin the proposer to both branches so the commit
    # propagates to everyone and the epoch completes across the membership.
    # Placed strictly after RECONNECT_ORBIT > slow-branch quorum, so it never
    # changes when quorum is first reached, only the final coverage. Only the two
    # proposer->branch edges are added; the branch-internal links (1,2)/(3,4)
    # already run at these orbits and carry the commit the last hop. K=2 holds.
    for i in range(RECONNECT_ORBIT, TOTAL_ORBITS):
        t = i * P
        for (a, b) in [(0, SLOW[0]), (0, FAST[0])]:
            w.append(win(a, b, t))

    return w


def write(path, windows):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(windows, f, indent=2)
    print(f"wrote {path} ({len(windows)} windows)")


if __name__ == "__main__":
    write("data/traces/e4.json", gen())