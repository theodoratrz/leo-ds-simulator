//! End-to-end tests that drive the full simulator over real contact traces and
//! assert the DS-contract properties (agreement, integrity, membership
//! soundness, termination), the safety/liveness boundary under partition,
//! determinism, and safety across seeds. These guard the Epoch Agreement fix and
//! the concurrent-proposal path against regression.

use catchup_simulator::node::Node;
use catchup_simulator::simulator::ablation::SimConfig;
use catchup_simulator::simulator::contact::ContactWindow;
use catchup_simulator::simulator::harness::Simulator;
use catchup_simulator::simulator::metrics::ExperimentMetrics;
use std::collections::HashMap;

/// Build the node set from the trace, seed founders, run, return metrics.
/// `make_config` receives the node count parsed from the trace so config and
/// trace can never disagree on group size.
fn run<F>(trace: &str, make_config: F) -> ExperimentMetrics
where
    F: FnOnce(usize) -> SimConfig,
{
    let (windows, node_count) = ContactWindow::load_contact_trace(trace);
    let config = make_config(node_count);
    let mut nodes = HashMap::new();
    for i in 0..node_count {
        let mut node = Node::new(i as u64, node_count);
        for f in &config.founders {
            node.membership.insert(*f);
        }
        nodes.insert(i as u64, node);
    }
    let mut sim = Simulator::new(nodes, windows, config);
    sim.run();
    sim.metrics
}

/// Canonical, order-independent view of the epoch-correctness checks, for
/// comparing two runs. HashMaps have no stable iteration order, so epochs are
/// sorted by node id before comparison.
fn canonical(m: &ExperimentMetrics) -> Vec<(u64, bool, bool, Vec<(u64, u64)>)> {
    m.epoch_correctness
        .iter()
        .map(|c| {
            let mut epochs: Vec<(u64, u64)> =
                c.actual_epochs.iter().map(|(n, e)| (*n, *e)).collect();
            epochs.sort();
            (c.expected_epoch, c.all_same_epoch, c.safety_holds, epochs)
        })
        .collect()
}

// ---- DS-contract: full contract holds under connectivity --------------------

#[test]
fn e3_mesh_meets_full_contract() {
    let m = run("data/traces/e3_mesh_n6.json", SimConfig::e3);
    let c = m.contract.expect("contract computed");
    assert!(c.agreement, "agreement (no two nodes disagree at an epoch)");
    assert!(c.integrity, "integrity (epoch == committed proposals)");
    assert!(c.membership_sound, "membership == founders + committed adds");
    assert!(c.termination, "termination under full mesh connectivity");
}

#[test]
fn concurrent_connected_commits_and_is_safe() {
    let m = run("data/traces/concurrent_n5.json", SimConfig::concurrent);
    let c = m.contract.expect("contract computed");
    assert!(c.agreement, "safe under concurrent proposers");
    assert!(c.integrity);
    assert!(c.membership_sound);
    assert!(c.termination, "all owned-epoch proposals commit when connected");
}

// ---- Regression guard: the Epoch Agreement bug lived at n >= 10 -------------

#[test]
fn n10_stays_safe() {
    let m = run("data/traces/e3_mesh_n10.json", SimConfig::e3);
    // every per-epoch check must be safe, not just the aggregate flag
    for check in &m.epoch_correctness {
        assert!(
            check.safety_holds,
            "epoch {} violates Epoch Agreement: {:?}",
            check.expected_epoch, check.actual_epochs
        );
    }
    assert!(m.contract.expect("contract").agreement);
}

// ---- Safety/liveness boundary: partition keeps safety, drops termination ----

#[test]
fn bridge_partition_is_safe_without_termination() {
    let m = run("data/traces/e3_bridge_n10.json", SimConfig::e3);
    let c = m.contract.expect("contract computed");
    // the three safety-side properties must hold even under partition
    assert!(c.agreement, "agreement holds under partition");
    assert!(c.integrity, "integrity holds under partition");
    assert!(c.membership_sound, "membership soundness holds under partition");
    // liveness is the property that gives way: a bridge cut cannot complete
    // quorum for every proposal on every node
    assert!(
        !c.termination,
        "bridge_n10 is the worst case; termination is expected to fail here"
    );
}

#[test]
fn concurrent_partition_is_safe() {
    let m = run("data/traces/concurrent_part_n5.json", SimConfig::concurrent);
    let c = m.contract.expect("contract computed");
    assert!(c.agreement, "minority cluster lags but never diverges");
    assert!(c.integrity);
    assert!(c.membership_sound);
}

// ---- Determinism: identical trace + config => identical outcome -------------

#[test]
fn same_trace_is_deterministic() {
    let a = run("data/traces/e3_mesh_n10.json", SimConfig::e3);
    let b = run("data/traces/e3_mesh_n10.json", SimConfig::e3);
    assert_eq!(
        canonical(&a),
        canonical(&b),
        "two runs of the same trace produced different epoch state"
    );
    assert_eq!(
        a.contract.map(|c| (c.agreement, c.integrity, c.membership_sound, c.termination)),
        b.contract.map(|c| (c.agreement, c.integrity, c.membership_sound, c.termination)),
    );
}

// ---- Marginal: safety holds across seeds (randomised window drops) ----------

#[test]
fn safety_holds_across_seeds() {
    // E1 drops windows pseudo-randomly under the given seed. Convergence may or
    // may not complete run to run, but Epoch Agreement must never break: a node
    // that misses a commit lags at an earlier epoch, it does not conflict.
    for seed in 0..12u64 {
        let m = run("data/traces/e1_missed4.json", |n| SimConfig::e1(n, 0.15, seed));
        for check in &m.epoch_correctness {
            assert!(
                check.safety_holds,
                "seed {seed}: epoch {} violated safety: {:?}",
                check.expected_epoch, check.actual_epochs
            );
        }
    }
}