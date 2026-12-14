"""Validate synchronized package versions and an optional exact release tag."""

import argparse

from release_common import check_version


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="Require a matching stable or prerelease tag")
    args = parser.parse_args()
    try:
        print(check_version(tag=args.tag))
    except ValueError as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
