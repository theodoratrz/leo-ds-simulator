import json
import matplotlib.pyplot as plt
import numpy as np
import sys
import os

def load_results(path):
    with open(path) as f:
        return json.load(f)

def extract_metrics(result_files):
    drop_probs = []
    total_events = []
    for path in result_files:
        data = load_results(path)
        drop_prob = data["config"]["partition"]["drop_probability"] if data["config"]["partition"] else 0.0
        events = sum(w["events_transferred"] for w in data["windows"])
        drop_probs.append(drop_prob)
        total_events.append(events)
    return drop_probs, total_events

def plot_e1(normal_files, ablation_files, output_path):
    normal_probs, normal_events = extract_metrics(normal_files)
    ablation_probs, ablation_events = extract_metrics(ablation_files)
    
    plt.figure(figsize=(8, 5))
    plt.plot(normal_probs, normal_events, marker='o', label='Normal (Orbit)')
    plt.plot(ablation_probs, ablation_events, marker='s', label='Ablation (no pre-computation)')
    plt.xlabel('Partition probability (p)')
    plt.ylabel('Total events transferred')
    plt.title('E1 - Partition Resilience')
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
    plot_e1(normal_files, ablation_files, output_path)