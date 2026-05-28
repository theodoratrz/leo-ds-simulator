use sha2::Digest;

pub type NodeId = u64;
pub type EpochId = u64;
pub type Hash = [u8; 32];

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum MembershipAction {
    Add,
    Remove,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum EventType {
    MembershipProposal{
        target: NodeId,
        action: MembershipAction,
    },
    Vote{
        proposal_id: Hash,
    },
    Reject{
        proposal_id: Hash,
    },
    Commit{
        proposals: Vec<Hash>,
        new_epoch_id: EpochId,
    },
    PcsKeyUpdateProposal{
        target: NodeId,
    },
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Event {
    pub event_type: EventType,
    pub epoch: EpochId,
    pub author: NodeId,
    pub parents: Vec<Hash>,
}

fn hash_event(event: &Event) -> Hash {
    let bytes = bincode::serialize(event).unwrap();
    let result= sha2::Sha256::digest(&bytes);
    result.into()
}

#[cfg(test)]
mod tests{
    use super::*;   

    #[test]
    fn identical_events_produce_same_hash() {
        let event = Event {
            event_type: EventType:: Vote { 
                proposal_id: [0u8; 32], 
            },
            epoch: 1,
            author: 2,
            parents: vec![],
        };

        let hash1 = hash_event(&event);
        let hash2 = hash_event(&event);
        assert_eq!(hash1, hash2);
    }
}
