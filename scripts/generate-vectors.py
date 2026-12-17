"""Generate identicons identity and visual vectors independently with hashlib."""

import argparse
import json
from hashlib import sha3_512
from pathlib import Path
from runpy import run_path
from struct import pack


def identity(namespace, seed):
    frame = b"identicons\0\1\1\1"
    frame += pack(">Q", len(namespace)) + namespace
    frame += pack(">Q", len(seed)) + seed
    return sha3_512(frame).digest()


VISUAL_NAMESPACE = b"example.test"
VISUAL_SEED = b"\0alice\xff"


def block_cells(bits, symmetry):
    """Expand each tile independently, then reflect and optionally transpose."""
    cells = [[False] * 25 for _ in range(25)]
    widths = (5, 5, 3) if symmetry != 3 else (5,) * 5
    for ty in range(5):
        for tx, width in enumerate(widths):
            base = bool(bits & 1)
            length = 6 if width == 3 else 8
            code = (bits >> 1) % (1 << length)
            bits >>= 1 + length
            distance, start = divmod(code, 5 * width)
            end = (start + distance + 1) % (5 * width)
            for i in range(5 * width):
                y, x = divmod(i, width)
                cells[5 * ty + y][5 * tx + x] = base != (i in (start, end))
    if symmetry != 3:
        for row in cells:
            row[13:] = reversed(row[:12])
    return list(zip(*cells)) if symmetry == 2 else cells


def visual(profile, symmetry, dark, edge, margin, colors, *,
           namespace=VISUAL_NAMESPACE, seed=VISUAL_SEED):
    grid = {1: 15, 2: 27, 3: 25, 4: 5}[profile]
    height = (grid + 1) // 2 if symmetry == 2 else grid
    width = (grid + 1) // 2 if symmetry == 1 else grid
    digest = identity(namespace, seed)

    def block(domain, counter):
        return sha3_512(
            b"identicons\0\1\1"
            + bytes((domain, profile, symmetry, counter))
            + digest
        ).digest()

    bits = int.from_bytes(block(2, 0) + block(2, 1), "little")
    if profile == 3:
        cells = block_cells(bits, symmetry)
    else:
        cells = [[False] * grid for _ in range(grid)]
        for y in range(height):
            for x in range(width):
                filled = bool(bits & (1 << (y * width + x)))
                cells[y][x] = filled
                if symmetry == 1:
                    cells[y][grid - x - 1] = filled
                if symmetry == 2:
                    cells[grid - y - 1][x] = filled
        if not any(map(any, cells)):
            cells[grid // 2][grid // 2] = True
    foreground = bytes(colors[block(3, 0)[0] % len(colors)])
    background = bytes([24 if dark else 240]) * 3
    pitch = (edge - 2 * margin) // grid
    origin = (edge - pitch * grid) // 2
    raw = bytearray(background * edge * edge)
    for y, row in enumerate(cells):
        for x, filled in enumerate(row):
            if filled:
                for scanline in range(origin + y * pitch, origin + (y + 1) * pitch):
                    offset = (scanline * edge + origin + x * pitch) * 3
                    raw[offset:offset + pitch * 3] = foreground * pitch
    return {
        "profile": profile,
        "symmetry": symmetry,
        "palette": "dark" if dark else "light",
        "edge": edge,
        "margin": margin,
        "foreground_rgb8": foreground.hex(),
        "background_rgb8": background.hex(),
        "rows": ["".join("1" if bit else "0" for bit in row) for row in cells],
        "rgb8_sha3_512": sha3_512(raw).hexdigest(),
    }


def vectors():
    inputs = (
        ("empty", b"", b"", 1),
        ("ascii", b"", b"alice", 1),
        ("binary", b"example\0app", b"\0\x80\xff", 1),
        ("large", b"", bytes(range(256)), 1024),
        ("split-left", b"a", b"bc", 1),
        ("split-right", b"ab", b"c", 1),
    )
    identities = [
        {
            "name": name,
            "namespace_hex": namespace.hex(),
            "seed_hex": seed.hex(),
            "repeat": repeat,
            "digest_hex": identity(namespace, seed * repeat).hex(),
        }
        for name, namespace, seed, repeat in inputs
    ]
    palette = run_path(str(Path(__file__).with_name("generate-palette.py")))["generate"]
    light, dark = palette(240), palette(24)
    fixtures = (
        (1, 1, 0, 16, 0),
        (1, 2, 1, 32, 1),
        (1, 3, 0, 64, 4),
        (2, 1, 0, 128, 5),
        (2, 2, 1, 420, 30),
        (2, 3, 1, 79, 2),
        (3, 1, 0, 32, 1),
        (3, 2, 1, 127, 1),
        (3, 3, 0, 25, 0),
        (4, 1, 0, 32, 1),
        (4, 2, 1, 16, 3),
        (4, 3, 0, 5, 0),
    )
    visuals = [visual(*entry, dark if entry[2] else light) for entry in fixtures]
    document = {
        "identity_format": "identicons-identity-v1-sha3-512",
        "identities": identities,
        "visual_version": 1,
        "visual_input": {
            "namespace_hex": VISUAL_NAMESPACE.hex(),
            "seed_hex": VISUAL_SEED.hex(),
            "digest_hex": identity(VISUAL_NAMESPACE, VISUAL_SEED).hex(),
        },
        "palettes": {
            name: [bytes(rgb).hex() for rgb in colors]
            for name, colors in (("light", light), ("dark", dark))
        },
        "visuals": visuals,
    }
    return {
        "identity-v1.hex": "".join(row["digest_hex"] + "\n" for row in identities),
        "visual-v1.hex": "".join(
            row["foreground_rgb8"] + " " + row["rgb8_sha3_512"] + "\n"
            for row in visuals
        ),
        "conformance-v1.json": json.dumps(document, indent=2) + "\n",
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    for filename, fixture in vectors().items():
        path = Path(__file__).resolve().parents[1] / "tests" / filename
        if args.check:
            if path.read_text(encoding="utf-8") != fixture:
                raise SystemExit(f"{filename} differs from the independent specification")
        else:
            path.write_text(fixture, encoding="utf-8")
