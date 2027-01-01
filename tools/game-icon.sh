#!/usr/bin/env bash
# The game's icon in the person's own copy, ARENA.ICO as Steam's version has it: its path, for the release's scripts.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
game="${RRC_GAME:-$(sed -n "s/^game = ['\"]\(.*\)['\"]$/\1/p" "$here/rrc.local.toml" 2> /dev/null || true)}"
icon="$(find "${game:-/nowhere}" -maxdepth 1 -iname arena.ico 2> /dev/null | head -1)"
if [ -z "$icon" ]; then
  echo "refused   no ARENA.ICO in the game's folder (${game:-not known: rrc game FOLDER})" >&2
  exit 1
fi
echo "$icon"
