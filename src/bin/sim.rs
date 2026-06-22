use catchup_simulator::simulator::ablation::{SimConfig, SimMode};
use catchup_simulator::simulator::contact::{ContactWindow};
use catchup_simulator::node::{Node};
use catchup_simulator::simulator::metrics::ExperimentMetrics;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let trace_path = args.get(1).expect("Usage: sim <trace_path> [experiment] [output_path] [drop_prob] [seed] [mode]");
    let experiment = args.get(2).map(|s| s.as_str()).unwrap_or("e1");
    let output_path = args.get(3).map(|s| s.as_str()).unwrap_or("metrics.json");
    let param = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0.5);
    let seed = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(42u64);
    let mode_arg = args.get(6).map(|s| s.as_str()).unwrap_or("normal");

    let (windows, node_count) = ContactWindow::load_contact_trace(trace_path);

    let windows: Vec<ContactWindow> = windows
        .into_iter()
        .filter(|w| w.duration_ms <= 10_000_000)
        .collect();

    // Build config based on experiment type
    let mut config = match experiment {
        "e1" => SimConfig::e1(node_count, param as f64, seed),
        "e1_no_precomp" => SimConfig::e1_no_precomp(node_count, param as f64, seed),
        "e2" => SimConfig::e2(node_count, param as u64),
        "e3" => SimConfig::e3(node_count),
        _ => panic!("unknown experiment: {}", experiment),
    };

    // Parse mode if provided
    config.mode = match mode_arg {
        "ablation" => SimMode::Ablation,
        "centralised" => SimMode::Centralised,
        "naive" => SimMode::NaiveExchange,
        _ => SimMode::Normal,
    };

    // Build nodes
    let mut nodes = std::collections::HashMap::new();
    for i in 0..node_count {
        nodes.insert(i as u64, Node::new(i as u64, node_count));
    }

    // Create simulator and run
    let mut simulator = catchup_simulator::simulator::harness::Simulator::new(nodes, windows, config);
    // Bootstrap for E1
    // if experiment == "e1" {
    //     simulator.bootstrap_e1();
    // }

    simulator.run();

    // Write results
    ExperimentMetrics::write_results(&simulator.metrics, output_path);
}