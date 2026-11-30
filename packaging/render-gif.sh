#!/usr/bin/env bash
# Render docs/shapla.gif from the real TUI renderer.
# Preferred: VHS (requires ttyd). Fallback: snapshot example + ImageMagick.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if command -v vhs >/dev/null 2>&1 && command -v ttyd >/dev/null 2>&1; then
    vhs docs/shapla.tape
    exit 0
fi

frames="$(mktemp -d)"
trap 'rm -rf "$frames"' EXIT
for page in 1 3 7 8 9; do
    SHAPLA_PAGE="$page" cargo run -q -p shapla-app --example snapshot > "$frames/page_$page.txt"
    magick -size 1200x650 -font Adwaita-Mono -pointsize 13 \
        -background '#0B1210' -fill '#D7E3DE' \
        "label:@$frames/page_$page.txt" "$frames/p$page.png"
done
magick -delay 160 "$frames"/p*.png -loop 0 docs/shapla.gif
echo "Rendered docs/shapla.gif"
