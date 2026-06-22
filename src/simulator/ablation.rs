use std::collections::HashMap;

use serde::Serialize;

use crate::{dag::{Hash, MembershipAction, NodeId}, simulator::metrics::WindowMetrics};

#[derive(Debug, Clone, Serialize)]
pub struct SimConfig {
    pub mode: SimMode,
    pub node_count: usize,
    pub partition: Option<PartitionSpec>,
    pub goal: Option<ExperimentGoal>,
    pub use_precomputation: bool,
    pub propagation_latency_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PartitionSpec {
    pub drop_probability: f64, 
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum SimMode {
    Normal,
    Ablation,
    Centralised,
    NaiveExchange,
}

#[derive(Debug, Clone, Serialize)]
pub enum ExperimentGoal {
    E1 {
        proposer: NodeId,
        target: NodeId,
        action: MembershipAction,
    },
}

impl SimConfig {
    pub fn e1(node_count: usize, drop_probability: f64, seed: u64) -> Self {
        SimConfig {
            mode: SimMode::Normal,
            node_count,
            partition: Some(PartitionSpec { 
                drop_probability,
                seed,
            }),
            goal: Some(ExperimentGoal::E1 {
                proposer: 0,
                target: 1,
                action: MembershipAction::Add,
            }),
            use_precomputation: true,
            propagation_latency_ms: 0,
        }
    }

    pub fn e1_no_precomp(node_count: usize, drop_probability: f64, seed: u64) -> Self {
        let mut config = SimConfig::e1(node_count, drop_probability, seed);
        config.use_precomputation = false;  // Toggle OFF
        config
    }

    pub fn e2(node_count: usize, propagation_latency_ms: u64) -> Self {
        SimConfig {
            mode: SimMode::Normal,
            node_count,
            partition: None,
            goal: Some(ExperimentGoal::E1 {
                proposer: 0,
                target: 1,
                action: MembershipAction::Add,
            }),
            use_precomputation: false,
            propagation_latency_ms,
        }
    }

    pub fn e3(node_count: usize) -> Self {
        SimConfig {
            mode: SimMode::Normal,
            node_count,
            partition: None,
            goal: None,
            use_precomputation: false,
            propagation_latency_ms : 0,
        }
    }
}
