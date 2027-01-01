#!/usr/bin/env bash
# The icon Steam shows for the game: its path, for the releases' scripts. Made once on a machine by tools/steam-icon.py from
# Steam's own pictures, in a folder of the person's, and never put in the repository.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
icon="${RRC_ICON:-$HOME/.rrecreate/arena-steam.ico}"
if [ ! -f "$icon" ]; then
  mkdir -p "$(dirname "$icon")"
  python3 "$here/tools/steam-icon.py" "$icon.new" >&2
  mv "$icon.new" "$icon"
fi
echo "$icon"
