    use std::collections::HashMap;
    use bincode;
    use std::collections::BTreeMap;

    use rand::{Rng, SeedableRng, rngs::StdRng};

    use crate::{dag::{Event, EventType, Hash, MembershipAction, NodeId}, node::Node, schedule::ScheduleEntry, simulator::{ablation::{ExperimentGoal, SimConfig, SimMode}, contact::ContactWindow, metrics::{EpochCorrectnessCheck, ExperimentMetrics, ProposalMetric, ProposalStatus, WindowMetrics, ContractCheck}}};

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
                    contract: None,
                }
            }
        }

        pub fn create_proposal(&mut self, proposer: NodeId, target: NodeId, action: MembershipAction) {
            if let Some(node) = self.nodes.get_mut(&proposer) {
                // Record the planner's quorum-time prediction (E4 part C), except
                // for E3, which fires many sequential proposals over large graphs
                // — running the planner each time is costly and E3 doesn't use the
                // prediction. Proposal behaviour is otherwise identical.
                let predict = !matches!(self.config.goal, Some(ExperimentGoal::E3 { .. }));
                let result = if predict {
                    node.plan_and_propose(target, action.clone(), self.clock)
                } else {
                    Some(node.propose_membership(target, action.clone()))
                };
                if let Some(proposal_hash) = result {
                    self.proposal_timeline.insert(proposal_hash, ProposalMetric {
                        proposal_hash,
                        proposer,
                        target,
                        created_at_ms: self.clock,
                        status: ProposalStatus::Pending,
                        node_committed_at_ms: HashMap::new(),
                        accumulated_latency_ms: HashMap::new(),
                        predicted_quorum_ms: self.nodes.get(&proposer).and_then(|n| n.predicted_quorum_ms),
                        actual_quorum_ms: None,
                    });
                    // only mark as proposed when actually submitted
                    self.nodes.get_mut(&proposer).unwrap().proposed_targets.insert(target);
                    self.nodes.get_mut(&proposer).unwrap().process_events(self.clock);
                    self.record_commits(proposer, self.clock);
                }
            }
        }
        fn update_proposal_metrics_from_events(&mut self, events: &[Event], node_id: NodeId, clock: u64) {
            for event in events {
                match &event.event_type {
                    EventType::Commit { proposals, .. } => {
                        for proposal_hash in proposals {
                            let acc = self.nodes.get(&node_id)
                                .and_then(|n| n.proposal_quorum_latency.get(proposal_hash).copied());
                            if let Some(metric) = self.proposal_timeline.get_mut(proposal_hash) {
                                metric.node_committed_at_ms.insert(node_id, clock);
                                if let Some(a) = acc {
                                    metric.accumulated_latency_ms.insert(node_id, a);
                                }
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

            // after populating entries, give every node the full contact trace
            for node in self.nodes.values_mut() {
                node.scheduler.all_contacts = self.windows.clone();
            }

            let mut by_time: BTreeMap<u64, Vec<ContactWindow>> = BTreeMap::new();
            for w in &self.windows {
                by_time.entry(w.start_ms).or_default().push(w.clone());
            }

            eprintln!("Starting window loop: {} time slots", by_time.len());
            for (i, (_, mut slot_windows)) in by_time.into_iter().enumerate() {
                if i % 5 == 0 {
                    eprintln!("Processing time slot {}", i);
                }

                if let Some(k) = self.config.terminal_budget {
                    // E4: each node has k terminals. Create any pending proposal
                    // at slot start, then service the top-k contacts per node
                    // (orbit-aware ranking vs recency).
                    let slot_time = slot_windows.first().map(|w| w.start_ms).unwrap_or(0);
                    self.clock = slot_time;
                    self.check_and_propose_for_goal();
                    let selected = self.select_windows_with_budget(slot_windows, k, slot_time);
                    for w in selected {
                        self.clock = w.start_ms;
                        self.run_contact(&w);
                    }
                } else {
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
            }
            
            // Epoch correctness check
            let actual_epochs: HashMap<NodeId, u64> = self.nodes.iter()
                .map(|(id, node)| (*id, node.current_epoch))
                .collect();

            let epoch_values: std::collections::HashSet<u64> = actual_epochs.values().cloned().collect();
            let all_same = epoch_values.len() == 1;

            // Safety (Epoch Agreement): group nodes by epoch; within each epoch
            // every node must agree on membership. A lagging partitioned node is
            // at an *earlier* epoch, so it never conflicts — this separates a
            // genuine safety violation from mere incomplete convergence.
            let mut membership_by_epoch: HashMap<u64, Vec<&std::collections::HashSet<NodeId>>> = HashMap::new();
            for node in self.nodes.values() {
                membership_by_epoch.entry(node.current_epoch).or_default().push(&node.membership);
            }
            let safety_holds = membership_by_epoch.values()
                .all(|memberships| memberships.windows(2).all(|w| w[0] == w[1]));

            let expected = self.proposal_timeline.values()
            .filter(|m| m.status == ProposalStatus::Committed)
            .count() as u64;
            let actual = epoch_values.iter().next().cloned().unwrap_or(0);

            self.metrics.epoch_correctness.push(EpochCorrectnessCheck {
                all_same_epoch: all_same,
                safety_holds,
                expected_epoch: expected,
                actual_epochs,
                epoch_matches_expected: all_same && actual == expected,
            });
            // E4 part C: actual quorum time = earliest commit across nodes
            for metric in self.proposal_timeline.values_mut() {
                metric.actual_quorum_ms = metric.node_committed_at_ms.values().min().copied();
            }
            // Catch-up latency: per committed proposal, the spread from the first
            // node to commit (quorum reached) to the last (stragglers caught up) —
            // i.e. how long lagging nodes take to catch up once a commit exists.
            // Convergence time: from proposal creation to full group convergence,
            // recorded only when every node committed the proposal.
            let node_count = self.config.node_count;
            let mut ordered: Vec<&ProposalMetric> = self.proposal_timeline.values().collect();
            ordered.sort_by_key(|m| m.created_at_ms);
            for metric in ordered {
                let times: Vec<u64> = metric.node_committed_at_ms.values().copied().collect();
                if times.len() >= 2 {
                    let lo = *times.iter().min().unwrap();
                    let hi = *times.iter().max().unwrap();
                    self.metrics.catch_up_latency_ms.push(hi - lo);
                }
                if metric.node_committed_at_ms.len() == node_count {
                    let hi = *metric.node_committed_at_ms.values().max().unwrap();
                    self.metrics.convergence_time_ms.push(hi.saturating_sub(metric.created_at_ms));
                }
            }
            self.metrics.proposal_timeline = self.proposal_timeline.values().cloned().collect();

            // DS-contract verification (see ContractCheck).
            let agreement = self.metrics.epoch_correctness.iter().all(|e| e.safety_holds);
            // integrity: epoch advances one-per-commit, no gaps or speculative jumps.
            let integrity = self.nodes.values()
                .all(|nd| nd.current_epoch as usize == nd.committed_proposals.len());
            // membership_sound: each node's membership is exactly founders plus the
            // Add targets it committed (all current proposals are Adds).
            let founders: std::collections::HashSet<NodeId> = self.config.founders.iter().copied().collect();
            let membership_sound = self.nodes.values().all(|nd| {
                let mut expected = founders.clone();
                for m in self.proposal_timeline.values() {
                    if nd.committed_proposals.contains(&m.proposal_hash) {
                        expected.insert(m.target);
                    }
                }
                nd.membership == expected
            });
            // termination: every raised proposal committed on every node.
            let n = self.config.node_count;
            let termination = !self.proposal_timeline.is_empty()
                && self.proposal_timeline.values().all(|m| m.node_committed_at_ms.len() == n);
            self.metrics.contract = Some(ContractCheck {
                agreement,
                integrity,
                membership_sound,
                termination,
            });
            //eprintln!("Done.");
        }

        // Simulates a single contact window between two nodes.
        pub fn run_contact(&mut self, window: &ContactWindow) {
            if self.config.mode == SimMode::Centralised {
                self.run_contact_centralised(window);
                return;
            }

            let neg_cost = self.config.mode.neg_cost();
            let lat = self.config.propagation_latency_ms;
            let hop_cost = neg_cost * 2 * lat; // negotiation delay charged on this hop
            // Window gate: negotiation must complete within the window, else the
            // sync spills and is retried at the next scheduled window with this
            // peer (one orbital period later). Short (neg_cost 0) never spills;
            // its cost shows up as redundant bytes, not as a missed window.
            if lat > 0 && hop_cost > window.duration_ms {
                self.record_window_metrics(window, 0, 0, 0.0, false);
                return;
            }

            let (events_a_to_b, events_b_to_a) = match self.config.mode {
                SimMode::Short => {
                    let a = {
                        let n = self.nodes.get(&window.node_a).unwrap();
                        n.events_to_send(n.sync_manager.get_last_known_head(window.node_b))
                    };
                    let b = {
                        let n = self.nodes.get(&window.node_b).unwrap();
                        n.events_to_send(n.sync_manager.get_last_known_head(window.node_a))
                    };
                    (a, b)
                }
                SimMode::Normal | SimMode::Off => {
                    self.nodes.get_mut(&window.node_a).unwrap().rebuild_merkle_tree();
                    self.nodes.get_mut(&window.node_b).unwrap().rebuild_merkle_tree();
                    self.negotiate_missing_events(window.node_a, window.node_b)
                }
                SimMode::Centralised => unreachable!(),
            };

            let utilisation = if lat == 0 || window.duration_ms == 0 {
                1.0
            } else {
                (1.0 - hop_cost as f64 / window.duration_ms as f64).max(0.0)
            };

            self.apply_events_and_update_state(window, events_a_to_b, events_b_to_a, hop_cost, utilisation, true);
        }

        fn record_commits(&mut self, node_id: NodeId, clock: u64) {
            let committed: Vec<Hash> = self.nodes[&node_id].committed_proposals.iter().copied().collect();
            for h in committed {
                let acc = self.nodes[&node_id].proposal_quorum_latency.get(&h).copied();
                if let Some(metric) = self.proposal_timeline.get_mut(&h) {
                    metric.node_committed_at_ms.entry(node_id).or_insert(clock);
                    if let Some(a) = acc {
                        metric.accumulated_latency_ms.entry(node_id).or_insert(a);
                    }
                    if metric.status == ProposalStatus::Pending {
                        metric.status = ProposalStatus::Committed;
                    }
                }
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
            // star coordinator pushes without negotiation: no per-hop delay
            self.apply_events_and_update_state(window, events_a_to_b, events_b_to_a, 0, 1.0, true);
        }

        /// Deliver events from `from` to `to`, carrying accumulated latency: each
        /// event arrives with the sender's accumulated latency plus this hop's
        /// negotiation cost, min-combined if already held via another path.
        fn deliver(&mut self, from: NodeId, to: NodeId, events: &[Event], hop_cost: u64) {
            let sender_lat: Vec<u64> = {
                let f = self.nodes.get(&from).unwrap();
                events.iter()
                    .map(|e| f.event_latency.get(&e.hash()).copied().unwrap_or(0))
                    .collect()
            };
            let recv = self.nodes.get_mut(&to).unwrap();
            recv.receive_events(events.to_vec());
            for (e, sl) in events.iter().zip(sender_lat) {
                let arrival = sl + hop_cost;
                let entry = recv.event_latency.entry(e.hash()).or_insert(arrival);
                *entry = (*entry).min(arrival);
            }
        }

        fn apply_events_and_update_state(&mut self, window: &ContactWindow, events_a_to_b: Vec<Event>, events_b_to_a: Vec<Event>, hop_cost: u64, utilisation: f64, sync_complete: bool) {
            self.deliver(window.node_a, window.node_b, &events_a_to_b, hop_cost);
            self.deliver(window.node_b, window.node_a, &events_b_to_a, hop_cost);
            let new_events_a = self.nodes.get_mut(&window.node_a).unwrap().process_events(self.clock);
            let new_events_b = self.nodes.get_mut(&window.node_b).unwrap().process_events(self.clock);
            self.record_commits(window.node_a, self.clock);
            self.record_commits(window.node_b, self.clock);
            //self.update_proposal_metrics_from_events(&new_events_a, window.node_a, self.clock);
            //self.update_proposal_metrics_from_events(&new_events_b, window.node_b, self.clock);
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
            self.record_window_metrics(window, events_a_to_b.len() + events_b_to_a.len(), bytes, utilisation, sync_complete);
        }

        pub fn check_and_propose_for_goal(&mut self) {
        let goal = self.config.goal.clone();
        match goal {
            Some(ExperimentGoal::E1 { proposer, target, action }) => {
                let (contains_target, already_proposed, is_deferred) = {
                let proposer_node = self.nodes.get(&proposer).unwrap();
                (
                    proposer_node.membership.contains(&target),
                    proposer_node.proposed_targets.contains(&target),
                    proposer_node.deferred_until_ms.map(|t| t > self.clock).unwrap_or(false),
                )
            };
            if !contains_target && !already_proposed && !is_deferred {
                self.create_proposal(proposer, target, action);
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
                    }
                }
            }
            Some(ExperimentGoal::Concurrent { count }) => {
                // Every one of the first `count` nodes wants to add a distinct
                // external member. Deterministic epoch ownership serialises them:
                // a node proposes its Add only at an epoch it owns, so each epoch
                // sees exactly one proposal and the safe single-proposer path
                // applies. All `count` adds commit across `count` consecutive
                // epochs, in owner order.
                let n = self.config.node_count;
                for proposer in 0..count as NodeId {
                    let target = (n as NodeId) + proposer;
                    let (owns, done) = {
                        let nd = self.nodes.get(&proposer).unwrap();
                        (nd.owns_epoch(n), nd.proposed_targets.contains(&target) || nd.membership.contains(&target))
                    };
                    if owns && !done {
                        self.create_proposal(proposer, target, MembershipAction::Add);
                    }
                }
            }
            None => {}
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

        /// Greedy terminal-constrained matching for a slot. Each window is
        /// scored — orbit-aware by the earliest quorum time reachable through
        /// either endpoint, naive by recency — then serviced best-first,
        /// skipping any whose endpoints have used their k terminals.
        fn select_windows_with_budget(&self, windows: Vec<ContactWindow>, k: usize, slot_time: u64) -> Vec<ContactWindow> {
            let score = |w: &ContactWindow| -> (u64, u64, NodeId, NodeId) {
                if self.config.orbit_aware_planning {
                    // Score by the RECEIVER's onward quorum time: a window that
                    // hands the proposal to the endpoint from which quorum is
                    // soonest reachable ranks first. Scoring the receiver (not
                    // the min over both ends) avoids the sender/hub's optimistic
                    // value dominating every window it touches.
                    let a_has = self.nodes[&w.node_a].has_proposal();
                    let b_has = self.nodes[&w.node_b].has_proposal();
                    match (a_has, b_has) {
                        (true, false) => (0, self.nodes[&w.node_a].quorum_time_committing(w.node_b, slot_time), w.node_a, w.node_b),
                        (false, true) => (0, self.nodes[&w.node_b].quorum_time_committing(w.node_a, slot_time), w.node_a, w.node_b),
                        // both hold it: redundant; neither: not useful yet
                        (true, true) => (2, 0, w.node_a, w.node_b),
                        (false, false) => (3, 0, w.node_a, w.node_b),
                    }
                } else {
                    // naive: most-recently-synced first
                    let ra = self.nodes[&w.node_a].recency_of(w.node_b);
                    let rb = self.nodes[&w.node_b].recency_of(w.node_a);
                    (u64::MAX - ra.max(rb), 0, w.node_a, w.node_b)
                }
            };

            let mut ordered = windows;
            ordered.sort_by_key(|w| score(w));

            let mut used: HashMap<NodeId, usize> = HashMap::new();
            let mut selected = Vec::new();
            for w in ordered {
                let ua = *used.get(&w.node_a).unwrap_or(&0);
                let ub = *used.get(&w.node_b).unwrap_or(&0);
                if ua < k && ub < k {
                    *used.entry(w.node_a).or_insert(0) += 1;
                    *used.entry(w.node_b).or_insert(0) += 1;
                    selected.push(w);
                }
            }
            selected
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
                start_ms: window.start_ms,
            });
        }
    }