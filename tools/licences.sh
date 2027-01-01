#!/usr/bin/env bash
# The licences that go with a build of the port, each a text in a folder: what its program links, and the sound font it holds.
#
#   licences.sh INTO PACKAGE TARGET WHAT    (WHAT: what the texts call the program, as arena.exe)
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
rrecreate="$(dirname "$here")/Rrecreate"
into="$1" package="$2" target="$3" what="$4"
mkdir -p "$into"
# Where the source of a crate it links is, its licence in it.
crate() {
  (cd "$here" && cargo metadata --format-version 1 --quiet | python3 -c '
import json, os, sys
m = json.load(sys.stdin)
print(next(os.path.dirname(p["manifest_path"]) for p in m["packages"] if p["name"] == sys.argv[1]))' "$1")
}
# Each crate it links, and that one's licence.
(cd "$here" && cargo tree -p "$package" --target "$target" -e normal --prefix none -f '{p} {l}' --quiet) \
  | sed 's/ (\*)$//; s/ (\/[^)]*)//; s/ (proc-macro)//' | sort -u > "$into/crates.txt"
cp "$rrecreate/LICENSE" "$into/rrecreate-MIT.txt"
cp "$(crate nuked-opl3)/LICENSE" "$into/nuked-opl3-LGPL-2.1.txt"
cp "$(crate oxisynth)/LICENSE" "$into/oxisynth-LGPL-2.1.txt"
tr -d '\r' < "$here/mods/sound/GeneralUser-GS-LICENSE.txt" > "$into/GeneralUser-GS.txt"
printf '%s\n' \
  "$what is built on Rrecreate's runtime and platform, MIT (rrecreate-MIT.txt):" \
  "https://github.com/MrMethor/Rrecreate, commit $(git -C "$rrecreate" rev-parse --short HEAD)." \
  "" \
  "Its music has two sounds:" \
  "- General MIDI: the sound font GeneralUser GS 2.0.3 by S. Christian Collins (GeneralUser-GS.txt), cut down to the" \
  "  instruments the game's songs use, played by OxiSynth 0.1, LGPL 2.1 (oxisynth-LGPL-2.1.txt):" \
  "  https://github.com/PolyMeilex/OxiSynth." \
  "- Sound Blaster: Nuked OPL3 in Rust, nuked-opl3 0.1, LGPL 2.1 or later (nuked-opl3-LGPL-2.1.txt):" \
  "  https://github.com/tgies/nuked-opl3-rs." \
  "" \
  "crates.txt has every crate it links, each with its licence." \
  > "$into/README.txt"
