"""Check repository Markdown links and local image references.

This checks the inline link, image and ATX heading forms used in this
repository. External sites and fenced code examples are not crawled.
"""

import re
import subprocess
from collections import Counter
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
GITHUB = "https://github.com/ekkolon/identicons/"
LINK = re.compile(r'\]\(([^\s()]+)\)|\bsrc="([^"]+)"')
HEADING = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$")


def prose(path):
    fence = None
    for line in path.read_text(encoding="utf-8").splitlines():
        match = re.match(r"^ {0,3}(`{3,}|~{3,})(.*)$", line)
        if match:
            marker, tail = match.groups()
            if fence is None:
                fence = marker
                continue
            if marker[0] == fence[0] and len(marker) >= len(fence) and not tail.strip():
                fence = None
                continue
        if fence is None:
            yield line
    if fence is not None:
        raise ValueError(f"{path.relative_to(ROOT)}: unclosed code fence")


def anchors(path):
    counts = Counter()
    result = set()
    for line in prose(path):
        match = HEADING.match(line)
        if match:
            heading = match.group(1).lower()
            slug = re.sub(r"[^\w\- ]", "", heading).replace(" ", "-")
            occurrence = counts[slug]
            result.add(f"{slug}-{occurrence}" if occurrence else slug)
            counts[slug] += 1
    return result


def target(source, url):
    parts = urlsplit(url)
    if url.startswith(GITHUB):
        relative = parts.path.removeprefix("/ekkolon/identicons/")
        for prefix in ("blob/main/", "tree/main/"):
            if relative.startswith(prefix):
                return ROOT / unquote(relative.removeprefix(prefix)), parts.fragment
        if relative.startswith("actions/workflows/"):
            name = relative.removeprefix("actions/workflows/").removesuffix("/badge.svg")
            return ROOT / ".github" / "workflows" / name, ""
        return None
    if parts.scheme or parts.netloc:
        return None
    path = source.parent / unquote(parts.path) if parts.path else source
    return path, parts.fragment


def main():
    tracked = subprocess.check_output(
        ["git", "ls-files", "-z", "--", "*.md"], cwd=ROOT
    ).decode().split("\0")
    failures = []
    checked = 0
    for name in filter(None, tracked):
        source = ROOT / name
        for line in prose(source):
            for match in LINK.finditer(line):
                url = match.group(1) or match.group(2)
                resolved = target(source, url)
                if resolved is None:
                    continue
                path, fragment = resolved
                path = path.resolve()
                checked += 1
                if not path.is_relative_to(ROOT) or not path.exists():
                    failures.append(f"{name}: missing target {url}")
                    continue
                if path.is_dir() and fragment:
                    path /= "README.md"
                if fragment and path.suffix.lower() == ".md":
                    if not path.is_file() or unquote(fragment) not in anchors(path):
                        failures.append(f"{name}: missing heading {url}")
    if failures:
        raise SystemExit("\n".join(failures))
    print(f"{checked} repository documentation references passed")


if __name__ == "__main__":
    main()
