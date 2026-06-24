use serde::{Deserialize, Serialize};

use crate::{dag::{NodeId}};

#[derive(Debug, Clone, Deserialize)]
pub struct ContactWindow {
    pub node_a: NodeId,
    pub node_b: NodeId,
    pub start_ms: u64,
    pub duration_ms: u64,
    #[serde(default)]
    pub is_bridge: bool,
}

impl ContactWindow {
    pub fn load_contact_trace(path: &str) -> (Vec<ContactWindow>, usize) {
        let contents = std::fs::read_to_string(path).unwrap();
        let mut deserialised: Vec<ContactWindow> = serde_json::from_str(&contents).unwrap();
        deserialised.sort_by_key(|a| a.start_ms);
        
        // Infer node count from max node ID in trace
        let max_node = deserialised.iter()
            .flat_map(|w| [w.node_a, w.node_b])
            .max()
            .unwrap_or(0);
        let node_count = (max_node + 1) as usize;
        
        (deserialised, node_count)
    }
}

