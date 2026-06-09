use catchup_simulator::simulator::ablation::{SimConfig, SimMode};
use catchup_simulator::simulator::contact::{ContactWindow};
use catchup_simulator::node::{Node};
use catchup_simulator::simulator::metrics::ExperimentMetrics;

fn main() {
    // Expected: sim <experiment> <trace_path> <output_path> <node_count> [drop_probability] [seed] [mode]
    let args: Vec<String> = std::env::args().collect();

    let node_count = args[4].parse().unwrap();

    // Build the experiment config based on the experiment
    let mut config = match args[1].as_str() {
        "e1" => {
            // parse them inside because they only exist here 
            let drop_probability: f64 = args[5].parse().unwrap();
            let seed: u64 = args[6].parse().unwrap();
            SimConfig::e1(node_count, drop_probability,seed)
        }
        "e2" => SimConfig::e2(node_count),
        "e3" => SimConfig::e3(node_count),
        _ => panic!("unkown experiment!"),
    };
    let mode_arg = match args[1].as_str() {
        "e1" => args.get(7),
        _ => args.get(5),
    };

    if let Some(mode) = mode_arg {
        config.mode = match mode.as_str() {
            "ablation" => SimMode::Ablation,
            "centralised" => SimMode::Centralised,
            "naive" => SimMode::NaiveExchange,
            _ => SimMode::Normal,
        };
    }

    // Load contact trace
    let windows = ContactWindow::load_contact_trace(&args[2]);

    // Build nodes
    let mut nodes = std::collections::HashMap::new();
    for i in 0..node_count {
        nodes.insert(i as u64, Node::new(i as u64, node_count));
    }

    // Create simulator and run
    let mut simulator = catchup_simulator::simulator::harness::Simulator::new(nodes, windows, config);
    simulator.run();

    // Write results
    ExperimentMetrics::write_results(&simulator.metrics, &args[3]);
}
