#!/bin/bash
set -e
SEED=42
mkdir -p data/results/concurrent

# connected: all N proposals commit, converge, safe
for N in 3 5 7; do
    python3 scripts/gen_concurrent_trace.py connected $N 20
    cargo run --release --bin sim -- \
        data/traces/concurrent_n${N}.json concurrent \
        data/results/concurrent/connected_n${N}.json 0.0 ${SEED} short
done

# partitioned: all commit eventually, minority cluster lags (safe, not converged)
python3 scripts/gen_concurrent_trace.py partitioned 5 20
cargo run --release --bin sim -- \
    data/traces/concurrent_part_n5.json concurrent \
    data/results/concurrent/partitioned_n5.json 0.0 ${SEED} short

python3 scripts/plot_concurrent.py