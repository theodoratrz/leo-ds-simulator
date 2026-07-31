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

    // Centralised baseline (E5): the highest node id is the authoritative hub; 
    // every other node is a client group member. Founders = all clients;
    // client 0 raises a single external Add, exactly as the decentralised E5 goal does, so both arms answer the same question.
    if experiment == "hub" {
        use catchup_simulator::simulator::hub::HubSimulator;
        let hub_id = (node_count - 1) as u64;
        let clients: Vec<u64> = (0..hub_id).collect();
        let mut config = SimConfig::e1(node_count, 0.0, seed);
        config.mode = SimMode::Centralised;
        config.founders = clients;
        let target = node_count as u64; // fresh external member, distinct from the hub
        let mut sim = HubSimulator::new(node_count, hub_id, windows, config);

        // Background traffic at the same rate and generator count as the
        // decentralised arm, so both architectures carry an identical offered
        // load (param slot carries the rate; 0 disables).
        let rate = param as usize;
        if rate > 0 {
            sim.with_traffic(rate, vec![0, hub_id.saturating_sub(1)]);
        }
        sim.seed_add(0, target);
        let metrics = sim.run();
        ExperimentMetrics::write_results(&metrics, output_path);
        return;
    }

    let mut config = match experiment {
        "e1" => SimConfig::e1(node_count, param, seed),
        "e2" => SimConfig::e2(node_count, param as u64, 30000), // 30s threshold default
        "e3" => SimConfig::e3(node_count),
        "e5" => {
            let mut c = SimConfig::e5(node_count);
            c.traffic_rate = param as usize;
            c
        }
        "e1t" => SimConfig::e1_traffic(node_count, param as usize),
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
            "fullresync" => SimMode::FullResync,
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