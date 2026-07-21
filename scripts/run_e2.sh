#!/bin/bash
set -e
SEED=42
DURATIONS=(1000 2000 3000 4000 5000 10000 30000 60000 90000 120000 300000)
MODES=(short normal off)
mkdir -p data/results/e2

for dur in "${DURATIONS[@]}"; do
    for mode in "${MODES[@]}"; do
        cargo run --release --bin sim -- \
            data/traces/e2_dur${dur}.json \
            e2 \
            data/results/e2/e2_dur${dur}_${mode}.json \
            1000 ${SEED} ${mode}
    done
done