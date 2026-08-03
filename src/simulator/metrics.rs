use std::collections::HashMap;

use serde::Serialize;

use crate::{dag::{NodeId, Hash}, simulator::ablation::{SimConfig}};

#[derive(Debug, Clone, Serialize)]
pub struct WindowMetrics {
    pub window_id: usize,
    pub node_a: NodeId,
    pub node_b: NodeId,
    pub events_transferred: usize,
    pub bytes_transferred: usize,
    pub sync_complete: bool,
    pub window_utilisation: f64,
    pub is_bridge: bool,
    pub start_ms: u64, 
}

#[derive(Debug, Serialize)]
pub struct ExperimentMetrics {
    pub config: SimConfig,
    pub windows: Vec<WindowMetrics>,
    pub catch_up_latency_ms: Vec<u64>,
    pub convergence_time_ms: Vec<u64>,
    pub epoch_correctness: Vec<EpochCorrectnessCheck>,
    pub proposal_timeline: Vec<ProposalMetric>,
    pub contract: Option<ContractCheck>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContractCheck {
    // Epoch Agreement: no two nodes at the same epoch disagree on membership.
    pub agreement: bool,
    // Every node's epoch equals the number of commits it has applied 
    pub integrity: bool,
    // Every node's membership is exactly the founders plus the proposals it has committed
    pub membership_sound: bool,
    // Every raised proposal committed on every node (full liveness). 
    pub termination: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EpochCorrectnessCheck {
    // convergence: every node has reached the same epoch
    pub all_same_epoch: bool,
    pub safety_holds: bool,
    pub expected_epoch: u64,
    pub actual_epochs: HashMap<NodeId, u64>,  // node_id -> epoch
    pub epoch_matches_expected: bool,
}

impl ExperimentMetrics{
    pub fn write_results(metrics: &ExperimentMetrics, path: &str){
        let contents = serde_json::to_string_pretty(metrics).unwrap();
        std::fs::write(path, contents).unwrap();
        
        
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum ProposalStatus {
    Pending,
    Rejected { at_ms: u64 },
    Committed,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProposalMetric {
    pub proposal_hash: Hash,
    pub proposer: NodeId,
    pub target: NodeId,
    pub created_at_ms: u64,
    pub status: ProposalStatus,
    pub node_committed_at_ms: HashMap<NodeId, u64>,
    // Accumulated propagation latency (ms) each node carried to reach the new epoch for this proposal. 
    pub accumulated_latency_ms: HashMap<NodeId, u64>,
    pub predicted_quorum_ms: Option<u64>,
    pub actual_quorum_ms: Option<u64>,
}

pub fn agreement_holds<'a, I>(nodes: I) -> bool
where
    I: IntoIterator<Item = (u64, &'a std::collections::HashSet<NodeId>)>,
{
    let mut seen_at_epoch: HashMap<u64, &std::collections::HashSet<NodeId>> = HashMap::new();
    for (epoch, membership) in nodes {
        match seen_at_epoch.get(&epoch) {
            Some(first) => {
                if *first != membership {
                    return false;
                }
            }
            None => {
                seen_at_epoch.insert(epoch, membership);
            }
        }
    }
    true
}

#[cfg(test)]
mod agreement_tests {
    use super::*;
    use std::collections::HashSet;

    fn set(ids: &[NodeId]) -> HashSet<NodeId> {
        ids.iter().copied().collect()
    }

    #[test]
    fn agreement_holds_when_same_epoch_agrees() {
        let a = set(&[0, 1, 2]);
        let b = set(&[0, 1, 2]);
        assert!(agreement_holds(vec![(3, &a), (3, &b)]));
    }

    #[test]
    fn agreement_rejects_a_fork_at_the_same_epoch() {
        // the violation the property exists to forbid
        let a = set(&[0, 1, 2]);
        let b = set(&[0, 1, 3]);
        assert!(!agreement_holds(vec![(3, &a), (3, &b)]));
    }

    #[test]
    fn agreement_permits_lag_across_epochs() {
        let behind = set(&[0, 1]);
        let ahead = set(&[0, 1, 2]);
        assert!(agreement_holds(vec![(2, &behind), (3, &ahead)]));
    }

    #[test]
    fn agreement_rejects_fork_hidden_among_agreeing_epochs() {
        // guards against a checker that only compares adjacent entries
        let a = set(&[0, 1]);
        let b = set(&[0, 1]);
        let c = set(&[0, 9]);
        assert!(!agreement_holds(vec![(1, &a), (1, &b), (1, &c)]));
    }
}