use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SimConfig {
    pub mode: SimMode,
    pub node_count: usize,
    pub partition: Option<PartitionSpec>,

}

#[derive(Debug, Clone, Serialize)]
pub struct PartitionSpec {
    pub drop_probability: f64, 
    pub seed: u64,
}

#[derive(Debug, Clone, Serialize)]
pub enum SimMode {
    Normal,
    Ablation,
    Centralised,
    NaiveExchange,
}

impl SimConfig {
    pub fn e1(node_count: usize, drop_probability: f64, seed: u64) -> Self {
        SimConfig {
            mode: SimMode::Normal,
            node_count,
            partition: Some(PartitionSpec { 
                drop_probability,
                seed,
            })
        }
    } 

    pub fn e2(node_count: usize) -> Self {
            SimConfig {
                mode: SimMode::Normal,
                node_count,
                partition: None,
            }
    }

    pub fn e3(node_count: usize) -> Self {
        SimConfig {
            mode: SimMode::Normal,
            node_count,
            partition: None,
    }
}
}