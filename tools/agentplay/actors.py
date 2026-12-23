#!/usr/bin/env python3
"""The enemies' records (actors[15..22]): position, state, flags, and distance from the player."""
import json, os, subprocess, math
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CW = os.path.join(os.path.dirname(REPO), "Rrecreate", "target", "release", "clockwork")
PORT = os.environ.get("AGENTPLAY_PORT", "4000")
def ask(*ops):
    out = subprocess.run([CW, "ask", "--port", PORT, *[json.dumps(o) for o in ops]], capture_output=True, text=True)
    return [json.loads(l) for l in out.stdout.splitlines() if l.startswith("{")]
d = ask({"op": "read", "ranges": [{"at": "+3C4B3", "len": 644}, {"at": "+47462", "len": 6}]})[0]["data"]
b = bytes.fromhex(d[0]); p = bytes.fromhex(d[1])
px, py = int.from_bytes(p[0:2], "little"), int.from_bytes(p[4:6], "little")
for i in range(15, 23):
    r = b[i * 28:(i + 1) * 28]
    u = lambda o: int.from_bytes(r[o:o + 2], "little")
    x, y, flags = u(0), u(4), u(15)
    if x == 0 and y == 0 and flags == 0:
        continue
    print(f"actor {i}: at {x},{y} cell {x // 128},{y // 128} state {r[12]:02X} frame {r[13]:02X} flags {flags:04X} data {u(18):04X} dist {int(math.hypot(x - px, y - py))}")
