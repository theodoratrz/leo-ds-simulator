use catchup_simulator::simulator::ablation::{SimConfig, SimMode};
use catchup_simulator::simulator::contact::ContactWindow;
use catchup_simulator::node::Node;
use catchup_simulator::simulator::metrics::ExperimentMetrics;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let trace_path = args.get(1).expect("Usage: sim <trace_path> [experiment] [output_path] [param] [seed] [mode]");
    let experiment = args.get(2).map(|s| s.as_str()).unwrap_or("e1");
    let output_path = args.get(3).map(|s| s.as_str()).unwrap_or("metrics.json");
    let param = args.get(4).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    let seed = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(42u64);
    let mode_arg = args.get(6).map(|s| s.as_str()).unwrap_or("short");

    let (windows, node_count) = ContactWindow::load_contact_trace(trace_path);

    let mut config = match experiment {
        "e1" => SimConfig::e1(node_count, param, seed),
        "e2" => SimConfig::e2(node_count, param as u64, 30000), // 30s threshold default
        "e3" => SimConfig::e3(node_count),
        _ => panic!("unknown experiment: {}", experiment),
    };

    config.mode = match mode_arg {
        "short" => SimMode::Short,
        "normal" => SimMode::Normal,
        "off" => SimMode::Off,
        "centralised" => SimMode::Centralised,
        _ => panic!("unknown mode: {}", mode_arg),
    };

    let mut nodes = std::collections::HashMap::new();
    for i in 0..node_count {
        nodes.insert(i as u64, Node::new(i as u64, node_count));
    }

    let mut simulator = catchup_simulator::simulator::harness::Simulator::new(nodes, windows, config);
    simulator.run();

    ExperimentMetrics::write_results(&simulator.metrics, output_path);
}