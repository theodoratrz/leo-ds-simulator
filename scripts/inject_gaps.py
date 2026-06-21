import json
import argparse
from pathlib import Path

def inject_gap(trace, gap_start_ms, gap_duration_ms):
    """Remove all windows that overlap the gap interval."""
    gap_end_ms = gap_start_ms + gap_duration_ms
    filtered = [w for w in trace 
                if not (w["start_ms"] < gap_end_ms and 
                        w["start_ms"] + w["duration_ms"] > gap_start_ms)]
    return filtered

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--trace", type=Path, required=True, help="input trace")
    ap.add_argument("--gap-start-ms", type=int, required=True, help="gap start time (ms)")
    ap.add_argument("--gap-duration-ms", type=int, required=True, help="gap duration (ms)")
    ap.add_argument("--out", type=Path, required=True, help="output trace")
    args = ap.parse_args()
    
    trace = json.loads(args.trace.read_text())
    gapped = inject_gap(trace, args.gap_start_ms, args.gap_duration_ms)
    
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(gapped, indent=2))
    print(f"injected gap {args.gap_start_ms}-{args.gap_start_ms + args.gap_duration_ms}ms: "
          f"{len(trace)} → {len(gapped)} windows")

if __name__ == "__main__":
    main()