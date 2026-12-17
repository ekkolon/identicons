"""Exercise documented CLI behavior with the built binary, not a registry install."""

import json
import subprocess
import sys
import tempfile
from pathlib import Path


def main(binary):
    binary = Path(binary).resolve(strict=True)
    with tempfile.TemporaryDirectory() as work:
        def run(*args, input=None):
            return subprocess.check_output(
                [str(binary), *args], cwd=work, input=input
            )

        run("--seed", "alice", "-o", "alice.png")
        run("--stdin-bytes", "5", "-o", "stdin.png", input=b"alice")
        assert (Path(work) / "alice.png").read_bytes() == (
            Path(work) / "stdin.png"
        ).read_bytes()
        run("--seed", "alice", "--format", "png-indexed", "--compression",
            "compact", "-o", "small.png")
        assert (Path(work) / "small.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        assert run("--seed", "alice", "--format", "svg", "-o", "-").startswith(b"<svg ")
        run("--seed", "bob", "--size", "64", "--thumbnail", "-o", "bob-64.png")
        assert (Path(work) / "bob-64.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        run("--seed", "alice", "--profile", "blocks", "--min-pattern-bits", "120",
            "--thumbnail", "--size", "128", "-o", "blocks.png")
        assert (Path(work) / "blocks.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        info = json.loads(run("--seed", "alice", "--info-json"))
        assert info["schema_version"] == 1
        assert info["identity_format"] == "identicons-identity-v1-sha3-512"
        assert len(bytes.fromhex(info["digest"])) == 64
        assert info["edge"] == 420
        assert len(info["grid"]) == 15
        assert all(len(row) == 15 and set(row) <= {"#", "."} for row in info["grid"])
        assert info["digest"] in run("--seed", "alice", "--info").decode()
    print("Documented CLI commands and JSON parsing passed")


if __name__ == "__main__":
    main(sys.argv[1])
