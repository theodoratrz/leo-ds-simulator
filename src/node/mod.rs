use std::{collections::HashSet};

use crate::{dag::{Dag, EpochId, Event, EventType::{Commit, MembershipProposal, Reject, Vote}, Hash, MembershipAction, NodeId}, mls_interface::{MlsInterface, MlsMock}, quorum::Quorum, schedule::Schedule, snapshot::Snapshot, stream::{GlobalStream, LocalStream}, sync::SyncManager};

const MAX_SNAPSHOTS: usize = 3;
pub struct Node {
    node_id: NodeId,
    current_epoch: EpochId,
    global_stream: GlobalStream,
    local_stream: LocalStream,
    dag: Dag,
    sync_manager: SyncManager,
    quorum: Quorum,
    scheduler: Schedule,
    mls_interface: MlsMock,
    snapshots: Vec<Snapshot>,
    membership: HashSet<NodeId>,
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