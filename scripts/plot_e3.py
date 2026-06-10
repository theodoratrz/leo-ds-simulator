import json
import matplotlib.pyplot as plt
import numpy as np
import sys
import os

def load_results(path):
    with open(path) as f:
        return json.load(f)

def extract_metrics(result_files):
    node_counts = []
    total_events = []
    for path in result_files:
        data = load_results(path)
        node_count = data["config"]["node_count"]
        events = sum(w["events_transferred"] for w in data["windows"])
        node_counts.append(node_count)
        total_events.append(events)
    return node_counts, total_events

def plot_e3(normal_files, ablation_files, output_path):
    normal_counts, normal_utils = extract_metrics(normal_files)
    ablation_counts, ablation_utils = extract_metrics(ablation_files)
    
    plt.figure(figsize=(8, 5))
    plt.plot(normal_counts, normal_utils, marker='o', label='Normal (Orbit)')
    plt.plot(ablation_counts, ablation_utils, marker='s', label='Ablation (no pre-computation)')
    plt.xlabel('Node count')
    plt.ylabel('Total events transferred')
    plt.title('E3 - Scaling')
    plt.legend()
    plt.tight_layout()
    plt.savefig(output_path)
    plt.close()

if __name__ == "__main__":
    args = sys.argv[1:]
    output_path = args[0]
    separator = args.index("--")
    normal_files = args[1:separator]
    ablation_files = args[separator+1:]
    plot_e3(normal_files, ablation_files, output_path)