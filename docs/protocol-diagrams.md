# Protocol Design — Diagrams


| § | Figure | Subject |
|---|---|---|
| 1 | 6 / 7 / 8 | Three-phase window model (Before / During / After) |
| 2 | 2 | The contiguous epoch chain |
| 3 | 3 | Deterministic epoch ownership |
| 4 | 4 | DAG structure and event linking |
| 5 | 1 | Proposal → vote → commit flow |
| 6 | 5 | Window exchange protocol |
| 7 | — | MLS interface boundary (doc only) |

---

## 1. Node Lifecycle — Three-Phase Window Model

Figures 6, 7 and 8 are the `BEFORE`, `DURING` and `AFTER` subgraphs respectively.

The ancestor differential is pre-computed **only on the paths that use it** —
Short, FullResync and Centralised. Normal and Off compute a Merkle leaf-set
difference in-window instead and never touch the ancestor differential.

```mermaid
flowchart TD
    subgraph BEFORE["Before Window — Pre-computation"]
        B1["Read contact schedule: which peers this slot?"]
        B2{"Terminal budget k binds?"}
        B3["Rank all peers by highest last_sync_epoch"]
        B4{"Selection policy"}
        B5["Naive: rank by recency"]
        B6["Orbit-aware: rank by class<br/>(exactly one endpoint holds proposal first),<br/>tie-break on receiver's time-to-quorum"]
        B7["Select greedily, skipping<br/>endpoints with no terminal free"]
        B8["Per peer: load last_known_head"]
        B9["Short / FullResync / Centralised only:<br/>pre-compute ancestor differential<br/>(events NOT ancestors of that head)"]
        B1 --> B2
        B2 -->|"No"| B3 --> B8
        B2 -->|"Yes"| B4
        B4 --> B5 --> B7
        B4 --> B6 --> B7
        B7 --> B8 --> B9
    end

    subgraph DURING["During Window — Data Exchange"]
        D1["Next selected peer"]
        D2{"Window gate:<br/>neg_cost x 2 x latency<br/>> window duration?"}
        D3["SPILL: zero events transferred<br/>sync_complete = false<br/>last_known_head unchanged"]
        D4{"Configured delivery mode"}
        D5["Short (0 RTT):<br/>blind-push pre-computed ancestor differential"]
        D6["Normal (1 RTT) / Off (2 RTT):<br/>rebuild Merkle tree, compare roots"]
        D7{"Roots equal?"}
        D8["Already in sync — no transfer"]
        D9["Exchange full leaf-hash sets<br/>compute set difference"]
        D10["Transfer missing events (unordered)"]
        D11["sync_complete = true"]
        D12{"More selected peers?"}
        D1 --> D2
        D2 -->|"Yes"| D3 --> D12
        D2 -->|"No"| D4
        D4 --> D5 --> D10
        D4 --> D6 --> D7
        D7 -->|"Yes"| D8 --> D12
        D7 -->|"No"| D9 --> D10
        D10 --> D11 --> D12
        D12 -->|"Yes"| D1
    end

    subgraph AFTER["After Window — State Integration"]
        A1["Topologically sort received events"]
        A2["Integrate into global stream / DAG"]
        A3{"Proposal at my current epoch<br/>and not yet voted this epoch?"}
        A4["Cast Vote"]
        A5{"Quorum observed<br/>for a proposal at my current epoch?"}
        A6["Create Commit, advance epoch"]
        A7["Call MLS apply_commit"]
        A8["Reset voted_this_epoch, take snapshot"]
        A9{"Received commit for a LATER epoch?"}
        A10["Buffer in pending_commits"]
        A11["Drain: apply any buffered commit<br/>now contiguous with current epoch"]
        A12["Rebuild Merkle tree"]
        A13["Update per-peer last_known_head"]
        A14["Wait for next window"]
        A1 --> A2 --> A3
        A3 -->|"Yes"| A4 --> A5
        A3 -->|"No"| A5
        A5 -->|"Yes"| A6 --> A7 --> A8 --> A11
        A5 -->|"No"| A9
        A9 -->|"Yes"| A10 --> A11
        A9 -->|"No"| A11
        A11 --> A12 --> A13 --> A14
    end

    BEFORE --> DURING --> AFTER

    style D3 fill:#ffcdd2,color:#000
    style A10 fill:#fff9c4,color:#000
    style A6 fill:#c8e6c9,color:#000
```

The division is analytical: the phases describe the order of operations during a
contact and do not correspond to separate software modules.

---

## 2. The Contiguous Epoch Chain

Figure 2. The mechanism that guarantees safety under partition. A commit whose
proposal epoch matches the current epoch is applied immediately; a later-epoch
commit is buffered until it becomes contiguous; an earlier one is discarded as
already past. A node that misses a commit **lags** rather than diverging,
preserving the invariant that equal epoch implies equal membership.

```mermaid
flowchart TD
    R["Receive Commit for P raised at Ep"]
    Q["Observe quorum for P raised at Ep"]
    D0{"Already in<br/>committed_proposals?"}
    DUP["Ignore: duplicate"]
    D1{"Ep vs my current_epoch"}
    EQ["Create Commit, apply_one,<br/>epoch + 1,<br/>MLS apply_commit,<br/>snapshot"]
    DRAIN["drain_pending: apply contiguous<br/>buffered commits,<br/>cascading until a gap"]
    GT["Buffer in pending_commits[Ep]"]
    LAG["Node lags at an earlier epoch<br/>until the missing commit arrives"]
    LT["No action: committing<br/>would skip an epoch"]

    R --> D0
    D0 -->|"Yes"| DUP
    D0 -->|"No"| D1
    Q --> D1
    D1 -->|"equal"| EQ --> DRAIN
    D1 -->|"greater"| GT -.-> LAG
    D1 -->|"less"| LT

    style EQ fill:#c8e6c9,color:#000
    style GT fill:#fff9c4,color:#000
    style DUP fill:#eeeeee,color:#000
    style LT fill:#ffcdd2,color:#000
```

Without this rule, votes and commits propagate independently, so along a long
path a node can collect enough votes to confirm a later-epoch proposal before the
intervening commit reaches it. Applying that commit on arrival would place the
node at its peers' epoch with a different membership — an Agreement violation.
The risk grows with group size, because longer propagation paths make it likelier
for votes to overtake commits.

---

## 3. Deterministic Epoch Ownership

Figure 3. Without ownership, simultaneous proposals may split the vote so that
none reaches a majority and the epoch cannot advance — safe, but not live.
Ownership serialises proposers into one contiguous chain, so concurrent proposals
commit across consecutive epochs in owner order.

```mermaid
flowchart TD
    S["Node i wants to add target T"]
    O{"owns_epoch:<br/>current_epoch mod group_size == i ?"}
    DEF["Defer; re-checked at next slot"]
    P["Raise MembershipProposal<br/>at current epoch"]
    ONE["Exactly one proposal per epoch"]
    SP["Single-proposer path:<br/>quorum, commit, epoch + 1"]
    ROT["Ownership rotates;<br/>next owner proposes"]

    S --> O
    O -->|"No"| DEF -.-> O
    O -->|"Yes"| P
    P --> ONE --> ROT
    P --> SP --> ROT
    ROT --> O

    style P fill:#c8e6c9,color:#000
    style DEF fill:#eeeeee,color:#000
```

`group_size` is the node count fixed at construction, not current membership.
Nodes **that are at the same epoch** compute the same owner, so contention cannot
arise among them; under partition the two sides are at different epochs and each
computes the owner for its own.

---

## 4. DAG Structure — Event Types and Linking

Figure 4. Each event hashes its sorted parent tips, so the links encode causal
history. The `Commit` advances the epoch to its `new_epoch_id`, while
`AppMessage` events carry application payload that has no consensus effect but
must still be reconciled on catch-up.

```mermaid
flowchart TD
    P1["MembershipProposal, add Node X<br/>epoch 0, author A (owner of epoch 0)<br/>no parents — DAG root"]
    VA["Vote for P1 by Node A<br/>epoch 0"]
    VB["Vote for P1 by Node B<br/>epoch 0"]
    M1["AppMessage (payload)<br/>epoch 0, author B<br/>no consensus effect"]
    C1["Commit, proposals=[P1]<br/>event epoch=0, new_epoch_id=1"]

    P2["MembershipProposal, add Node Y<br/>epoch 1, author B (owner of epoch 1)"]
    VB2["Vote for P2 by Node B<br/>epoch 1"]
    M2["AppMessage (payload)<br/>epoch 1, author C"]

    P1 --> VA
    P1 --> VB
    VA --> C1
    VB --> C1
    VB --> M1
    M1 --> C1
    C1 --> P2
    P2 --> VB2
    P2 --> M2

    style P1 fill:#e1f5fe,color:#000
    style C1 fill:#c8e6c9,color:#000
    style M1 fill:#f3e5f5,color:#000
    style M2 fill:#f3e5f5,color:#000
```

`Reject` and `PcsKeyUpdateProposal` are declared in `EventType` but never
constructed in any experiment, so they do not appear in any measured DAG.

---

## 5. Proposal — Vote — Commit Flow

Figure 1. Four nodes, so quorum is ⌊4/2⌋+1 = **3**.

```mermaid
sequenceDiagram
    participant A as Node A (owns epoch 0)
    participant B as Node B
    participant C as Node C
    participant D as Node D

    Note over A: 0 mod 4 = 0, so A may propose at epoch 0
    A->>A: Create MembershipProposal (epoch 0)
    A->>A: Vote — epoch matches, not yet voted (1 vote)

    Note over A,D: Proposal propagates via contact windows

    A->>B: Sync: proposal + 1 vote
    B->>B: Epoch matches, not yet voted — Vote (2 votes)

    B->>D: Sync: proposal + 2 votes
    D->>D: Epoch matches, not yet voted — Vote (3 votes)

    Note over D: D observes 3 votes >= quorum (3)
    D->>D: Create Commit (new_epoch_id = 1)
    D->>D: apply_commit via MLS, advance to epoch 1
    D->>D: Reset voted_this_epoch, snapshot

    Note over A,D: Any node observing quorum may commit — not only the proposer

    D->>B: Sync: commit
    B->>B: Epoch matches current — apply, advance to epoch 1
    B->>C: Sync: proposal + commit
    C->>C: Apply commit, advance to epoch 1
    B->>A: Sync: commit
    A->>A: Apply commit, advance to epoch 1

    Note over A,D: All nodes at epoch 1 with identical membership
```

---

## 6. Window Exchange Protocol

Figure 5. `Short` pushes the pre-computed ancestor differential with no round
trips. `Normal` and `Off` run the *same* Merkle negotiation — root comparison,
then leaf hashes, then transfer of only the missing events — and are charged one
or two round trips respectively.

```mermaid
sequenceDiagram
    participant A as Node A
    participant B as Node B

    alt Window gate trips (neg_cost x 2 x latency > duration)
        Note over A,B: SPILL — zero events transferred
        Note over A: sync_complete = false; last_known_head unchanged
        Note over A: Exchange deferred to the next scheduled contact
    else Window sufficient

        alt Short mode (0 RTT)
            rect rgb(240, 255, 240)
                Note over A,B: No negotiation — blind push
                Note over A: Ancestor differential from stored last_known_head
                A->>B: pre-computed differential
                B->>A: pre-computed differential
            end
        else Normal (1 RTT) / Off (2 RTT)
            rect rgb(240, 248, 255)
                Note over A,B: Round 1 — Merkle root comparison
                A->>B: my_root_hash
                B->>A: my_root_hash
            end

            alt Roots equal
                Note over A,B: Already in sync — no transfer
            else Roots differ
                rect rgb(240, 248, 255)
                    Note over A,B: Round 2 — full leaf-hash sets
                    A->>B: leaf hashes
                    B->>A: leaf hashes
                end
                rect rgb(240, 255, 240)
                    Note over A,B: Transfer set difference — unordered, causal order recovered by receiver
                    A->>B: events B is missing
                    B->>A: events A is missing
                end
            end
        end

        Note over A: sync_complete = true
        Note over A: last_known_head = B's current head
    end
```

Root and leaf-hash exchanges are charged as **time** through `neg_cost`; their
bytes are not counted in `bytes_transferred`, which covers transferred events
only.

---

## 7. MLS Interface Boundary

Doc only; no corresponding figure in the dissertation.

```mermaid
flowchart TD
    subgraph DS["DS Layer — this protocol"]
        GS["Global Stream / DAG"]
        MT["Merkle Tree"]
        QR["Quorum / Voting"]
        SN["Snapshots"]
        CS["Contact Schedule"]
        PS["Per-Peer State"]

        GS --- MT
        GS --- QR
        GS --- SN
        CS --- PS
    end

    subgraph IFACE["DS to MLS Interface"]
        I1["apply_commit — invoked on every committed proposal"]
        I2["self_update — declared, never invoked by the DS"]
    end

    subgraph MLSL["MLS Layer — black box"]
        RT["Ratchet Tree"]
        KD["Key Derivation"]
        EP["Epoch Management"]
        KM["Key Material"]

        RT --- KD
        KD --- EP
        EP --- KM
    end

    QR -->|"commit event"| I1
    GS -.->|"not exercised"| I2
    I1 --> RT
    I2 -.-> RT

    subgraph NEVER["DS never touches"]
        KM2["Key Material"]
    end

    style DS fill:#e3f2fd,color:#000
    style MLSL fill:#fce4ec,color:#000
    style IFACE fill:#fff9c4,color:#000
    style NEVER fill:#ffcdd2,color:#000
    style I2 fill:#eeeeee,color:#000
```
