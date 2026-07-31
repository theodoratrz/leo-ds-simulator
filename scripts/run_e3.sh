#!/bin/bash
set -e
SEED=42
NODES=(6 10 14)
TOPOLOGIES=(bridge ring mesh)
MODES=(short centralised)

mkdir -p data/results/e3
python3 scripts/gen_e3_trace.py


for n in "${NODES[@]}"; do
  for topo in "${TOPOLOGIES[@]}"; do
    cargo run --release --bin sim -- \
      data/traces/e3_${topo}_n${n}.json e3 \
      data/results/e3/e3_${topo}_n${n}_short.json 0.0 ${SEED} short
  done
  cargo run --release --bin sim -- \
    data/traces/e3_centralised_n${n}.json e3 \
    data/results/e3/e3_centralised_n${n}.json 0.0 ${SEED} centralised
done

python3 scripts/plot_e3.py