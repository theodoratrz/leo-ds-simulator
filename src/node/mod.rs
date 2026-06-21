use std::{collections::HashSet};

use crate::{merkle::MerkleTree, dag::{Dag, EpochId, Event, EventType::{self, Commit, MembershipProposal, Reject, Vote}, Hash, MembershipAction, NodeId}, mls_interface::{MlsInterface, MlsMock}, quorum::Quorum, schedule::Schedule, snapshot::Snapshot, stream::{GlobalStream, LocalStream}, sync::SyncManager};

const MAX_SNAPSHOTS: usize = 3;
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
    }

    pub fn try_commit(&mut self, proposal_id: Hash, action: MembershipAction, target: NodeId) {
        if self.quorum.has_quorum(&proposal_id){
            let commit_event = Event {
                event_type: Commit { proposals: vec![proposal_id], new_epoch_id: self.current_epoch },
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
            self.capture_snapshot();
        }
    }

    pub fn capture_snapshot(&mut self) {
        let snapshot = Snapshot{
            epoch: self.current_epoch,
            membership: self.membership.clone(),
            dag_tips: self.dag.get_tip_hashes(),
            pending_proposals: vec![],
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

    pub fn process_events(&mut self) {
        let events = self.global_stream.get_events().clone();
        
        // Phase 1: Process all received events and record votes
        for event in &events {
            match &event.event_type {
                EventType::MembershipProposal { target, action } => {
                    if event.epoch == self.current_epoch {
                        let proposal_hash = event.hash();
                        let already_voted = self.quorum.votes_received
                            .get(&proposal_hash)
                            .map(|voters| voters.contains(&self.node_id))
                            .unwrap_or(false);
                        
                        if !already_voted {
                            self.vote(proposal_hash);
                        }
                    }
                }
                EventType::Vote { proposal_id } => {
                    self.quorum.record_vote(event.author, *proposal_id);
                }
                EventType::Reject { proposal_id } => {
                    self.quorum.record_rejected_vote(event.author, *proposal_id);
                }
                EventType::Commit { proposals, new_epoch_id } => {
                    self.current_epoch = *new_epoch_id;
                    self.proposed_targets.clear();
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
                        self.try_commit(proposal_hash, action.clone(), *target);
                    }
                }
            }
        }

        let proposal_hashes: Vec<_> = self.quorum.votes_received.keys().cloned().collect();
        for proposal_hash in proposal_hashes {
            let vote_count = self.quorum.votes_received.get(&proposal_hash).map(|v| v.len()).unwrap_or(0);
            eprintln!("Node {}: proposal {:?} has {} votes (quorum={}, need {})", 
                self.node_id, 
                &proposal_hash[..8],
                vote_count,
                self.quorum.has_quorum(&proposal_hash),
                self.quorum.required_nodes
            );
        }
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
    node1.try_commit(proposal_id, MembershipAction::Add, 4);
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