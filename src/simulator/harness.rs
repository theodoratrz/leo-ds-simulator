    use std::collections::HashMap;
    use bincode;
    use std::collections::BTreeMap;

    use rand::{Rng, SeedableRng, rngs::StdRng};

    use crate::{dag::{Event, EventType, Hash, MembershipAction, NodeId}, node::Node, schedule::ScheduleEntry, simulator::{ablation::{ExperimentGoal, SimConfig, SimMode}, contact::ContactWindow, metrics::{EpochCorrectnessCheck, ExperimentMetrics, ProposalMetric, ProposalStatus, WindowMetrics}}};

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
                node.process_events(self.clock);
                
                // Track the proposal
                self.proposal_timeline.insert(proposal_hash, ProposalMetric {
                    proposal_hash,
                    proposer,
                    target,
                    created_at_ms: self.clock,
                    status: ProposalStatus::Pending,
                    node_committed_at_ms: HashMap::new(),
                });
            }
        }

        fn update_proposal_metrics_from_events(&mut self, events: &[Event], node_id: NodeId, clock: u64) {
            for event in events {
                match &event.event_type {
                    EventType::Commit { proposals, .. } => {
                        for proposal_hash in proposals {
                            if let Some(metric) = self.proposal_timeline.get_mut(proposal_hash) {
                                metric.node_committed_at_ms.insert(node_id, clock);
                                if metric.status == ProposalStatus::Pending {
                                    metric.status = ProposalStatus::Committed;
                                }
                            }
                        }
                    }
                    EventType::Reject { proposal_id } => {
                        // Check if reject quorum is met
                        if let Some(node) = self.nodes.get(&node_id) {
                            if node.quorum.has_rejected(proposal_id) {
                                if let Some(metric) = self.proposal_timeline.get_mut(proposal_id) {
                                    if metric.status == ProposalStatus::Pending {
                                        metric.status = ProposalStatus::Rejected { at_ms: clock };
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // Runs the full simulation over all contact windows.
       pub fn run(&mut self) {
            eprintln!("Starting run...");
            
            if let Some(spec) = &self.config.partition {
                eprintln!("Filtering windows by partition (drop_prob: {})", spec.drop_probability);
                let mut rng = StdRng::seed_from_u64(spec.seed);
                self.windows.retain(|w| {
                    if w.is_bridge {
                        rng.r#gen::<f64>() >= spec.drop_probability
                    } else {
                        true
                    }
                });
                eprintln!("Windows after filter: {}", self.windows.len());
            }
            
            // Populate each node's contact schedule from the trace
            for w in &self.windows {
                if let Some(node) = self.nodes.get_mut(&w.node_a) {
                    node.scheduler.add_entry(ScheduleEntry::new(w.node_b, w.start_ms, w.duration_ms));
                }
                if let Some(node) = self.nodes.get_mut(&w.node_b) {
                    node.scheduler.add_entry(ScheduleEntry::new(w.node_a, w.start_ms, w.duration_ms));
                }
            }

            // let windows = self.windows.clone();
            // eprintln!("Starting window loop: {} windows", windows.len());
            
            // for (i, w) in windows.iter().enumerate() {
            //     if i % 5 == 0 {
            //         eprintln!("Processing window {}", i);
            //     }
            //     self.clock = w.start_ms;
            //     self.check_and_propose_for_goal();
            //     self.run_contact(&w);
            // }

            let mut by_time: BTreeMap<u64, Vec<ContactWindow>> = BTreeMap::new();
            for w in &self.windows {
                by_time.entry(w.start_ms).or_default().push(w.clone());
            }

            eprintln!("Starting window loop: {} time slots", by_time.len());
            for (i, (_, mut slot_windows)) in by_time.into_iter().enumerate() {
                if i % 5 == 0 {
                    eprintln!("Processing time slot {}", i);
                }
                // sort by peer recency — most recently synced peers first
                // slot_windows.sort_by_key(|w| {
                //     let epoch_a = self.nodes[&w.node_a].sync_manager.get_last_synced_epoch(w.node_b);
                //     let epoch_b = self.nodes[&w.node_b].sync_manager.get_last_synced_epoch(w.node_a);
                //     std::cmp::Reverse(epoch_a.max(epoch_b))
                // });

                slot_windows.sort_by_key(|w| {
                    if self.config.mode == SimMode::Centralised {
                        return std::cmp::Reverse(0u64);
                    }
                    let epoch_a = self.nodes[&w.node_a].sync_manager.get_last_synced_epoch(w.node_b);
                    let epoch_b = self.nodes[&w.node_b].sync_manager.get_last_synced_epoch(w.node_a);
                    std::cmp::Reverse(epoch_a.max(epoch_b))
                });
                for w in slot_windows {
                    self.clock = w.start_ms;
                    self.check_and_propose_for_goal();
                    self.run_contact(&w);
                }
            }
            
            // Epoch correctness check
            let actual_epochs: HashMap<NodeId, u64> = self.nodes.iter()
                .map(|(id, node)| (*id, node.current_epoch))
                .collect();

            let epoch_values: std::collections::HashSet<u64> = actual_epochs.values().cloned().collect();
            let all_same = epoch_values.len() == 1;
            //let expected = self.proposal_timeline.len() as u64; // one epoch advance per committed proposal
            let expected = self.proposal_timeline.values()
            .filter(|m| m.status == ProposalStatus::Committed)
            .count() as u64;
            let actual = epoch_values.iter().next().cloned().unwrap_or(0);

            self.metrics.epoch_correctness.push(EpochCorrectnessCheck {
                all_same_epoch: all_same,
                expected_epoch: expected,
                actual_epochs,
                epoch_matches_expected: all_same && actual == expected,
            });
            self.metrics.proposal_timeline = self.proposal_timeline.values().cloned().collect();
            //eprintln!("Done.");
        }

        // Simulates a single contact window between two nodes.
        pub fn run_contact(&mut self, window: &ContactWindow) {
            match self.config.mode {
                SimMode::Centralised => self.run_contact_centralised(window),
                SimMode::Short => self.run_contact_short(window),
                SimMode::Off => self.run_contact_off(window),
                SimMode::Normal => self.run_contact_normal(window),
            }
        }

        fn run_contact_centralised(&mut self, window: &ContactWindow) {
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
        // both directions — coordinator needs to pull state too
        self.nodes.get_mut(&window.node_b).unwrap().receive_events(events_a_to_b.clone());
        self.nodes.get_mut(&window.node_a).unwrap().receive_events(events_b_to_a.clone());
            let new_events_b = self.nodes.get_mut(&window.node_b).unwrap().process_events(self.clock);
            let new_events_a = self.nodes.get_mut(&window.node_a).unwrap().process_events(self.clock);
            self.update_proposal_metrics_from_events(&new_events_a, window.node_a, self.clock);
            self.update_proposal_metrics_from_events(&new_events_b, window.node_b, self.clock);
            self.scan_all_nodes_for_commits();
            self.nodes.get_mut(&window.node_a).unwrap().rebuild_merkle_tree();
            self.nodes.get_mut(&window.node_b).unwrap().rebuild_merkle_tree();
            let node_b_tip = self.nodes.get(&window.node_b).unwrap().get_tip();
            if let Some(node) = self.nodes.get_mut(&window.node_a) {
                if let Some(tip) = node_b_tip {
                    node.sync_manager.update_peer_state(window.node_b, tip, node.current_epoch);
                }
            }
            let bytes = events_a_to_b.iter().map(|e| bincode::serialized_size(e).unwrap_or(0)).sum::<u64>() as usize;
            self.record_window_metrics(window, events_a_to_b.len(), bytes, 1.0, true);
        }

        fn run_contact_short(&mut self, window: &ContactWindow) {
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
            self.apply_events_and_update_state(window, events_a_to_b, events_b_to_a, 1.0, true);
        }

        fn run_contact_off(&mut self, window: &ContactWindow) {
            self.nodes.get_mut(&window.node_a).unwrap().rebuild_merkle_tree();
            self.nodes.get_mut(&window.node_b).unwrap().rebuild_merkle_tree();
            let max_rtts = if self.config.propagation_latency_ms > 0 {
                window.duration_ms / (2 * self.config.propagation_latency_ms)
            } else {
                u64::MAX
            };
            let (events_a_to_b, events_b_to_a) = if max_rtts >= 3 {
                self.negotiate_missing_events(window.node_a, window.node_b)
            } else {
                (vec![], vec![])
            };
            let utilisation = if max_rtts >= 3 {
                (1.0 - (6 * self.config.propagation_latency_ms) as f64 / window.duration_ms as f64).max(0.0)
            } else {
                0.0
            };
            self.apply_events_and_update_state(window, events_a_to_b, events_b_to_a, utilisation, max_rtts >= 3);
        }

        fn run_contact_normal(&mut self, window: &ContactWindow) {
            // 2 RTT: exchange heads to verify pre-computed diff is still accurate,
            // then targeted transfer
            let max_rtts = if self.config.propagation_latency_ms > 0 {
                window.duration_ms / (2 * self.config.propagation_latency_ms)
            } else {
                u64::MAX
            };
            if max_rtts < 2 {
                // Window too short even for head exchange — fall back to short mode behaviour
                self.run_contact_short(window);
                return;
            }
            // RTT 1: exchange heads, correct stale pre-computed diff
            // RTT 2: exchange leaf hashes, identify missing events precisely
            self.nodes.get_mut(&window.node_a).unwrap().rebuild_merkle_tree();
            self.nodes.get_mut(&window.node_b).unwrap().rebuild_merkle_tree();
            let (events_a_to_b, events_b_to_a) = self.negotiate_missing_events(window.node_a, window.node_b);
            let rtt_cost = 2 * 2 * self.config.propagation_latency_ms; // 2 RTTs
            let utilisation = if window.duration_ms > 0 {
                1.0 - (rtt_cost as f64 / window.duration_ms as f64)
            } else {
                1.0
            };
            self.apply_events_and_update_state(window, events_a_to_b, events_b_to_a, utilisation.max(0.0),max_rtts >= 2);
        }

        fn apply_events_and_update_state(&mut self, window: &ContactWindow, events_a_to_b: Vec<Event>, events_b_to_a: Vec<Event>, utilisation: f64, sync_complete:bool ) {
            self.nodes.get_mut(&window.node_b).unwrap().receive_events(events_a_to_b.clone());
            self.nodes.get_mut(&window.node_a).unwrap().receive_events(events_b_to_a.clone());
            let new_events_a = self.nodes.get_mut(&window.node_a).unwrap().process_events(self.clock);
            let new_events_b = self.nodes.get_mut(&window.node_b).unwrap().process_events(self.clock);
            self.update_proposal_metrics_from_events(&new_events_a, window.node_a, self.clock);
            self.update_proposal_metrics_from_events(&new_events_b, window.node_b, self.clock);
            self.scan_all_nodes_for_commits();
            self.nodes.get_mut(&window.node_a).unwrap().rebuild_merkle_tree();
            self.nodes.get_mut(&window.node_b).unwrap().rebuild_merkle_tree();
            let node_a_tip = self.nodes.get(&window.node_a).unwrap().get_tip();
            let node_b_tip = self.nodes.get(&window.node_b).unwrap().get_tip();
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
            let bytes = events_a_to_b.iter().chain(events_b_to_a.iter())
                .map(|e| bincode::serialized_size(e).unwrap_or(0))
                .sum::<u64>() as usize;
            self.record_window_metrics(window, events_a_to_b.len() + events_b_to_a.len(), bytes, utilisation,sync_complete);
        }

        pub fn check_and_propose_for_goal(&mut self) {
            let goal = self.config.goal.clone();
            match goal {
                Some(ExperimentGoal::E1 { proposer, target, action }) => {
                    // existing E1 logic unchanged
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
                Some(ExperimentGoal::E3 { proposer }) => {
                    let committed_count = self.nodes.get(&proposer).unwrap().current_epoch as usize;
                    let next_target = (committed_count + 1) as NodeId;
                    if next_target < self.config.node_count as NodeId {
                        let already_proposed = self.nodes.get(&proposer)
                            .unwrap()
                            .proposed_targets
                            .contains(&next_target);
                        if !already_proposed {
                            self.create_proposal(proposer, next_target, MembershipAction::Add);
                            self.nodes.get_mut(&proposer).unwrap().proposed_targets.insert(next_target);
                        }
                    }
                }
                None => {}
            }
        }

        fn scan_all_nodes_for_commits(&mut self) {
            let node_ids: Vec<NodeId> = self.nodes.keys().cloned().collect();
            for node_id in node_ids {
                if let Some(ts) = self.nodes[&node_id].committed_at_ms {
                    let events = self.nodes[&node_id].global_stream.get_events().clone();
                    self.update_proposal_metrics_from_events(&events, node_id, ts);
                }
            }
        }

        fn negotiate_missing_events(&self,node_a_id: NodeId,node_b_id: NodeId,) -> (Vec<Event>, Vec<Event>) {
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

        fn record_window_metrics(&mut self, window: &ContactWindow, events_transferred: usize, bytes_transferred: usize, window_utilisation: f64, sync_complete: bool) {
            self.metrics.windows.push(WindowMetrics {
                window_id: self.metrics.windows.len(),
                node_a: window.node_a,
                node_b: window.node_b,
                events_transferred,
                bytes_transferred,
                sync_complete,
                window_utilisation,
                is_bridge: window.is_bridge,
            });
        }
    }