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
    // Application-layer message payload. Carries no consensus meaning: it does not vote, advance epochs, or change membership, but it occupies the
    // global stream and must be reconciled on catch-up, exactly like real secure-messaging traffic. 
    //Used by E1's background-traffic variant to make the reconciliation backlog grow with disconnection duration.
    AppMessage{
        author_seq: u64,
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
        // sorted so event parent sets (and thus event hashes) are deterministic
        // regardless of HashSet iteration order
        let mut hashes: Vec<Hash> = self.current_tips.iter().copied().collect();
        hashes.sort_unstable();
        hashes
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

    pub fn topo_sort(&self) -> Vec<Hash> {
        let mut stack: Vec<Hash> = Vec::new();
        let mut visited: HashSet<Hash> = HashSet::new();
        let mut result: Vec<Hash> = Vec::new();
        let mut sorted_tips: Vec<Hash> = self.current_tips.iter().cloned().collect();
        sorted_tips.sort();

        for tip in sorted_tips.iter().rev(){
            stack.push(*tip);
        }

        while let Some(node) = stack.pop(){
            if visited.contains(&node){
                result.push(node);
                continue;
            }

            visited.insert(node);
            stack.push(node);

            if let Some(event) = self.events.get(&node) {
                let mut sorted_parents: Vec<Hash> = event.parents.iter().cloned().collect();
                sorted_parents.sort();
                for parent in sorted_parents.iter().rev(){ 
                    if !visited.contains(parent){
                        stack.push(*parent);
                    }
                }
            }
        }

        return result;
    }

    // Events the peer (whose known frontier is `last_known_head`) cannot already have: everything that is NOT an ancestor of that head, 
    // returned in topological order.
    // Computing the ancestor set: it may over-send events the peer has  since obtained via another path (harmless; receipt is idempotent), but it
    // never under-sends.
    pub fn get_events_since(&self, last_known_head: &Hash) -> Vec<Event> {
        if !self.events.contains_key(last_known_head) {
            // head unknown to us: send everything, deterministically ordered
            return self.get_all_events();
        }
        // Ancestor set of the head (inclusive) = what the peer provably has.
        let mut ancestors: HashSet<Hash> = HashSet::new();
        let mut stack = vec![*last_known_head];
        while let Some(h) = stack.pop() {
            if !ancestors.insert(h) {
                continue;
            }
            if let Some(ev) = self.events.get(&h) {
                for p in &ev.parents {
                    stack.push(*p);
                }
            }
        }
        self.topo_sort()
            .iter()
            .filter(|h| !ancestors.contains(*h))
            .filter_map(|h| self.events.get(h).cloned())
            .collect()
    }

    pub fn get_all_events(&self) -> Vec<Event> {
        self.topo_sort()
            .iter()
            .filter_map(|h| self.events.get(h))
            .cloned()
            .collect()
    }

    pub fn prune_below(&mut self, tips: &[Hash]){
        let sorted_dag =  self.topo_sort();

        // what's the earliest position in the sorted DAG where a snapshot tip appears?
        let slice = tips.iter()
            .filter_map(|t| sorted_dag.iter().position(|h| h == t))
            .min().unwrap_or(0);

        let keep: HashSet<Hash> = sorted_dag[slice..].iter().cloned().collect();
        self.events.retain(|hash, _| keep.contains(hash));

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

    #[test]
    fn insert_updates_tips_correctly(){
        let mut dag = Dag::new();
        let genesis_event = Event {
            event_type: EventType:: Vote {
                proposal_id: [0u8; 32],
            },
            epoch: 1,   
            author: 2,
            parents: vec![],
        };

        let hash1 = dag.insert_event(genesis_event.clone());
        assert_eq!(dag.get_tips().len(), 1);
        assert_eq!(dag.get_tips()[0].hash(), hash1);
    }

    #[test]
    fn topo_sort_works_correctly(){
        let mut dag = Dag::new();
        let genesis_event = Event {
            event_type: EventType:: Vote {
                proposal_id: [0u8; 32],
            },
            epoch: 1,
            author: 2,
            parents: vec![],
        };

        let event1 = Event {
            event_type: EventType:: Vote {
                proposal_id: [0u8; 32],
            },
            epoch: 1,
            author: 3,
            parents: vec![genesis_event.hash()],
        };

        let event2 = Event {
            event_type: EventType:: Vote {
                proposal_id: [0u8; 32],
            },
            epoch: 1,   
            author: 4,
            parents: vec![genesis_event.hash()],
        };

        let hash1 = dag.insert_event(genesis_event.clone());
        let hash2 = dag.insert_event(event1);
        let hash3 = dag.insert_event(event2);
        let sorted = dag.topo_sort();
        if hash2 < hash3 {
            assert_eq!(sorted, vec![hash1, hash2, hash3]);
        } else {
            assert_eq!(sorted, vec![hash1, hash3, hash2]);
        }

        assert_eq!(sorted.len(), 3);
    }

    #[test]
    fn get_events_since_works_correctly(){
        let mut dag = Dag::new();
        let genesis_event = Event {
            event_type: EventType:: Vote {
                proposal_id: [0u8; 32],
            },
            epoch: 1,
            author: 2,
            parents: vec![],
        };

        let event1 = Event {
            event_type: EventType:: Vote {
                proposal_id: [0u8; 32],
            },
            epoch: 1,
            author: 3,
            parents: vec![genesis_event.hash()],
        };

        let event2 = Event {
            event_type: EventType:: Vote {
                proposal_id: [0u8; 32],
            },
            epoch: 1,
            author: 4,
            parents: vec![event1.hash()],
        };

        let hash1 = dag.insert_event(genesis_event.clone());
        let hash2 = dag.insert_event(event1);
        let hash3 = dag.insert_event(event2);
        let events_since = dag.get_events_since(&hash2);
        assert_eq!(events_since.len(), 1);
        assert_eq!(events_since[0].author, 4);
    }
}