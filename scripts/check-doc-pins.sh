#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
#
# Every install instruction must pin the SDK version being released. A vendor who
# follows a stale pin gets an SDK from an earlier ontology and their events are
# silently discarded downstream, so this is checked before a release is cut.
#
# Usage:  scripts/check-doc-pins.sh [version]   (default: the SDK, rust/Cargo.toml)
set -euo pipefail
want="${1:-$(grep -m1 '^version' rust/Cargo.toml | cut -d'"' -f2)}"
docs=(README.md docs/*.md)

bad=0
for f in "${docs[@]}"; do
  # Every SDK pin: vN.N.N, ==N.N.N, @N.N.N or cpp-N.N.N. A connector's own tag,
  # <name>-vN.N.N, is not one.
  while IFS=: read -r line pin; do
    [ -n "$line" ] || continue
    echo "  $f:$line: $pin"
    bad=1
  done < <(grep -noE "(==|@|cpp-|(^|[^-0-9A-Za-z])v)[0-9]+\.[0-9]+\.[0-9]+" "$f" \
    | grep -vE "[^0-9.]${want//./\\.}$" || true)
done

if [ "$bad" -ne 0 ]; then
  echo "::error::the pins above name a version other than $want; update them before releasing"
  exit 1
fi
echo "doc pins OK: every documented version is $want"
