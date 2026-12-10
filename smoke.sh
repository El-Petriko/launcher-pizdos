#!/bin/bash
# Usage: smoke.sh [binary]  - runs `list` over temp dummy data, expects 8 games.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
bin=${1:-}
if [ -z "$bin" ]; then cargo build --release; bin=target/release/launcher-pizdos; fi
bin=$(readlink -f "$bin")
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
export HOME=$t XDG_CONFIG_HOME=$t/c XDG_STATE_HOME=$t/s LPZ_CONFIG_DIR=$t/c/lp LPZ_STATE_DIR=$t/s/lp LPZ_CACHE_DIR=$t/cache
sh ./dummy-data.sh >/dev/null
out=$("$bin" list)
n=$(grep -ci -E 'cyber drift|iron lantern|moss kingdom|neon tide|hollow signal|rust prairie|frost engine|paper wolves' <<<"$out" || true)
[ "$n" -eq 8 ] || { echo "smoke: așteptam 8 jocuri, am găsit $n"; echo "$out"; exit 1; }
echo "smoke: ok (8 jocuri)"
