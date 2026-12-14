"""Measure shape similarity after native rendering, scaling and circular clipping.

These are deterministic binary-shape proxies, not perceptual or human-recognition
measurements. Nearest-neighbor distances ignore colour and antialiasing.
"""

import argparse
import json
import statistics
import subprocess
from collections import Counter
from pathlib import Path

SIZES = (16, 24, 32, 48, 64, 128)
PROFILES = ("avatar", "dense")


def grid_samples(binary, profile, count):
    for seed in range(count):
        result = subprocess.check_output(
            [str(binary), str(seed), "--namespace", "visual-review-v1",
             "--profile", profile, "--info-json"],
            text=True,
        )
        metadata = json.loads(result)
        if metadata["schema_version"] != 1:
            raise ValueError("unexpected metadata schema")
        yield metadata["grid"]


def mapping(grid, edge, scaled, circular):
    source_edge = 420 if scaled else edge
    margin = min(source_edge // 14, (source_edge - grid) // 2)
    pitch = (source_edge - 2 * margin) // grid
    origin = (source_edge - grid * pitch) // 2
    positions = []
    visible = 0
    for y in range(edge):
        for x in range(edge):
            if circular and (2 * x + 1 - edge) ** 2 + (2 * y + 1 - edge) ** 2 > edge ** 2:
                continue
            visible += 1
            sx = (2 * x + 1) * source_edge // (2 * edge)
            sy = (2 * y + 1) * source_edge // (2 * edge)
            if origin <= sx < origin + grid * pitch and origin <= sy < origin + grid * pitch:
                positions.append(((sy - origin) // pitch, (sx - origin) // pitch, visible - 1))
    return positions, visible


def shape(rows, positions):
    # Build bytes first: repeatedly growing a large Python integer is costly.
    packed = bytearray((max((index for _, _, index in positions), default=0) + 8) // 8)
    for y, x, index in positions:
        if rows[y][x] == "#":
            packed[index // 8] |= 1 << (index % 8)
    return int.from_bytes(packed, "little")


def assess(grids, edge, scaled, circular):
    positions, visible = mapping(len(grids[0]), edge, scaled, circular)
    shapes = [shape(rows, positions) for rows in grids]
    counts = Counter(shapes)
    nearest = [visible] * len(shapes)
    for i, first in enumerate(shapes):
        for j in range(i):
            distance = (first ^ shapes[j]).bit_count()
            nearest[i] = min(nearest[i], distance)
            nearest[j] = min(nearest[j], distance)
    ordered = sorted(nearest)
    return {
        "edge": edge,
        "mode": "scaled-from-420-nearest" if scaled else "native",
        "clip": "circle" if circular else "square",
        "visible_pixels": visible,
        "duplicate_shape_pairs": sum(n * (n - 1) // 2 for n in counts.values()),
        "empty_shapes": counts[0],
        "minimum_nearest_distance": round(ordered[0] / visible, 6),
        "p05_nearest_distance": round(ordered[(len(ordered) - 1) // 20] / visible, 6),
        "median_nearest_distance": round(statistics.median(ordered) / visible, 6),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--samples", type=int, default=256)
    args = parser.parse_args()
    if not 2 <= args.samples <= 4096:
        parser.error("--samples must be in 2..4096")
    binary = args.binary.resolve(strict=True)
    for profile in PROFILES:
        grids = list(grid_samples(binary, profile, args.samples))
        grid = len(grids[0])
        for edge in SIZES:
            for scaled in (False, True):
                if not scaled and edge < grid:
                    continue
                for circular in (False, True):
                    result = assess(grids, edge, scaled, circular)
                    print(json.dumps({"profile": profile, "samples": args.samples, **result}), flush=True)


if __name__ == "__main__":
    main()
