"""Run the CLI examples from both READMEs in order against one local binary."""

import json
import re
import shlex
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CARGO_COMMANDS = {
    "cargo add identicons --features png",
    "cargo install identicons-cli --locked",
}


def examples(path):
    # Parse the documented subset without handing Markdown to a shell.
    text = path.read_text(encoding="utf-8")
    for block in re.findall(r"^```sh\n(.*?)^```$", text, re.MULTILINE | re.DOTALL):
        for line in block.replace("\\\n", "").splitlines():
            if line in CARGO_COMMANDS:
                continue
            args = shlex.split(line, comments=True)
            data = b""
            if args[:2] == ["printf", "%s"] and args[3:4] == ["|"]:
                data = args[2].encode("utf-8")
                args = args[4:]
            if not args or args[0] != "identicon":
                raise ValueError(f"{path}: unsupported command: {line}")
            # Keep all documented file arguments inside the temporary directory.
            if any("/" in arg or "\\" in arg or arg in (".", "..") for arg in args):
                raise ValueError(f"{path}: expected local filenames: {line}")
            yield args[1:], data


def check_images(work):
    sizes = {
        "bob.png": 420, "bob-64.png": 64, "42.png": 420,
        "account.png": 420, "username.png": 420, "from-file.png": 420,
        "from-text.png": 420, "from-stdin.png": 420, "dense.png": 128,
        "blocks-128.png": 128, "margin-32.png": 32, "thumbnail-32.png": 32,
        "custom.png": 420, "indexed.png": 420,
    }
    assert {file.name for file in work.iterdir()} == set(sizes)
    for name, edge in sizes.items():
        image = (work / name).read_bytes()
        assert image.startswith(b"\x89PNG\r\n\x1a\n"), name
        assert struct.unpack_from(">II", image, 16) == (edge, edge), name
        # IHDR bit depth and colour type: indexed or truecolour.
        assert image[24:26] == (b"\x01\x03" if name == "indexed.png" else b"\x08\x02"), name
    for first, second in [("from-text", "from-stdin"), ("margin-32", "thumbnail-32")]:
        assert (work / f"{first}.png").read_bytes() == (work / f"{second}.png").read_bytes()
    assert (work / "account.png").read_bytes() != (work / "username.png").read_bytes()


def check_metadata(text, raw):
    info = json.loads(raw)
    assert info["schema_version"] == 1
    assert info["identity_format"] == "identicons-identity-v1-sha3-512"
    assert re.fullmatch("[0-9a-f]{128}", info["digest"])
    assert info["edge"] == 420
    for key in ("foreground", "background"):
        assert re.fullmatch("#[0-9a-f]{6}", info[key])
    assert len(info["grid"]) == 15
    assert all(re.fullmatch("[#.]{15}", row) for row in info["grid"])
    assert info["digest"] in text.decode("utf-8")


def main(binary):
    binary = Path(binary).resolve(strict=True)
    stdout = {}
    count = 0
    with tempfile.TemporaryDirectory() as work:
        for path in (ROOT / "README.md", ROOT / "cli/README.md"):
            for args, data in examples(path):
                output = subprocess.check_output([binary, *args], cwd=work, input=data, timeout=30)
                count += 1
                if "--info-json" in args:
                    stdout["json"] = output
                elif "--info" in args:
                    stdout["text"] = output
                elif "--format" in args and "svg" in args:
                    stdout["svg"] = output
                else:
                    assert not output, args
        check_images(Path(work))
        assert stdout["svg"].startswith(b"<svg ")
        check_metadata(stdout["text"], stdout["json"])
    print(f"Passed {count} README CLI examples in sequence")


if __name__ == "__main__":
    main(sys.argv[1])
