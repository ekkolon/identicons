"""Validate the origin of release evidence used by a recovery run."""

import argparse
import json
import os
import re
import subprocess

from release_common import git

CI = {
    "ci / test (ubuntu-latest, stable)", "ci / test (ubuntu-latest, 1.85.0)",
    "ci / test (windows-latest, stable)", "ci / test (macos-latest, stable)",
    "ci / lint", "ci / dependencies", "ci / features", "ci / downstream",
    "ci / no-std", "ci / model", "ci / portable (wasm32-wasip1)",
    "ci / portable (s390x-unknown-linux-gnu)",
}
REQUIRED = CI | {
    "preflight", "packages / packages", "extended / fuzz", "extended / miri",
    "extended / distribution", "extended / dependencies", "extended / visual",
}


def gh_api(path, paginate=False):
    args = ["gh", "api", path]
    if paginate:
        args += ["--paginate", "--slurp"]
    return json.loads(subprocess.check_output(args, text=True))


def validate(run, jobs, artifacts, commit, tag):
    if (run.get("head_sha") != commit or run.get("head_branch") != tag
            or run.get("event") != "workflow_dispatch"
            or run.get("path", "").split("@", 1)[0] != ".github/workflows/publish.yml"
            or run.get("status") != "completed"):
        raise ValueError("recovery run is not a completed publication run for this tag")
    for name in REQUIRED:
        matching = [j for j in jobs if j["name"] == name]
        latest = max((j.get("run_attempt", 0) for j in matching), default=-1)
        matching = [j for j in matching if j.get("run_attempt", 0) == latest]
        if len(matching) != 1 or matching[0].get("conclusion") != "success":
            raise ValueError(f"recovery run did not uniquely pass qualification job: {name}")
    matching = [a for a in artifacts if a["name"] == "release-candidate"
                and a.get("expired") is False]
    if len(matching) != 1:
        raise ValueError("recovery run must contain exactly one unexpired candidate artifact")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run_id")
    parser.add_argument("tag")
    args = parser.parse_args()
    try:
        if not re.fullmatch(r"[1-9][0-9]*", args.run_id):
            raise ValueError("invalid recovery run ID")
        base = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{args.run_id}"
        run = gh_api(base)
        jobs = [job for page in gh_api(base + "/jobs?per_page=100&filter=all", True)
                for job in page["jobs"]]
        artifacts = [a for page in gh_api(base + "/artifacts?per_page=100", True)
                     for a in page["artifacts"]]
        validate(run, jobs, artifacts, git("rev-parse", "HEAD"), args.tag)
        print(f"Validated recovery evidence from run {args.run_id}")
    except (ValueError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
