# VHS tape: render a demo GIF of Shapla.
# Usage: vhs docs/shapla.tape
# Requires: vhs and ttyd. The fallback packaging/screenshots.sh needs only magick.
Output docs/shapla.gif

Set Shell "bash"
Set FontSize 15
Set Width 1600
Set Height 900
Set Theme "TokyoNight"

Type "./target/release/shapla-app"
Enter
Sleep 2s
Type "2"
Sleep 1s
Type "3"
Sleep 1s
Type "7"
Sleep 1s
Type "Q"
Sleep 1s
Type "R"
Sleep 1s
Type "1"
Sleep 1s
Type "q"
