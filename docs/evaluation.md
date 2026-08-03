# Evaluation

Companion to Chapter 6 of the dissertation. Every number below is read back from
`data/results/`; the extraction is reproducible from the JSON with the plot
scripts in `scripts/`.

**Conventions.** One orbit = 5,400,000 ms. "KB" throughout means 1000 bytes, the
convention used by every plot script. Byte counts are `bincode::serialized_size`
summed over transferred **events**; Merkle root and leaf-hash exchanges are
charged as time, not as bytes (see *Limitations*).

---

## 1. What the evaluation is for

Two claims, and one architectural question.

1. **The safety/liveness split is real.** Agreement, Integrity and Membership
   Soundness hold unconditionally; only Termination depends on connectivity and
   window budget. If this holds, a partition is a delay and not a fork, which is
   exactly what MLS needs from a DS.
2. **Decentralisation is affordable.** Removing the coordinator should cost
   bandwidth, not correctness, and should buy latency independence.
3. **Where does reconciliation strategy actually matter, and where does topology
   dominate it?**

Every run emits a `ContractCheck`, so each result reports whether the guarantees
held under the corresponding conditions.

---

## 2. Contract results across the suite

116 result files. Across all of them:

| Property | Holds |
|---|---|
| Agreement | **116 / 116** |
| Integrity | **116 / 116** |
| Membership Soundness | **116 / 116** |
| Termination | 111 / 116 |

Termination fails in exactly five runs, every one of them starved of contact:

| Run | Cause |
|---|---|
| `concurrent/partitioned_n5` | genuine partition; minority never reaches quorum |
| `e2/e2_dur1000_normal` | 1 s window < Normal's 2 s negotiation cost |
| `e2/e2_dur1000_off` | 1 s window < Off's 4 s negotiation cost |
| `e2/e2_dur2000_off` | 2 s window < 4 s |
| `e2/e2_dur3000_off` | 3 s window < 4 s |

The two mechanisms are independent — one is a partition, the other is a window
too short for a handshake — which is why the split is a property of the protocol
rather than of a particular trace.

---

## 3. E1 — catch-up cost against disconnection duration

Bridged two-cluster topology, n = 6. Clusters {0,1,2} and {3,4,5} run
independently for `missed` orbits; an intermittent bridge then opens for four
recovery windows, followed by six intra-cluster drain periods. Three arms on the
**identical trace**, differing only in reconciliation.

**Total bytes transferred**

| missed | FullResync | Short (0 RTT) | Normal (1 RTT) |
|---:|---:|---:|---:|
| 1 | 70,348 | 12,128 | 4,520 |
| 2 | 83,404 | 12,496 | 4,520 |
| 4 | 74,508 | 13,232 | 4,520 |
| 8 | 91,724 | 14,704 | 4,520 |
| 16 | 91,148 | 17,648 | 4,520 |

Normal is **15.6× – 20.2×** cheaper than full resync and **2.7× – 3.9×** cheaper
than blind push, both ratios widening with absence.

**Timing is identical across all three arms, to the millisecond.** First commit
lands at `missed × P`; last commit at `(missed + 2) × P`. The two extra orbits
carry the commit back across the bridge and then to node 1, whose only scheduled
contact is the proposer. Commit latency is set entirely by the contact schedule,
so the figure reports bandwidth alone.

`ContractCheck` is all-true for all fifteen runs: the bridge is intermittently
disconnected, not permanently partitioned, so connectivity is eventually restored
and liveness returns.

---

## 4. E1t — the same, with a growing backlog

E1 moves one membership operation, so little state accumulates and the byte gap
measures redundant retransmission rather than a real backlog. E1t injects
background traffic — one generator per cluster, 5 `AppMessage` events per slot —
so the backlog a reconnecting cluster must clear scales with absence.

| missed | FullResync | Short | Normal | naive ÷ verified |
|---:|---:|---:|---:|---:|
| 1 | 601 KB | 143 KB | 44 KB | 13.6× |
| 2 | 701 KB | 125 KB | 47 KB | 14.9× |
| 4 | 863 KB | 160 KB | 54 KB | 16.0× |
| 8 | 1,257 KB | 194 KB | 68 KB | 18.6× |
| 16 | 2,185 KB | 228 KB | 95 KB | 23.1× |

The naive baseline re-transmits the accumulated backlog on every contact; the
verified differential carries each backlog event across the bridge once. Blind
push sits between the two because it re-sends its over-approximated residual at
each contact — and note it is **not monotonic** in `missed` (143 → 125 → 160 →
194 → 228), because the residual depends on where the DAG frontier happens to sit
when the bridge opens, not on absence length alone.

Where E1 shows that differential reconciliation avoids redundant transmission,
E1t shows the saving scales with absence.

---

## 5. E2 — delivery mode and the window-duration floor

Fixed topology (n = 6), fixed **1 s per-hop propagation latency**, window
duration swept over {1, 2, 3, 4, 5, 10, 30, 60, 90, 120, 300} s. Each mode is
charged `neg_cost × 2 × latency` against the window.

| mode | round trips | negotiation cost | minimum window that completes |
|---|---:|---:|---:|
| Short | 0 | 0 s | 1 s (all tested durations) |
| Normal | 1 | 2 s | **2 s** |
| Off | 2 | 4 s | **4 s** |

Each mode's floor is exactly its negotiation cost — the mechanism is visible
directly in the numbers, not inferred.

**Below the floor the contract matrix splits.** No commit is produced, the
proposal stays `Pending`, and `ContractCheck` reports Agreement, Integrity and
Membership Soundness `true` with Termination `false`. The limiting factor here is
window length, not loss of connectivity — a second, independent route to the same
safety/liveness boundary observed under genuine partition in §8.

**Bytes.** Short transfers 11,540 B total (4,140 B on bridge windows); Normal and
Off both transfer 4,396 B (1,220 B on bridge windows) at every duration where
they complete. They are byte-identical because they execute the same function.

**Deployment rule.** Off is never right in deployment: same bytes as Normal,
double the minimum window. It is retained only as the no-pre-computation
ablation. Between the other two, the crossover is the negotiation cost itself —
use the verified differential wherever a round trip fits in the window, and fall
back to blind push only where it does not.

---

## 6. E3 — scaling across topologies

n ∈ {6, 10, 14}; bridge, ring, mesh and star. The proposer issues n−1 sequential
Adds, one per epoch. Contact horizon fixed at 3n orbits, so convergence is bounded
by the graph and not by the trace running out. All arms use blind push (`short`);
the star arm additionally runs with negotiation disabled (`centralised`).

**Time to last commit (orbits)**

| n | bridge | ring | star | mesh |
|---:|---:|---:|---:|---:|
| 6 | 14 | 9 | 8 | 5 |
| 10 | 26 | 17 | 14 | 7 |
| 14 | 38 | 25 | 20 | 10 |

**Total bytes**

| n | bridge | ring | star | mesh |
|---:|---:|---:|---:|---:|
| 6 | 0.18 MB | 0.13 MB | 0.27 MB | 0.45 MB |
| 10 | 2.10 MB | 0.93 MB | 1.84 MB | 5.84 MB |
| 14 | 8.91 MB | 3.90 MB | 9.20 MB | 18.34 MB |

Every topology completes every proposal at every size, so completion rate is
uninformative and time-to-last-commit is the metric that separates them.

The informative comparison is **ring vs star**. A bare ring — two links per node,
no central relay — converges within 25% of the hub-shaped star (25 vs 20 orbits
at n = 14) while transferring 42% of its bytes. The gap widens with size:
**+12.5%** at n = 6, **+21%** at n = 10, **+25%** at n = 14.

**Byte cost tracks residual re-sent, not link count.** The mesh has the most
links and transfers the most data because every contact re-offers whatever
remains of the ancestor differential. The ring's two-neighbour degree keeps that
residual small; the star's hub re-sends its growing residual to every client each
orbit. Same conclusion as E1 by a different route: under blind push, bandwidth is
driven by repeated transmission of the same data.

**Mesh caveat.** With direct proposer-to-voter contact and sequential within-slot
processing, a vote can return to the proposer in the slot the proposal was
issued. At n = 14 the mesh retires up to **two** proposals in a single orbit
where ring and star retire one. The mesh's convergence latency is therefore an
empirical **lower bound** — an intra-slot timing advantage of the discrete-event
model that carries no cost penalty, not architectural superiority.

---

## 7. E4 — orbit-aware peer selection under contention

n = 5 (quorum 3), terminal budget k = 2. The proposer can seed exactly one of two
disjoint 2-node branches. The fast branch's internal link opens at orbit 1; the
slow branch's at orbit 6. Node ids place the slow branch lowest, so a
recency-ordered selector seeds it.

| selector | quorum reached |
|---|---:|
| naive (recency) | **6 orbits** |
| orbit-aware | **1 orbit** |

A sixfold reduction. Its **magnitude is a property of this trace** — specifically
the temporal offset between the two branches' internal links — so it is an
illustrative validation of the mechanism, not a generalisable constant. What
generalises is that contention-aware ranking reliably identifies and seeds the
branch through which quorum is soonest reachable.

**Planner as predictor.** Across the E1 missed-window sweep:

| missed | predicted | actual | difference |
|---:|---:|---:|---:|
| 1 | 5,401,000 ms | 5,400,000 ms | +1,000 ms |
| 2 | 10,801,000 | 10,800,000 | +1,000 |
| 4 | 21,601,000 | 21,600,000 | +1,000 |
| 8 | 43,201,000 | 43,200,000 | +1,000 |
| 16 | 86,401,000 | 86,400,000 | +1,000 |

Prediction and observation coincide to within 1,000 ms — exactly `HOP_COST_MS`,
the planner's tie-breaker constant, and 0.02% of an orbital period. Points lie on
`y = x` at plot resolution.

Two things this does **not** show. First, the planner models the outward leg only
and never the return of votes; it agrees here because in these traces quorum is
observed at the moment the proposal arrives. Second, because of the tie-breaker
constant the prediction sits marginally **above** the observation, so it is not a
lower bound in raw milliseconds — the "lower bound" framing holds at orbit
granularity, not at millisecond granularity.

---

## 8. E5 — against a centralised coordinator

Six group members. One authoritative hub sequences every operation with no
quorum; clients synchronise only with the hub. The decentralised arm uses a dense
client mesh over the same physical constellation. `H` = orbital periods between
hub passes.

**Single membership operation, no background traffic**

| H | hub convergence | decentralised convergence | hub bytes | dec. Normal | dec. Short |
|---:|---:|---:|---:|---:|---:|
| 1 | 1 orbit | 1 orbit | 736 | 4,680 | 159 KB |
| 2 | 2 | 1 | 736 | 4,680 | 287 KB |
| 4 | 4 | 1 | 736 | 4,680 | 544 KB |
| 8 | 8 | 1 | 736 | 4,680 | 1,056 KB |
| 16 | 16 | 1 | 736 | 4,680 | 2,081 KB |

The arms cross at **H = 2**. Hub convergence is exactly H orbits — clients learn
of the operation only at the next pass. Decentralised convergence is one orbit at
every H and under both reconciliation modes: convergence depends on architecture,
not on reconciliation strategy. By H = 16 the decentralised arm is sixteen times
faster.

Under Normal, decentralisation costs a flat **6.4×** the hub's bytes in exchange
for hub-independent latency. Blind push instead grows to **2,828×** the hub at
H = 16 on the same single-operation workload — growth that tracks trace duration,
not workload, because the residual is retransmitted on every contact for ever.

**Per-period cost at H = 1** shows the mechanism directly:

| period | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Short | 12,088 | 18,800 | 21,360 | 21,360 | 21,360 | 21,360 | 21,360 | 21,360 |
| Normal | 3,704 | 976 | 0 | 0 | 0 | 0 | 0 | 0 |

The DAG stops growing after period 2. Normal drops to zero once Merkle roots
match; Short settles at a permanent **21,360 B per period** plateau. This is the
single-head/multi-tip limitation made visible: a single recorded head cannot
describe a multi-branch frontier, so the ancestor differential never empties and
blind push cannot tell that it is done.

**E5t — identical offered load (5 msgs/generator/period, both arms)**

| H | hub | dec. Normal | ratio |
|---:|---:|---:|---:|
| 1 | 17 KB | 34 KB | 2.0× |
| 2 | 32 KB | 57 KB | 1.8× |
| 4 | 60 KB | 101 KB | 1.7× |
| 8 | 117 KB | 191 KB | 1.6× |
| 16 | 231 KB | 369 KB | **1.60×** |

The latency crossover is unchanged, but the byte gap narrows from 6.4× to 1.6×.
The single-operation gap is therefore the **fixed cost of quorum formation**, not
an ongoing per-message overhead — under real traffic it amortises away.

The hub-pass model is conservative in the hub's favour: one simulated pass
synchronises all clients simultaneously, whereas real ground-station passes are
staggered. A staggered model would only slow the centralised arm further.

---

## 9. Concurrent proposers

Every node raises a distinct Add at once — genuine contention for an epoch slot.
Deterministic epoch ownership serialises them: a node proposes only at an epoch
it owns, so each epoch admits exactly one proposal and the safe single-proposer
path applies throughout.

**Connected** (n ∈ {3, 5, 7}): all n proposals commit across n consecutive epochs
in owner order; every node ends at epoch n; all four contract properties `true`.

**Partitioned** (n = 5, bridge severed): the three-node majority advances to
epoch 5 while the two-node minority holds at **epoch 4**. The minority is not
forked — it holds a consistent membership for its epoch, and the per-epoch safety
check passes. All three safety properties hold; Termination is `false`.

This is the safety/liveness split at its sharpest: concurrency is resolved by
serialisation, and partition produces lag rather than divergence.

---

## 10. Limitations

Bounding the claims, not the contribution.

1. **MLS is mocked.** The evaluation shows the DS supplies the conditions MLS
   requires; it measures no cryptographic property. The artefact is not a secure
   messaging system.
2. **Negotiation bytes are not counted.** `bytes_transferred` covers transferred
   events only. Merkle roots and leaf-hash sets are charged as time through
   `neg_cost` but never as bytes. For E1 at missed = 16, root exchange alone
   (2 × 32 B per contact over 112 windows ≈ 7.2 KB) already exceeds Normal's
   entire reported 4,520 B, before leaf-hash sets. **Normal's and Off's byte
   figures are event bytes, not wire bytes, and their advantage over Short is
   overstated by an unmeasured amount.** The comparative ordering across arms is
   unaffected — every configuration is measured the same way — but the ratios are
   not absolute.
3. **The blind-push residual is structural**, not an experimental artefact: the
   pre-computed differential never empties, so its steady-state cost grows
   linearly with group size on a ring and quadratically on a mesh.
4. **Add-only.** Remove is implemented but never exercised; `Reject` and
   `PcsKeyUpdateProposal` are declared but never generated. The Membership
   Soundness predicate is written for Add-only histories. This is the one genuine
   restriction on coverage.
5. **Quorum is fixed at the construction-time node count**, not current
   membership, and progress assumes each epoch owner eventually becomes
   reachable. Neither is explored experimentally.
6. **Traces are synthetic**, pre-computation is a cost model rather than a second
   implementation, and events within a slot are processed sequentially — which
   gives dense topologies a modest timing advantage, reported as a lower bound.
7. **Single seed, no drops.** All 116 published runs use seed 42 with
   `drop_probability = 0.0`. The stochastic bridge-drop path is never exercised
   in the shipped results, and no multi-seed sweep is included.
8. **Snapshot pruning is never triggered.** `MAX_SNAPSHOTS` is 1000; the largest
   run produces 13 snapshots. Bounded storage is a property of the mechanism, not
   something these experiments demonstrate.

Limitations 2, 3 and 6 are findings in their own right: the non-emptying
differential is the mechanism behind the blind-push plateau, and in-window
negotiation is why the "usable short passes" half of the pre-computation
objective is only partially achieved.