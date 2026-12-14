"""Prepare a joint release without changing the dependency resolution."""

import argparse
import re
from collections import defaultdict

from release_common import ROOT, check_version, git, release_notes, require_clean, version_key

FILES = (
    "Cargo.toml", "cli/Cargo.toml", "fuzz/Cargo.toml", "Cargo.lock",
    "fuzz/Cargo.lock", "README.md", "cli/README.md", "CHANGELOG.md",
)
GROUPS = (
    ("feat", "Features"), ("fix", "Fixes"), ("perf", "Performance"),
    ("docs", "Documentation"), ("refactor", "Refactoring"),
    ("test", "Verification"), ("build", "Build and dependencies"),
    ("ci", "Release and CI"), ("chore", "Maintenance"),
    ("other", "Other changes"),
)
CONVENTIONAL = re.compile(r"^([a-z]+)(?:\([^)]*\))?(!)?: (.+)$")


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected exactly one occurrence of {old!r}")
    return text.replace(old, new, 1)


def escape_markdown(text):
    return re.sub(r"([\\\x60*_\[\]<>])", r"\\\1", text)


def changelog(commits):
    groups = defaultdict(list)
    for subject, body in commits:
        if subject.startswith("chore(release):"):
            continue
        match = CONVENTIONAL.fullmatch(subject)
        kind, breaking, description = (
            match.groups() if match else ("other", "", subject)
        )
        if kind not in dict(GROUPS):
            kind = "other"
        breaking = breaking or re.search(r"^BREAKING[ -]CHANGE: .+", body, re.MULTILINE)
        item = ("**Breaking:** " if breaking else "") + escape_markdown(description)
        if item not in groups[kind]:
            groups[kind].append(item)
    return "\n\n".join(
        "### " + title + "\n\n" + "\n".join("- " + item for item in groups[kind])
        for kind, title in GROUPS if groups[kind]
    ) or "No implementation changes since the previous release."


def promoted_notes(root, version, tags):
    if "-" in version:
        return ""
    earlier = []
    for tag in tags:
        candidate = tag[1:]
        if candidate.startswith(version + "-"):
            version_key(candidate)
            earlier.append(candidate)
    if not earlier:
        return ""
    sections = ["### Included prereleases"]
    for candidate in sorted(earlier, key=version_key):
        notes = release_notes(candidate, root).rstrip()
        # Prefix copied headings to avoid duplicates in the full changelog.
        notes = re.sub(
            r"^#{3,6} (.+)$", lambda m: f"##### {candidate}: {m[1]}",
            notes, flags=re.MULTILINE,
        )
        sections.append(f"#### {candidate}\n\n{notes}")
    return "\n\n" + "\n\n".join(sections)


def prepare(root, version, ci=False):
    old = check_version(root)
    version_key(version)
    require_clean(root)
    if not ci:
        if version.startswith("0.0.0-alpha."):
            raise ValueError("CI-only versions are reserved")
        if version_key(version) <= version_key(old):
            raise ValueError("new release version must be greater than the current version")
        tags = git("tag", "--list", "v*", root=root).splitlines()
        for tag in tags:
            try:
                key = version_key(tag[1:])
            except ValueError:
                continue
            if key >= version_key(version):
                raise ValueError(f"version is not newer than existing tag {tag}")
        previous = []
        for tag in tags:
            try:
                key = version_key(tag[1:])
            except ValueError:
                continue
            if key > version_key(old):
                continue
            commit = git("rev-parse", tag + "^{commit}", root=root)
            if git("merge-base", commit, "HEAD", root=root) == commit:
                previous.append((key, tag))
        if not previous:
            raise ValueError("no prior ancestor release tag")
        # A merged but abandoned release preparation need not be tagged.
        latest = max(previous)[1]
        history = git("log", "--first-parent", "-z", "--format=%s%x00%b",
                      latest + "..HEAD", root=root)
        fields = history.rstrip("\0").split("\0") if history else []
        if len(fields) % 2:
            # Empty last commit body is represented by an empty field.
            fields.append("")
        notes = changelog(zip(fields[::2], fields[1::2]))
        notes += promoted_notes(root, version, tags)
    else:
        notes = "Temporary package qualification version. Never publish."
    contents = {p: (root / p).read_text(encoding="utf-8") for p in FILES}
    if re.search(rf"^## {re.escape(version)}$", contents["CHANGELOG.md"], re.MULTILINE):
        raise ValueError("changelog already contains the intended version")
    for path in ("Cargo.toml", "cli/Cargo.toml"):
        contents[path] = replace_once(
            contents[path], f'\nversion = "{old}"', f'\nversion = "{version}"'
        )
    for path in ("cli/Cargo.toml", "fuzz/Cargo.toml"):
        contents[path] = replace_once(
            contents[path], f'identicons = {{ version = "={old}"',
            f'identicons = {{ version = "={version}"'
        )
    for path, names in (
        ("Cargo.lock", ("identicons", "identicons-cli")),
        ("fuzz/Cargo.lock", ("identicons",)),
    ):
        for name in names:
            contents[path] = replace_once(
                contents[path], f'[[package]]\nname = "{name}"\nversion = "{old}"',
                f'[[package]]\nname = "{name}"\nversion = "{version}"'
            )
    for path in ("README.md", "cli/README.md"):
        contents[path] = replace_once(
            contents[path], f"cargo install identicons-cli --version '={old}' --locked",
            f"cargo install identicons-cli --version '={version}' --locked"
        )
    contents["README.md"] = replace_once(
        contents["README.md"], f"cargo add identicons@={old} --features png",
        f"cargo add identicons@={version} --features png"
    )
    sentence = " This prerelease must be selected explicitly."
    contents["README.md"] = contents["README.md"].replace(sentence, "")
    if "-" in version:
        contents["README.md"] = replace_once(
            contents["README.md"], "Requires Rust 1.85 or later.",
            "Requires Rust 1.85 or later." + sentence
        )
    contents["CHANGELOG.md"] = replace_once(
        contents["CHANGELOG.md"], "# Changelog\n\n",
        f"# Changelog\n\n## {version}\n\n{notes}\n\n"
    )
    for path, content in contents.items():
        (root / path).write_text(content, encoding="utf-8")
    check_version(root, "v" + version)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("--ci", action="store_true", help="Temporary package test only")
    args = parser.parse_args()
    try:
        if args.ci and not re.fullmatch(r"0\.0\.0-alpha\.[1-9][0-9]*", args.version):
            raise ValueError("CI package version must be 0.0.0-alpha.<run-id>")
        prepare(ROOT, args.version, args.ci)
    except ValueError as exc:
        parser.error(str(exc))
    print(args.version)


if __name__ == "__main__":
    main()
