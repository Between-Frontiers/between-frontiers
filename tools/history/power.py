#!/usr/bin/env python3
"""Electricity by state in a run's history (`bf-bench --game --history-out`), one line a year.

    power.py HISTORY.json [YEAR ...]

- met: share of the states' demand met, the world weighted by demand;
- >=90%: of the states that asked for power, how many had 90 % of it or more;
- p90/p10: price of the dearest tenth over the cheapest tenth of a country's states, the median
  of the countries with four states or more, those with a national grid apart from the others;
- held: plant levels whose next method waits for power the state does not have;
- grids: countries whose electricity flows across all their states.
"""

import json
import statistics
import sys
from collections import defaultdict

MIN_STATES = 4


def percentile(values, q):
    """Value at share `q` of the sorted list, between neighbours."""
    v = sorted(values)
    at = q * (len(v) - 1)
    i = int(at)
    j = min(i + 1, len(v) - 1)
    return v[i] + (v[j] - v[i]) * (at - i)


def year(h, i):
    """The figures of the year at index `i`."""
    asked = [s for s in h["states"] if s["power_demand"][i] > 0]
    demand = sum(s["power_demand"][i] for s in asked)
    met = sum(s["power_demand"][i] * s["power_met"][i] for s in asked)
    grid = {c["tag"]: c["grid"][i] for c in h["countries"]}
    prices = defaultdict(list)
    for s in asked:
        prices[s["owner"][i]].append(s["power_price"][i])
    spread = {True: [], False: []}
    for tag, p in prices.items():
        low = percentile(p, 0.1)
        if len(p) >= MIN_STATES and low > 0:
            spread[grid[tag]].append(percentile(p, 0.9) / low)
    return {
        "met": met / demand if demand else 0.0,
        "asked": len(asked),
        "served": sum(s["power_met"][i] >= 0.9 for s in asked),
        "apart": statistics.median(spread[False]) if spread[False] else None,
        "joined": statistics.median(spread[True]) if spread[True] else None,
        "held": sum(s["power_held"][i] for s in h["states"]),
        "grids": sum(grid.values()),
    }


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    with open(sys.argv[1], encoding="utf-8") as f:
        h = json.load(f)
    wanted = {int(y) for y in sys.argv[2:]}

    def ratio(x):
        return "    -" if x is None else f"{x:5.2f}"

    print("year    met  >=90%        p90/p10 no grid  grid      held  grids")
    for i, y in enumerate(h["years"]):
        if wanted and y not in wanted:
            continue
        r = year(h, i)
        print(
            f"{y}  {r['met'] * 100:4.1f}%  {r['served']:4}/{r['asked']:<4}"
            f"  {ratio(r['apart']):>15}  {ratio(r['joined'])}  {r['held']:8}  {r['grids']:5}"
        )


if __name__ == "__main__":
    main()
