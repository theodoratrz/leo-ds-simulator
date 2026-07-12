use crate::dag::NodeId;
use crate::simulator::contact::ContactWindow;
use crate::schedule::planner::{critical_path_to_quorum, QuorumPlan};

pub mod planner;

pub struct ScheduleEntry {
    peer: NodeId,
    window_start: u64,
    window_duration: u64,
}

impl ScheduleEntry {
    pub fn new(peer: NodeId, window_start: u64, window_duration: u64) -> Self {
        ScheduleEntry { peer, window_start, window_duration }
    }

    pub fn is_long_enough_for_normal_mode(&self, threshold: u64) -> bool {
        self.window_duration >= threshold
    }
}

pub struct Schedule {
    entries: Vec<ScheduleEntry>,
    pub all_contacts: Vec<ContactWindow>,
}

impl Schedule {
    pub fn new() -> Self {
        Schedule { entries: Vec::new(), all_contacts: Vec::new() }
    }

    pub fn add_entry(&mut self, entry: ScheduleEntry) {
        self.entries.push(entry);
    }

    pub fn get_entries(&self) -> &Vec<ScheduleEntry> {
        &self.entries
    }

    pub fn get_next_window(&self, peer: NodeId) -> Option<&ScheduleEntry> {
        self.entries.iter().find(|entry| entry.peer == peer)
    }

    pub fn plan_quorum(
        &self,
        from_node: NodeId,
        current_time_ms: u64,
        quorum_size: usize,
    ) -> Option<QuorumPlan> {
        critical_path_to_quorum(&self.all_contacts, from_node, current_time_ms, quorum_size)
    }
}