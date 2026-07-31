#!/bin/bash
set -e
SEED=42
RATE=5          # messages per generator per orbital period, BOTH arms
mkdir -p data/results/e5 data/results/e5t
python3 scripts/gen_e5_trace.py

for h in 1 2 4 8 16; do
  # single-operation comparison (no background traffic)
  cargo run --release --bin sim -- data/traces/e5_hub_H${h}.json hub data/results/e5/e5_hub_H${h}.json 0 ${SEED} centralised
  for mode in normal short; do
    cargo run --release --bin sim -- data/traces/e5_peers_H${h}.json e5 data/results/e5/e5_dec_H${h}_${mode}.json 0 ${SEED} ${mode}
  done

  # symmetric offered load: identical traffic through both architectures 
  cargo run --release --bin sim -- data/traces/e5_hub_H${h}.json hub data/results/e5t/e5t_hub_H${h}.json ${RATE} ${SEED} centralised
  for mode in normal short; do
    cargo run --release --bin sim -- data/traces/e5_peers_H${h}.json e5 \
      data/results/e5t/e5t_dec_H${h}_${mode}.json ${RATE} ${SEED} ${mode}
  done
done
# plots both variants: figures/e5_crossover.png and figures/e5_symmetric.png
python3 scripts/plot_e5.py
python3 scripts/plot_e5_perperiod.py
