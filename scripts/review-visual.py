"""Measure shape similarity after native rendering, scaling and circular clipping.

These are deterministic binary-shape proxies, not perceptual or human-recognition
measurements. Distances use binary masks and ignore colour. Box filtering is thresholded.
"""

import argparse
import json
import re
import statistics
import subprocess
from collections import Counter
from pathlib import Path
from runpy import run_path

SIZES = (16, 24, 32, 48, 64, 128)
PROFILES = ("avatar", "dense", "blocks", "classic")


def validate_metrics():
    """Check the measurement code against shapes with known areas and topology."""
    if components(["#.", ".#"]) != 2 or components(["##", ".#"]) != 1:
        raise ValueError("Component counting must use four-connected neighbours")
    for grid in (15, 27, 25, 5):
        for edge in (16, 24, 32):
            weights = box_filter(grid, edge, False)
            area = sum(w for pixel in weights for _, _, w in pixel)
            if area != (grid * (360 // grid) * edge) ** 2:
                raise ValueError("Box filter lost foreground area")
            if any(sum(w for _, _, w in pixel) > 420 ** 2 for pixel in weights):
                raise ValueError("Overlapping box-filter contributions")
    if threshold(["#"], [[(0, 0, 88200)], [(0, 0, 88199)]]) != 1:
        raise ValueError("Box filter must include exactly half-covered pixels")
    if distances([0, 1, 1], 1, 1, False, 1, "test")["duplicate_shape_pairs"] != 1:
        raise ValueError("Incorrect duplicate pair count")


def differential(binary):
    """Check all mappings, including the second dense block and binary inputs."""
    here = Path(__file__).parent
    model = run_path(str(here / "generate-vectors.py"))
    palette = run_path(str(here / "generate-palette.py"))["generate"]
    namespace = "visual-review-v1"
    for profile_id, profile in enumerate(PROFILES, 1):
        for axis, symmetry in enumerate(("horizontal", "vertical", "none"), 1):
            for dark, theme in enumerate(("light", "dark")):
                colors = palette(24 if dark else 240)
                for size in (0, 1, 71, 72, 73, 255, 1024):
                    seed = bytes(i % 256 for i in range(size))
                    args = [str(binary), "--stdin-bytes", str(size), "--namespace", namespace,
                            "--profile", profile, "--symmetry", symmetry, "--theme", theme,
                            "--size", "32", "--info-json"]
                    actual = json.loads(subprocess.check_output(args, input=seed))
                    expected = model["visual"](profile_id, axis, dark, 32, 2, colors,
                                               namespace=namespace.encode(), seed=seed)
                    rows = [row.replace("1", "#").replace("0", ".") for row in expected["rows"]]
                    if (actual["digest"] != model["identity"](namespace.encode(), seed).hex()
                            or actual["grid"] != rows
                            or actual["foreground"] != "#" + expected["foreground_rgb8"]
                            or actual["background"] != "#" + expected["background_rgb8"]):
                        raise ValueError(f"V1 mismatch: {profile}/{symmetry}/{theme}/{size}")


def thumbnail_axis(grid, edge):
    # Map each pixel center to the source grid independently of the Rust
    # renderer, which rounds the grid boundaries and walks foreground runs.
    border = min((edge + 16) // 32, (edge - grid) // 2)
    span = edge - 2 * border
    return [None] * border + [
        (2 * pos + 1) * grid // (2 * span) for pos in range(span)
    ] + [None] * border


def check_thumbnail(binary, profile, grid, edge):
    command = [str(binary), "42", "--profile", profile, "--size", str(edge), "--thumbnail"]
    rows = json.loads(subprocess.check_output([*command, "--info-json"]))["grid"]
    svg = subprocess.check_output([*command, "--format", "svg", "-o", "-"], text=True)
    path = svg.split(' d="')[2].split('"')[0]
    axis = thumbnail_axis(grid, edge)
    expected = {(x, y) for y, row in enumerate(axis) for x, col in enumerate(axis)
                if row is not None and col is not None and rows[row][col] == "#"}
    actual = set()
    for run in path.split("M")[1:]:
        match = re.fullmatch(r"(\d+) (\d+)h(\d+)v(\d+)H(\d+)z", run)
        if not match:
            raise ValueError(f"Unexpected SVG run: {run}")
        x, y, width, height, left = map(int, match.groups())
        if x != left or not 0 < width <= edge - x or not 0 < height <= edge - y:
            raise ValueError(f"Invalid SVG bounds: {run}")
        actual.update((i, j) for j in range(y, y + height) for i in range(x, x + width))
    if actual != expected:
        raise ValueError(f"Thumbnail geometry mismatch: {profile}/{edge}")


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


def mapping(grid, edge, scaled, circular, thumbnail=False):
    source_edge = 420 if scaled else edge
    margin = min(source_edge // 14, (source_edge - grid) // 2)
    pitch = (source_edge - 2 * margin) // grid
    axis = thumbnail_axis(grid, edge) if thumbnail else None
    origin = (source_edge - grid * pitch) // 2
    positions = []
    visible = 0
    for y in range(edge):
        for x in range(edge):
            if circular and (2 * x + 1 - edge) ** 2 + (2 * y + 1 - edge) ** 2 > edge ** 2:
                continue
            visible += 1
            if axis is not None:
                if axis[x] is not None and axis[y] is not None:
                    positions.append((axis[y], axis[x], visible - 1))
                continue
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


def box_filter(grid, edge, circular):
    """Exact area weights from a 420px source, in units of 1/edge per axis."""
    pitch = 360 // grid
    origin = (420 - grid * pitch) // 2
    axis = []
    for pixel in range(edge):
        weights = []
        for cell in range(grid):
            start = (origin + cell * pitch) * edge
            overlap = min((pixel + 1) * 420, start + pitch * edge) - max(pixel * 420, start)
            if overlap > 0:
                weights.append((cell, overlap))
        axis.append(weights)
    return [
        [(y, x, wx * wy) for y, wy in ys for x, wx in xs]
        for j, ys in enumerate(axis) for i, xs in enumerate(axis)
        if not circular or (2 * i + 1 - edge) ** 2 + (2 * j + 1 - edge) ** 2 <= edge ** 2
    ]


def threshold(rows, weights):
    packed = bytearray((len(weights) + 7) // 8)
    for i, pixel in enumerate(weights):
        ink = sum(area for y, x, area in pixel if rows[y][x] == "#")
        if ink * 2 >= 420 ** 2:
            packed[i // 8] |= 1 << (i % 8)
    return int.from_bytes(packed, "little")


def components(rows):
    """Count four-connected foreground regions before scaling or clipping."""
    cells = {(x, y) for y, row in enumerate(rows) for x, bit in enumerate(row) if bit == "#"}
    count = 0
    while cells:
        stack = [cells.pop()]
        count += 1
        while stack:
            x, y = stack.pop()
            for neighbor in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)):
                if neighbor in cells:
                    cells.remove(neighbor)
                    stack.append(neighbor)
    return count


def assess(grids, edge, scaled, circular, thumbnail=False):
    positions, visible = mapping(len(grids[0]), edge, scaled, circular, thumbnail)
    shapes = [shape(rows, positions) for rows in grids]
    return distances(shapes, visible, edge, circular, len(positions) / visible,
                     "scaled-from-420-nearest" if scaled else ("thumbnail" if thumbnail else "native"))


def distances(shapes, visible, edge, circular, coverage, mode):
    counts = Counter(shapes)
    nearest = [visible] * len(shapes)
    for i, first in enumerate(shapes):
        for j in range(i):
            distance = (first ^ shapes[j]).bit_count()
            nearest[i] = min(nearest[i], distance)
            nearest[j] = min(nearest[j], distance)
    ordered = sorted(nearest)
    occupancy = [value.bit_count() / visible for value in shapes]
    return {
        "edge": edge,
        "mode": mode,
        "grid_coverage": round(coverage, 6),
        "median_ink_coverage": round(statistics.median(occupancy), 6),
        "min_ink_coverage": round(min(occupancy), 6),
        "max_ink_coverage": round(max(occupancy), 6),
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
    validate_metrics()
    differential(binary)
    for profile in PROFILES:
        grids = list(grid_samples(binary, profile, args.samples))
        grid = len(grids[0])
        regions = [components(rows) for rows in grids]
        summary = {"profile": profile, "samples": args.samples,
                   "median_grid_components": statistics.median(regions)}
        for edge in SIZES:
            if edge >= grid:
                check_thumbnail(binary, profile, grid, edge)
            if edge <= 32:
                for circular in (False, True):
                    weights = box_filter(grid, edge, circular)
                    masks = [threshold(rows, weights) for rows in grids]
                    coverage = sum(w for pixel in weights for _, _, w in pixel) / (420 ** 2 * len(weights))
                    result = distances(masks, len(weights), edge, circular, coverage, "box-420-threshold")
                    emit(summary, result)
            for scaled, thumbnail in ((False, False), (False, True), (True, False)):
                if not scaled and edge < grid:
                    continue
                for circular in (False, True):
                    result = assess(grids, edge, scaled, circular, thumbnail)
                    emit(summary, result)


def emit(summary, result):
    print(json.dumps({**summary, **result}), flush=True)
    # The fixed classic corpus already contains one matching pair before rendering.
    expected_pairs = 1 if summary["profile"] == "classic" else 0
    if summary["samples"] == 256 and (
        result["empty_shapes"] or result["duplicate_shape_pairs"] != expected_pairs
    ):
        raise ValueError(f"Fixed corpus lost a shape: {summary} {result}")


if __name__ == "__main__":
    main()
