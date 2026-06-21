use std::collections::{HashMap, HashSet};

use crate::dag::{Hash, NodeId};

pub struct Quorum {
    pub total_nodes: usize,
    pub required_nodes: usize,
    pub votes_received: HashMap<Hash, HashSet<NodeId>>,
    pub votes_rejected: HashMap<Hash, HashSet<NodeId>>,
}

impl Quorum {
    pub fn new(total_nodes: usize) -> Self {
        Self{
            total_nodes,
            required_nodes: total_nodes / 2 + 1,
            votes_received: HashMap::new(),
            votes_rejected: HashMap::new(),
        }


    }

    // If no entry exists for this proposal, create an empty set, then add the voter
    pub fn record_vote(&mut self, node_id: NodeId, proposal_id: Hash) {
        self.votes_received.entry(proposal_id).or_insert_with(HashSet::new).insert(node_id);
    }

    pub fn record_rejected_vote(&mut self, node_id: NodeId, proposal_id: Hash) {
        self.votes_rejected.entry(proposal_id).or_insert_with(HashSet::new).insert(node_id);
    }

    pub fn has_quorum(&self, proposal_id: &Hash) -> bool {
        if let Some(voters) = self.votes_received.get(proposal_id) {
            return voters.len() >= self.required_nodes;
        }
        return false;
    }

    pub fn has_rejected(&self, proposal_id: &Hash) -> bool {
        if let Some(voters) = self.votes_rejected.get(proposal_id) {
            return voters.len() >= self.total_nodes - self.required_nodes;
        }
        return false;
    }
}

#[test]
fn test_quorum() {
    let mut quorum = Quorum::new(5);
    let proposal_id = [0u8; 32];   
    quorum.record_vote(1, proposal_id);
    quorum.record_vote(2, proposal_id);
    assert!(!quorum.has_quorum(&proposal_id));
    quorum.record_vote(3, proposal_id);
    assert!(quorum.has_quorum(&proposal_id));
}