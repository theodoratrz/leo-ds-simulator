#!/bin/bash
set -e
SEED=42
MISSED=(1 2 4 8 16)
mkdir -p data/results/e1

for missed in "${MISSED[@]}"; do
    # decentralised modes
    for mode in short centralised; do
        if [ "$mode" = "centralised" ]; then
            trace="data/traces/e1_missed${missed}_centralised.json"
        else
            trace="data/traces/e1_missed${missed}.json"
        fi
        cargo run --release --bin sim -- \
            ${trace} \
            e1 \
            data/results/e1/e1_missed${missed}_${mode}.json \
            0.0 ${SEED} ${mode}
    done
done