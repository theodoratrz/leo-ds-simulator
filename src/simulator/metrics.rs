use std::{collections::HashMap, fs};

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
}

#[derive(Debug, Serialize)]
pub struct ExperimentMetrics {
    pub config: SimConfig,
    pub windows: Vec<WindowMetrics>,
    pub catch_up_latency_ms: Vec<u64>,
    pub convergence_time_ms: Vec<u64>,
    pub epoch_correctness: Vec<EpochCorrectnessCheck>,
    pub proposal_timeline: Vec<ProposalMetric>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EpochCorrectnessCheck {
    pub all_same_epoch: bool,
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
}