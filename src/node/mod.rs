use std::collections::{HashMap, HashSet};

use crate::{dag::{Dag, EpochId, Event, EventType::{self, Commit, MembershipProposal, Reject, Vote}, Hash, MembershipAction, NodeId}, merkle::MerkleTree, mls_interface::{MlsInterface, MlsMock}, quorum::Quorum, schedule::{Schedule, planner::critical_path_to_quorum}, snapshot::{PendingProposal, Snapshot}, stream::{GlobalStream, LocalEvent, LocalStream}, sync::SyncManager};

const MAX_SNAPSHOTS: usize = 1000;
pub struct Node {
    pub node_id: NodeId,
    pub current_epoch: EpochId,
    pub global_stream: GlobalStream,
    pub local_stream: LocalStream,
    pub dag: Dag,
    pub sync_manager: SyncManager,
    pub quorum: Quorum,
    pub scheduler: Schedule,
    pub mls_interface: MlsMock,
    pub snapshots: Vec<Snapshot>,
    pub membership: HashSet<NodeId>,
    pub proposed_targets: HashSet<NodeId>,
    pub merkle_tree: Option<MerkleTree>,
    pub committed_proposals: HashSet<Hash>, 
    pub last_processed_idx: usize,
    pub committed_at_ms: Option<u64>,
    pub voted_this_epoch: bool,
    pub deferred_until_ms: Option<u64>,
    // Accumulated propagation latency each event carried when it reached this
    // node (0 for events this node authored). Transport-only, not hashed.
    pub event_latency: HashMap<Hash, u64>,
    // Per proposal: max accumulated latency across the votes counted so far.
    pub vote_max_latency: HashMap<Hash, u64>,
    // Per proposal: accumulated latency at which this node reached the new epoch.
    pub proposal_quorum_latency: HashMap<Hash, u64>,
    // Planner's predicted earliest quorum time, recorded at propose (E4 part C).
    pub predicted_quorum_ms: Option<u64>,
    // Commits received out of epoch order are held here, keyed by the epoch the
    // proposal was raised in, and applied once the node reaches that epoch. This
    // keeps every node on the same contiguous epoch chain: a node missing a
    // commit stays behind rather than advancing with a divergent membership.
    pub pending_commits: HashMap<EpochId, (Hash, MembershipAction, NodeId, u64)>,
}

impl Node {
    pub fn new(node_id: NodeId, total_nodes: usize) -> Self {
        Node {
            node_id,
            current_epoch: 0,
            global_stream: GlobalStream::new(),
            local_stream: LocalStream::new(),
            dag: Dag::new(),
            sync_manager: SyncManager::new(),
            quorum: Quorum::new(total_nodes),
            scheduler: Schedule::new(),
            mls_interface: MlsMock::new(),
            snapshots: Vec::new(),
            membership: HashSet::new(),
            proposed_targets: HashSet::new(),
            merkle_tree: None,
            committed_proposals: HashSet::new(),
            last_processed_idx: 0,
            committed_at_ms: None,
            voted_this_epoch: false,
            deferred_until_ms: None,
            event_latency: HashMap::new(),
            vote_max_latency: HashMap::new(),
            proposal_quorum_latency: HashMap::new(),
            predicted_quorum_ms: None,
            pending_commits: HashMap::new(),
        }
    }

    pub fn get_tip(&self) -> Option<Hash> {
        self.dag.get_tip_hashes().last().cloned()
    }
    
    // Emit an application-message payload event into the global stream. No consensus effect; it simply accumulates and must be reconciled on
    // catch-up. Used to generate background traffic during disconnection.
    pub fn emit_app_message(&mut self, seq: u64) -> Hash {
        let msg_event = Event {
            event_type: EventType::AppMessage { author_seq: seq },
            epoch: self.current_epoch,
            author: self.node_id,
            parents: self.dag.get_tip_hashes(),
        };
        self.global_stream.push(msg_event.clone());
        let h = self.dag.insert_event(msg_event);
        self.event_latency.insert(h, 0);
        h
    }

    pub fn propose_membership(&mut self, target: NodeId, action: MembershipAction) -> Hash{
        let proposed_event = Event {
            event_type: MembershipProposal {
                target,
                action,
            },
            epoch: self.current_epoch,
            author: self.node_id,
            parents: self.dag.get_tip_hashes(),
        };
        self.global_stream.push(proposed_event.clone());
        let h = self.dag.insert_event(proposed_event);
        self.event_latency.insert(h, 0);
        h
    }

    pub fn vote(&mut self, proposal_id: Hash){
        let vote_event = Event {
            event_type: Vote { proposal_id },
            epoch: self.current_epoch,
            author: self.node_id,
            parents: self.dag.get_tip_hashes(),
        };
        self.global_stream.push(vote_event.clone());
        let vote_hash = vote_event.hash();
        self.dag.insert_event(vote_event);
        self.event_latency.insert(vote_hash, 0);
        let entry = self.vote_max_latency.entry(proposal_id).or_insert(0);
        *entry = (*entry).max(0);
        self.quorum.record_vote(self.node_id, proposal_id);
        self.voted_this_epoch = true;
    }

    pub fn reject(&mut self, proposal_id: Hash) {
        let reject_event = Event {
            event_type: Reject { proposal_id },
            epoch: self.current_epoch,
            author: self.node_id,
            parents: self.dag.get_tip_hashes(),
        };
        self.global_stream.push(reject_event.clone());
        let reject_hash = reject_event.hash();
        self.dag.insert_event(reject_event);
        self.event_latency.insert(reject_hash, 0);
        self.quorum.record_rejected_vote(self.node_id, proposal_id);
        self.voted_this_epoch = true; 
    }

    // Look up the epoch a proposal was raised in, from the node's history.
    fn proposal_epoch(&self, proposal_id: &Hash) -> Option<EpochId> {
        self.global_stream.get_events()
            .iter()
            .find(|e| e.hash() == *proposal_id)
            .map(|e| e.epoch)
    }

    // Deterministic epoch ownership: exactly one participant may propose at each epoch, so there is never contention for an epoch slot. 
    //Because every node agrees on the current epoch (Epoch Agreement), they all agree on the owner.
    // This lets any member propose while keeping the safe one-proposal-per-epoch structure the contiguous chain relies on.
    pub fn owns_epoch(&self, group_size: usize) -> bool {
        group_size > 0 && (self.current_epoch as usize) % group_size == self.node_id as usize
    }

    // Apply a single committed proposal to local state and advance one epoch.
    // The caller guarantees this proposal is the one for the current epoch.
    fn apply_one(&mut self, proposal_id: Hash, action: MembershipAction, target: NodeId, latency: u64, clock: u64) {
        self.proposal_quorum_latency.entry(proposal_id).or_insert(latency);
        self.current_epoch += 1;
        self.mls_interface.apply_commit(action.clone(), target);
        match action {
            MembershipAction::Add => { self.membership.insert(target); }
            MembershipAction::Remove => { self.membership.remove(&target); }
        }
        self.committed_proposals.insert(proposal_id);
        if self.committed_at_ms.is_none() {
            self.committed_at_ms = Some(clock);
        }
        self.voted_this_epoch = false;
        self.capture_snapshot();
    }

    // Apply pending commits that have become contiguous with the current epoch.
    fn drain_pending(&mut self, clock: u64) {
        while let Some((h, a, t, l)) = self.pending_commits.remove(&self.current_epoch) {
            if !self.committed_proposals.contains(&h) {
                self.apply_one(h, a, t, l, clock);
            }
        }
    }

    // Integrate a committed proposal, respecting epoch order: apply now if it is the current epoch's proposal (then drain any that become contiguous),
    // otherwise buffer it until the node catches up. A commit for an epoch already passed is a duplicate and ignored.
    fn integrate_commit(&mut self, proposal_epoch: EpochId, proposal_id: Hash, action: MembershipAction, target: NodeId, latency: u64, clock: u64) {
        if self.committed_proposals.contains(&proposal_id) {
            return;
        }
        if proposal_epoch == self.current_epoch {
            self.apply_one(proposal_id, action, target, latency, clock);
            self.drain_pending(clock);
        } else if proposal_epoch > self.current_epoch {
            self.pending_commits.insert(proposal_epoch, (proposal_id, action, target, latency));
        }
    }

    pub fn try_commit(&mut self, proposal_id: Hash, action: MembershipAction, target: NodeId, clock: u64) {
        if !self.quorum.has_quorum(&proposal_id) || self.committed_proposals.contains(&proposal_id) {
            return;
        }
        // Only commit the proposal belonging to this node's current epoch. 
        //A node may observe quorum for a later-epoch proposal (via received votes) before it has advanced; committing it now would skip an epoch and diverge.
        let proposal_epoch = self.proposal_epoch(&proposal_id).unwrap_or(self.current_epoch);
        if proposal_epoch != self.current_epoch {
            return;
        }
        let new_epoch = proposal_epoch + 1;
        let commit_event = Event {
            event_type: Commit { proposals: vec![proposal_id], new_epoch_id: new_epoch },
            epoch: proposal_epoch,
            author: self.node_id,
            parents: self.dag.get_tip_hashes(),
        };
        self.global_stream.push(commit_event.clone());
        let commit_hash = commit_event.hash();
        self.dag.insert_event(commit_event);
        self.event_latency.insert(commit_hash, 0);
        // accumulated latency at which this node observed quorum = the slowest
        // vote that made up the majority
        let q_lat = self.vote_max_latency.get(&proposal_id).copied().unwrap_or(0);
        self.apply_one(proposal_id, action, target, q_lat, clock);
        self.drain_pending(clock);
    }

    pub fn capture_snapshot(&mut self) {
        let mut pending_proposals: Vec<PendingProposal> = self.quorum.votes_received
            .iter()
            .filter(|(hash, _)| !self.committed_proposals.contains(*hash))
            .map(|(hash, votes)| PendingProposal {
                proposal_hash: *hash,
                votes: votes.clone(),
                rejects: self.quorum.votes_rejected
                    .get(hash)
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect();
        pending_proposals.sort_by_key(|p| p.proposal_hash);

        let snapshot = Snapshot {
            epoch: self.current_epoch,
            membership: self.membership.clone(),
            dag_tips: self.dag.get_tip_hashes(),
            pending_proposals,
        };
        self.snapshots.push(snapshot);
        self.prune_dag();
    }

    pub fn prune_dag(&mut self) {
        if self.snapshots.len() > MAX_SNAPSHOTS {
            if let Some(oldest) = self.snapshots.first() {
                self.dag.prune_below(&oldest.dag_tips.clone());
            }
            self.snapshots.remove(0);
        }
    }

    pub fn events_to_send(&self, peer_last_known_head: Option<Hash>) -> Vec<Event> {
        match peer_last_known_head {
            Some(head) => self.dag.get_events_since(&head),
            None => self.dag.get_all_events(),
        }
    }

    pub fn receive_events(&mut self, events: Vec<Event>) {
        for event in events {
            self.dag.insert_event(event.clone());
            self.global_stream.push(event);
        }
    }

    pub fn process_events(&mut self, clock: u64) -> Vec<Event> {
        let events = self.global_stream.get_events().clone();
        let new_events: Vec<Event> = events[self.last_processed_idx..].to_vec();
        self.last_processed_idx = events.len();
        
        // Phase 1: Process all received events and record votes
        for event in &new_events {
            match &event.event_type {
                EventType::MembershipProposal { .. } => {
                    if event.epoch == self.current_epoch {
                        let proposal_hash = event.hash();
                        if !self.voted_this_epoch {
                            self.vote(proposal_hash);
                        }
                    }
                }
                EventType::Vote { proposal_id } => {
                    self.quorum.record_vote(event.author, *proposal_id);
                    let vlat = self.event_latency.get(&event.hash()).copied().unwrap_or(0);
                    let entry = self.vote_max_latency.entry(*proposal_id).or_insert(0);
                    *entry = (*entry).max(vlat);
                }
                EventType::Reject { proposal_id } => {
                    self.quorum.record_rejected_vote(event.author, *proposal_id);
                    // if self.quorum.has_rejected(proposal_id) {
                    //     self.voted_this_epoch = false;
                    // }
                    if self.quorum.has_rejected(proposal_id)
                        && self.quorum.votes_received
                            .get(proposal_id)
                            .is_some_and(|v| v.contains(&self.node_id))
                    {
                        self.voted_this_epoch = false;
                    }
                }
                EventType::Commit { proposals, new_epoch_id: _ } => {
                    let commit_lat = self.event_latency.get(&event.hash()).copied().unwrap_or(0);
                    for proposal_hash in proposals {
                        if self.committed_proposals.contains(proposal_hash) {
                            continue;
                        }
                        // resolve the proposal (epoch, action, target) from history;
                        // topological delivery guarantees it precedes its commit
                        let resolved = self.global_stream.get_events()
                            .iter()
                            .find(|e| e.hash() == *proposal_hash)
                            .and_then(|e| match &e.event_type {
                                EventType::MembershipProposal { target, action } => Some((e.epoch, action.clone(), *target)),
                                _ => None,
                            });
                        if let Some((pe, action, target)) = resolved {
                            self.integrate_commit(pe, *proposal_hash, action, target, commit_lat, clock);
                        }
                    }
                }
                _ => {}
            }
        }
        
        // Phase 2: Check for quorum and create commits. Look the proposal up in the node's full event history, not just this round's newly-received
        // events: the quorum-completing vote often arrives in a later round than the proposal, and the node must still commit then.
        let mut proposal_hashes: Vec<_> = self.quorum.votes_received.keys().cloned().collect();
        proposal_hashes.sort_unstable();
        for proposal_hash in proposal_hashes {
            if self.quorum.has_quorum(&proposal_hash) {
                let found = self.global_stream.get_events()
                    .iter()
                    .find(|e| e.hash() == proposal_hash)
                    .and_then(|e| match &e.event_type {
                        EventType::MembershipProposal { target, action } => Some((*target, action.clone())),
                        _ => None,
                    });
                if let Some((target, action)) = found {
                    self.try_commit(proposal_hash, action, target, clock);
                }
            }
        }
        new_events
    }

    pub fn rebuild_merkle_tree(&mut self) {
        let event_hashes: Vec<Hash> = self.dag.topo_sort();
        self.merkle_tree = Some(MerkleTree::build(event_hashes));
    }

    pub fn get_merkle_root(&self) -> Option<Hash> {
        self.merkle_tree.as_ref().and_then(|t| t.get_root())
    }

    pub fn get_merkle_leaves(&self) -> Vec<Hash> {
        self.merkle_tree
            .as_ref()
            .map(|t| t.get_leaves().clone())
            .unwrap_or_default()
    }

    // Propose now, recording the planner's predicted quorum time for validation against the simulated actual (E4 part C). 
    //No deferral: waiting is free in the planner model, so proposing early always dominates. Orbit-awareness lives in peer selection, not timing.
    pub fn plan_and_propose(&mut self, target: NodeId, action: MembershipAction, current_time_ms: u64) -> Option<Hash> {
        if let Some(plan) = critical_path_to_quorum(
            &self.scheduler.all_contacts,
            self.node_id,
            current_time_ms,
            self.quorum.required_nodes,
        ) {
            self.predicted_quorum_ms = Some(plan.earliest_quorum_ms);
            self.local_stream.push(
                LocalEvent::QuorumPathComputed {
                    earliest_quorum_ms: plan.earliest_quorum_ms,
                    critical_path: plan.critical_path,
                },
                current_time_ms,
            );
        }
        Some(self.propose_membership(target, action))
    }

    // Contention-aware: earliest quorum time if this node commits its terminal to peer for this slot, forgoing its other contacts at t. 
    //Dropping the sibling contacts stops the planner routing the proposal back through this node to a competing branch, so the peer choice becomes consequential 
    //(a contention-blind planner rates every neighbour identically otherwise).
    pub fn quorum_time_committing(&self, peer: NodeId, t: u64) -> u64 {
        let filtered: Vec<crate::simulator::contact::ContactWindow> = self.scheduler.all_contacts.iter()
            .filter(|w| {
                if w.start_ms != t { return true; }
                let involves_self = w.node_a == self.node_id || w.node_b == self.node_id;
                if !involves_self { return true; }
                (w.node_a == self.node_id && w.node_b == peer)
                    || (w.node_b == self.node_id && w.node_a == peer)
            })
            .cloned()
            .collect();
        critical_path_to_quorum(&filtered, peer, t, self.quorum.required_nodes)
            .map(|plan| plan.earliest_quorum_ms).unwrap_or(u64::MAX)
    }

    // Recency key for naive selection: most-recently-synced first.
    pub fn recency_of(&self, peer: NodeId) -> u64 {
        self.sync_manager.get_last_synced_epoch(peer)
    }

    // Whether this node currently holds the proposal (has seen it and voted).
    pub fn has_proposal(&self) -> bool {
        !self.quorum.votes_received.is_empty()
    }
}

#[test]
fn test_propose_membership() {
    let mut node1 = Node::new(1, 3);
    let mut node2 = Node::new(2, 3);
    let mut node3 = Node::new(3, 3);
    let proposal_id = node1.propose_membership(4, MembershipAction::Add);
    node1.vote(proposal_id);
    node1.quorum.record_vote(node2.node_id, proposal_id);
    node1.quorum.record_vote(node3.node_id, proposal_id);
    node1.try_commit(proposal_id, MembershipAction::Add, 4,0);
    assert_eq!(node1.current_epoch, 1);
    assert_eq!(node2.current_epoch, 0); // node2 and node3 haven't processed the commit yet
    assert_eq!(node3.current_epoch, 0);
}

#[test]
fn test_epoch_ownership() {
    // Exactly one participant owns each epoch, rotating by (epoch mod group).
    let n = 3;
    assert!(Node::new(0, n).owns_epoch(n));   // epoch 0 -> owner 0
    let mut node1 = Node::new(1, n);
    assert!(!node1.owns_epoch(n));            // node 1 does not own epoch 0
    node1.current_epoch = 1;
    assert!(node1.owns_epoch(n));             // node 1 owns epoch 1
    node1.current_epoch = 4;
    assert!(node1.owns_epoch(n));             // and epoch 4 (4 % 3 == 1)
    node1.current_epoch = 2;
    assert!(!node1.owns_epoch(n));            // but not epoch 2
}

#[test]
fn test_capture_snapshot() {
    let mut node = Node::new(1, 3);
    node.membership.insert(2);
    node.membership.insert(3);
    node.capture_snapshot();
    assert_eq!(node.snapshots.len(), 1);
    let snapshot = &node.snapshots[0];
    assert_eq!(snapshot.epoch, 0);
    assert!(snapshot.membership.contains(&2));
    assert!(snapshot.membership.contains(&3));
}

#[test]
pub fn test_prune(){
    let mut node = Node::new(1, 3);
    for i in 0..MAX_SNAPSHOTS + 1 {
        node.capture_snapshot();
    }
    assert_eq!(node.snapshots.len(), MAX_SNAPSHOTS);
}