    # Evaluation Design

    ## Contribution Claims

    Each experiment isolates one contribution claim.

    | Claim | What it shows | Experiment |
    |---|---|---|
    | Orbit-awareness | Pre-computed diffs eliminate negotiation overhead during contact windows | Ablation (pre-comp ON vs OFF) |
    | Decentralisation | Protocol replaces centralised DS without sacrificing correctness | Protocol vs Centralised DS |
    | Efficient reconciliation | Merkle + DAG + streams outperform brute-force sync | Protocol vs Naive full exchange |

    ---

    ## Metrics

    ### Primary
    1. **Catch-up latency**: time from window open to full synchronisation (ms)
    2. **Contact window utilisation**: fraction of window spent on data transfer vs protocol overhead (%)

    ### Secondary
    3. **Bandwidth overhead**: bytes transferred beyond raw message payload (Merkle hashes, DAG metadata, quorum confirmations)
    4. **Convergence time**: number of contact windows until all nodes reach consistent global stream state

    ### Validation
    5. **Epoch advancement correctness**: do all nodes end up in the correct epoch after reconnection? How many fork resolutions were needed?

    ---

    ## Baselines (priority order)

    ### P0 - Ablation: pre-computation ON vs OFF
    - **What:** Identical protocol, one flag toggled
    - **Implementation cost:** Zero, it's a config flag
    - **Isolates:** Orbit-awareness contribution
    - **Why P0:** Strongest experiment, most novel claim, free to implement

    ### P1 - Centralised DS
    - **What:** Server with full message history, replays on reconnection
    - **Implementation cost:** Low, message array + replay function
    - **Isolates:** Cost of decentralisation
    - **Why P1:** MLS's default assumption; the natural "what are you replacing?" comparison

    ### P2 - Naive full exchange
    - **What:** On each contact, nodes dump entire local history to each other. No Merkle diff, no DAG comparison.
    - **Implementation cost:** Low, but lower priority
    - **Isolates:** Value of intelligent reconciliation (Merkle + DAG + streams)
    - **Why P2:** Nice-to-have.

    ---

    ## Network Conditions

    ### Primary: Partition frequency / duration
    - Vary how often and how long nodes are disconnected
    - Comes naturally from TLE contact traces (different constellation configs)
    - Can synthetically extend gap durations to stress-test
    - This is the existential condition — the protocol exists because of it

    ### Secondary: Latency
    - Propagation delay across the contact window
    - High latency = round trips are expensive = pre-computation wins most visibly
    - Modelled as a delay parameter per contact window in the trace

    ---

    ## Experiments (priority order)

    ### Experiment 1: Partition Resilience (P0)
    - **Setup:** Fixed group size (6 nodes, one orbital plane). Vary partition duration from one missed window to multiple orbital periods.
    - **Systems:** Protocol (pre-comp ON), Protocol (pre-comp OFF), Centralised DS
    - **Metrics:** Catch-up latency, convergence time, epoch correctness
    - **Story:** Protocol handles disconnection correctly and recovers efficiently; orbit-awareness reduces recovery cost

    ### Experiment 2: Window Utilisation Under Latency (P1)
    - **Setup:** Fixed constellation. Vary propagation delay from low (nearby satellites) to high (cross-plane, long path).
    - **Systems:** Protocol (pre-comp ON), Protocol (pre-comp OFF)
    - **Metrics:** Contact window utilisation, bandwidth overhead
    - **Story:** Orbit-aware pre-computation eliminates negotiation round trips, pushing window utilisation toward pure data exchange

    ### Experiment 3: Scaling (P2)
    - **Setup:** Vary group size from 4 to 16 nodes.
    - **Systems:** Protocol (pre-comp ON), Centralised DS, Naive full exchange (if implemented)
    - **Metrics:** Convergence time, bandwidth overhead
    - **Story:** Protocol doesn't blow up with group size; overhead scales reasonably

    ---

    ## Implementation Order

    1. Protocol (DAG, Merkle, dual-stream, quorum, orbit-aware pre-computation)
    2. Simulator harness (event loop, TLE contact traces, measurement hooks)
    3. Pre-comp ON/OFF ablation (config flag)
    4. Centralised DS baseline
    5. Naive full exchange baseline (if time permits)
    6. Experiment 1 (partition resilience)
    7. Experiment 2 (window utilisation)
    8. Experiment 3 (scaling - if time permits)