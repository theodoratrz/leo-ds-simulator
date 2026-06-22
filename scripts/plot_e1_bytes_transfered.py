import json
import matplotlib.pyplot as plt
import re
import glob

def load_results(path):
    with open(path) as f:
        return json.load(f)

def extract_bandwidth(path):
    data = load_results(path)
    total_bytes = sum(w["bytes_transferred"] for w in data["windows"])
    return total_bytes

def plot_bandwidth(on_files, off_files, cent_files, output_path):
    on_data = [(int(re.search(r'_(\d+)_', f).group(1)), extract_bandwidth(f)) for f in on_files]
    off_data = [(int(re.search(r'_(\d+)_', f).group(1)), extract_bandwidth(f)) for f in off_files]
    cent_data = [(int(re.search(r'_(\d+)_', f).group(1)), extract_bandwidth(f)) for f in cent_files]
    
    on_data.sort()
    off_data.sort()
    cent_data.sort()
    
    plt.figure(figsize=(10, 6))
    if on_data:
        plt.plot([x[0] for x in on_data], [x[1] for x in on_data], marker='o', label='Protocol (pre-computation ON)', linewidth=2)
    if off_data:
        plt.plot([x[0] for x in off_data], [x[1] for x in off_data], marker='s', label='Protocol (no pre-computation)', linewidth=2)
    if cent_data:
        plt.plot([x[0] for x in cent_data], [x[1] for x in cent_data], marker='^', label='Centralised DS', linewidth=2)
    
    plt.xlabel('ISL range threshold (km)', fontsize=12)
    plt.ylabel('Total bytes transferred', fontsize=12)
    plt.title('E1 - Bandwidth: Protocol vs Centralised', fontsize=14)
    plt.legend(fontsize=11)
    plt.grid(True, alpha=0.3)
    plt.tight_layout()
    plt.savefig(output_path, dpi=150)
    plt.close()
    print(f"Saved plot to {output_path}")

if __name__ == "__main__":
    on_files = sorted(glob.glob("data/results/e1_1*_on.json"))
    off_files = sorted(glob.glob("data/results/e1_1*_off.json"))
    cent_files = sorted(glob.glob("data/results/e1_1*_centralised.json"))
    
    plot_bandwidth(on_files, off_files, cent_files, "figures/e1_bytes_transfered.png")