#!/bin/bash
# Shows the window gate (Off spills first) and accumulated protocol latency.
set -e
SEED=42
LATS=(0 5000 15000 25000 40000)
MODES=(short normal off centralised)
mkdir -p data/results/e1_lat
for lat in "${LATS[@]}"; do
  for mode in "${MODES[@]}"; do
    if [ "$mode" = "centralised" ]; then
      trace="data/traces/e1_missed4_centralised.json"
    else
      trace="data/traces/e1_missed4.json"
    fi
    cargo run --release --bin sim -- \
      "$trace" e1 "data/results/e1_lat/m4_${mode}_lat${lat}.json" \
      0.0 ${SEED} ${mode} ${lat}
  done
done