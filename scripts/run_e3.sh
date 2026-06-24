#!/bin/bash
set -e
SEED=42
NODES=(6 10 14)
TOPOLOGIES=(bridge ring mesh)
MODES=(short centralised)

mkdir -p data/results/e3

for n in "${NODES[@]}"; do
    for topo in "${TOPOLOGIES[@]}"; do
        for mode in "${MODES[@]}"; do
            cargo run --release --bin sim -- \
                data/traces/e3_${topo}_n${n}.json \
                e3 \
                data/results/e3/e3_${topo}_n${n}_${mode}.json \
                0.0 ${SEED} ${mode}
        done
    done
done