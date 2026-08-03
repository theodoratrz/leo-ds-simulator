//centralised baseline: the architecture our protocol is measured against
//Clients sync nly with the hub, never peer-to-peer.

use std::collections::{HashMap, HashSet};

use crate::dag::{Event, EventType, Hash, MembershipAction, NodeId};

// Nominal LEO orbital period. Background traffic accrues on this cadence in
// both architectures, so the offered load is identical and only the routing differs.
const LEO_PERIOD_MS: u64 = 5_400_000;
use crate::simulator::ablation::SimConfig;
use crate::simulator::contact::ContactWindow;
use crate::simulator::metrics::{
    ContractCheck, EpochCorrectnessCheck, ExperimentMetrics, ProposalMetric, ProposalStatus,
    WindowMetrics,
};

#[derive(Clone)]
struct Pending {
    proposal: Event,
    target: NodeId,
    action: MembershipAction,
    hash: Hash,
    created_at_ms: u64,
}

// A client's cached view of authoritative state
struct HubClient {
    epoch: u64,
    membership: HashSet<NodeId>,
    last_seq: usize,             // index into the hub log already downloaded
    applied: usize,              // number of commits applied (invariant: == epoch)
    pending: Vec<Pending>,       // locally-raised ops not yet accepted by the hub
    proposed: HashSet<NodeId>,   // targets already raised, to avoid re-proposing
    pending_msgs: Vec<Event>,
}

impl HubClient {
    fn new(founders: &HashSet<NodeId>) -> Self {
        HubClient {
            epoch: 0,
            membership: founders.clone(),
            last_seq: 0,
            applied: 0,
            pending: Vec::new(),
            proposed: HashSet::new(),
            pending_msgs: Vec::new(),
        }
    }
}

struct Hub {
    id: NodeId,
    epoch: u64,
    membership: HashSet<NodeId>,
    log: Vec<Event>,
    applied_hashes: HashSet<Hash>,
    applied_at_ms: HashMap<Hash, u64>,
}

impl Hub {
    fn new(id: NodeId, founders: &HashSet<NodeId>) -> Self {
        Hub {
            id,
            epoch: 0,
            membership: founders.clone(),
            log: Vec::new(),
            applied_hashes: HashSet::new(),
            applied_at_ms: HashMap::new(),
        }
    }

    // Sequence an uploaded proposal with no quorum: append proposal + commit
    // to the log, advance the authoritative epoch, update membership. 
    fn accept(&mut self, p: &Pending, now: u64) {
        if self.applied_hashes.contains(&p.hash) {
            return;
        }
        let commit = Event {
            event_type: EventType::Commit {
                proposals: vec![p.hash],
                new_epoch_id: self.epoch + 1,
            },
            epoch: self.epoch,
            author: self.id,
            parents: Vec::new(),
        };
        self.log.push(p.proposal.clone());
        self.log.push(commit);
        self.epoch += 1;
        match p.action {
            MembershipAction::Add => {
                self.membership.insert(p.target);
            }
            MembershipAction::Remove => {
                self.membership.remove(&p.target);
            }
        }
        self.applied_hashes.insert(p.hash);
        self.applied_at_ms.insert(p.hash, now);
    }
}

pub struct HubSimulator {
    hub: Hub,
    clients: HashMap<NodeId, HubClient>,
    windows: Vec<ContactWindow>,
    config: SimConfig,
    committed_at: HashMap<Hash, HashMap<NodeId, u64>>,
    proposals: HashMap<Hash, Pending>,
    window_metrics: Vec<WindowMetrics>,
    traffic_rate: usize,
    generators: Vec<NodeId>,
    msg_seq: u64,
    next_traffic_ms: u64,
}

impl HubSimulator {
    pub fn new(node_count: usize, hub_id: NodeId, windows: Vec<ContactWindow>, config: SimConfig) -> Self {
        let founders: HashSet<NodeId> = config.founders.iter().copied().collect();
        let mut clients = HashMap::new();
        for i in 0..node_count as NodeId {
            if i != hub_id {
                clients.insert(i, HubClient::new(&founders));
            }
        }
        HubSimulator {
            hub: Hub::new(hub_id, &founders),
            clients,
            windows,
            config,
            committed_at: HashMap::new(),
            proposals: HashMap::new(),
            window_metrics: Vec::new(),
            traffic_rate: 0,
            generators: Vec::new(),
            msg_seq: 0,
            next_traffic_ms: 0,
        }
    }

    // Seed the experiment's single membership add on `proposer` at t=0, exactly
    // as the decentralised E1/E5 goal does, so both arms answer the same
    // question: how long until every client learns of the add.
    pub fn seed_add(&mut self, proposer: NodeId, target: NodeId) {
        let proposal = Event {
            event_type: EventType::MembershipProposal { target, action: MembershipAction::Add },
            epoch: 0,
            author: proposer,
            parents: Vec::new(),
        };
        let hash = proposal.hash();
        let p = Pending { proposal, target, action: MembershipAction::Add, hash, created_at_ms: 0 };
        self.proposals.insert(hash, p.clone());
        self.committed_at.insert(hash, HashMap::new());
        if let Some(c) = self.clients.get_mut(&proposer) {
            c.pending.push(p);
            c.proposed.insert(target);
        }
    }


    // Enable background application traffic 
    pub fn with_traffic(&mut self, rate: usize, generators: Vec<NodeId>) {
        self.traffic_rate = rate;
        self.generators = generators;
    }

    // Generate traffic for every orbital-period boundary up to `now`.
    fn generate_traffic_up_to(&mut self, now: u64, period_ms: u64) {
        if self.traffic_rate == 0 {
            return;
        }
        while self.next_traffic_ms <= now {
            let at = self.next_traffic_ms;
            for g in self.generators.clone() {
                if let Some(c) = self.clients.get_mut(&g) {
                    for _ in 0..self.traffic_rate {
                        c.pending_msgs.push(Event {
                            event_type: EventType::AppMessage { author_seq: self.msg_seq },
                            epoch: c.epoch,
                            author: g,
                            parents: Vec::new(),
                        });
                        self.msg_seq += 1;
                    }
                }
            }
            let _ = at;
            self.next_traffic_ms += period_ms;
        }
    }

    fn is_hub_window(&self, w: &ContactWindow) -> Option<NodeId> {
        if w.node_a == self.hub.id {
            Some(w.node_b)
        } else if w.node_b == self.hub.id {
            Some(w.node_a)
        } else {
            None
        }
    }

    pub fn run(&mut self) -> ExperimentMetrics {
        let mut windows = self.windows.clone();
        windows.sort_by_key(|w| w.start_ms);

        for (i, w) in windows.iter().enumerate() {
            // A centralised architecture only ever uses client<->hub contacts.
            let client_id = match self.is_hub_window(w) {
                Some(c) => c,
                None => continue,
            };
            let now = w.start_ms;
            self.generate_traffic_up_to(now, LEO_PERIOD_MS);

            let uploads: Vec<Pending> = self
                .clients
                .get(&client_id)
                .map(|c| c.pending.clone())
                .unwrap_or_default();
            let mut up_bytes = 0u64;
            let mut up_events = 0usize;
            for p in &uploads {
                if !self.hub.applied_hashes.contains(&p.hash) {
                    up_bytes += bincode::serialized_size(&p.proposal).unwrap_or(0);
                    up_events += 1;
                }
                self.hub.accept(p, now);
            }
            if let Some(c) = self.clients.get_mut(&client_id) {
                c.pending.clear();
            }
 
            let msgs: Vec<Event> = self
                .clients
                .get_mut(&client_id)
                .map(|c| std::mem::take(&mut c.pending_msgs))
                .unwrap_or_default();
            for m in msgs {
                up_bytes += bincode::serialized_size(&m).unwrap_or(0);
                up_events += 1;
                self.hub.log.push(m);
            }

            let start = self.clients[&client_id].last_seq;
            let delta: Vec<Event> = self.hub.log[start..].to_vec();
            let down_bytes: u64 = delta
                .iter()
                .map(|e| bincode::serialized_size(e).unwrap_or(0))
                .sum();
            let down_events = delta.len();

            {
                let c = self.clients.get_mut(&client_id).unwrap();
                for e in &delta {
                    if let EventType::Commit { proposals, .. } = &e.event_type {
                        for _ in proposals {
                            c.epoch += 1;
                            c.applied += 1;
                        }
                    }
                }
                c.last_seq = self.hub.log.len();
            }

            self.recompute_membership(client_id);
            // Record commit time for every proposal that appeared in this slice.
            for e in &delta {
                if let EventType::Commit { proposals, .. } = &e.event_type {
                    for ph in proposals {
                        self.committed_at
                            .entry(*ph)
                            .or_default()
                            .entry(client_id)
                            .or_insert(now);
                    }
                }
            }

            self.window_metrics.push(WindowMetrics {
                window_id: i,
                node_a: w.node_a,
                node_b: w.node_b,
                events_transferred: up_events + down_events,
                bytes_transferred: (up_bytes + down_bytes) as usize,
                sync_complete: true,
                window_utilisation: 1.0,
                is_bridge: w.is_bridge,
                start_ms: w.start_ms,
            });
        }

        self.finalise()
    }

    fn recompute_membership(&mut self, client_id: NodeId) {
        let founders: HashSet<NodeId> = self.config.founders.iter().copied().collect();
        let last_seq = self.clients[&client_id].last_seq;
        let mut m = founders;
        for e in &self.hub.log[..last_seq] {
            if let EventType::MembershipProposal { target, action } = &e.event_type {
                match action {
                    MembershipAction::Add => {
                        m.insert(*target);
                    }
                    MembershipAction::Remove => {
                        m.remove(target);
                    }
                }
            }
        }
        if let Some(c) = self.clients.get_mut(&client_id) {
            c.membership = m;
        }
    }

    fn finalise(&mut self) -> ExperimentMetrics {
        let n_clients = self.clients.len();
        let founders: HashSet<NodeId> = self.config.founders.iter().copied().collect();

        let mut proposal_timeline = Vec::new();
        let mut catch_up_latency_ms = Vec::new();
        let mut convergence_time_ms = Vec::new();
        for (hash, p) in &self.proposals {
            let committed = self.committed_at.get(hash).cloned().unwrap_or_default();
            let status = if self.hub.applied_hashes.contains(hash) {
                ProposalStatus::Committed
            } else {
                ProposalStatus::Pending
            };
            let times: Vec<u64> = committed.values().copied().collect();
            if times.len() >= 2 {
                catch_up_latency_ms.push(times.iter().max().unwrap() - times.iter().min().unwrap());
            }
            if committed.len() == n_clients {
                let hi = *committed.values().max().unwrap();
                convergence_time_ms.push(hi.saturating_sub(p.created_at_ms));
            }
            proposal_timeline.push(ProposalMetric {
                proposal_hash: *hash,
                proposer: p.proposal.author,
                target: p.target,
                created_at_ms: p.created_at_ms,
                status,
                node_committed_at_ms: committed,
                accumulated_latency_ms: HashMap::new(),
                predicted_quorum_ms: None,
                actual_quorum_ms: self.hub.applied_at_ms.get(hash).copied(),
            });
        }

        let actual_epochs: HashMap<NodeId, u64> =
            self.clients.iter().map(|(id, c)| (*id, c.epoch)).collect();
        let epoch_values: HashSet<u64> = actual_epochs.values().copied().collect();
        let all_same = epoch_values.len() == 1;

        let mut membership_by_epoch: HashMap<u64, Vec<&HashSet<NodeId>>> = HashMap::new();
        for c in self.clients.values() {
            membership_by_epoch.entry(c.epoch).or_default().push(&c.membership);
        }
        let safety_holds = membership_by_epoch
            .values()
            .all(|ms| ms.windows(2).all(|w| w[0] == w[1]));

        let expected = self.hub.applied_hashes.len() as u64;
        let actual = epoch_values.iter().next().copied().unwrap_or(0);
        let epoch_correctness = vec![EpochCorrectnessCheck {
            all_same_epoch: all_same,
            safety_holds,
            expected_epoch: expected,
            actual_epochs,
            epoch_matches_expected: all_same && actual == expected,
        }];

        // DS-contract, same shape as the decentralised arm.
        let integrity = self.clients.values().all(|c| c.epoch as usize == c.applied);
        let membership_sound = self.clients.values().all(|c| {
            let mut expected = founders.clone();
            for e in &self.hub.log[..c.last_seq] {
                if let EventType::MembershipProposal { target, action } = &e.event_type {
                    match action {
                        MembershipAction::Add => { expected.insert(*target); }
                        MembershipAction::Remove => { expected.remove(target); }
                    }
                }
            }
            c.membership == expected
        });
        let termination = !self.proposals.is_empty()
            && self.proposals.keys().all(|h| {
                self.committed_at.get(h).map(|m| m.len()).unwrap_or(0) == n_clients
            });
        let contract = Some(ContractCheck { agreement: safety_holds, integrity, membership_sound, termination });

        ExperimentMetrics {
            config: self.config.clone(),
            windows: std::mem::take(&mut self.window_metrics),
            catch_up_latency_ms,
            convergence_time_ms,
            epoch_correctness,
            proposal_timeline,
            contract,
        }
    }
}
