"""Compare the Lean model with the built CLI. Run from verification/."""

import argparse
import json
import os
import shutil
import subprocess
from hashlib import sha3_512
from pathlib import Path


def cases():
    ids = {0, 2**64 - 1}
    for power in range(20):
        ids.update((10**power - 1, 10**power, 10**power + 1))
    for value in sorted(ids):
        for profile, grid in ((1, 15), (2, 27)):
            for symmetry in (1, 2, 3):
                yield str(value), profile, grid, symmetry, 64
    # Exercise every supported custom palette size without relying on the
    # built-in 64-entry selection alone.
    for count in (1, 2, 4, 8, 16, 32):
        for profile, grid in ((1, 15), (2, 27)):
            for symmetry in (1, 2, 3):
                yield str(count + 1), profile, grid, symmetry, count


def visual_block(digest, profile, symmetry, domain, counter=0):
    return sha3_512(
        b"identicons\0\1\1" + bytes((domain, profile, symmetry, counter)) + digest
    ).digest()


def find_lake():
    lake = shutil.which("lake")
    if lake:
        return lake
    home = Path(os.environ.get("ELAN_HOME") or Path.home() / ".elan")
    lake = shutil.which("lake", path=str(home / "bin"))
    if not lake:
        raise SystemExit(
            "Lake was not found. Install Elan (https://lean-lang.org/install/) "
            f"or add the directory containing lake to PATH. Checked {home / 'bin'}."
        )
    return lake


def main(binary):
    lake = find_lake()
    if not shutil.which(binary):
        raise SystemExit(
            f"Cannot run {binary}. Build the CLI with cargo build --locked -p identicons-cli."
        )
    # Build imports before collecting fixtures, including on a fresh checkout.
    subprocess.run([lake, "build"], check=True)
    vectors = json.loads(Path("../tests/conformance-v1.json").read_text(encoding="utf-8"))
    fixtures = []
    observed = []
    for value, profile, grid, symmetry, count in cases():
        name = "avatar" if profile == 1 else "dense"
        theme = "light" if int(value) % 2 == 0 else "dark"
        axis = ("horizontal", "vertical", "none")[symmetry - 1]
        args = [binary, value, "--namespace", "app.users", "--profile", name,
                "--theme", theme, "--symmetry", axis, "--info"]
        if count != 64:
            args += ["--foreground", ",".join(vectors["palettes"][theme][:count])]
        lines = subprocess.check_output(args, text=True).splitlines()
        digest = bytes.fromhex(lines[0].removeprefix("sha3-512 "))
        colour = visual_block(digest, profile, symmetry, 3)[0]
        width = (grid + 1) // 2 if symmetry == 1 else grid
        height = (grid + 1) // 2 if symmetry == 2 else grid
        blocks = visual_block(digest, profile, symmetry, 2)
        if width * height > 512:
            blocks += visual_block(digest, profile, symmetry, 2, 1)
        raw = "".join(f"{byte:08b}"[::-1] for byte in blocks)[:width * height]
        if "1" not in raw:
            centre = (grid // 2) * width + grid // 2
            raw = raw[:centre] + "1" + raw[centre + 1:]
        fixtures.append(f"{value} {grid} {symmetry} {count} {colour} {raw}")
        observed.append(lines)

    results = subprocess.check_output(
        [lake, "env", "lean", "--run", "Compare.lean"],
        input="\n".join(fixtures) + "\n", text=True
    ).splitlines()
    for (value, profile, grid, symmetry, count), lines, result in zip(
        cases(), observed, results, strict=True
    ):
        frame, index, cells = result.rsplit(" ", 2)
        digest = sha3_512(b"identicons\0\1\1\1" + bytes(json.loads(frame))).hexdigest()
        theme = "light" if int(value) % 2 == 0 else "dark"
        rgb = vectors["palettes"][theme][int(index)]
        pixels = cells.translate(str.maketrans("01", ".#"))
        rows = [pixels[i:i + grid] for i in range(0, len(pixels), grid)]
        if lines != [f"sha3-512 {digest}", f"color  #{rgb}", "grid", *rows]:
            raise SystemExit(
                f"model disagreement at ID {value}, profile {profile}, "
                f"symmetry {symmetry}, palette size {count}"
            )
    print(f"{len(results)} CLI/model comparisons passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", help="path to the identicon executable")
    try:
        main(parser.parse_args().binary)
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.stdout or str(error)) from None
