use std::fs;

use serde::Serialize;

use crate::{dag::NodeId, simulator::ablation::{ProposalMetric, SimConfig}};

#[derive(Debug, Clone, Serialize)]
pub struct WindowMetrics {
    pub window_id: usize,
    pub node_a: NodeId,
    pub node_b: NodeId,
    pub events_transferred: usize,
    pub bytes_transferred: usize,
    pub sync_complete: bool,
    pub window_utilisation: f64,
}

#[derive(Debug, Serialize)]
pub struct ExperimentMetrics {
    pub config: SimConfig,
    pub windows: Vec<WindowMetrics>,
    pub catch_up_latency_ms: Vec<u64>,
    pub convergence_time_ms: Vec<u64>,
    pub epoch_correctness: Vec<bool>,
    pub proposal_timeline: Vec<ProposalMetric>,
}

impl ExperimentMetrics{
    pub fn write_results(metrics: &ExperimentMetrics, path: &str){
        let contents = serde_json::to_string_pretty(metrics).unwrap();
        std::fs::write(path, contents).unwrap();
        
        
    }
}