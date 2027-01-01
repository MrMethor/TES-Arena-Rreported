#!/usr/bin/env bash
# An icon's pixels for a window on X11 (Rrecreate D325): each size's width, height and pixels, ARGB, in words of 32 bits.
#
#   window-icon.sh ICON INTO
set -euo pipefail
icon="$1" into="$2"
: > "$into"
while read -r size n; do
  python3 -c 'import struct, sys; sys.stdout.buffer.write(struct.pack("<2I", *[int(sys.argv[1])] * 2))' "$size" >> "$into"
  # A word's bytes from the lowest: blue, green, red and how much of it covers.
  convert "$icon[$n]" -alpha set -depth 8 BGRA:- >> "$into"
done < <(identify -format '%w %s\n' "$icon")
