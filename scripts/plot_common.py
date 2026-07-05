"""Shared plotting helpers. `plot_series` draws a set of labelled lines and, where
several coincide (one hidden under another), staggers their style so the lower
ones peek through as dashed overlays and adds an arrow naming the coincident set.
"""
import numpy as np

_DASHES = ["-", (0, (6, 2)), (0, (2, 2)), (0, (1, 3))]


def _coincident_groups(ys, rtol=0.02, atol=1e-6):
    n = len(ys)
    used = [False] * n
    groups = []
    for i in range(n):
        if used[i]:
            continue
        g = [i]
        used[i] = True
        for j in range(i + 1, n):
            if not used[j] and np.allclose(ys[i], ys[j], rtol=rtol, atol=atol):
                g.append(j)
                used[j] = True
        groups.append(g)
    return groups


def plot_series(ax, x, series, annotate=True, ann_x=0.5, ann_y0=0.42):
    """series: list of dicts {label, y, color, marker?, short?}. Coincident lines
    are drawn thickest-solid underneath to thinnest-dashed on top, so every member
    is visible, and a single arrow annotation names the coincident set (using the
    optional short label to stay inside the panel)."""
    import textwrap
    x = np.asarray(x, dtype=float)
    ys = [np.asarray(s["y"], dtype=float) for s in series]
    groups = _coincident_groups(ys)
    annotations = []
    for g in groups:
        for rank, idx in enumerate(g):
            s = series[idx]
            solo = len(g) == 1
            ls = "-" if solo else _DASHES[rank % len(_DASHES)]
            lw = 2.0 if solo else 2.0 + 1.6 * (len(g) - 1 - rank)
            ax.plot(x, ys[idx], ls=ls, lw=lw, marker=s.get("marker", "o"),
                    color=s["color"], label=s["label"], zorder=2 + rank)
        if len(g) > 1 and annotate:
            names = " = ".join(series[i].get("short", series[i]["label"]) for i in g)
            k = len(x) // 2
            annotations.append((x[k], ys[g[0]][k], names))
    for rank, (px, py, names) in enumerate(annotations):
        wrapped = "\n".join(textwrap.wrap("coincident: " + names, width=20))
        ax.annotate(wrapped, xy=(px, py),
                    xytext=(ann_x, ann_y0 - 0.16 * rank), textcoords=ax.transAxes,
                    fontsize=7, color="dimgray", ha="center", va="center",
                    arrowprops=dict(arrowstyle="->", color="dimgray", lw=0.8),
                    bbox=dict(boxstyle="round,pad=0.25", fc="white", ec="0.8", alpha=0.85),
                    zorder=10)
