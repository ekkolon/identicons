#!/usr/bin/env bash
# Compares identicon's output with the live files served by github.com.
# Fails if GitHub ever changes its generator (algorithm, palette, or PNG encoder).
set -euo pipefail
bin="${1:-target/release/identicon}"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
fail=0
# login:user-id pairs (ids are immutable)
for pair in mojombo:1 defunkt:2 pjhyett:3 wycats:4 ezmobius:5 ivey:6 evanphx:7 octocat:583231 torvalds:1024025; do
  login="${pair%%:*}"; id="${pair##*:}"
  curl -fsSL --retry 3 -o "$tmp/live.png" "https://github.com/identicons/${login}.png"
  "$bin" "$id" -o "$tmp/mine.png"
  if cmp -s "$tmp/live.png" "$tmp/mine.png"; then echo "ok    $login ($id)"; else echo "DIFF  $login ($id)"; fail=1; fi
done
exit "$fail"
