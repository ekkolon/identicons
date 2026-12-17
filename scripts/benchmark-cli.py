"""Measure end-to-end CLI latency, including process startup and stdout transfer."""

import argparse
import hashlib
import json
import statistics
import subprocess
import time
from pathlib import Path


def measure(binary):
    version = subprocess.check_output([binary, "--version"], text=True).strip()
    if not version.startswith("identicon "):
        raise ValueError(f"Unexpected binary version: {version}")
    cases = []
    for edge in (32, 420):
        for encoding in ("png", "png-indexed"):
            for compression in ("fast", "compact"):
                command = [binary, "--seed", "alice", "--size", str(edge), "--format",
                           encoding, "--compression", compression, "-o", "-"]
                expected = subprocess.check_output(command)
                if (not expected.startswith(b"\x89PNG\r\n\x1a\n")
                        or expected[16:24] != edge.to_bytes(4, "big") * 2):
                    raise ValueError(f"Invalid PNG dimensions for {command}")
                timings = []
                for _ in range(31):
                    start = time.perf_counter_ns()
                    image = subprocess.check_output(command)
                    timings.append(time.perf_counter_ns() - start)
                    if image != expected:
                        raise ValueError(f"Output changed during measurement: {command}")
                cases.append(dict(edge=edge, format=encoding, compression=compression,
                                  bytes=len(expected), median_ns=statistics.median(timings),
                                  p95_ns=sorted(timings)[29], samples=len(timings)))
    return dict(version=version, executable_bytes=binary.stat().st_size,
                sha256=hashlib.sha256(binary.read_bytes()).hexdigest(), cases=cases)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    print(json.dumps(measure(args.binary.resolve(strict=True)), indent=2))
