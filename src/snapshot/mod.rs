use std::collections::HashSet;

use crate::dag::{EpochId, Hash, NodeId};

pub struct Snapshot {
    pub membership: HashSet<NodeId>,
    pub epoch: EpochId,
    pub dag_tips: Vec<Hash>,
    pub pending_proposals: Vec<PendingProposal>,
}

pub struct PendingProposal {
    pub proposal_hash: Hash,
    pub votes: HashSet<NodeId>,
    pub rejects: HashSet<NodeId>,
}

impl Snapshot {
    pub fn new(membership: HashSet<NodeId>, epoch: EpochId, dag_tips: Vec<Hash>, pending_proposals: Vec<PendingProposal>) -> Self {
        Self {
            membership,
            epoch,
            dag_tips,
            pending_proposals,
        }
    }
}

#[test]
fn test_snapshot_new() {
    let membership = HashSet::new();
    let epoch = 0;
    let dag_tips = Vec::new();
    let pending_proposals = Vec::new();

    let snapshot = Snapshot::new(membership, epoch, dag_tips, pending_proposals);

    assert_eq!(snapshot.membership.len(), 0);
    assert_eq!(snapshot.epoch, epoch);
    assert_eq!(snapshot.dag_tips.len(), 0);
    assert_eq!(snapshot.pending_proposals.len(), 0);
}