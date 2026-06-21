    use std::collections::HashMap;

    use rand::{Rng, SeedableRng, rngs::StdRng};

    use crate::{dag::{Event, EventType, Hash, MembershipAction, NodeId}, node::Node, simulator::{ablation::{ExperimentGoal, ProposalMetric, SimConfig}, contact::ContactWindow, metrics::{ExperimentMetrics, WindowMetrics}}};

    pub struct Simulator {
        pub nodes: HashMap<NodeId, Node>,
        pub windows: Vec<ContactWindow>,
        pub clock: u64,
        pub config: SimConfig,
        pub metrics: ExperimentMetrics,
        pub proposal_timeline: HashMap<Hash, ProposalMetric>,
    }

    impl Simulator {
        pub fn new(nodes: HashMap<NodeId,Node>, windows: Vec<ContactWindow>, config: SimConfig) -> Self {
            Self {
                nodes,
                windows,
                clock: 0,
                config: config.clone(),
                proposal_timeline: HashMap::new(), 
                metrics: ExperimentMetrics {
                    config,
                    windows: vec![],
                    catch_up_latency_ms: vec![],
                    convergence_time_ms: vec![],
                    epoch_correctness: vec![],
                    proposal_timeline: vec![],
                }
            }
        }

        pub fn create_proposal(&mut self, proposer: NodeId, target: NodeId, action: MembershipAction) {
            if let Some(node) = self.nodes.get_mut(&proposer) {
                let proposal_hash = node.propose_membership(target, action);
                node.process_events();
                
                // Track the proposal
                self.proposal_timeline.insert(proposal_hash, ProposalMetric {
                    proposal_hash,
                    created_at_ms: self.clock,
                    quorum_reached_at_ms: None,
                    committed_at_ms: None,
                });
            }
        }

        // Runs the full simulation over all contact windows.
        pub fn run(&mut self) {
            eprintln!("Starting run...");
            
            if let Some(spec) = &self.config.partition {
                eprintln!("Filtering windows by partition (drop_prob: {})", spec.drop_probability);
                let mut rng = StdRng::seed_from_u64(spec.seed);
                self.windows.retain(|_| rng.r#gen::<f64>() >= spec.drop_probability);
                eprintln!("Windows after filter: {}", self.windows.len());
            }
            
            let windows = self.windows.clone();
            eprintln!("Starting window loop: {} windows", windows.len());
            
            for (i, w) in windows.iter().enumerate() {
                if i % 5 == 0 {
                    eprintln!("Processing window {}", i);
                }
                self.clock = w.start_ms;
                self.check_and_propose_for_goal();
                self.run_contact(&w);
            }
            
            eprintln!("Loop complete, converting metrics...");
            self.finalize_proposal_timeline();
            self.metrics.proposal_timeline = self.proposal_timeline.values().cloned().collect();
            eprintln!("Done.");
        }

        pub fn bootstrap_e1(&mut self) {
            // Node 0 proposes to add nodes 1-5
            if let Some(node) = self.nodes.get_mut(&0) {
                for target in 1..6 {
                    node.propose_membership(target as u64, MembershipAction::Add);
                }
                node.process_events();  // vote on its own proposals
            }
        }

        // Simulates a single contact window between two nodes.
        pub fn run_contact(&mut self, window: &ContactWindow) {
        // Calculate events to transfer based on mode
        let (events_a_to_b, events_b_to_a) = if self.config.use_precomputation {
            // ON mode: use pre-computed heads from sync manager
            let events_a_to_b = {
                let node_a = self.nodes.get(&window.node_a).unwrap();
                let tip = node_a.sync_manager.get_last_known_head(window.node_b);
                node_a.events_to_send(tip)
            };
            
            let events_b_to_a = {
                let node_b = self.nodes.get(&window.node_b).unwrap();
                let tip = node_b.sync_manager.get_last_known_head(window.node_a);
                node_b.events_to_send(tip)
            };
            
            (events_a_to_b, events_b_to_a)
        } else {
            // OFF mode: rebuild trees and negotiate via Merkle
            self.nodes.get_mut(&window.node_a).unwrap().rebuild_merkle_tree();
            self.nodes.get_mut(&window.node_b).unwrap().rebuild_merkle_tree();
            
            self.negotiate_missing_events(window.node_a, window.node_b)
        };
        
        // Receive events
        self.nodes.get_mut(&window.node_b).unwrap().receive_events(events_a_to_b.clone());
        self.nodes.get_mut(&window.node_a).unwrap().receive_events(events_b_to_a.clone());
        
        // Process events (voting, quorum, commits)
        self.nodes.get_mut(&window.node_a).unwrap().process_events();
        self.nodes.get_mut(&window.node_b).unwrap().process_events();
        
        // Rebuild trees after processing (for snapshots and next window)
        self.nodes.get_mut(&window.node_a).unwrap().rebuild_merkle_tree();
        self.nodes.get_mut(&window.node_b).unwrap().rebuild_merkle_tree();
        
        // Capture tips
        let node_a_tip = self.nodes.get(&window.node_a).unwrap().get_tip();
        let node_b_tip = self.nodes.get(&window.node_b).unwrap().get_tip();
        
        // Update per-peer state
        if let Some(node) = self.nodes.get_mut(&window.node_a) {
            if let Some(tip) = node_b_tip {
                node.sync_manager.update_peer_state(window.node_b, tip, node.current_epoch);
            }
        }
        
        if let Some(node) = self.nodes.get_mut(&window.node_b) {
            if let Some(tip) = node_a_tip {
                node.sync_manager.update_peer_state(window.node_a, tip, node.current_epoch);
            }
        }
        
        // Record metrics
        let events_transferred = events_a_to_b.len() + events_b_to_a.len();
        let window_metrics = WindowMetrics {
            window_id: self.metrics.windows.len(),
            node_a: window.node_a,
            node_b: window.node_b,
            events_transferred,
            bytes_transferred: 0,
            sync_complete: true,
            window_utilisation: 1.0,
        };
        
        self.metrics.windows.push(window_metrics);
    }

        pub fn check_and_propose_for_goal(&mut self) {
            let goal = self.config.goal.clone();
            
            if let Some(ExperimentGoal::E1 { proposer, target, action }) = goal {
                let (contains_target, already_proposed) = {
                    let proposer_node = self.nodes.get(&proposer).unwrap();
                    (
                        proposer_node.membership.contains(&target),
                        proposer_node.proposed_targets.contains(&target)
                    )
                };
                
                if !contains_target && !already_proposed {
                    self.create_proposal(proposer, target, action);
                    self.nodes.get_mut(&proposer).unwrap().proposed_targets.insert(target);
                }
            }
        }

        pub fn extract_proposal_timeline(&self) -> Vec<ProposalMetric> {
        let mut timeline = vec![];
        
        // Get all events from all nodes' global streams
        for node in self.nodes.values() {
            for event in node.global_stream.get_events() {
                // If it's a proposal, create a metric entry
                if let EventType::MembershipProposal { .. } = event.event_type {
                    let proposal_hash = event.hash();
                    timeline.push(ProposalMetric {
                        proposal_hash,
                        created_at_ms: self.clock,  
                        quorum_reached_at_ms: None,
                        committed_at_ms: None,
                    });
                }
            }
        }
        
        timeline
    }

    pub fn finalize_proposal_timeline(&mut self) {

        let proposal_hashes: Vec<_> = self.proposal_timeline.keys().cloned().collect();
        // For each tracked proposal, scan all nodes' quorum state
        for proposal_hash in proposal_hashes {
            for node in self.nodes.values() {
                if let Some(voters) = node.quorum.votes_received.get(&proposal_hash) {
                    if voters.len() >= node.quorum.required_nodes {
                        // Quorum was reached
                        if let Some(metric) = self.proposal_timeline.get_mut(&proposal_hash) {
                            if metric.quorum_reached_at_ms.is_none() {
                                metric.quorum_reached_at_ms = Some(self.clock);
                            }
                        }
                        break;
                    }
                }
            }
        }
    }

    fn negotiate_missing_events(
    &self,
    node_a_id: NodeId,
    node_b_id: NodeId,
) -> (Vec<Event>, Vec<Event>) {
    let node_a = self.nodes.get(&node_a_id).unwrap();
    let node_b = self.nodes.get(&node_b_id).unwrap();
    
    let root_a = node_a.get_merkle_root();
    let root_b = node_b.get_merkle_root();
    
    if root_a == root_b {
        return (vec![], vec![]);
    }
    
    let leaves_a = node_a.get_merkle_leaves();
    let leaves_b = node_b.get_merkle_leaves();
    
    let leaves_a_set: std::collections::HashSet<_> = leaves_a.iter().copied().collect();
    let leaves_b_set: std::collections::HashSet<_> = leaves_b.iter().copied().collect();
    
    let missing_at_b: Vec<_> = leaves_a.iter()
        .filter(|h| !leaves_b_set.contains(*h))
        .copied()
        .collect();
    
    let missing_at_a: Vec<_> = leaves_b.iter()
        .filter(|h| !leaves_a_set.contains(*h))
        .copied()
        .collect();
    
    let events_a_to_b: Vec<Event> = missing_at_b.iter()
        .filter_map(|h| node_a.dag.get_event(h).cloned())
        .collect();
    
    let events_b_to_a: Vec<Event> = missing_at_a.iter()
        .filter_map(|h| node_b.dag.get_event(h).cloned())
        .collect();
    
    (events_a_to_b, events_b_to_a)
}
    }