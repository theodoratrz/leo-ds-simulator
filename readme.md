# catchup-simulator

A discrete-event simulator, an orbit-aware decentralised Delivery Service (DS) for the Messaging Layer Security protocol (RFC 9420), targeting LEO satellite constellations with intermittent connectivity.

RFC 9420 defines the Delivery Service as an abstract component and deliberately leaves it unspecified. Every deployed MLS system supplies a centralised one. In a LEO constellation there is no node that everybody can reach, so this work asks what a DS looks like when no such node exists. MLS itself is treated as a black box throughout: the contribution is entirely at the DS layer, and no key material is ever handled by the code here.

The simulator models contact windows between satellites, runs a causal DAG with quorum-based membership commits over those windows, and measures what the design costs against a genuinely centralised baseline.

---

## Requirements

| | |
|---|---|
| Rust | 1.75+ (edition 2021) |
| Python | 3.9+ |
| Python packages | see `requirements.txt` |

```bash
git clone https://github.com/theodoratrz/catchup-simulator
cd catchup-simulator

python3 -m venv .venv
source .venv/bin/activate         
pip install -r requirements.txt

cargo build --release
```

The virtual environment must stay activated when running the experiments, the shell scripts call `python3` for trace generation and plotting.

---

## Quick start

To reproduce the entire evaluation from a clean tree:

```bash
python3 scripts/demo.py
```

This deletes `data/results`, `data/traces` and `figures`, then runs all six experiments through `run_*.sh` scripts, renders the figures, and finishes with the test suite. Raw stdout and stderr from every command is written to `demo-run.log`; the terminal shows a readable summary read back from the JSON each command just produced. Takes roughly five minutes and produces 116 result files.

```bash
python3 scripts/demo.py --only e1 e5      
python3 scripts/demo.py --dry-run         
python3 scripts/demo.py --pace 1.8        
```

To run one experiment on its own:

```bash
bash scripts/run_e1.sh                    
```

Each `run_*.sh` generates its own traces, runs every configuration of that experiment, and calls the relevant plot scripts.

---

## The simulator binary

```
cargo run --release --bin sim -- <trace> <experiment> <output> <param> <seed> <mode>
```

| Argument | Values |
|---|---|
| `trace` | a contact trace under `data/traces/` |
| `experiment` | `e1` `e1t` `e2` `e3` `e4` `e5` `hub` `concurrent` |
| `output` | path for the result JSON |
| `param` | experiment-specific: missed windows, window duration, traffic rate |
| `seed` | RNG seed (all published runs use 42) |
| `mode` | `short` `normal` `off` `fullresync` `centralised` |

The reconciliation modes differ only in how many round trips they spend before sending. `short` sends immediately (0 RTT), `normal` exchanges Merkle roots first and sends a verified differential (1 RTT), `off` performs a full negotiation (2 RTT), and `fullresync` retransmits everything as a naive baseline.

Example:

```bash
cargo run --release --bin sim -- \
  data/traces/e1_missed16.json e1 out.json 0.0 42 normal
```

---

## Layout

```
src/
  lib.rs
  bin/
    sim.rs               experiment runner
    mls_poc.rs           standalone OpenMLS proof of concept; touches no experiment
  dag/                   Event, hashing, tips, topological ordering
  merkle/                binary Merkle tree over the event window
  quorum/                majority rule, vote counting
  node/                  per-node protocol state and the DS behaviour
  sync/                  reconciliation: head exchange, differential, transfer
  snapshot/              periodic state snapshots and DAG pruning
  stream/                dual-stream separation (global evidence / local private)
  schedule/
    mod.rs               contact schedule
    planner.rs           orbit-aware pre-computation before a window opens
  mls_interface/         the DS→MLS boundary; MLS is a black box behind it
  simulator/
    harness.rs           the window loop, metrics, DS-contract checks
    hub.rs               centralised baseline (E5)
    contact.rs           contact window model and trace loading
    ablation.rs          SimConfig, SimMode, experiment goals
    metrics.rs           ExperimentMetrics, ContractCheck, agreement_holds()

scripts/
  demo.py                narrated end-to-end run (see Quick start)
  run_*.sh               one script per experiment: traces → runs → plots
  gen_*_trace.py         synthetic contact trace generators
  plot_*.py              figure rendering
  plot_common.py         shared plotting helpers
  select_sats.py         satellite selection from TLE data (not used now - needs skyfield)

tests/
  integration.rs         10 integration tests

data/
  traces/                generated contact traces
  results/               experiment output (JSON)
  starlink-100626.tle    TLE snapshot used for orbital parameters
```

---

## Experiments

| | Question | Independent variable |
|---|---|---|
| **E1** | Does checking before sending pay for itself? | missed windows, 1-16 |
| **E1t** | The same, with background message traffic | missed windows |
| **E2** | How short can a contact window get before a mode fails? | window duration, 1 s - 300 s |
| **E3** | Does the contact topology decide the outcome? | topology × group size |
| **E4** | Does pre-computing the diff before the window help? | naive vs orbit-aware |
| **E5** | What does removing the central coordinator cost? | hub availability gap H |
| **concurrent** | Do the guarantees survive concurrency and partition? | connected vs partitioned |

---

## The DS contract

The design is stated as four properties, three of which are safety and must hold unconditionally, and one of which is liveness and is allowed to wait for connectivity. The harness evaluates all four on **every** run (`src/simulator/harness.rs:228–258`).

| Property | Kind | How it is checked |
|---|---|---|
| **Agreement** | safety | No two nodes at the same epoch hold different membership. Checked as a running invariant after every window, not only at the end, so a fork that later heals still fails. |
| **Integrity** | safety | `current_epoch == committed_proposals.len()` on every node: no gaps, no speculative jumps. |
| **Membership Soundness** | safety | Each node's membership equals the founders plus exactly the Add targets it committed. |
| **Termination** | liveness | Every proposal raised has committed on every node. |

The `agreement_holds()` predicate is a standalone function in `src/simulator/metrics.rs` so it can be tested directly; two mutation tests deliberately violate it to confirm the check has teeth.

---

## Results

Across all 116 runs the three safety properties hold **116/116**. Termination fails in exactly five, all of them starved of contact: the permanent partition,and four E2 configurations where the window is too short for that mode to
complete an exchange.

**E1**: after 16 missed windows, bytes exchanged to catch up:

| strategy | bytes |
|---|---|
| full resync | 91,148 |
| blind push (0 RTT) | 17,648 |
| verified differential (1 RTT) | 4,520 |

Verified differential is 20.2× cheaper than resending everything. Blind push never fully empties: a single recorded head cannot describe a multi-branch history, so a residual persists after convergence.

**E2**: shortest contact window each mode can complete in: 1000 ms (`short`, 0 RTT), 2000 ms (`normal`, 1 RTT), 4000 ms (`off`, 2 RTT). The floor scales with the round trips each mode spends.

**E3**: time to last commit at n=14: bridge 38 orbits, ring 25, star 20, mesh 10. A bare ring, with two links per node and no central relay, lands within 25% of a hub-shaped star; the gap widens with group size (+12% at n=6, +21% at n=10).

**E4**: time to quorum: 6 orbits naive, 1 orbit with orbit-aware pre-computation.

**E5**: convergence against hub availability gap H:

| H | centralised hub | decentralised |
|---|---|---|
| 1 | 1 orbit | 1 orbit |
| 2 | 2 | 1 |
| 4 | 4 | 1 |
| 8 | 8 | 1 |
| 16 | 16 | 1 |

Decentralised convergence is independent of hub availability; the hub arm grows linearly with it. Under matched message load the decentralised arm costs 1.60× the hub's bandwidth at H=16.

**concurrent**: with every member proposing at once, all five proposals commit. Behind a partition that never heals, the majority side advances to epoch 5 while the minority holds at epoch 4: one epoch behind, never forked. All three safety properties hold; only Termination does not.

---

## Tests

```bash
cargo test --release
```

24 unit tests and 10 integration tests.

---

## Notes

Contact traces are generated analytically rather than propagated from live ephemeris. This is on purpose: it allows topology to be isolated as an independent variable, which a real orbital trace does not permit.

Membership changes exercised in the experiments are Adds. Removal is implemented but not measured, and the Membership Soundness check assumes Add-only histories.