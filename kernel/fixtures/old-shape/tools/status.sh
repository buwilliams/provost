#!/bin/sh
# Types the status line of NOTES.md into README.md, so the two say the same.
# The figure itself is typed into NOTES.md by hand.
status=$(grep '^Status:' NOTES.md | head -n 1)
[ -n "$status" ] || { echo "NOTES.md has no status line" >&2; exit 1; }
sed "s/^Status:.*/$status/" README.md > README.md.new && cat README.md.new > README.md && rm README.md.new
