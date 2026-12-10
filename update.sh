#!/bin/bash
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
echo "Actualizez sursele..."
git pull --ff-only
echo "Construiesc și instalez..."
BUILDDIR=${TMPDIR:-/tmp}/lpz-build makepkg -si
