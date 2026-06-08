use serde::{Deserialize, Serialize};

use crate::{dag::{NodeId}};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactWindow {
    pub node_a: NodeId,
    pub node_b: NodeId,
    pub start_ms: u64,
    pub duration_ms: u64,
    
}

impl ContactWindow {
    pub fn load_contact_trace(path: &str) -> Vec<ContactWindow> {
        let contents = std::fs::read_to_string(path).unwrap();
        let mut deserialised: Vec<ContactWindow> = serde_json::from_str(&contents).unwrap();
        deserialised.sort_by_key(|a| a.start_ms);
        deserialised
    }
}

