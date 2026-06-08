use crate::dag::NodeId;

pub struct ScheduleEntry {
    peer: NodeId,
    window_start: u64,
    window_duration: u64,
}

impl ScheduleEntry {
    pub fn new(peer: NodeId, window_start: u64, window_duration: u64) -> Self {
        ScheduleEntry {
            peer,
            window_start,
            window_duration,
        }
    }

    pub fn is_long_enough_for_normal_mode(&self, threshold: u64) -> bool {
        self.window_duration >= threshold
    }
}

pub struct Schedule {
    entries: Vec<ScheduleEntry>,
}

impl Schedule {
    pub fn new() -> Self {
        Schedule { entries: Vec::new() }
    }

    pub fn add_entry(&mut self, entry: ScheduleEntry) {
        self.entries.push(entry);
    }

    pub fn get_entries(&self) -> &Vec<ScheduleEntry> {
        &self.entries
    }

    // Assumes entries are ordered by window_start
    pub fn get_next_window(&self, peer: NodeId) -> Option<&ScheduleEntry> {
        self.entries.iter().find(|entry| entry.peer == peer)
    }
}

#[test]
fn get_next_window_returns_correct_entry() {
    let mut schedule = Schedule::new();
    schedule.add_entry(ScheduleEntry::new(1, 100, 50));
    schedule.add_entry(ScheduleEntry::new(2, 150, 30));
    schedule.add_entry(ScheduleEntry::new(1, 200, 20));

    let entry = schedule.get_next_window(1).unwrap();
    assert_eq!(entry.peer, 1);
    assert_eq!(entry.window_start, 100);
    assert_eq!(entry.window_duration, 50);
}

#[test]
fn get_next_window_returns_none_for_nonexistent_peer() {
    let mut schedule = Schedule::new();
    schedule.add_entry(ScheduleEntry::new(1, 100, 50));
    schedule.add_entry(ScheduleEntry::new(2, 150, 30));

    let entry = schedule.get_next_window(3);
    assert!(entry.is_none());
}