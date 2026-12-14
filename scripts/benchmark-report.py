"""Record host metadata, timings, image sizes and isolated process memory.

Run on Linux from a clean checkout. The memory figures include Rust runtime,
argument parsing and process overhead. Valgrind counts all process allocations,
not just library allocations. No timing threshold is enforced on shared hosts.
"""

import argparse
import json
import os
import platform
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def capture(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def build_probe():
    messages = capture(
        "cargo", "bench", "--locked", "-p", "identicons", "--features",
        "png,svg", "--bench", "resources", "--no-run", "--message-format=json"
    )
    for line in messages.splitlines():
        message = json.loads(line)
        if (
            message.get("reason") == "compiler-artifact"
            and message.get("target", {}).get("name") == "resources"
            and message.get("executable")
        ):
            return message["executable"]
    raise SystemExit("Resource benchmark executable not found")


def probe(executable, operation, edge, profile, directory, allocations):
    command = [executable, operation, str(edge), profile]
    rss = directory / "rss.txt"
    subprocess.run(
        ["/usr/bin/time", "-f", "%M", "-o", str(rss), *command],
        cwd=ROOT, check=True
    )
    result = {
        "operation": operation,
        "edge": edge,
        "profile": profile,
        "peak_process_rss_kib": int(rss.read_text().strip()),
    }
    if allocations:
        log = directory / "valgrind.txt"
        subprocess.run(
            ["valgrind", "--tool=memcheck", "--leak-check=no",
             "--error-exitcode=1", f"--log-file={log}", *command],
            cwd=ROOT, check=True
        )
        match = re.search(
            r"total heap usage: ([\d,]+) allocs, ([\d,]+) frees, ([\d,]+) bytes allocated",
            log.read_text()
        )
        if not match:
            raise SystemExit("Valgrind heap statistics not found")
        result["process_allocations"], result["process_frees"], result["process_bytes_allocated"] = (
            int(value.replace(",", "")) for value in match.groups()
        )
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--allocations", action="store_true")
    parser.add_argument("--machine-id", help="Non-sensitive label for a dedicated benchmark host")
    args = parser.parse_args()
    if capture("git", "status", "--porcelain", "--untracked-files=no"):
        parser.error("benchmark reports require a clean tracked working tree")
    args.output.mkdir(parents=True, exist_ok=True)
    os.environ["LC_ALL"] = "C"
    executable = build_probe()
    host = {
        "schema_version": 1,
        "commit": capture("git", "rev-parse", "HEAD"),
        "machine_id": args.machine_id,
        "affinity": sorted(os.sched_getaffinity(0)),
        "build_environment": {
            key: value for key, value in sorted(os.environ.items())
            if key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET")
            or key.startswith("CARGO_PROFILE_BENCH_")
        },
        "rustc": capture("rustc", "-Vv"),
        "cargo": capture("cargo", "-V"),
        "system": platform.platform(),
        "cpu": capture("lscpu"),
        "logical_cpus": os.cpu_count(),
        "benchmark_executable_bytes": Path(executable).stat().st_size,
    }
    (args.output / "host.json").write_text(json.dumps(host, indent=2) + "\n")
    with (args.output / "operations.txt").open("w") as log:
        subprocess.run(
            ["cargo", "bench", "--locked", "-p", "identicons", "--features",
             "png,svg", "--bench", "operations"],
            cwd=ROOT, stdout=log, check=True
        )
    results = []
    with tempfile.TemporaryDirectory() as work:
        for profile in ("avatar", "dense"):
            for edge in (64, 420, 8192):
                for operation in ("derive", "rgb", "rgba", "indexed", "png-rgb",
                                  "png-indexed", "png-collected", "svg"):
                    # A maximum-size RGB/RGBA allocation is measured natively;
                    # Valgrind's shadow memory is not part of the RSS figure.
                    result = probe(
                        executable, operation, edge, profile, Path(work),
                        args.allocations and edge != 8192
                    )
                    results.append(result)
                    print(json.dumps(result), flush=True)
    (args.output / "resources.json").write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()
