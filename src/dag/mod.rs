use std::collections::{HashMap, HashSet};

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

pub fn hash_event(event: &Event) -> Hash {
    let bytes = bincode::serialize(event).unwrap();
    let result= sha2::Sha256::digest(&bytes);
    result.into()
}

impl Event {
    pub fn hash(&self) -> Hash {
        hash_event(self)
    }
}

pub struct Dag {
    events: HashMap<Hash, Event>,
    current_tips: HashSet<Hash>,
}

impl Dag {
    pub fn new() -> Self {
        Self {
            events: HashMap::new(),
            current_tips: HashSet::new(),
        }
    }

    pub fn get_event(&self, hash: &Hash) -> Option<&Event> {
        self.events.get(hash)
    }

    pub fn get_tips(&self) -> Vec<&Event> {
        self.current_tips.iter().filter_map(|hash| self.events.get(hash)).collect()
    }

    pub fn get_tip_hashes(&self) -> Vec<Hash> {
        self.current_tips.iter().copied().collect()
    }

    pub fn insert_event(&mut self, event: Event) -> Hash {
        let hashed_event = event.hash();
        for parent in &event.parents {
            self.current_tips.remove(parent);
        }
        self.events.insert(hashed_event, event);
        self.current_tips.insert(hashed_event);
        
        hashed_event
    }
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

    #[test]
    fn different_events_produce_different_hash() {
        let event1 = Event {
            event_type: EventType:: Vote { 
                proposal_id: [0u8; 32], 
            },
            epoch: 1,
            author: 2,
            parents: vec![],
        };

        let event2 = Event {
            event_type: EventType:: Vote { 
                proposal_id: [0u8; 32], 
            },
            epoch: 1,
            author: 5,
            parents: vec![],
        };

        let hash1 = hash_event(&event1);
        let hash2 = hash_event(&event2);
        assert_ne!(hash1, hash2);
    }
}
