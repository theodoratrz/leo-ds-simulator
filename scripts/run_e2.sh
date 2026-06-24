#!/bin/bash
set -e
LATENCY=1000
SEED=42
DURATIONS=(5000 10000 30000 60000 90000 120000 300000)
MODES=(short normal off)

mkdir -p data/results/e2

for n in "${NODES[@]}"; do
    for topo in "${TOPOLOGIES[@]}"; do
        for mode in short centralised; do
            cargo run --bin sim -- \
                data/traces/e3_${topo}_n${n}.json \
                e3 \
                data/results/e3/e3_${topo}_n${n}_${mode}.json \
                0.0 ${SEED} ${mode}
        done
    done
done