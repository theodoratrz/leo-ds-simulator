use crate::dag::{Event, MembershipAction, NodeId};

pub struct GlobalStream{
    stream: Vec<Event>
}

pub struct LocalStream{
    stream: Vec<LocalEntry>
}

pub struct LocalEntry {
    pub window_start_ms: u64,
    pub event: LocalEvent,
}

pub enum LocalEvent {
    ProposalDeferred {
        target: NodeId,
        action: MembershipAction,
        deferred_until_ms: u64,
        reason: DeferralReason,
    },
    ModeSelected {
        peer: NodeId,
        window_start_ms: u64,
        mode: DeliveryMode,
        predicted_quorum_ms: Option<u64>,
    },
    QuorumPathComputed {
        earliest_quorum_ms: u64,
        critical_path: Vec<(NodeId, u64)>,
    },
}

pub enum DeferralReason {
    AwaitingBetterConnectivity { expected_reachable: usize },
    WindowTooShort,
}

pub enum DeliveryMode {
    Short,
    Normal,
}

impl GlobalStream {
    pub fn new() -> Self {
        GlobalStream { stream: Vec::new() }
    }

    pub fn push(&mut self, event: Event) {
        self.stream.push(event);
    }

    pub fn get_events(&self) -> &Vec<Event> {
        &self.stream
    }
}

impl LocalStream {
    pub fn new() -> Self {
        LocalStream { stream: Vec::new() }
    }

    pub fn push(&mut self, event: LocalEvent, window_start_ms: u64) {
        self.stream.push(LocalEntry { window_start_ms, event });
    }

    pub fn get_events(&self) -> &Vec<LocalEntry> {
        &self.stream
    }
}