#!/usr/bin/env bash
# Render docs/shapla.gif from the real TUI renderer.
# Preferred: VHS (requires ttyd). Fallback: all 15 pages via screenshots.sh.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if command -v vhs >/dev/null 2>&1 && command -v ttyd >/dev/null 2>&1; then
    vhs docs/shapla.tape
    exit 0
fi

./packaging/screenshots.sh
