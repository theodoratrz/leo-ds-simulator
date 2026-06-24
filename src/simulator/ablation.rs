use std::collections::HashMap;

use serde::Serialize;

use crate::{dag::{Hash, MembershipAction, NodeId}, simulator::metrics::WindowMetrics};

#[derive(Debug, Clone, Serialize)]
pub struct SimConfig {
    pub mode: SimMode,
    pub node_count: usize,
    pub partition: Option<PartitionSpec>,
    pub goal: Option<ExperimentGoal>,
    pub propagation_latency_ms: u64,
    pub normal_mode_threshold_ms: u64, // window duration cutoff for Normal vs Short
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum SimMode {
    Short,        // 0 RTT, pre-computed diff push
    Normal,       // 2 RTT, pre-computed diff + Merkle verification
    Off,          // 2 RTT, diff computed in-window (no pre-comp)
    Centralised,  // coordinator push, no negotiation
}

#[derive(Debug, Clone, Serialize)]
pub struct PartitionSpec {
    pub drop_probability: f64, 
    pub seed: u64,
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
            mode: SimMode::Short,
            node_count,
            partition: Some(PartitionSpec { drop_probability, seed }),
            goal: Some(ExperimentGoal::E1 {
                proposer: 0,
                target: 1,
                action: MembershipAction::Add,
            }),
            propagation_latency_ms: 0,
            normal_mode_threshold_ms: 0,
        }
    }

    pub fn e1_off(node_count: usize, drop_probability: f64, seed: u64) -> Self {
        let mut config = SimConfig::e1(node_count, drop_probability, seed);
        config.mode = SimMode::Off;
        config
    }

    pub fn e1_centralised(node_count: usize, drop_probability: f64, seed: u64) -> Self {
        let mut config = SimConfig::e1(node_count, drop_probability, seed);
        config.mode = SimMode::Centralised;
        config
    }

    pub fn e2(node_count: usize, propagation_latency_ms: u64, normal_mode_threshold_ms: u64) -> Self {
        SimConfig {
            mode: SimMode::Normal,
            node_count,
            partition: None,
            goal: Some(ExperimentGoal::E1 {
                proposer: 0,
                target: 1,
                action: MembershipAction::Add,
            }),
            propagation_latency_ms,
            normal_mode_threshold_ms,
        }
    }

    pub fn e3(node_count: usize) -> Self {
        SimConfig {
            mode: SimMode::Short,
            node_count,
            partition: None,
            goal: Some(ExperimentGoal::E1 {
                proposer: 0,
                target: 1,
                action: MembershipAction::Add,
            }),
            propagation_latency_ms: 0,
            normal_mode_threshold_ms: 0,
        }
    }
}
