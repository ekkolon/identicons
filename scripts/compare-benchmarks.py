"""Compare timing reports collected on the same dedicated host.

Timing thresholds are opt-in. The caller must control frequency scaling,
background load, tool configuration and physical host identity.
"""

import argparse
import json
import math
import re
from pathlib import Path

TIMING = re.compile(r"^\s*(.+?)\s+([0-9.]+) ns\s+\[([0-9.]+), ([0-9.]+)\]$")
HARDWARE_FIELDS = ("Architecture", "Vendor ID", "Model name", "CPU family", "Model", "Stepping")


def hardware(cpu):
    fields = dict(
        (key.strip(), value.strip())
        for line in cpu.splitlines() if ":" in line
        for key, value in [line.split(":", 1)]
    )
    return {key: fields.get(key) for key in HARDWARE_FIELDS}


def comparable(before, after):
    if not before.get("machine_id") or before.get("machine_id") != after.get("machine_id"):
        raise ValueError("reports require matching, explicit --machine-id labels")
    for key in ("schema_version", "rustc", "cargo", "system", "logical_cpus",
                "affinity", "build_environment"):
        if key not in before or key not in after or before[key] != after[key]:
            raise ValueError(f"incompatible benchmark environment: {key}")
    if hardware(before["cpu"]) != hardware(after["cpu"]):
        raise ValueError("incompatible CPU metadata")


def timings(text):
    result = {}
    section = "initial"
    profile = None
    edge = None
    for line in text.splitlines():
        if line.startswith("Seed "):
            section, profile, edge = line, None, None
        elif line.startswith("Profile "):
            section, profile, edge = "rendering", line, None
        elif line.startswith("Edge "):
            edge = line
        elif line in ("Standalone operations", "Mixed PNG batch", "Compression tradeoff"):
            section, profile, edge = line, None, None
        else:
            match = TIMING.fullmatch(line)
            if not match:
                continue
            name, median, low, high = match.groups()
            key = " / ".join(part for part in (section, profile, edge, name) if part)
            numbers = tuple(map(float, (median, low, high)))
            if key in result or not all(math.isfinite(n) and n > 0 for n in numbers):
                raise ValueError(f"invalid or duplicate timing: {key}")
            if not numbers[1] <= numbers[0] <= numbers[2]:
                raise ValueError(f"invalid sample range: {key}")
            result[key] = numbers
    if not result:
        raise ValueError("no benchmark timings found")
    return result


def compare(before, after):
    missing = sorted(before.keys() - after.keys())
    if missing:
        raise ValueError("missing baseline operations: " + ", ".join(missing))
    return [
        (key, baseline[0], after[key][0], 100 * (after[key][0] / baseline[0] - 1))
        for key, baseline in sorted(before.items())
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--max-regression-percent", type=float)
    args = parser.parse_args()
    threshold = args.max_regression_percent
    if threshold is not None and (not math.isfinite(threshold) or threshold < 0):
        parser.error("regression threshold must be finite and nonnegative")
    try:
        hosts = [json.loads((p / "host.json").read_text()) for p in (args.baseline, args.candidate)]
        comparable(*hosts)
        before, after = [timings((p / "operations.txt").read_text()) for p in (args.baseline, args.candidate)]
        rows = compare(before, after)
    except (ValueError, KeyError, OSError) as exc:
        parser.exit(2, f"benchmark comparison: {exc}\n")
    print(f"Baseline: {hosts[0]['commit']}\nCandidate: {hosts[1]['commit']}")
    for key, old, new, change in rows:
        print(f"{change:+8.2f}%  {old:12.1f} -> {new:12.1f} ns  {key}")
    for key in sorted(after.keys() - before.keys()):
        print(f"new operation: {key}")
    if threshold is not None and any(row[3] > threshold for row in rows):
        parser.exit(1, "one or more timing medians exceed the regression threshold\n")


if __name__ == "__main__":
    main()
