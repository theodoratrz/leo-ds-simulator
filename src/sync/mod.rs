use std::collections::HashMap;

use crate::dag::{Dag, EpochId, Event, Hash, NodeId};

pub struct PeerState {
    last_known_head: Hash,
    sync_complete: bool,
    last_sync_epoch: EpochId,
}

pub struct SyncManager {
    peer_states: HashMap<NodeId, PeerState>,
}

impl SyncManager {
    pub fn new() -> Self {
        SyncManager {
            peer_states: HashMap::new(),
        }
    }

    pub fn get_last_synced_epoch(&self, peer: NodeId) -> EpochId {
        self.peer_states.get(&peer).map(|s| s.last_sync_epoch).unwrap_or(0)
    }

    pub fn sync(&mut self, peer: NodeId, dag: &mut Dag) -> Vec<Event>{
        let peer_state = match self.peer_states.get(&peer) {
            Some(state) => state,
            None => return vec![],
        };
        let events = dag.get_events_since(&peer_state.last_known_head);
        events
    }

    pub fn update_peer_state(&mut self, peer: NodeId, new_head: Hash, epoch: EpochId) {
        let peer_state = self.peer_states.entry(peer).or_insert(PeerState {
            last_known_head: [0u8;32],
            sync_complete: false,
            last_sync_epoch: 0,
        });
        peer_state.last_known_head = new_head;
        peer_state.last_sync_epoch = epoch;
        peer_state.sync_complete = true;
    }

    pub fn get_last_known_head(&self, peer: NodeId) -> Option<Hash> {
        self.peer_states.get(&peer).map(|s| s.last_known_head)
    }
}

#[test]
fn test_sync() {
    let mut sync_manager = SyncManager::new();
    let mut dag = Dag::new();
    let peer = 0;
    let events = sync_manager.sync(peer, &mut dag);
    assert_eq!(events.len(), 0);
}

#[test]
fn test_update_peer_state() {
    let mut sync_manager = SyncManager::new();
    let peer = 0;
    let new_head = [1u8; 32];
    let epoch = 1;
    sync_manager.update_peer_state(peer, new_head, epoch);
    let peer_state = sync_manager.peer_states.get(&peer).unwrap();
    assert_eq!(peer_state.last_known_head, new_head);
    assert_eq!(peer_state.last_sync_epoch, epoch);
    assert!(peer_state.sync_complete);
}