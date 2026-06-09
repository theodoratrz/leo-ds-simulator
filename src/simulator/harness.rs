use std::collections::HashMap;

use crate::{dag::NodeId, node::Node, simulator::{ablation::SimConfig, contact::ContactWindow, metrics::ExperimentMetrics}};

pub struct Simulator {
    pub nodes: HashMap<NodeId, Node>,
    pub windows: Vec<ContactWindow>,
    pub clock: u64,
    pub config: SimConfig,
    pub metrics: ExperimentMetrics,
}

impl Simulator {
    pub fn new(nodes: HashMap<NodeId,Node>, windows: Vec<ContactWindow>, config: SimConfig) -> Self {
        Self {
            nodes,
            windows,
            clock: 0,
            config: config.clone(),
            metrics: ExperimentMetrics {
                config,
                windows: vec![],
                catch_up_latency_ms: vec![],
                convergence_time_ms: vec![],
                epoch_correctness: vec![],
            }
        }
    }

    pub fn run(&mut self){
        
    }
}