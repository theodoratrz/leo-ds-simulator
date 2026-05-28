# Protocol Design — High-Level Specification

## 1. Design Philosophy

- **Protocol-agnostic**: The catch-up protocol operates at the Delivery Service (DS) layer. It guarantees the preconditions of the messaging protocol above it (causal ordering, epoch advancement) without modifying that protocol.
- **MLS as instantiation**: MLS (RFC 9420) is the primary instantiation because it represents the most demanding DS requirements. The protocol treats MLS as a black box.
- **LEO as instantiation**: LEO satellite constellations are the primary network instantiation. The protocol generalises to any DTN with predictable, intermittent connectivity.

## 2. Protocol Stack

```
Streams (foundational model)
  └── Dual stream (architecture)
        └── DAG + Merkle + CRDT + Quorum (mechanisms)
              └── Orbit-aware pre-computation (optimisation)
                    └── MLS (instantiation)
```

## 3. System Inputs

- **Pre-computed contact traces**: TLE-generated (SGP4/skyfield) schedules defining which nodes can communicate, when, and for how long.
- **Node profiles**: CubeSat-class hardware constraints (storage, compute, bandwidth).
- **MLS KeyPackages**: Pre-provisioned keying material for new nodes.

## 4. Dual-Stream Architecture

Each node maintains two streams:

- **Global stream**: Public epoch evidence only: proposals, commits, membership changes, public group state. Synced between nodes via Merkle reconciliation.
- **Local stream**: Private to the node. Contains the node's own pending events and private key material. Never synced.

The DAG records *that* an epoch transition happened, not the key material itself.

## 5. Node Lifecycle

### 5.1 Joining

The protocol does not dictate *who* proposes a new node's addition, that is an application-level decision. The protocol handles what happens after a proposal exists.

1. An existing group member proposes the addition. The protocol can use the contact schedule to route the proposal through whichever existing member has the earliest contact window.
2. The proposal propagates through the network via normal data exchange.
3. Quorum confirms the proposal (majority of nodes vote).
4. Epoch advances. MLS derives keys for the new node (MLS's responsibility, not ours).
5. On first contact window, the new node receives: the latest **snapshot** of the global stream, plus all events after it. This gives it a verified starting point without needing the full history.

### 5.2 Normal Operation: Three-Phase Window Model

#### Before Window (Pre-computation)

The node knows from the contact schedule which peers it will see and for how long.

**Per-peer state stored:**
- Last-known DAG head (hash) for the peer: the anchor from the last completed sync.
- Sync-complete flag: whether the previous sync finished or was interrupted.

**Peer ordering:**
- Peers ordered by recency of last contact (most recent first).
- Rationale: recently-seen peers have the smallest diffs, so they sync fastest. This maximises the number of peers synced per window, which maximises group-wide state coverage and helps quorum advancement.

**Mechanism:**
- Merkle reconciliation only. In a constellation with predictable orbits and transitive connectivity, every peer has a pre-computable diff. 
- Pre-compute Merkle diff between current global stream head and each peer's last-known head.

#### During Window (Data Exchange)

1. **Exchange current heads**: Quick comparison to check if the pre-computed diff is still accurate (the peer may have synced with others since last contact).
2. **Transfer events**: Send/receive whatever the other is missing. No ordering required during transfer. Events are hash-linked, so causal order can be reconstructed afterwards.
3. **Quorum participation**: If a proposal is pending, vote. Votes are explicit (signed proposal hash), piggybacked onto the data exchange. Non-conflicting proposals (e.g., add X and remove Y) can be batched into a single commit. Nodes can also explicitly reject proposals (see Section 6).
4. **Fragmentation**: If the window runs out before transfer completes, it picks up in the next window with the same or another peer. The stream model handles this naturally.

#### After Window (State Integration)

1. **Topological sort**: Order received events using the hash-linked DAG to reconstruct causal ordering. Merge any branches.
2. **Integrate into global stream**: Apply sorted events.
3. **Update per-peer state**: Record the new last-known head for each peer synced in this window.
4. **Snapshot**: Take a snapshot of the global stream head as a clean anchor point (storage efficiency, reconnection reference, Merkle diff base).
5. **Check quorum**: If any pending proposal has reached majority, commit locally and advance epoch. Reset vote flag.

### 5.3 Missed Windows and Reconnection

**Missed windows are not emergencies.** A node can miss a window for mundane reasons (hardware glitch, debris avoidance). The protocol does not trigger epoch advancement on a single missed window.

**Detection**: Absence of a node's events in the global stream over time is the signal, not individual missed contacts. This emerges naturally from the stream, no explicit "missed contact" events needed.

**Reconnection self-healing (correct order):**
1. Reconnect.
2. Compare sealed local snapshot (hash of local state at window close) against current local state. Purely internal, no peers involved.
3. Match → not tampered. Catch up via Merkle diff, then rejoin quorum.
4. Mismatch → propose MLS key update *first*, then catch up into the new epoch.
5. Never catch up before self-check. Doing so would compromise forward secrecy.

**Snapshot sealing**: Under the NIST hardware hardening assumption (tamper-resistant storage), the sealed snapshot is not a security mechanism. Hardware protects state at rest. Hash chain integrity at merge time (local stream reconnects to last known global stream anchor) is sufficient for tamper detection. Snapshots remain for storage efficiency only.

**PCS and missing nodes**: The regular PCS update schedule handles key rotation. If a node is absent for an extended period, any group member can propose a key update or eventually a removal. The PCS vulnerability window equals disconnection duration. The same limitation as RFC 9420, but predictable from the orbital schedule.

## 6. Proposals and Quorum

### Proposal Types

Three types of proposals require quorum:
- **Membership change** (add/remove a node)
- **PCS key update** (rotate keys for a node, can be self or another node absent for too long)
- **Self-clearance** (after reconnection with tamper detection mismatch)

### Proposal Flow

1. Any group member can propose at any time.
2. The proposal enters the global stream and propagates through normal data exchange.
3. Nodes vote for the **first proposal they see** for a given epoch.
4. Votes are explicit events: **Vote (yes)** or **Reject (no)**.
5. Majority quorum (`floor(n/2) + 1`) guarantees at most one proposal wins mathematically, two proposals cannot both reach majority.
6. On quorum, any node observing the threshold commits locally. Duplicate commits for the same proposal are harmless, the second is discarded since the epoch already advanced.

### Voting Rules

- A node votes for the first proposal it receives for the current epoch.
- A node can explicitly reject a proposal by casting a Reject vote.
- Vote flag resets on each epoch advancement.
- If a proposal cannot reach majority (enough Reject votes), it is dead and cleared without advancing the epoch. [Details TBD: see Section 9.]

### Concurrent Proposals

Concurrent proposals are unavoidable in a DTN. The protocol does not try to prevent them.

- **Same target** (e.g., two proposals to add X): First to reach quorum wins. The second becomes redundant and is dropped.
- **Non-conflicting** (e.g., add X and remove Y): Can be batched into a single commit.
- **Deterministic tiebreaker**: In edge cases, lower proposal hash wins.

### Membership State

Membership is a simple `HashSet<NodeId>`, updated deterministically when a commit is processed. No CRDT is needed: the quorum + commit pipeline guarantees all nodes converge to the same membership list after processing the same commits.


## 7. Security Properties

- **Forward secrecy**: Fully preserved. Nodes never catch up before self-check on reconnection.
- **Post-compromise security**: Bounded vulnerability window equal to disconnection duration. Predictable from orbital schedule. Same limitation as RFC 9420. Accepted explicitly.
- **DS boundary**: DS layer handles liveness and ordering only. MLS owns all cryptographic security.
- **Concurrent fork resolution**: Quorum picks the winning commit using only public information. The losing node re-issues its proposal on top of the winning epoch. MLS derives keys locally. This preserves forward secrecy.
- **Hardware assumption**: NIST hardware hardening assumed to bound physical compromise threat.

## 8. Key Design Decisions

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Sync mechanism | Merkle only | Gossip adds no value when diffs are pre-computable from predictable contact schedules |
| Delivery modes | Normal (2 RTT) / Short (optimistic push) | Window duration determines mode; same pre-computed diff, different delivery |
| Peer ordering | Recency (most recent first) | Maximises peer coverage per window → helps quorum |
| Proposal routing | Orbit-aware | Contact schedule determines optimal proposer |
| Voting | First-seen, explicit yes/no | Simple, deterministic, avoids coordination |
| Membership model | HashSet + quorum commits | CRDTs unnecessary — quorum pipeline guarantees convergence |
| Snapshot purpose | Storage efficiency only | Hardware hardening makes security sealing redundant |
| Missed window handling | No special logic | Regular PCS cycle + stream absence detection suffices |
| Timestamps | None — epoch numbers only | Avoids clock sync problem; epochs are sufficient for logical time |


## 9. DAG Structure — Detailed Design

### Event Struct

Each event in the global stream is represented as a struct with the following fields:

```
Event {
    parent_hashes: Vec<Hash>    // hashes of parent events (causal predecessors)
    author:        NodeId       // the node that created this event
    epoch:         EpochId      // the epoch this event belongs to
    event_type:    EventType    // what this event represents
}
```

The event's **hash is its unique identity**: no separate ID field. The hash is computed over all fields via canonical serialisation (serde + bincode) followed by SHA-256. Two nodes independently hashing the same event will always produce the same result because bincode serialises fields in declaration order with no ambiguity.

Hash verification: a receiving node takes the event's fields, serialises them with bincode, hashes with SHA-256, and compares against the included hash. Mismatch means the event has been tampered with or corrupted.

### Event Types

```
EventType {
    MembershipProposal {
        target:      NodeId     // node being added or removed
        action:      Add | Remove
    }
    Vote {
        proposal_hash: Hash     // hash of the proposal event being voted on
    }
    Reject {
        proposal_hash: Hash     // hash of the proposal event being rejected
    }
    Commit {
        proposals: Vec<Hash>    // batch of proposal hashes being committed
        new_epoch: EpochId      // the epoch being advanced to
    }
    PcsKeyUpdateProposal {
        target: NodeId           // node whose keys should be rotated (can be self)
    }
}
```

**Note:** Since the event hash is the unique identity, `proposal_id` in `MembershipProposal` is unnecessary: the event's own hash serves as the proposal identifier. Votes and Rejects reference this hash directly.

### Parent Rules

- **Genesis event**: zero parents. The only event with an empty `parent_hashes`. Created when the group is formed.
- **All other events**: parent hashes = all tips (out-degree 0 events) of the node's **current local view** of the global DAG at the time of creation.

A node's local view may be behind the actual state of the DAG if the node has been offline. This is normal, it creates a branch that will be merged when another node sees both branches.

In normal operation, an event typically has 1-3 parents. A node returning from extended absence may see more unmerged tips; these can be merged incrementally across multiple events if needed.

### Ordering

The DAG enforces **causal order only**, not total order. This means:

- If event A is an ancestor of event B (there is a path from A to B following parent links), then A must be processed before B.
- If two events are concurrent (neither is an ancestor of the other), they can be processed in any order. Different nodes may order them differently.
- Ordering is reconstructed via topological sort over the hash-linked DAG after receiving events in a contact window.

This is sufficient for MLS, which requires causal ordering of proposals and commits but does not require total ordering.

### Logical Time

No wall-clock timestamps. Epoch numbers serve as logical time:

- Each event carries the epoch it belongs to.
- Node absence is measured in epochs, not seconds: "node B has not authored any event in N epochs."
- This avoids the clock synchronisation problem across a constellation with intermittent connectivity.

## 10. Merkle Tree: Detailed Design

### Purpose

The Merkle tree enables efficient state comparison between nodes. Instead of comparing events one by one, nodes compare tree hashes to quickly identify what a peer is missing.

### Tree Structure

- **Type**: Simple binary Merkle tree, rebuilt before each contact window.
- **Scope**: Covers events since the last snapshot only. Older history is pruned. The snapshot serves as the verified base.
- **Hash function**: SHA-256 (same as event hashing).

### Leaf Ordering

Leaves are the events of the global stream, ordered deterministically so that every node builds the same tree:

1. **Causally related events**: topological sort (ancestors before descendants).
2. **Concurrent events** (no causal relationship): sorted by hash value, lexicographic comparison (smaller hash first).

This ordering is only for tree construction. The protocol still processes concurrent events in any causal-valid order.

### Pre-computation (Before Window)

Each node stores a **last-known DAG head** per peer. Before a contact window, the node:

1. Reconstructs (or approximates) what the peer's Merkle tree looked like at their last-known head.
2. Computes the diff: the set of events present in the node's current tree but absent from the peer's estimated tree.
3. Prepares the missing events for transfer.

This moves the expensive tree traversal out of the contact window and into the pre-computation phase, where time is not constrained.

### Window Exchange Protocol

The contact window exchange uses at most **two round trips** before pure data transfer:

```
Round 1: Exchange roots
    A -> B: my_root_hash
    B -> A: my_root_hash

    If roots match → fully synced, done.

Round 2: Exchange leaf hashes
    A -> B: list of leaf hashes in my tree
    B -> A: list of leaf hashes in my tree

    Each side identifies which hashes they are missing.

Data transfer: Send/receive only the missing events.
    No ordering required during transfer. causal order
    is reconstructed afterwards via topological sort.
```

**Why two round trips instead of O(log n):** Pre-computation already identified the approximate diff. The head exchange in round 1 is a quick correction in case the peer synced with others since last contact. Exchanging leaf hashes in round 2 handles the case where the pre-computed diff is slightly stale (the peer already has some of the prepared events). The peer simply skips events it already has.

**Window timeout:** If the window closes before transfer completes, the partial transfer is recorded. The remaining events are picked up in the next window with the same or another peer. The stream model handles fragmentation naturally.

### Delivery Modes

The mechanism is always Merkle-based, with two delivery modes selected by window duration:

- **Normal window** (sufficient for 2 round trips + data transfer): Full exchange protocol as described above. Roots → leaf hashes → targeted transfer. Minimises redundant data.
- **Short window** (insufficient for negotiation): Optimistic one-way push. The node sends its pre-computed diff directly, with no negotiation. The peer may already have some of the events. Redundant data is accepted as the cost of skipping round trips. Bandwidth waste is bounded because the window is short anyway.

The threshold between modes is a configuration parameter based on expected round-trip time and available bandwidth for the link. Both modes use the same pre-computed diff; only the delivery strategy differs.

### Diff Efficiency

The diff cost is proportional to the number of *missing* events, not the total tree size. In the typical case:

- Recently-synced peers: very few missing events (small diff, fast sync).
- Peers not seen for several epochs: larger diff, but bounded by the snapshot interval.

### Assumptions and Limitations

- **Small event volume**: The protocol targets small-to-medium constellations where global stream event volume between snapshots is on the order of hundreds, not thousands. At this scale, rebuilding the full tree before each window is negligible computation.
- **Scalability boundary**: For very large constellations generating thousands of events between snapshots, the tree construction and leaf hash exchange may become expensive. 


## 11. Quorum Protocol: Detailed Design

### Quorum Threshold

Strict majority: `floor(n/2) + 1` where n is the current membership size. This guarantees at most one proposal can win per epoch: there are not enough votes for two.

### Vote Events

Votes are explicit events in the global stream:

- **Vote**: confirms a proposal (yes).
- **Reject**: explicitly opposes a proposal (no).

Both are regular DAG events with the same structure as any other event. They reference the proposal by its event hash.

### Vote Counting

A node counts votes by scanning the global stream for Vote and Reject events referencing a given proposal hash, counting unique author NodeIds against the current membership list.

- If `Vote count >= floor(n/2) + 1` → proposal reaches quorum, any observing node can commit.
- If `Reject count > n - floor(n/2) - 1` → proposal can no longer reach majority, it is dead.
- Duplicate commits for the same proposal are harmless, the epoch has already advanced, so the second commit is discarded.

### Commit Creation

Any node that observes quorum can create the commit. The commit event contains:
- The list of proposal hashes being committed (may be a batch of non-conflicting proposals).
- The new epoch number.

The commit is a normal event in the global DAG and propagates through contact windows like any other event.

### Rejected Proposals

A rejected proposal does **not** block the epoch or the group.

1. A proposal is dead when it receives enough Reject votes that it can no longer reach majority (`Reject count > n - floor(n/2) - 1`).
2. No explicit rejection resolution event is needed. Each node independently counts Reject votes and determines the proposal is dead.
3. The proposal event stays in the DAG (it's hash-linked; removing it would break the chain), but it is treated as resolved with no effect.
4. All nodes that voted on the dead proposal **reset their vote flag**, allowing them to vote on new proposals immediately.
5. New proposals can be submitted in the same epoch, no epoch advancement is required.
6. MLS is unaffected: no commit was issued, so MLS never saw the proposal. This is purely DS-layer logic, consistent with the protocol-agnostic boundary.


## 12. Snapshot Format: Detailed Design

### Contents

A snapshot captures the minimum state needed to participate without replaying the full history:

```
Snapshot {
    membership:         HashSet<NodeId>     // current group members
    epoch:              EpochId             // current epoch number
    dag_tips:           Vec<Hash>           // DAG tips at snapshot time (Merkle anchor)
    pending_proposals:  Vec<PendingProposal> // active proposals and their vote state
}

PendingProposal {
    proposal_hash:  Hash                // hash of the proposal event
    votes:          HashSet<NodeId>     // nodes that voted yes
    rejects:        HashSet<NodeId>     // nodes that voted no
}
```

### When

Snapshots are taken **after each epoch advancement**. Epochs are the natural boundary: each represents a confirmed group state change (membership change, key update). This ensures the snapshot always reflects a clean, committed state.

### Who

Each node takes its own snapshot locally. Snapshots are not synced between nodes, they are local bookkeeping. When a new or reconnecting node needs a snapshot, it receives one from the peer it first contacts.

### Retention

Nodes retain the **last N snapshots**, where N is the absence threshold, the number of epochs after which a node is considered potentially compromised. This ensures:

- Any legitimately reconnecting node (absent for fewer than N epochs) can find a snapshot close to where it left off and replay forward.
- A node absent for more than N epochs would need a PCS key update anyway, so older snapshots are unnecessary.

N is a configurable parameter, to be tuned through simulation.

### Pruning

DAG events older than the oldest retained snapshot can be discarded. This bounds storage growth to roughly N epochs' worth of events, regardless of total group history length.

### New and Reconnecting Nodes

- **New nodes**: receive the latest snapshot + all events after it from their first contact peer. Per-peer state (last-known heads) is initialised as empty: all peers treated as "never seen." After one round of contacts, per-peer state is populated normally.
- **Reconnecting nodes**: same approach. The self-check happens against the local state hash, not the snapshot. After self-check passes (or key update is proposed), the node catches up from the nearest retained snapshot.

## 13. Contact Schedule & Per-Peer State: Detailed Design

### Contact Schedule

The contact schedule is **static input** derived from pre-computed TLE traces (SGP4/skyfield). It is not part of the global stream and is not synced between nodes.

Each node maintains a queue of upcoming contacts, sorted by window start time:

```
ScheduleEntry {
    peer:            NodeId      // which node we'll see
    window_start:    Timestamp   // from TLE trace
    window_duration: Duration    // from TLE trace
}
```

The schedule is consumed in order. The node pops the next entry when preparing for a window. The schedule can be regenerated from updated TLE data if orbital parameters change.

### Per-Peer State

Each node maintains dynamic state about every peer it has interacted with, stored in a `HashMap<NodeId, PeerState>`:

```
PeerState {
    peer:              NodeId
    last_known_head:   Option<Hash>   // peer's DAG head when we last synced
    sync_complete:     bool           // did the last sync finish?
    last_synced_epoch: EpochId        // which epoch we last synced in
}
```

- `last_known_head`: used to pre-compute Merkle diffs before a window. `None` if we've never synced with this peer.
- `sync_complete`: if `false`, the previous sync was interrupted (window ran out). The next sync with this peer should prioritise completing the transfer.
- `last_synced_epoch`: used for peer ordering. peers are sorted by this value (most recent first) to maximise coverage per window.

Per-peer state is **local only**: it is not part of the global stream and is not included in snapshots. New and reconnecting nodes initialise all peers as "never seen" (`last_known_head: None`) and populate state through normal contact.

### Local Node State

In addition to per-peer state, each node maintains:

```
voted_this_epoch: bool   // has this node voted on a proposal in the current epoch?
```

This flag resets on epoch advancement or when a proposal is rejected (cannot reach majority).

### Peer Ordering Algorithm

Before each window, the node:

1. Looks up which peers appear in the upcoming schedule entries for this window.
2. Sorts them by `last_synced_epoch`. Most recent first (smallest diff, fastest sync, maximises coverage).
3. Processes peers in this order during the window.

### Delivery Mode Selection

For each peer in the window, the node selects a delivery mode based on `window_duration`:

- `window_duration >= threshold` → **Normal mode**: 2 round trips + targeted transfer.
- `window_duration < threshold` → **Short mode**: optimistic one-way push of pre-computed diff.

The threshold is a configuration parameter based on expected round-trip time and available bandwidth for the link type.

## 14. MLS Interface: Detailed Design

### Boundary

The DS layer is responsible for liveness and ordering only. MLS owns all cryptographic security. The DS layer never touches key material — it only tells MLS *when* to act.

### Interface

The DS layer calls into the local MLS instance at two trigger points:

```
1. On commit event (add / remove / group-initiated PCS update):
    DS → MLS: apply_commit(action, target_node)
    MLS → DS: ok (new epoch, keys derived locally)

2. On self-initiated PCS update (no quorum needed):
    DS → MLS: self_update()
    MLS → DS: ok (new epoch, keys derived locally)
```

### Trigger Rules

- **Commit events** (membership change, group-initiated PCS key update): go through the full proposal → vote → quorum → commit pipeline. Every node calls `apply_commit` on its local MLS instance when it processes the commit event in the DAG. The node that authored the commit calls it immediately; other nodes call it when they receive the commit during sync.
- **Self-initiated PCS update**: a node rotates its own keys without quorum. No proposal, no voting. The node calls `self_update` on its local MLS instance directly and records the update event in the global stream so other nodes know it happened.

Both paths advance the epoch.

### Correctness Guarantee

MLS is designed so that every group member applying the same proposals and commits to their local state arrives at the same group state deterministically. The DS layer's job is ensuring every node sees the same commits in causal order, which the DAG and topological sort guarantee. A node catching up after absence applies commits sequentially (epoch 5 before epoch 6), and MLS handles the state transitions.

### What DS Does NOT Do

- DS never reads or writes MLS key material.
- DS never modifies MLS's ratchet tree.
- DS never makes decisions about cryptographic operations.
- DS only knows that an epoch transition happened, not what keys were derived.

## 15. Fragmentation: Design Note

Fragmentation (partial transfers across windows) does not require a dedicated mechanism. It is handled by the existing per-peer state and pre-computation logic:

1. A sync is interrupted when the window closes mid-transfer.
2. `PeerState.sync_complete` is set to `false`. `PeerState.last_known_head` remains at its old value (the sync didn't finish, so the peer's known state hasn't changed from our perspective).
3. Before the next window with the same peer, the node checks `sync_complete`. If `false`, it recomputes the diff against the unchanged `last_known_head`.
4. The recomputed diff may be smaller than before. The peer might have received some of the missing events through another peer in the meantime.
5. If the next window is with a **different peer**, no special action is needed. The events that couldn't reach peer B may reach B transitively through other peers.

This means fragmentation is a natural consequence of the three-phase window model, not an additional protocol feature.

## 16. Configuration Parameters: Design Note
The following parameters need to be tuned through simulation:

- **N** (absence threshold / snapshot retention): how many epochs of absence before a node is considered potentially compromised
- **Delivery mode threshold**: window duration cutoff between normal (2 RTT) and short (optimistic push) modes
- **Snapshot frequency**: currently set to every epoch advancement, may be adjusted based on event volume
