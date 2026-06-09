use std::collections::HashMap;

use rand::{Rng, SeedableRng, rngs::StdRng};

use crate::{dag::NodeId, node::Node, simulator::{ablation::SimConfig, contact::ContactWindow, metrics::{ExperimentMetrics, WindowMetrics}}};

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

    // Runs the full simulation over all contact windows.
    pub fn run(&mut self){
        // Apply partition filter: randomly drop windows based on drop_probability.
        // Uses a seeded RNG so the same config always produces the same partition pattern.
        if let Some(spec) = &self.config.partition {
            let mut rng = StdRng::seed_from_u64(spec.seed);
            self.windows.retain(|_| rng.r#gen::<f64>() >= spec.drop_probability);
        }
        
        // Iterate over surviving windows in chronological order.
        let windows = self.windows.clone();
        for w in windows{
            self.clock = w.start_ms; // Advance the logical clock to this window's start time.
            self.run_contact(&w); // Simulate the bidirectional sync between the two nodes in this window.
        }
    }

    // Simulates a single contact window between two nodes.
    pub fn run_contact(&mut self, window: &ContactWindow){

        // This is the core exchange mechanism of the simulator. During a contact window,
        // two nodes synchronise their DAGs bidirectionally. each sends the other the
        // events it is missing, based on what the receiving node's current DAG tip is.
        let events_a_to_b = {
            let node_a = self.nodes.get(&window.node_a).unwrap();
            let node_b = self.nodes.get(&window.node_b).unwrap();
            let tip = node_b.get_tip();
            node_a.events_to_send(tip)

        };

        let events_b_to_a = {
            let node_b = self.nodes.get(&window.node_b).unwrap();
            let node_a = self.nodes.get(&window.node_a).unwrap();
            let tip = node_a.get_tip();
            node_b.events_to_send(tip)

        };

        // The exchange is split into two phases to avoid simultaneous mutable borrows from the same HashMap:
        //   1. Collect events to send (immutable borrows, scoped and dropped
        //   2. Deliver events to the receiving node (mutable borrow)
        self.nodes.get_mut(&window.node_b).unwrap().receive_events(events_a_to_b.clone());
        self.nodes.get_mut(&window.node_a).unwrap().receive_events(events_b_to_a.clone());

        // record metrics for this window
        let window_metrics = WindowMetrics {
            window_id: self.metrics.windows.len(),
            node_a: window.node_a,
            node_b: window.node_b,
            events_transferred: events_a_to_b.len() + events_b_to_a.len(),
            bytes_transferred: 0,
            sync_complete: true,
            window_utilisation: 1.0,
        };

        self.metrics.windows.push(window_metrics);
    }
}