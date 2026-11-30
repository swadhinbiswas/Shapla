# VHS tape: render a demo GIF of Shapla.
# Usage: vhs docs/shapla.tape
Output docs/shapla.gif

Set Shell "bash"
Set FontSize 15
Set Width 1600
Set Height 900
Set Theme "TokyoNight"

Type "./target/release/shapla-app --demo"
Enter
Sleep 2s
Type "3"
Sleep 1s
Type "7"
Sleep 1s
Type "8"
Sleep 1s
Type "1"
Sleep 1s
Type "q"
