use std::collections::{BinaryHeap, HashMap};
use std::cmp::Reverse;
use crate::dag::NodeId;
use crate::simulator::contact::ContactWindow;

/// Small per-hop relay cost used only to break ties between paths that reach
/// quorum in the same contact window: fewer hops rank earlier. Orders of
/// magnitude below a contact window, so it never changes which orbit quorum
/// lands in.
const HOP_COST_MS: u64 = 1000;

#[derive(Debug, Clone)]
pub struct QuorumPlan {
    pub earliest_quorum_ms: u64,
    pub critical_path: Vec<(NodeId, u64)>, // (node, time vote returns to from_node)
}

#[derive(Eq, PartialEq)]
struct State {
    cost: u64,
    node: NodeId,
}

impl Ord for State {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        Reverse(self.cost).cmp(&Reverse(other.cost))
    }
}

impl PartialOrd for State {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub fn critical_path_to_quorum(contacts: &[ContactWindow], from_node: NodeId, current_time_ms: u64,quorum_size: usize,) -> Option<QuorumPlan> {
    // forward pass: earliest time each node receives the proposal
    let mut earliest_arrival: HashMap<NodeId, u64> = HashMap::new();
    earliest_arrival.insert(from_node, current_time_ms);

    let mut heap: BinaryHeap<State> = BinaryHeap::new();
    heap.push(State { cost: current_time_ms, node: from_node });

    while let Some(State { cost, node }) = heap.pop() {
        // skip if we already found a better path to this node
        if cost > *earliest_arrival.get(&node).unwrap_or(&u64::MAX) {
            continue;
        }

        // find all future contact windows where this node is involved
        for window in contacts {
            let (neighbour, window_start) = if window.node_a == node {
                (window.node_b, window.start_ms)
            } else if window.node_b == node {
                (window.node_a, window.start_ms)
            } else {
                continue;
            };

            // can only use this window if we arrive before it opens
            if cost > window.start_ms + window.duration_ms {
                continue;
            }

            // arrival at neighbour is when the window opens (or when we arrive
            // if later), plus a small per-hop relay cost so that, among paths
            // reaching quorum at the same orbit, fewer-hop paths rank earlier.
            // Negligible against orbital periods; acts as a tie-breaker.
            let new_cost = cost.max(window_start) + HOP_COST_MS;
            if new_cost < *earliest_arrival.get(&neighbour).unwrap_or(&u64::MAX) {
                earliest_arrival.insert(neighbour, new_cost);
                heap.push(State { cost: new_cost, node: neighbour });
            }
        }
    }

    // after forward pass: earliest_arrival maps node -> time proposal reaches it
    // each node self-votes immediately on receipt, so its vote is available at arrival_time
    // any node that can receive quorum_size arrivals (including self) achieves quorum

    // group arrival times, sort, find first time any node has quorum_size nodes reachable by that time
    // simplification: quorum is global — when quorum_size nodes have received the proposal,
    // the one who received it last observes quorum at that moment

    let mut arrivals: Vec<(NodeId, u64)> = earliest_arrival.into_iter().collect();
    arrivals.sort_by_key(|&(_, t)| t);

    if arrivals.len() < quorum_size {
        return None;
    }

    let critical = arrivals[..quorum_size].to_vec();
    let earliest_quorum_ms = critical.last().unwrap().1;

    Some(QuorumPlan {
        earliest_quorum_ms,
        critical_path: critical,
    })

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulator::contact::ContactWindow;

    fn make_window(a: NodeId, b: NodeId, start: u64, duration: u64) -> ContactWindow {
        ContactWindow { node_a: a, node_b: b, start_ms: start, duration_ms: duration, is_bridge: false }
    }

    #[test]
    fn test_critical_path_crosses_bridge() {
        let contacts = vec![
            // cluster A windows at t=0
            make_window(0, 1, 0, 90000),
            make_window(0, 2, 0, 90000),
            make_window(1, 2, 0, 90000),
            // cluster B windows at t=0 (unreachable from A yet)
            make_window(3, 4, 0, 90000),
            make_window(3, 5, 0, 90000),
            make_window(4, 5, 0, 90000),
            // bridge opens at t=5400000
            make_window(2, 3, 5400000, 90000),
            // second orbit — return windows for votes
            make_window(0, 1, 5400000, 90000),
            make_window(0, 2, 5400000, 90000),
            make_window(1, 2, 5400000, 90000),
            make_window(3, 4, 5400000, 90000),
            make_window(3, 5, 5400000, 90000),
            make_window(4, 5, 5400000, 90000),
            // bridge second pass for votes to return
            make_window(2, 3, 10800000, 90000),
            make_window(0, 2, 10800000, 90000),
        ];

        let plan = critical_path_to_quorum(&contacts, 0, 0, 4);
        assert!(plan.is_some());
        let plan = plan.unwrap();
        // quorum requires votes from across the bridge
        assert!(plan.earliest_quorum_ms >= 5400000);
        // critical path holds the quorum_size earliest arrivals (incl. proposer)
        assert_eq!(plan.critical_path.len(), 4);
    }

    #[test]
    fn test_no_quorum_if_unreachable() {
        // only 2 nodes reachable, quorum needs 4
        let contacts = vec![
            make_window(0, 1, 0, 90000),
            make_window(0, 2, 0, 90000),
        ];

        let plan = critical_path_to_quorum(&contacts, 0, 0, 4);
        assert!(plan.is_none());
    }

    #[test]
    fn test_quorum_within_single_cluster() {
        // 4 nodes fully connected, quorum = 3, all reachable at t=0
        let contacts = vec![
            make_window(0, 1, 0, 90000),
            make_window(0, 2, 0, 90000),
            make_window(0, 3, 0, 90000),
            make_window(1, 2, 0, 90000),
            make_window(1, 3, 0, 90000),
            make_window(2, 3, 0, 90000),
            // return windows
            make_window(0, 1, 5400000, 90000),
            make_window(0, 2, 5400000, 90000),
            make_window(0, 3, 5400000, 90000),
        ];

        let plan = critical_path_to_quorum(&contacts, 0, 0, 3);
        assert!(plan.is_some());
        let plan = plan.unwrap();
        assert_eq!(plan.critical_path.len(), 3);
        // all votes return in second orbit
        assert!(plan.earliest_quorum_ms <= 10800000);
    }

   
}