# Protocol Design — Diagrams

## 1. Node Lifecycle — Three-Phase Window Model

```mermaid
flowchart TD
    subgraph BEFORE["Before Window — Pre-computation"]
        B1["Check schedule: which peers upcoming?"]
        B2["Sort peers by recency"]
        B3["For each peer: load last_known_head"]
        B4["Pre-compute Merkle diff per peer"]
        B5{"Window duration?"}
        B6["Select Normal mode — 2 RTT"]
        B7["Select Short mode — optimistic push"]
        B1 --> B2 --> B3 --> B4 --> B5
        B5 -->|">= threshold"| B6
        B5 -->|"< threshold"| B7
    end

    subgraph DURING["During Window — Data Exchange"]
        D1["Connect to next peer in order"]
        D2["Exchange current DAG heads"]
        D3{"Roots match?"}
        D4["Fully synced — skip to next peer"]
        D5["Exchange leaf hashes"]
        D6["Transfer missing events"]
        D7{"Pending proposal?"}
        D8["Cast Vote or Reject — piggyback"]
        D9{"Window time remaining?"}
        D10["Move to next peer"]
        D11["Record partial transfer"]
        D1 --> D2 --> D3
        D3 -->|"Yes"| D4
        D3 -->|"No"| D5 --> D6
        D6 --> D7
        D4 --> D7
        D7 -->|"Yes"| D8 --> D9
        D7 -->|"No"| D9
        D9 -->|"Time left + more peers"| D10 --> D1
        D9 -->|"Window closing"| D11
    end

    subgraph AFTER["After Window — State Integration"]
        A1["Topological sort received events via DAG"]
        A2["Integrate into global stream"]
        A3["Update last_known_head per peer"]
        A4["Take snapshot if epoch advanced"]
        A5{"Proposal reached quorum?"}
        A6["Commit locally — advance epoch"]
        A7["Call MLS: apply_commit"]
        A8["Reset voted_this_epoch flag"]
        A9{"Proposal rejected?"}
        A10["Reset voted_this_epoch flag"]
        A11["Done — wait for next window"]
        A1 --> A2 --> A3 --> A4 --> A5
        A5 -->|"Yes"| A6 --> A7 --> A8 --> A11
        A5 -->|"No"| A9
        A9 -->|"Yes"| A10 --> A11
        A9 -->|"No"| A11
    end

    BEFORE --> DURING --> AFTER
```

## 2. DAG Structure — Event Types and Linking

```mermaid
flowchart TD
    G["Genesis Event (zero parents)"]

    P1["MembershipProposal — add Node X — epoch 1"]
    V1["Vote for P1 by Node B — epoch 1"]
    V2["Vote for P1 by Node C — epoch 1"]
    C1["Commit P1 — epoch 1 to 2"]

    P2["PcsKeyUpdateProposal — target: Node D — epoch 2"]
    V3["Vote for P2 by Node A — epoch 2"]
    R1["Reject for P2 by Node B — epoch 2"]

    G --> P1
    G --> V1
    P1 --> V2
    V1 --> C1
    V2 --> C1
    C1 --> P2
    C1 --> V3
    P2 --> R1

    style G fill:#e1f5fe,color:#000
    style C1 fill:#c8e6c9,color:#000
    style R1 fill:#ffcdd2,color:#000
```

## 3. Proposal — Vote — Commit Flow

```mermaid
sequenceDiagram
    participant A as Node A (Proposer)
    participant B as Node B
    participant C as Node C
    participant D as Node D

    Note over A: Proposal created
    A->>A: Create MembershipProposal event
    A->>A: Vote for own proposal

    Note over A,D: Proposal propagates via contact windows

    A->>B: Sync: proposal + vote
    B->>B: First proposal seen — Vote yes

    A->>C: Sync: proposal + vote
    C->>C: First proposal seen — Vote yes

    Note over B,C: B syncs with D, carrying votes
    B->>D: Sync: proposal + 3 votes
    D->>D: First proposal seen — Vote yes

    Note over D: D counts: 4 votes >= quorum
    D->>D: Create Commit event
    D->>D: apply_commit via MLS
    D->>D: Reset voted_this_epoch

    Note over A,D: Commit propagates to all nodes
    D->>B: Sync: commit
    B->>B: apply_commit via MLS
    B->>C: Sync: commit
    C->>C: apply_commit via MLS
    B->>A: Sync: commit
    A->>A: apply_commit via MLS

    Note over A,D: All nodes now in same epoch
```

## 4. Window Exchange Protocol — Merkle Sync

```mermaid
sequenceDiagram
    participant A as Node A
    participant B as Node B

    Note over A: Pre-computed diff ready

    rect rgb(240, 248, 255)
        Note over A,B: Round 1 — Head Exchange
        A->>B: my_root_hash
        B->>A: my_root_hash
    end

    alt Roots match
        Note over A,B: Fully synced — done
    else Roots differ
        rect rgb(240, 248, 255)
            Note over A,B: Round 2 — Leaf Hash Exchange
            A->>B: list of leaf hashes
            B->>A: list of leaf hashes
        end

        Note over A: B is missing events [e3, e7, e9]
        Note over B: A is missing events [e5, e8]

        rect rgb(240, 255, 240)
            Note over A,B: Data Transfer — unordered
            A->>B: events [e3, e7, e9]
            B->>A: events [e5, e8]
        end
    end

    alt Window runs out mid-transfer
        Note over A: sync_complete = false
        Note over A: Recompute diff before next window
    else Transfer complete
        Note over A: sync_complete = true
        Note over A: last_known_head = B current head
    end
```

## 5. MLS Interface Boundary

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
        I1["apply_commit — on commit event — goes through quorum"]
        I2["self_update — self-initiated PCS — no quorum needed"]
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
    GS -->|"self PCS update"| I2
    I1 --> RT
    I2 --> RT

    subgraph NEVER["DS never touches"]
        KM2["Key Material"]
    end

    style DS fill:#e3f2fd,color:#000
    style MLSL fill:#fce4ec,color:#000
    style IFACE fill:#fff9c4,color:#000
    style NEVER fill:#ffcdd2,color:#000
```

## 6. Reconnection Self-Healing Flow

```mermaid
flowchart TD
    R1["Node reconnects after absence"]
    R2["Compare local state hash against sealed snapshot"]
    R3{"Match?"}

    R4["Not tampered"]
    R5["Catch up via Merkle diff with first peer"]
    R6["Rejoin quorum"]
    R7["Resume normal operation"]

    R8["Potential tampering detected"]
    R9["Propose MLS key update — self_update"]
    R10["Wait for key update to apply"]
    R11["Catch up into new epoch"]
    R12["Resume normal operation"]

    R1 --> R2 --> R3
    R3 -->|"Yes"| R4 --> R5 --> R6 --> R7
    R3 -->|"No"| R8 --> R9 --> R10 --> R11 --> R12

    style R8 fill:#ffcdd2,color:#000
    style R4 fill:#c8e6c9,color:#000
```