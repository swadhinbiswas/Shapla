#!/usr/bin/env bash
# Render every TUI page from committed fixtures into PNGs and a GIF.
# Usage: ./packaging/screenshots.sh
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

pages=(1 2 3 4 5 6 7 8 9 0 A Q R S '?')
out="docs/screenshots"
mkdir -p "$out"

cargo build -q -p shapla-app --example snapshot

for p in "${pages[@]}"; do
    name="page_${p//\?/help}"
    SHAPLA_PAGE="$p" cargo run -q -p shapla-app --example snapshot > "$out/$name.txt"
    magick -size 1700x980 xc:'#0B1210' \
        -font Adwaita-Mono -pointsize 17 -fill '#D7E3DE' \
        -gravity northwest -annotate +25+25 "@$out/$name.txt" \
        "$out/$name.png"
done

# Contact sheet: all pages in a 3-column grid.
magick montage "$out"/page_*.png -tile 3x -geometry 800x460+6+6 \
    -background '#0B1210' "$out/contact-sheet.png"

# Animated demo GIF in page order.
magick -delay 140 "$out"/page_1.png "$out"/page_2.png "$out"/page_3.png \
    "$out"/page_4.png "$out"/page_5.png "$out"/page_6.png "$out"/page_7.png \
    "$out"/page_8.png "$out"/page_9.png "$out"/page_0.png "$out"/page_A.png \
    "$out"/page_Q.png "$out"/page_R.png "$out"/page_S.png "$out"/page_help.png \
    -loop 0 docs/shapla.gif

echo "Rendered $(printf '%s\n' "${pages[@]}" | wc -l) pages to $out and docs/shapla.gif"
