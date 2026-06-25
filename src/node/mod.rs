use std::{collections::HashSet};

use crate::{dag::{Dag, EpochId, Event, EventType::{self, Commit, MembershipProposal, Reject, Vote}, Hash, MembershipAction, NodeId}, merkle::MerkleTree, mls_interface::{MlsInterface, MlsMock}, quorum::Quorum, schedule::Schedule, snapshot::{PendingProposal, Snapshot}, stream::{GlobalStream, LocalStream}, sync::SyncManager};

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
    voted_this_epoch: bool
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
        }
    }

    pub fn get_tip(&self) -> Option<Hash> {
        self.dag.get_tip_hashes().last().cloned()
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
        self.dag.insert_event(proposed_event)
    }

    pub fn vote(&mut self, proposal_id: Hash){
        let vote_event = Event {
            event_type: Vote { proposal_id },
            epoch: self.current_epoch,
            author: self.node_id,
            parents: self.dag.get_tip_hashes(),
        };
        self.global_stream.push(vote_event.clone());
        self.dag.insert_event(vote_event);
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
        self.dag.insert_event(reject_event);
        self.quorum.record_rejected_vote(self.node_id, proposal_id);
        self.voted_this_epoch = true; 
    }

    pub fn try_commit(&mut self, proposal_id: Hash, action: MembershipAction, target: NodeId, clock: u64) { 
        if self.quorum.has_quorum(&proposal_id) && !self.committed_proposals.contains(&proposal_id) {
            let commit_event = Event {
                event_type: Commit { proposals: vec![proposal_id], new_epoch_id: self.current_epoch + 1 },
                epoch: self.current_epoch,
                author: self.node_id,
                parents: self.dag.get_tip_hashes(),
            };
            self.global_stream.push(commit_event.clone());
            self.dag.insert_event(commit_event);
            self.current_epoch += 1;
            self.mls_interface.apply_commit(action.clone(), target);
            match action {
                MembershipAction::Add => { self.membership.insert(target); },
                MembershipAction::Remove => { self.membership.remove(&target); },
            };
            self.committed_proposals.insert(proposal_id);
            if self.committed_at_ms.is_none() {
                self.committed_at_ms = Some(clock);
            }
            self.capture_snapshot();
            self.voted_this_epoch = false;
        }
    }

    pub fn capture_snapshot(&mut self) {
        let pending_proposals = self.quorum.votes_received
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
                EventType::MembershipProposal { target, action } => {
                    if event.epoch == self.current_epoch {
                        let proposal_hash = event.hash();
                        if !self.voted_this_epoch {
                            self.vote(proposal_hash);
                        }
                    }
                }
                EventType::Vote { proposal_id } => {
                    self.quorum.record_vote(event.author, *proposal_id);
                }
                EventType::Reject { proposal_id } => {
                    self.quorum.record_rejected_vote(event.author, *proposal_id);
                    if self.quorum.has_rejected(proposal_id) {
                        self.voted_this_epoch = false;
                    }
                }
                EventType::Commit { proposals, new_epoch_id } => {
                    for proposal_hash in proposals {
                        if !self.committed_proposals.contains(proposal_hash) {
                            self.committed_proposals.insert(*proposal_hash);
                            self.current_epoch = *new_epoch_id;
                            if self.committed_at_ms.is_none() {
                                self.committed_at_ms = Some(clock);
                            }
                            if let Some(proposal_event) = self.global_stream.get_events()
                                .iter()
                                .find(|e| e.hash() == *proposal_hash)
                            {
                                if let EventType::MembershipProposal { target, action } = &proposal_event.event_type {
                                    match action {
                                        MembershipAction::Add => { self.membership.insert(*target); }
                                        MembershipAction::Remove => { self.membership.remove(target); }
                                    }
                                }
                            }
                        }
                    }
                    self.voted_this_epoch = false;
                }
                _ => {}
            }
        }
        
        // Phase 2: Check for quorum and create commits
        let proposal_hashes: Vec<_> = self.quorum.votes_received.keys().cloned().collect();
        for proposal_hash in proposal_hashes {
            if self.quorum.has_quorum(&proposal_hash) {
                // Find the proposal event to extract target and action
                if let Some(proposal_event) = events.iter().find(|e| e.hash() == proposal_hash) {
                    if let EventType::MembershipProposal { target, action } = &proposal_event.event_type {
                        self.try_commit(proposal_hash, action.clone(), *target, clock);
                    }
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