
use serde::Serialize;

use crate::dag::{MembershipAction, NodeId};

#[derive(Debug, Clone, Serialize)]
pub struct SimConfig {
    pub mode: SimMode,
    pub node_count: usize,
    pub partition: Option<PartitionSpec>,
    pub goal: Option<ExperimentGoal>,
    pub propagation_latency_ms: u64,
    pub normal_mode_threshold_ms: u64, // window duration cutoff for Normal vs Short
    pub orbit_aware_planning: bool,
    // Laser terminals per node. None = unlimited (E1/E2/E3). Some(k) caps how
    // many contacts a node can service per slot, forcing a peer-selection decision (E4).
    pub terminal_budget: Option<usize>,
    // Founding members present in the group at epoch 0. 
    pub founders: Vec<NodeId>,
    // Background application traffic: messages each generator emits per time slot. 0 disables it (all experiments except E1's traffic variant). 
    // When> 0, one generator per cluster emits payload events every slot, so a disconnected cluster's reconciliation backlog grows with absence.
    #[serde(default)]
    pub traffic_rate: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum SimMode {
    Short,        // 0 RTT: pre-computed diff, blind push
    Normal,       // 1 RTT: pre-computed diff, verify roots, then send
    Off,          // 2 RTT: no pre-comp, exchange roots + leaf hashes, then send
    Centralised,  // coordinator push, no negotiation
    // Naive catch-up baseline: on every contact, blind-push the entire post-snapshot state instead of the diff. Ignores the per-peer last-known
    FullResync,
}

impl SimMode {
    // Negotiation round trips charged before data can flow, per hop.
    // This is the single source of truth for the window gate and the accumulated per-hop latency cost.
    pub fn neg_cost(&self) -> u64 {
        match self {
            SimMode::Short => 0,
            SimMode::Normal => 1,
            SimMode::Off => 2,
            SimMode::Centralised => 0,
            SimMode::FullResync => 0, // blind push, no negotiation
        }
    }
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
    E3 {
        proposer: NodeId,
    },
    // Every listed node raises a distinct Add at epoch 0: genuine contention for the same epoch slot,
    //  used to probe behaviour under concurrent proposers.
    Concurrent {
        count: usize,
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
            orbit_aware_planning: false,
            terminal_budget: None,
            founders: vec![0],
            traffic_rate: 0,
        }
    }

    pub fn e1_off(node_count: usize, drop_probability: f64, seed: u64) -> Self {
        let mut config = SimConfig::e1(node_count, drop_probability, seed);
        config.mode = SimMode::Off;
        config
    }

    // E1 background-traffic variant: same bridged missed-window setup, but each cluster emits `rate` payload messages per slot. The reconciliation
    // backlog then grows with disconnection duration, so resource-aware diffing(transfer the backlog once) separates sharply from naive full-resync
    // (re-transfer the whole accumulated state every contact).
    pub fn e1_traffic(node_count: usize, rate: usize) -> Self {
        let mut config = SimConfig::e1(node_count, 0.0, 42);
        config.traffic_rate = rate;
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
            orbit_aware_planning: false,
            terminal_budget: None,
            founders: vec![0],
            traffic_rate: 0,
        }
    }

    pub fn e3(node_count: usize) -> Self {
        SimConfig {
            mode: SimMode::Short,
            node_count,
            partition: None,
            goal: Some(ExperimentGoal::E3 { proposer: 0 }),
            propagation_latency_ms: 0,
            normal_mode_threshold_ms: 0,
            orbit_aware_planning: false,
            terminal_budget: None,
            founders: vec![0],
            traffic_rate: 0,
        }
    }

    pub fn concurrent(node_count: usize) -> Self {
        SimConfig {
            mode: SimMode::Short,
            node_count,
            partition: None,
            goal: Some(ExperimentGoal::Concurrent { count: node_count }),
            propagation_latency_ms: 0,
            normal_mode_threshold_ms: 0,
            orbit_aware_planning: false,
            terminal_budget: None,
            founders: (0..node_count as NodeId).collect(),
            traffic_rate: 0,
        }
    }

    // E4 naive baseline: peers serviced by recency, terminal-limited.
    pub fn e4_naive(node_count: usize) -> Self {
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
            orbit_aware_planning: false,
            terminal_budget: Some(2),
            founders: vec![0],
            traffic_rate: 0,
        }
    }

    // E5 decentralised arm: the full group are founders and a single external Add is raised by node 0, run over the dense peer mesh. 
    // Mirrors the true- hub goal so both arms answer the same question (time for every member tolearn the add). Mode is set by the caller 
    // (short is the baseline configuration for the crossover).
    pub fn e5(node_count: usize) -> Self {
        SimConfig {
            mode: SimMode::Short,
            node_count,
            partition: None,
            goal: Some(ExperimentGoal::E1 {
                proposer: 0,
                target: node_count as NodeId, // external, not an existing member
                action: MembershipAction::Add,
            }),
            propagation_latency_ms: 0,
            normal_mode_threshold_ms: 0,
            orbit_aware_planning: false,
            terminal_budget: None,
            founders: (0..node_count as NodeId).collect(),
            traffic_rate: 0,
        }
    }

    // E4 orbit-aware: peers ranked by predicted quorum contribution.
    pub fn e4_aware(node_count: usize) -> Self {
        let mut c = SimConfig::e4_naive(node_count);
        c.orbit_aware_planning = true;
        c
    }
}
