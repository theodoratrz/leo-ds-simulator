use std::collections::HashMap;

use serde::Serialize;

use crate::{dag::{NodeId, Hash}, simulator::ablation::{SimConfig}};

#[derive(Debug, Clone, Serialize)]
pub struct WindowMetrics {
    pub window_id: usize,
    pub node_a: NodeId,
    pub node_b: NodeId,
    pub events_transferred: usize,
    pub bytes_transferred: usize,
    pub sync_complete: bool,
    pub window_utilisation: f64,
    pub is_bridge: bool,
    pub start_ms: u64, 
}

#[derive(Debug, Serialize)]
pub struct ExperimentMetrics {
    pub config: SimConfig,
    pub windows: Vec<WindowMetrics>,
    pub catch_up_latency_ms: Vec<u64>,
    pub convergence_time_ms: Vec<u64>,
    pub epoch_correctness: Vec<EpochCorrectnessCheck>,
    pub proposal_timeline: Vec<ProposalMetric>,
    pub contract: Option<ContractCheck>,
}

// End-of-run verification of the DS-contract properties Orbit is meant to
// provide. Agreement is the safety property; integrity and membership_sound are
// the structural conditions that let MLS keep its own FS/PCS guarantees (the DS
// delivers a gap-free, quorum-backed epoch sequence and never mutates state
// speculatively); termination is liveness under sufficient connectivity.
#[derive(Debug, Clone, Serialize)]
pub struct ContractCheck {
    // Epoch Agreement: no two nodes at the same epoch disagree on membership.
    pub agreement: bool,
    // Every node's epoch equals the number of commits it has applied — epochs
    // advance one-per-commit, with no gaps, rollbacks or speculative jumps.
    pub integrity: bool,
    // Every node's membership is exactly the founders plus the proposals it has
    // committed — no membership change occurs without a quorum-backed commit.
    pub membership_sound: bool,
    // Every raised proposal committed on every node (full liveness). Expected to
    // be false while a partition is active; true once connectivity is sufficient.
    pub termination: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EpochCorrectnessCheck {
    // convergence: every node has reached the same epoch
    pub all_same_epoch: bool,
    // safety (Epoch Agreement): no two nodes at the same epoch disagree on
    // membership. Holds even when convergence does not (e.g. partitioned nodes
    // lagging behind are simply at an earlier epoch, not in conflict).
    pub safety_holds: bool,
    pub expected_epoch: u64,
    pub actual_epochs: HashMap<NodeId, u64>,  // node_id -> epoch
    pub epoch_matches_expected: bool,
}

impl ExperimentMetrics{
    pub fn write_results(metrics: &ExperimentMetrics, path: &str){
        let contents = serde_json::to_string_pretty(metrics).unwrap();
        std::fs::write(path, contents).unwrap();
        
        
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum ProposalStatus {
    Pending,
    Rejected { at_ms: u64 },
    Committed,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProposalMetric {
    pub proposal_hash: Hash,
    pub proposer: NodeId,
    pub target: NodeId,
    pub created_at_ms: u64,
    pub status: ProposalStatus,
    pub node_committed_at_ms: HashMap<NodeId, u64>,
    // Accumulated propagation latency (ms) each node carried to reach the new
    // epoch for this proposal. Separate from node_committed_at_ms, which is
    // trace/orbital time.
    pub accumulated_latency_ms: HashMap<NodeId, u64>,
    // E4 part C: planner's predicted earliest quorum time vs the simulated
    // actual (first commit). Both absolute ms; None outside E4.
    pub predicted_quorum_ms: Option<u64>,
    pub actual_quorum_ms: Option<u64>,
}