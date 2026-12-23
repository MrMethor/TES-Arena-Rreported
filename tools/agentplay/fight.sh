#!/bin/bash
# fight.sh ACTOR [MAX]: swing (the right button dragged down) until actors[ACTOR] is a corpse (state C5, frame 02, twice).
cd "$(dirname "$0")"
n=${2:-10}; dead=0
for i in $(seq 1 $n); do
  python3 play.py step 1300 "+0:{mouse 320 40 2}{mouse 320 70 2}{mouse 320 110 2}{mouse 320 110 0}" >/dev/null
  line=$(python3 actors.py | grep "^actor $1:")
  echo "swing $i: $line"
  if echo "$line" | grep -q 'state C5 frame 02'; then dead=$((dead+1)); [ $dead -ge 2 ] && { echo dead; exit 0; }; else dead=0; fi
done
echo "not dead after $n"
