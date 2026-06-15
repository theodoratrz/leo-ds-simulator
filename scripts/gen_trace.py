"""
Generate a contact trace for the selected satellites.

Reads the node list (data/nodes.json), loads exactly those satellites from the
TLE, propagates them with SGP4 over the simulation window, tests the contact
predicate at each timestep, and collapses each pair's contact series into
windows.

Output format (read by the Rust simulator):
    [ { "node_a": 0, "node_b": 1, "start_ms": 1000, "duration_ms": 500 }, ... ]
  - node_a < node_b           each undirected pair appears once
  - start_ms                  window opens, ms from sim start (= 0)
  - duration_ms               window length

A pair is in contact at a timestep when both hold:
  1. their separation is within the ISL range threshold
  2. the line between them is not blocked by Earth (clears R_earth + margin)

The range threshold must match the one used in select_sats.py, otherwise the
trace will not reflect the links the node set was chosen for.

Run from the repo root, e.g.:
    python scripts/gen_trace.py --max-range-km 1500 --hours 24
"""

import argparse
import json
from pathlib import Path

import numpy as np
from skyfield.api import load

TLE_PATH = Path("data/starlink-100626.tle")
NODES_PATH = Path("data/nodes.json")
TRACE_OUT = Path("data/traces/contact_trace.json")

DEFAULT_HOURS = 24.0
DEFAULT_STEP_S = 10.0
EARTH_RADIUS_KM = 6371.0
DEFAULT_MARGIN_KM = 100.0


def load_selected_satellites(tle_path, nodes_path):
    """Load the satellites listed in nodes.json, ordered by node_id."""
    nodes = json.loads(nodes_path.read_text())
    by_catalog = {s.model.satnum: s for s in load.tle_file(str(tle_path))}
    sats = []
    for node in sorted(nodes, key=lambda n: n["node_id"]):
        cat = node["catalog"]
        if cat not in by_catalog:
            raise SystemExit(f"catalog {cat} (node {node['node_id']}) not in TLE")
        sats.append(by_catalog[cat])
    return sats


def propagate_positions(sats, ts, hours, step_s):
    """
    Positions of all satellites at every timestep, shape (n_sats, n_steps, 3),
    in km. All sampled at the same instants, so pairwise geometry is direct
    vector arithmetic. The window is anchored at the earliest TLE epoch.
    """
    n_steps = int(round(hours * 3600 / step_s)) + 1
    t0 = min(sat.epoch for sat in sats)
    seconds = np.arange(n_steps) * step_s
    times = ts.tt_jd(t0.tt + seconds / 86400.0)
    positions = np.empty((len(sats), n_steps, 3))
    for i, sat in enumerate(sats):
        positions[i] = sat.at(times).position.km.T
    return times, positions


def segment_clears_earth(a, b, min_radius_km):
    """
    True if the segment a-b stays outside a sphere of radius min_radius_km at
    the origin. The closest point on the segment to the origin is at parameter
    t, clamped to [0, 1]; the link is occluded if that point is inside Earth.
    """
    ab = b - a
    denom = ab.dot(ab)
    if denom == 0.0:
        return np.linalg.norm(a) > min_radius_km
    t = max(0.0, min(1.0, -a.dot(ab) / denom))
    return np.linalg.norm(a + t * ab) > min_radius_km


def compute_contacts(positions, max_range_km, min_radius_km):
    """Boolean in-contact series for each unordered pair (i < j)."""
    n_sats, n_steps, _ = positions.shape
    contacts = {}
    for i in range(n_sats):
        for j in range(i + 1, n_sats):
            series = np.zeros(n_steps, dtype=bool)
            for k in range(n_steps):
                a, b = positions[i, k], positions[j, k]
                if np.linalg.norm(b - a) <= max_range_km:
                    series[k] = segment_clears_earth(a, b, min_radius_km)
            contacts[(i, j)] = series
    return contacts


def extract_windows(series, step_s):
    """
    Turn a boolean contact series into (start_ms, duration_ms) windows. A
    window spans a run of True samples; using sample indices for the edges
    means the timing error is at most one step.
    """
    windows = []
    n = len(series)
    k = 0
    while k < n:
        if series[k]:
            start = k
            while k < n and series[k]:
                k += 1
            start_ms = int(round(start * step_s * 1000))
            duration_ms = int(round((k - start) * step_s * 1000))
            windows.append((start_ms, duration_ms))
        else:
            k += 1
    return windows


def main():
    ap = argparse.ArgumentParser(description="Generate a contact trace.")
    ap.add_argument("--max-range-km", type=float, required=True,
                    help="ISL range threshold; must match select_sats.py")
    ap.add_argument("--hours", type=float, default=DEFAULT_HOURS)
    ap.add_argument("--step", type=float, default=DEFAULT_STEP_S, help="timestep (s)")
    ap.add_argument("--margin-km", type=float, default=DEFAULT_MARGIN_KM)
    ap.add_argument("--tle", type=Path, default=TLE_PATH)
    ap.add_argument("--nodes", type=Path, default=NODES_PATH)
    ap.add_argument("--out", type=Path, default=TRACE_OUT)
    args = ap.parse_args()

    ts = load.timescale()
    sats = load_selected_satellites(args.tle, args.nodes)
    print(f"loaded {len(sats)} selected satellites")

    times, positions = propagate_positions(sats, ts, args.hours, args.step)
    print(f"propagated {positions.shape[1]} steps over {args.hours} h "
          f"at {args.step}s")

    min_radius = EARTH_RADIUS_KM + args.margin_km
    contacts = compute_contacts(positions, args.max_range_km, min_radius)

    trace = []
    total_windows = 0
    for (i, j), series in sorted(contacts.items()):
        wins = extract_windows(series, args.step)
        total_windows += len(wins)
        for start_ms, duration_ms in wins:
            trace.append({"node_a": i, "node_b": j,
                          "start_ms": start_ms, "duration_ms": duration_ms})

    trace.sort(key=lambda w: (w["start_ms"], w["node_a"], w["node_b"]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(trace, indent=2))

    n_pairs = len(sats) * (len(sats) - 1) // 2
    print(f"\n{total_windows} contact windows across {n_pairs} pairs")
    print(f"mean {total_windows / n_pairs:.1f} windows/pair over {args.hours} h")
    for (i, j), series in sorted(contacts.items()):
        nwin = len(extract_windows(series, args.step))
        print(f"  {i}-{j}: {nwin:2d} windows, in contact {series.mean()*100:4.1f}%")
    print(f"\nwrote trace to {args.out}")


if __name__ == "__main__":
    main()