# Design

An orbit-aware decentralised Delivery Service (DS) for MLS (RFC 9420) over
LEO-satellite delay-tolerant networks (DTNs).

This document is the engineering companion to Chapter 4 of the dissertation. It
describes what the `catchup-simulator` crate implements. Where the two differ,
the code is authoritative and the divergence is noted inline.

---

## 1. System model and assumptions

### Network

Nodes are CubeSat-class satellites whose connectivity is governed by orbital
mechanics. Contact is intermittent but **predictable**: the times and durations
of future contact windows are known before they open. The design assumes only
that a contact schedule is available before each window begins. A contact is

```
ContactWindow { node_a, node_b, start_ms, duration_ms, is_bridge }
```

where `is_bridge` marks a contact joining two otherwise-separate partitions.

Traces are generated **analytically** at a nominal 5400 s LEO orbital period
(`scripts/gen_*_trace.py`), not propagated from ephemeris. No SGP4 or TLE
propagation is performed anywhere in the running code. `data/starlink-100626.tle`
and `scripts/select_sats.py` are retained as provenance for the orbital
parameters but are not on any execution path.

### Nodes

Each node has bounded storage and a fixed number of communication terminals,
modelled as a per-node budget `k`: the maximum number of contacts a node can
service in a single time slot (`SimConfig::terminal_budget`, `None` = unlimited).

### Failure model

Reordering, delay, dropping and partitioning — the DS misbehaviours MLS already
tolerates. In an orbital setting these are normal operating conditions, not
attacks. Nodes are **honest but intermittent**: they follow the protocol and go
offline frequently. Byzantine behaviour, including equivocation, is out of scope.

### Cryptographic boundary

MLS owns all cryptography; the DS layer owns liveness and ordering. MLS is
represented by `MlsMock`, which records applied actions and counts self-updates
and performs no cryptographic operation. **No key material exists anywhere in the
crate, and no claim is made about the cipher suite or signature scheme** — that
is a property of whatever MLS implementation sits above this layer, not of this
design.

### Hardware

NIST-style hardware hardening is assumed, so on-board state is protected by
tamper-resistant storage. This is used only to justify that snapshots need not
provide an additional security boundary. It has no bearing on protocol logic.

---

## 2. The DS contract

MLS delegates sequencing to an external DS but does not say how to build one.
The dependency is formalised as four properties an implementation can check
directly against node state (`ContractCheck` in `src/simulator/metrics.rs`):

| Property | Kind | Definition |
|---|---|---|
| **Agreement** | safety | No two nodes hold different memberships while at the same epoch. |
| **Integrity** | safety | Every node's epoch number equals the number of commits it has applied. |
| **Membership Soundness** | safety | Membership = founders + committed Add targets − committed Remove targets. |
| **Termination** | liveness | Every proposal raised is eventually committed on every node. |

The three safety properties hold **unconditionally, including under partition**.
Termination depends on connectivity and on contact windows long enough to carry
the required exchange. This split is the design's central claim.

Mapping onto the six DS-contract properties of Paillat et al.: Epoch Agreement →
Agreement; Epoch Termination → Termination; Epoch Validity and Epoch-Content
Consistency → Integrity; Proposal Validity and Proposal Totality → Membership
Soundness.

---

## 3. Data model

Each node maintains two append-only streams:

- a **global stream**, synchronised between peers, carrying epoch evidence
  (proposals, votes, rejects, commits) and application payloads; and
- a **local stream**, private to the node and never synchronised. It holds
  planner output only.

The global stream is a **hash-linked DAG**. Each event records:

| field | meaning |
|---|---|
| `event_type` | the payload (below) |
| `epoch` | the logical epoch in which the event was created |
| `author` | the originating node |
| `parents` | hashes of the events this event causally follows |

An event's identifier is the SHA-256 digest of its canonical `bincode`
serialisation over those four fields in declaration order. `parents` holds the
DAG tips present at creation time, sorted, so parent sets and therefore event
hashes are independent of `HashSet` iteration order. There is **no wall-clock
time**: epoch numbers are the only notion of logical time, and causal order is
carried entirely by parent links.

### Event types (`src/dag/mod.rs`)

| variant | status |
|---|---|
| `MembershipProposal { target, action }` | constructed and handled |
| `Vote { proposal_id }` | constructed and handled |
| `Reject { proposal_id }` | **handled on receipt, but never constructed by any experiment** — `Node::reject` exists and is not called |
| `Commit { proposals, new_epoch_id }` | constructed and handled; `proposals` is typed as a vector but execution enforces single-proposal commits |
| `AppMessage { author_seq }` | constructed by the background-traffic path; no consensus effect, but occupies the global stream and must be reconciled |
| `PcsKeyUpdateProposal { target }` | **reserved variant; neither constructed nor handled** |

---

## 4. Membership and epoch advancement

### 4.1 Epoch ownership

Exactly one proposer is authorised per epoch. Node `i` owns epoch `e` iff

```
e mod group_size == i
```

`group_size` is the **node count fixed at construction** (`SimConfig::node_count`,
derived from the trace), not the current membership set. Ownership rotates
deterministically and is offline-computable from the epoch index alone, so it
needs no coordination.

Nodes *that are at the same epoch* compute the same owner, so contention for an
epoch slot cannot arise among them. This is deliberately weaker than "all nodes
agree on the current epoch": under partition, nodes are at *different* epochs by
design (§7), and each side computes the owner for its own epoch. Safety does not
depend on global epoch agreement; it comes from the contiguous chain of §4.3.

The trade-off is a liveness dependency: progress at epoch `e` requires
`owner(e)` to reach a quorum. That is acceptable when contact is predictable and
every node is periodically reachable.

### 4.2 Proposal lifecycle

1. The epoch owner emits a `MembershipProposal`.
2. A member that observes a proposal **at its current epoch**, and has not
   already voted this epoch, emits a `Vote`.
3. When distinct endorsements reach a **majority quorum** — `floor(n/2) + 1`,
   `n` = the node count fixed at construction — **any** node observing the
   quorum emits a `Commit`, not only the proposer.
4. Applying the commit advances the epoch by one, calls
   `MlsInterface::apply_commit`, updates membership, resets the per-epoch vote
   flag and takes a snapshot.

Votes are a `HashSet` of voter ids per proposal, so repeated votes are idempotent.
A proposal is identified by the hash of the event containing it; because that
hash covers the event's epoch, votes cannot be combined across epochs.

A majority quorum guarantees at most one commit per epoch: there are not enough
distinct members to form two majorities.

Fixing the quorum to the construction-time `n` rather than to current membership
is sound for the Add-only workloads evaluated here. The trade-off is recorded as
a limitation, not resolved.

### 4.3 The contiguous epoch chain

Commits are applied in a **strictly contiguous epoch chain**
(`Node::integrate_commit`):

- a commit whose proposal epoch **equals** the node's current epoch is applied
  immediately, then `drain_pending` cascades any buffered commits that have
  become contiguous;
- a commit for a **later** epoch is buffered in `pending_commits`;
- a commit for an **earlier** epoch, or one already in `committed_proposals`, is
  discarded as a duplicate.

`Node::try_commit` applies the same gate on the quorum path: a node that observes
quorum for a later-epoch proposal does not commit it, because doing so would skip
an epoch.

This forbids the failure mode where votes overtake commits along a long
propagation path: a node that misses a commit **lags** rather than diverging.
Consequently, if two nodes are at the same epoch they hold the same membership —
which is exactly Agreement.

---

## 5. Ordering and convergence

The global stream is a **causal DAG**; the committed epochs form a **total
order**. Group state (epoch and membership) is a pure function of the committed
prefix, so nodes that have applied the same commits hold identical state
regardless of the order in which they saw concurrent non-commit events.

Topological sort breaks ties between concurrent events hash-lexicographically, so
nodes holding identical event sets derive identical orderings without
coordinating.

---

## 6. Catch-up protocol

### 6.1 Three-phase window model

The division is **analytical**: the phases describe the order of operations
during a contact and do not correspond to separate software modules. The delivery
mode is fixed once per run and is never negotiated per window.

- **Before (pre-computation).** Contacts are scored, sorted and selected greedily
  in score order, skipping any whose endpoints have exhausted their `k`
  terminals. Where the ancestor differential is used, it is computed from the
  peer's stored `last_known_head`.
- **During (exchange).** A window gate is applied, then the mode's exchange runs.
- **After (integration).** Received events are topologically sorted and
  integrated; a vote is cast if eligible; quorum is checked; commits are drained
  in strict epoch order; the Merkle tree is rebuilt; per-peer state is updated.

### 6.2 Peer selection

| policy | scoring |
|---|---|
| naive | recency — most-recently-synced peers first (`last_sync_epoch`) |
| orbit-aware | class first (contacts where **exactly one** endpoint holds the proposal rank ahead of those where both or neither do), then the **receiver's** estimated onward time-to-quorum |

Scoring the receiver rather than the best of both endpoints stops a
well-connected sender's optimistic value from governing every window it touches.

Orbit-awareness governs peer **selection**, not proposal **timing**: proposals are
emitted immediately, because waiting never yields a better schedule in the
planner's model.

### 6.3 The quorum planner

`critical_path_to_quorum` runs a Dijkstra forward pass over the known contact
schedule, computing the earliest time the proposal reaches each node, and returns
the time at which the `quorum_size`-th node is reached. A 1 s per-hop constant
(`HOP_COST_MS`) breaks ties between paths that reach quorum in the same window;
it is orders of magnitude below an orbital period and never changes which orbit
quorum lands in.

The model covers the **outward leg only** — it does not model votes returning to
an observing node. It is a ranking heuristic, not a latency predictor.

### 6.4 Reconciliation — two distinct mechanisms

These are genuinely different code paths, not one mechanism with a verification
step bolted on. The distinction matters for reading the results.

**Ancestor differential** (`Dag::get_events_since`). Given the peer's last-known
head `h`, send every event that is **not an ancestor of `h`**, in topological
order. Correct under concurrency: any event concurrent with `h` is by definition
not an ancestor of `h` and is therefore included. It may **over-approximate**
(re-sending an event the peer obtained by another path, which the receiver
absorbs idempotently) but never under-sends.

Because `last_known_head` is a **single hash** while a DAG has **several
concurrent tips**, this differential never fully empties. That is a structural
property of the design, and it is what produces the blind-push plateau in the
evaluation.

**Merkle leaf-set difference** (`Simulator::negotiate_missing_events`). Both
endpoints rebuild a binary Merkle tree, compare roots, and — if the roots differ
— compare full leaf-hash sets and transfer exactly the set difference. This path
does **not** use the ancestor differential at all.

### 6.5 Delivery modes

| mode | `neg_cost` | reconciliation path | behaviour |
|---|---|---|---|
| **Short** | 0 | ancestor differential | blind-push the differential; no negotiation, so it never spills |
| **Normal** | 1 | Merkle leaf-set difference | compare roots, then leaf hashes, then transfer only what is missing |
| **Off** | 2 | Merkle leaf-set difference | **identical code path to Normal**; charged two round trips instead of one |
| **FullResync** | 0 | none | blind-push the entire retained state on every contact (naive baseline) |
| **Centralised** | 0 | ancestor differential | push without negotiation and without per-hop delay |

Normal and Off transfer **identical bytes** because they execute the same
function; they differ only in the round trips charged. Off is retained as the
no-pre-computation ablation, not as a deployable mode.

### 6.6 The window gate

```
hop_cost = neg_cost × 2 × propagation_latency_ms
if propagation_latency_ms > 0 and hop_cost > window.duration_ms:
    spill
```

A spilled window transfers nothing, leaves `sync_complete = false` and
`last_known_head` unchanged, and defers the exchange to the next scheduled
contact. Short is charged no round trips and therefore never spills at any
latency; its cost surfaces as redundant bytes instead of a missed window.

---

## 7. Snapshots, storage and partition semantics

A snapshot `{membership, epoch, dag_tips, pending_proposals}` is taken on every
epoch advance. Each pending proposal carries its hash together with the votes and
rejections seen so far, so a proposal in progress resumes rather than restarting.
Nodes retain `MAX_SNAPSHOTS` (currently a hardcoded 1000) and prune DAG events
below the oldest retained snapshot. Under the hardware-hardening assumption,
snapshots serve storage efficiency alone.

Two regimes are separated:

- **Intermittent connectivity.** Contact is sparse but present. Reconnection
  eventually carries every vote and commit; quorum completes and every node
  advances. The protocol **terminates**.
- **Genuine partition.** A subset has no contact path for the duration of the
  run. All three safety properties still hold; **termination gives way**.
  Isolated nodes remain at an earlier epoch and never diverge, and converge once
  contact is restored. Lag is not a fork.

---

## 8. The MLS interface boundary

The DS touches MLS at two declared points (`src/mls_interface/mod.rs`):

- `apply_commit(action, target)` — invoked from the commit path on every
  committed proposal. This is the **only** MLS-side effect the simulator
  observes.
- `self_update()` — declared for post-compromise key updates; **never invoked by
  the DS** in any experiment.

The DS never reads key material, alters ratchet trees, or executes cryptographic
routines. Its only duty is causal, in-order delivery of commits to every node.

---

## 9. Evaluation design

### 9.1 What every run reports

- **Bytes on the wire** — `bincode::serialized_size` summed over transferred
  events, across all windows.
- **Convergence time** — proposal creation to the last node committing it.
- **Catch-up latency** — spread between the first and last node to commit.
- **Window utilisation** — `1 − hop_cost / duration`, and whether the window
  spilled.
- **Epoch correctness** — whether all nodes end at the same epoch, and whether
  nodes at a common epoch hold identical membership.
- **`ContractCheck`** — the four booleans of §2. Agreement is additionally
  evaluated as a running invariant after **every** window, so a fork that later
  heals still fails the run.

### 9.2 Experiments

| | Question | Independent variable | Arms |
|---|---|---|---|
| **E1** | What does catch-up cost as a function of absence? | missed windows ∈ {1,2,4,8,16} | FullResync / Short / Normal |
| **E1t** | The same, with a backlog that grows with absence | missed windows, 5 msgs/generator/slot | FullResync / Short / Normal |
| **E2** | How short can a window get before a mode fails? | window duration ∈ {1…300} s at 1 s/hop latency | Short / Normal / Off |
| **E3** | Does contact topology decide the outcome? | topology × group size (n ∈ {6,10,14}) | bridge / ring / mesh / star |
| **E4** | Does orbit-aware peer selection pay off under a terminal budget? | naive vs orbit-aware, k = 2 | plus planner-vs-actual on the E1 traces |
| **E5** | What does removing the central coordinator cost? | hub-pass interval H ∈ {1,2,4,8,16} | true hub / decentralised Normal / decentralised Short |
| **E5t** | The same under identical offered load | H, 5 msgs/generator/period both arms | as E5 |
| **concurrent** | Do the guarantees survive concurrency and partition? | connected (n ∈ {3,5,7}) vs partitioned (n = 5) | — |

### 9.3 Baselines

Two baselines, isolating two different things.

**`FullResync`** varies the *reconciliation strategy* while holding topology and
protocol constant: it blind-pushes the whole retained state on every contact
instead of a differential. Comparing against it isolates the value of
differential reconciliation, with no architectural confound.

**`HubSimulator`** varies the *architecture* while holding reconciliation aside.
A single authoritative hub sequences every operation with **no quorum**: it
applies an uploaded proposal on receipt, appends the proposal and its commit to
an ordered log, and advances its own epoch. Clients synchronise only with the
hub, never with one another. Over one physical constellation the decentralised
arm uses inter-client links and the centralised arm uses only client–hub links;
that mutual exclusion is the definition of the architecture, not a handicap. The
hub's structural advantages — no quorum rounds, no peer reconciliation,
authoritative ordering — are deliberately retained rather than hobbled, so any
observed benefit of decentralisation is not an artefact of an unfair comparison.
Byte counts use the same `bincode` serialisation in both arms.

The hub-pass model is deliberately generous: one simulated pass synchronises all
clients at once, whereas real ground-station passes are staggered. Any crossover
found is therefore a conservative bound on where decentralisation starts to win.

