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
        "concurrent" => SimConfig::concurrent(node_count),
        "e4" => match mode_arg {
            "aware" => SimConfig::e4_aware(node_count),
            "naive" => SimConfig::e4_naive(node_count),
            _ => panic!("e4 mode must be 'naive' or 'aware', got: {}", mode_arg),
        },
        _ => panic!("unknown experiment: {}", experiment),
    };

    // e4 fixes its own mode/selection above; other experiments take mode_arg here
    if experiment != "e4" {
        config.mode = match mode_arg {
            "short" => SimMode::Short,
            "normal" => SimMode::Normal,
            "off" => SimMode::Off,
            "centralised" => SimMode::Centralised,
            _ => panic!("unknown mode: {}", mode_arg),
        };
    }

    // optional arg 7: propagation latency (ms) per hop, overrides the experiment default
    if let Some(lat) = args.get(7).and_then(|s| s.parse::<u64>().ok()) {
        config.propagation_latency_ms = lat;
    }

    let mut nodes = std::collections::HashMap::new();
    for i in 0..node_count {
        let mut node = Node::new(i as u64, node_count);
        for f in &config.founders { node.membership.insert(*f); }
        nodes.insert(i as u64, node);
    }

    let mut simulator = catchup_simulator::simulator::harness::Simulator::new(nodes, windows, config);
    simulator.run();

    ExperimentMetrics::write_results(&simulator.metrics, output_path);
}