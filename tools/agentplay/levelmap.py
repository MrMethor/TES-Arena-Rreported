#!/usr/bin/env python3
"""Read the level's map from the serve's machine: 50 x 50 words, print it (north up, west left)."""
import json, os, subprocess, sys
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CW = os.path.join(os.path.dirname(REPO), "Rrecreate", "target", "release", "clockwork")
PORT = os.environ.get("AGENTPLAY_PORT", "4000")
def ask(*ops):
    out = subprocess.run([CW, "ask", "--port", PORT, *[json.dumps(o) for o in ops]], capture_output=True, text=True)
    return [json.loads(l) for l in out.stdout.splitlines() if l.startswith("{")]
def grid(n=50):
    d = ask({"op": "read", "ranges": [{"at": "+49206", "len": 2}]})[0]["data"][0]
    seg = d[2:4] + d[0:2]
    rows = ask({"op": "read", "ranges": [{"at": f"{seg}:{y * 256:04X}", "len": n * 2} for y in range(n)]})[0]["data"]
    return [[int(r[i * 4 + 2:i * 4 + 4] + r[i * 4:i * 4 + 2], 16) for i in range(n)] for r in rows]
def char(v):
    hi = v >> 8
    if v == 0: return "."
    if 0x18 <= hi <= 0x1D: return "#"
    if hi in (0xB0, 0xBE) or (hi & 0xF0) == 0xB0: return "D"
    if hi in (0x80, 0x82): return "f"
    return "?"
if __name__ == "__main__":
    g = grid()
    px, py = (int(a) for a in sys.argv[1:3]) if len(sys.argv) > 2 else (-1, -1)
    print("   " + "".join(str((x // 10) % 10) for x in range(49, -1, -1)))
    print("   " + "".join(str(x % 10) for x in range(49, -1, -1)))
    for y in range(50):
        print(f"{y:2} " + "".join("@" if (x, y) == (px, py) else char(g[y][x]) for x in range(49, -1, -1)))
    others = sorted({v for row in g for v in row if char(v) == "?"})
    print("other values:", " ".join(f"{v:04X}" for v in others[:30]))

def path(g, start, goal, n=50):
    from collections import deque
    ok = lambda v: char(v) in ".fD" or v == 0x0F0F
    prev = {start: None}
    q = deque([start])
    while q:
        c = q.popleft()
        if c == goal:
            break
        x, y = c
        for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if 0 <= nx < n and 0 <= ny < n and (nx, ny) not in prev and ok(g[ny][nx]):
                prev[(nx, ny)] = c
                q.append((nx, ny))
    if goal not in prev:
        return None
    out, c = [], goal
    while c:
        out.append(c)
        c = prev[c]
    return out[::-1]

def corners(p):
    # The cells where the route turns, and its end.
    out = []
    for i in range(1, len(p)):
        if i == len(p) - 1 or (p[i + 1][0] - p[i][0], p[i + 1][1] - p[i][1]) != (p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]):
            out.append(p[i])
    return out

def floor(n=50):
    d = ask({"op": "read", "ranges": [{"at": "+486D0", "len": 2}]})[0]["data"][0]
    seg = d[2:4] + d[0:2]
    rows = ask({"op": "read", "ranges": [{"at": f"{seg}:{y * 256:04X}", "len": n * 2} for y in range(n)]})[0]["data"]
    return [[int(r[i * 4 + 2:i * 4 + 4] + r[i * 4:i * 4 + 2], 16) for i in range(n)] for r in rows]

def dry_path(g, fl, start, goal, n=50):
    # As path, with the water's floor (EDxx) left out but for the start.
    g2 = [[(0x1818 if (fl[y][x] >> 8) == 0xED and (x, y) != start else g[y][x]) for x in range(n)] for y in range(n)]
    return path(g2, start, goal, n)

def solid_test():
    # The port's cell_shape (ACD.EXE+0FB3A's shapes): which cells block a walk at the ground. Raised blocks and
    # diagonals count as blocking (a route keeps off them).
    rec = bytes.fromhex(ask({"op": "read", "ranges": [{"at": "+4879E", "len": 790}]})[0]["data"][0])
    base = int.from_bytes(bytes.fromhex(ask({"op": "read", "ranges": [{"at": "+47D8E", "len": 2}]})[0]["data"][0]), "little")
    def solid(v):
        if v == 0:
            return False
        lo, hi = v & 0xFF, v >> 8
        if v & 0x8000 == 0:
            return True
        k = v >> 12
        if k == 0x8:
            if v & 0x200:
                return False
            i = (lo + base) * 5 + 3
            return i < len(rec) and rec[i] & 1 != 0
        if k == 0xD:
            return True
        if k == 0xA:
            return v & 0x100 != 0
        if k == 0x9:
            return v & 0x100 == 0
        if k == 0xB:
            return v & 0xF00 == 0
        return False
    return solid

def route_cells(start, goals, n=128):
    # Breadth first over cells neither solid nor water; the shortest to any goal.
    from collections import deque
    g, fl = grid(n), floor(n)
    lim = int.from_bytes(bytes.fromhex(ask({"op": "read", "ranges": [{"at": "+486CE", "len": 2}]})[0]["data"][0]), "little")
    solid = solid_test()
    free = lambda x, y: not solid(g[y][x]) and fl[y][x] < lim
    prev = {start: None}
    q = deque([start])
    while q:
        c = q.popleft()
        if c in goals:
            out = []
            while c:
                out.append(c)
                c = prev[c]
            return out[::-1]
        x, y = c
        for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if 0 <= nx < n and 0 <= ny < n and (nx, ny) not in prev and free(nx, ny):
                prev[(nx, ny)] = c
                q.append((nx, ny))
    return None
