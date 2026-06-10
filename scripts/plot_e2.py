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
    avg_utilisations = []
    for path in result_files:
        data = load_results(path)
        node_count = data["config"]["node_count"] if data["config"] else 0.0
        utilisations = [w["window_utilisation"] for w in data["windows"]]
        avg_utilisation = sum(utilisations) / len(utilisations) if utilisations else 0.0            
        node_counts.append(node_count)
        avg_utilisations.append(avg_utilisation)
    return node_counts, avg_utilisations

def plot_e2(normal_files, ablation_files, output_path):
    normal_counts, normal_utils = extract_metrics(normal_files)
    ablation_counts, ablation_utils = extract_metrics(ablation_files)
    
    plt.figure(figsize=(8, 5))
    plt.plot(normal_counts, normal_utils, marker='o', label='Normal (Orbit)')
    plt.plot(ablation_counts, ablation_utils, marker='s', label='Ablation (no pre-computation)')
    plt.xlabel('Node count')
    plt.ylabel('Average window utilisation')
    plt.title('E2 - Window Utilisation')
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
    plot_e2(normal_files, ablation_files, output_path)