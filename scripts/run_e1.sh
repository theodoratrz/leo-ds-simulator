#!/bin/bash
set -e
SEED=42
MISSED=(1 2 4 8 16)
mkdir -p data/results/e1
python3 scripts/gen_e1_trace.py

for missed in "${MISSED[@]}"; do
    trace="data/traces/e1_missed${missed}.json"
    # Both arms run on the SAME bridged trace; they differ only in catch-up strategy
    # short = resource-aware (diff from per-peer last-known head, exploiting the predictable schedule)
    # fullresync = naive (blind-push the whole post-snapshot state every contact).
    for mode in short normal fullresync; do
        cargo run --release --bin sim -- \
            ${trace} \
            e1 \
            data/results/e1/e1_missed${missed}_${mode}.json \
            0.0 ${SEED} ${mode}
    done
done

# Background-traffic variant (E1t): same bridged missed-window traces, but each cluster
#  emits payload messages every slot, so the reconciliation backlog grows
# with disconnection duration. 
RATE=5
mkdir -p data/results/e1t
for missed in "${MISSED[@]}"; do
    for mode in short normal fullresync; do
        cargo run --release --bin sim -- \
            data/traces/e1_missed${missed}.json e1t \
            data/results/e1t/e1t_missed${missed}_${mode}.json \
            ${RATE} ${SEED} ${mode}
    done
done
python3 scripts/plot_e1.py