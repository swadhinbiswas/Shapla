# Page gallery

Every TUI page rendered at 160x45 from the committed DSE, BB, World Bank and RSS fixtures. No network and no invented values.

- `page_1.txt` through `page_help.txt` are the plain text captures.
- `page_*.png` are the rendered images.
- `contact-sheet.png` shows all 15 pages together.
- `../shapla.gif` cycles through them in page order.

Regenerate with `./packaging/screenshots.sh` from the repo root. The script needs ImageMagick (`magick` and `montage`) and uses the `Adwaita-Mono` font. The VHS tape in `docs/shapla.tape` records the live binary when `vhs` and `ttyd` are installed.
