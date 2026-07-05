#!/bin/bash
set -e
SEED=42
mkdir -p data/results/e4

# regenerate the E4 contention trace
python3 scripts/gen_e4_trace.py

# --- Part A: peer-selection ablation (naive recency vs orbit-aware) ---
for mode in naive aware; do
    cargo run --release --bin sim -- \
        data/traces/e4.json \
        e4 \
        data/results/e4/e4_${mode}.json \
        0.0 ${SEED} ${mode}
done

# --- Part C: planner-as-predictor, validated on the E1 topologies where the
#     no-contention assumption holds. Each run records the planner's predicted
#     quorum time alongside the simulated actual. ---
for missed in 1 2 4 8 16; do
    cargo run --release --bin sim -- \
        data/traces/e1_missed${missed}.json \
        e1 \
        data/results/e4/e1_pred_missed${missed}.json \
        0.0 ${SEED} short
done