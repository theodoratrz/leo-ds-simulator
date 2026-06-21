"""
Select 6 Starlink satellites for the Orbit contact-trace evaluation.

We want a node set that exhibits a partition: two groups that stay internally
connected but only reach each other through links that open and close on the
orbital schedule. When those inter-group links are down the network is split;
when they open it rejoins. That is the scenario the E1 experiment studies.

Approach (selection is on actual contact behaviour, not orbital proxies):
  1. filter to Starlink's 53 deg shell (its most populous, so the largest
     candidate pool, and a single shell keeps the geometry homogeneous)
  2. pre-filter to pairs whose RAAN and phase are close enough to possibly
     come within range, so we only propagate plausible pairs
  3. propagate those pairs with SGP4 and measure, per pair, the fraction of
     time they are in contact
  4. classify each link as steady (in contact almost always) or intermittent
     (in contact some of the time)
  5. pick two internally-connected groups joined by an intermittent link

The ISL range threshold is supplied with --range-km. A realistic laser-ISL
range (~1500 km) is needed: left to the raw distance distribution the value
comes out far too large, because most candidate pairs are far apart.

Run from the repo root:
    python scripts/select_sats.py --range-km 1500

Writes data/nodes.json (node_id -> satellite), deterministic from the TLE.
"""

import argparse
import json
import math
import itertools
from pathlib import Path

import numpy as np
from skyfield.api import load

TLE_PATH = Path("data/starlink-100626.tle")
NODES_OUT = Path("data/nodes.json")

# 53 deg operational shell: mean motion fixes altitude, inclination fixes the
# shell. Both are needed -- altitude alone does not identify a shell.
#MM_LO, MM_HI = 15.05, 15.15
#INC_LO, INC_HI = 53.0, 53.3
MM_LO, MM_HI = 15.8, 16.2
INC_LO, INC_HI = 53.0, 53.3

# Selection is done over a 6 h window; long enough to see contacts recur.
HOURS = 24.0
STEP_S = 30.0
EARTH_RADIUS_KM = 6371.0
EARTH_MARGIN_KM = 100.0

# Only propagate pairs this close in plane and phase; others can't reach ISL
# range, so testing them would waste propagation.
RAAN_PREFILTER_DEG = 8.0
PHASE_PREFILTER_DEG = 30.0

# A link in contact >= 95% of the time is "steady"; one in contact between 5%
# and 95% is "intermittent". Below 5% we treat as effectively never in contact.
STEADY_FRAC = 0.95
INTERMITTENT_LO = 0.05
INTERMITTENT_HI = 0.95


def collect_survivors(sats):
    """Read orbital elements and keep satellites in the 53 deg shell."""
    out = []
    for sat in sats:
        n = sat.model.no_kozai * 1440 / (2 * math.pi)   # rev/day
        raan = math.degrees(sat.model.nodeo)
        incl = math.degrees(sat.model.inclo)
        M = math.degrees(sat.model.mo)
        if MM_LO <= n <= MM_HI and INC_LO <= incl <= INC_HI:
            out.append({"sat": sat, "name": sat.name, "catalog": sat.model.satnum,
                        "raan": raan, "incl": incl, "mm": n, "M": M})
    return out


def ang_gap(a, b):
    """Smallest angular separation between two angles in degrees."""
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


def prefilter_pairs(surv):
    pairs = []
    for i, j in itertools.combinations(range(len(surv)), 2):
        if ang_gap(surv[i]["raan"], surv[j]["raan"]) <= RAAN_PREFILTER_DEG and \
           ang_gap(surv[i]["M"], surv[j]["M"]) <= PHASE_PREFILTER_DEG:
            pairs.append((i, j))
    return pairs


def segment_clears_earth(a, b, min_r):
    """True if the segment a-b stays outside a sphere of radius min_r."""
    ab = b - a
    denom = ab.dot(ab)
    if denom == 0.0:
        return np.linalg.norm(a) > min_r
    t = max(0.0, min(1.0, -a.dot(ab) / denom))
    return np.linalg.norm(a + t * ab) > min_r


def pair_min_distance(pa, pb):
    return float(np.linalg.norm(pb - pa, axis=1).min())


def contact_fraction(pa, pb, max_range_km, min_r):
    """Fraction of timesteps the pair is in range and not occluded by Earth."""
    d = np.linalg.norm(pb - pa, axis=1)
    inrange = d <= max_range_km
    if not inrange.any():
        return 0.0
    los = np.array([segment_clears_earth(pa[k], pb[k], min_r)
                    for k in range(len(d))])
    return float((inrange & los).mean())


def stars_around(adj):
    """
    Groups of three: a centre node plus two of its steady neighbours. The two
    neighbours need not be linked to each other, so this is a star, not
    necessarily a triangle.
    """
    found = set()
    for centre, nbrs in adj.items():
        for a, b in itertools.combinations(sorted(nbrs), 2):
            found.add(tuple(sorted((centre, a, b))))
    return list(found)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--range-km", type=float, required=True,
                    help="ISL range threshold in km (e.g. 1500)")
    ap.add_argument("--tle", type=Path, default=TLE_PATH)
    ap.add_argument("--out", type=Path, default=NODES_OUT)
    args = ap.parse_args()

    ts = load.timescale()
    sats = load.tle_file(str(args.tle))
    surv = collect_survivors(sats)
    print(f"{len(surv)} survivors in 53 deg shell")

    pairs = prefilter_pairs(surv)
    print(f"{len(pairs)} candidate pairs after pre-filter")
    if not pairs:
        raise SystemExit("no candidate pairs; widen the pre-filter bounds")

    # Propagate only the satellites that appear in some candidate pair.
    involved = sorted({i for p in pairs for i in p})
    n_steps = int(round(HOURS * 3600 / STEP_S)) + 1
    t0 = min(surv[i]["sat"].epoch for i in involved)
    secs = np.arange(n_steps) * STEP_S
    times = ts.tt_jd(t0.tt + secs / 86400.0)
    pos = {i: surv[i]["sat"].at(times).position.km.T for i in involved}
    print(f"propagated {len(involved)} satellites over {HOURS} h")

    thr = args.range_km
    min_r = EARTH_RADIUS_KM + EARTH_MARGIN_KM
    min_d = {(i, j): pair_min_distance(pos[i], pos[j]) for i, j in pairs}

    steady, intermittent = {}, {}
    for i, j in pairs:
        if min_d[(i, j)] > thr:
            continue   # closest approach already beyond range
        f = contact_fraction(pos[i], pos[j], thr, min_r)
        if f >= STEADY_FRAC:
            steady.setdefault(i, set()).add(j)
            steady.setdefault(j, set()).add(i)
        elif INTERMITTENT_LO <= f <= INTERMITTENT_HI:
            intermittent.setdefault(i, set()).add(j)
            intermittent.setdefault(j, set()).add(i)

    n_steady = sum(len(v) for v in steady.values()) // 2
    n_int = sum(len(v) for v in intermittent.values()) // 2
    print(f"{n_steady} steady links, {n_int} intermittent links at {thr:.0f} km")
    if not steady:
        raise SystemExit("no steady links; try a larger --range-km")

    groups = stars_around(steady)
    print(f"{len(groups)} internally-connected groups of three")
    if not groups:
        raise SystemExit("no connected groups; try a larger --range-km")

    # Two disjoint groups joined by at least one intermittent link.
    chosen = None
    for ga, gb in itertools.combinations(groups, 2):
        if set(ga) & set(gb):
            continue
        if any(u in intermittent and v in intermittent[u] for u in ga for v in gb):
            chosen = (ga, gb)
            break
    if chosen is None:
        raise SystemExit("no two groups joined by an intermittent link; "
                         "try a different --range-km")

    ga, gb = chosen
    order = list(ga) + list(gb)
    node_list = []
    for nid, idx in enumerate(order):
        s = surv[idx]
        node_list.append({"node_id": nid, "name": s["name"], "catalog": s["catalog"],
                          "raan": round(s["raan"], 4), "incl": round(s["incl"], 4),
                          "mm": round(s["mm"], 6),
                          "group": "A" if nid < 3 else "B"})

    print("\nselected 6 nodes:")
    for nd in node_list:
        print(f"  node {nd['node_id']} [{nd['group']}]: {nd['name']:16s} "
              f"cat={nd['catalog']:<6d} RAAN={nd['raan']:7.2f}")

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(node_list, indent=2))
    print(f"\nwrote {len(node_list)} nodes to {args.out}")
    print(f"use the same range with the trace generator: "
          f"--max-range-km {thr:.0f}")


if __name__ == "__main__":
    main()