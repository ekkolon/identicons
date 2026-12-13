"""Generate identicons identity and visual vectors independently with hashlib."""

import argparse
from hashlib import sha3_512
from pathlib import Path
from runpy import run_path
from struct import pack


def identity(namespace, seed):
    frame = b"identicons\0\1\1\1"
    frame += pack(">Q", len(namespace)) + namespace
    frame += pack(">Q", len(seed)) + seed
    return sha3_512(frame).digest()


def visual(profile, symmetry, dark, edge, margin, colors):
    grid = {1: 15, 2: 27}[profile]
    height = (grid + 1) // 2 if symmetry == 2 else grid
    width = (grid + 1) // 2 if symmetry == 1 else grid
    digest = identity(b"example.test", b"\0alice\xff")

    def block(domain, counter):
        return sha3_512(
            b"identicons\0\1\1"
            + bytes((domain, profile, symmetry, counter))
            + digest
        ).digest()

    bits = int.from_bytes(block(2, 0) + block(2, 1), "little")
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
    return foreground.hex() + " " + sha3_512(raw).hexdigest()


def vectors():
    inputs = (
        (b"", b""),
        (b"", b"alice"),
        (b"example\0app", b"\0\x80\xff"),
        (b"", bytes(range(256)) * 1024),
        (b"a", b"bc"),
        (b"ab", b"c"),
    )
    palette = run_path(str(Path(__file__).with_name("generate-palette.py")))["generate"]
    light, dark = palette(240), palette(24)
    fixtures = (
        (1, 1, 0, 16, 0),
        (1, 2, 1, 32, 1),
        (1, 3, 0, 64, 4),
        (2, 1, 0, 128, 5),
        (2, 2, 1, 420, 30),
        (2, 3, 1, 79, 2),
    )
    return {
        "identity-v1.hex": "".join(identity(*entry).hex() + "\n" for entry in inputs),
        "visual-v1.hex": "".join(
            visual(*entry, dark if entry[2] else light) + "\n" for entry in fixtures
        ),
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
