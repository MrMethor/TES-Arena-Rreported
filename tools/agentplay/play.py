#!/usr/bin/env python3
"""The agent's own play of the original in a Clockwork serve, stepped as a player would: look, act, run on.

Start the machine first: ../Rrecreate/target/release/clockwork serve --port 4000 (AGENTPLAY_PORT for another).

play.py load                      the machine at power-on (rrc.toml's [original], rrc.local.toml's game), "start"
play.py step MS [+DT:INPUT ...]   inputs at now+DT (ms, at least 1), then run MS more; a screenshot (now.png)
play.py look                      a screenshot of now
play.py snap NAME | back NAME     a copy in memory, or back to it (the inputs after it dropped)
play.py face ANGLE                turned exactly to ANGLE (keys to within 17, then the mouse in a side zone)
play.py leg X Y                   along one axis to X, Y with forward held down, ending in taps; exit 2 if stopped
play.py goto X Y                  straight at X, Y by holds (drifts: prefer legs)
play.py resume SESSION            the play rebuilt from a session cut from it (power-on, its chain's inputs, run
                                  to its end): inputs.log its lines, a snapshot by its name
play.py prove SESSION             a session cut from the play (recorded, --seconds the machine's ms / 1000) is
                                  the play's run: its trace ends at the machine's cycle with its state hash
The lines that worked, with their times from power-on, are kept in inputs.log in order: a session's input
(rrc session add NAME --inputs FILE, or --from SESSION --tick N with the lines after that tick). State and
pictures are in .rrc/agentplay/ (AGENTPLAY_DIR for another). Notes: notes/play.md, "The agent's own play".
"""
import json, os, subprocess, sys, tomllib

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.environ.get("AGENTPLAY_DIR") or os.path.join(REPO, ".rrc", "agentplay")
os.makedirs(HERE, exist_ok=True)
STATE = os.path.join(HERE, "state.json")
LOG = os.path.join(HERE, "inputs.log")
CW = os.path.join(os.path.dirname(REPO), "Rrecreate", "target", "release", "clockwork")
PORT = os.environ.get("AGENTPLAY_PORT", "4000")


def argv():
    original = tomllib.load(open(os.path.join(REPO, "rrc.toml"), "rb"))["original"]
    game = tomllib.load(open(os.path.join(REPO, "rrc.local.toml"), "rb"))["game"]
    return [game, original["program"], *original.get("options", [])]


def ask(*ops):
    out = subprocess.run([CW, "ask", "--port", PORT, *[json.dumps(o) for o in ops]], capture_output=True, text=True)
    answers = [json.loads(l) for l in out.stdout.splitlines() if l.strip().startswith("{")]
    for a in answers:
        if not a.get("ok", True) or "error" in a:
            sys.exit(f"refused: {a}")
    if out.returncode != 0:
        sys.exit(out.stderr.strip() or "ask failed")
    return answers


def state():
    return json.load(open(STATE)) if os.path.exists(STATE) else {"ms": 0, "snaps": {}}


def save(s):
    json.dump(s, open(STATE, "w"))


def shot(s):
    n = s.get("shots", 0) + 1
    s["shots"] = n
    raw = os.path.join(HERE, "raw.png")
    ask({"op": "screenshot", "file": raw})
    out = os.path.join(HERE, "now.png")
    subprocess.run(["convert", raw, "-scale", "200%", out], check=True)
    subprocess.run(["cp", out, os.path.join(HERE, f"shot{n:04d}.png")], check=True)
    d = ask({"op": "read", "ranges": [{"at": "+47462", "len": 6}, {"at": "+47DDA", "len": 2}]})[0]["data"]
    x, y, ang = int(d[0][2:4] + d[0][0:2], 16), int(d[0][10:12] + d[0][8:10], 16), int(d[1][2:4] + d[1][0:2], 16)
    print(f"ms {s['ms']}  shot {n}  at {x},{y} (cell {x // 128},{y // 128})  angle {ang}")


def cache_dir():
    return os.environ.get("RRC_CACHE") or tomllib.load(open(os.path.join(REPO, "rrc.local.toml"), "rb")).get(
        "cache") or os.path.join(os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"), "rrecreate")


def lines_count():
    return sum(1 for _ in open(LOG)) if os.path.exists(LOG) else 0


cmd = sys.argv[1]
s = state()
if cmd == "load":
    a = ask({"op": "load", "argv": argv()}, {"op": "snapshot", "name": "start"})
    s = {"ms": 0, "snaps": {"start": [0, 0]}, "shots": 0}
    open(LOG, "w").close()
    save(s)
    print(a[0])
elif cmd == "step":
    run = int(sys.argv[2])
    lines = []
    for arg in sys.argv[3:]:
        dt, _, what = arg.partition(":")
        assert dt.startswith("+"), arg
        lines.append(f"{s['ms'] + max(1, int(dt[1:]))}:{what}")
    if lines:
        # Alone first: a refused line must not leave the run going on without it.
        ask({"op": "input", "lines": lines})
    a = ask({"op": "run", "until_ms": s["ms"] + run})
    s["ms"] = int(a[-1].get("ms", s["ms"] + run))
    with open(LOG, "a") as f:
        for l in lines:
            f.write(l + "\n")
    shot(s)
    save(s)
    if a[-1].get("stop") not in (None, "ms", "until", "time limit reached"):
        print("stop", a[-1].get("stop"))
elif cmd in ("face", "goto", "leg"):
    import math

    def where():
        d = ask({"op": "read", "ranges": [{"at": "+47462", "len": 6}, {"at": "+47DDA", "len": 2}]})[0]["data"]
        return int(d[0][2:4] + d[0][0:2], 16), int(d[0][10:12] + d[0][8:10], 16), int(d[1][2:4] + d[1][0:2], 16)

    def hold(key, ms):
        # One input line at now+100, then run past its end and a pass to settle.
        line = f"{s['ms'] + 100}:{{hold {key} {ms}}}"
        ask({"op": "input", "lines": [line]})
        a = ask({"op": "run", "until_ms": s["ms"] + 100 + ms + 300})
        s["ms"] = int(a[-1].get("ms", s["ms"] + ms + 400))
        with open(LOG, "a") as f:
            f.write(line + "\n")
        save(s)

    def turn_to(want):
        for _ in range(12):
            x, y, ang = where()
            diff = (want - ang + 256) % 512 - 256  # + : right (the angle grows turning right)
            if abs(diff) <= 6:
                return
            ms = max(200, min(700, int(abs(diff) * 6)))
            hold("right" if diff > 0 else "left", ms)

    def lines_at(pairs):
        # Input lines at now + dt, logged; nothing run.
        ls = [f"{s['ms'] + max(1, dt)}:{what}" for dt, what in pairs]
        ask({"op": "input", "lines": ls})
        with open(LOG, "a") as f:
            for l in ls:
                f.write(l + "\n")
        return ls

    def run_for(ms):
        a = ask({"op": "run", "until_ms": s["ms"] + ms})
        s["ms"] = int(a[-1].get("ms", s["ms"] + ms))
        save(s)

    def fine_to(want):
        # Keys to within 17, then the mouse in a turning zone: 6 game pixels in turns 1 a pass, 10 turn 2.
        for _ in range(40):
            x, y, ang = where()
            diff = (want - ang + 256) % 512 - 256
            if diff == 0:
                return True
            if abs(diff) > 17:
                hold("right" if diff > 0 else "left", max(200, min(700, int((abs(diff) - 8) * 6))))
                continue
            depth = 6 if abs(diff) <= 3 else 10
            gx = 86 - depth if diff < 0 else 235 + depth
            # Released in the zone, and only a pass later moved to the middle: a release in the middle zone is a
            # click on what the view shows there (a citizen talked to).
            lines_at([(100, f"{{mouse {gx * 2} 80 1}}"), (300, f"{{mouse {gx * 2} 80 0}}"), (600, "{mouse 320 80 0}")])
            run_for(800)
        return False

    if cmd == "face":
        print("exact" if fine_to(int(sys.argv[2])) else "not exact")
    elif cmd == "leg":
        # Along one axis to (tx, ty), the key held down throughout (water's climb needs it unbroken).
        tx, ty = int(sys.argv[2]), int(sys.argv[3])
        x, y, ang = where()
        if abs(tx - x) >= abs(ty - y):
            want = 128 if tx > x else 384
        else:
            want = 0 if ty > y else 256
        fine_to(want)
        lines_at([(50, "{keydown up}")])
        run_for(100)
        last, still = None, 0
        for _ in range(400):
            run_for(300)
            x, y, ang = where()
            left = (tx - x) if want == 128 else (x - tx) if want == 384 else (ty - y) if want == 0 else (y - ty)
            d = ask({"op": "read", "ranges": [{"at": "+47462", "len": 6}, {"at": "+47D98", "len": 2}]})[0]["data"]
            z = int(d[0][6:8] + d[0][4:6], 16)
            climbing = int(d[1][2:4] + d[1][0:2], 16) & 0x200
            if left <= 90:
                break
            if (x, y, z) == last and not climbing:
                still += 1
                if still >= 3:
                    print("stopped: no progress")
                    break
            else:
                still = 0
            last = (x, y, z)
        lines_at([(0, "{keyup up}")])
        run_for(300)
        # Short taps, forward or back, to within 12 of the target along the axis.
        stopped = still >= 3
        for _ in range(30):
            if stopped:
                break
            x, y, ang = where()
            left = (tx - x) if want == 128 else (x - tx) if want == 384 else (ty - y) if want == 0 else (y - ty)
            if abs(left) <= 12:
                break
            hold("up" if left > 0 else "down", 150 if abs(left) < 40 else 300)
        x, y, ang = where()
        print(f"leg end {x},{y} cell {x // 128},{y // 128} angle {ang}")
        if stopped:
            shot(s)
            save(s)
            sys.exit(2)
    elif cmd == "goto":
        tx, ty = int(sys.argv[2]), int(sys.argv[3])
        for _ in range(40):
            x, y, ang = where()
            dx, dy = tx - x, ty - y
            dist = math.hypot(dx, dy)
            if dist <= 12:
                break
            want = int(round(math.atan2(dx, dy) * 256 / math.pi)) % 512
            turn_to(want)
            hold("up", max(150, min(2000, int(dist * 6))))
    shot(s)
    save(s)
elif cmd == "look":
    shot(s)
    save(s)
elif cmd == "snap":
    ask({"op": "snapshot", "name": sys.argv[2]})
    s["snaps"][sys.argv[2]] = [s["ms"], lines_count()]
    save(s)
elif cmd == "back":
    ms, n = s["snaps"][sys.argv[2]]
    ask({"op": "restore", "name": sys.argv[2]})
    kept = open(LOG).read().splitlines()[:n]
    open(LOG, "w").write("".join(l + "\n" for l in kept))
    s["ms"] = ms
    # The snapshots taken later are off the play's line now.
    s["snaps"] = {k: v for k, v in s["snaps"].items() if v[0] <= ms}
    save(s)
    shot(s)
elif cmd == "resume":
    # The play rebuilt from a session cut from it: power-on, the inputs of its chain (each file's lines are times
    # from power-on) given, run to its end; inputs.log is those lines, so the play goes on from there.
    chain, name = [], sys.argv[2]
    while name:
        session = tomllib.load(open(os.path.join(REPO, "sessions", name + ".toml"), "rb"))
        chain.insert(0, session)
        name = session.get("from", {}).get("session")
    edited = [s["inputs"].rsplit(".", 1)[0] for s in chain if s.get("edit")]
    if edited:
        # A scenario's edits are written by rrc at a tick's sync point, as their types read; inputs alone can't.
        sys.exit(f"resume: {', '.join(edited)} edit the run (a scenario): its inputs alone don't rebuild it; load "
                 "a snapshot of its recording")
    lines = []
    for session in chain:
        for l in open(os.path.join(REPO, "sessions", session["inputs"])):
            if l.strip() and not l.startswith("#"):
                lines.append(l.rstrip("\n"))
    end = round(chain[-1]["seconds"] * 1000)
    # The root's folder as it was recorded (Rrecreate D170), built in the cache by its recording, else the game's.
    import hashlib
    files = chain[0].get("folder", {})
    listed = "".join(f"{p}\t{h}\n" for p, h in sorted(files.items()))
    built = os.path.join(cache_dir(), "folders", hashlib.sha256(listed.encode()).hexdigest())
    run_argv = argv()
    if files and os.path.isdir(built):
        run_argv[0] = built
    print(f"folder   {'the recorded one' if run_argv[0] == built else 'the game folder'}: {run_argv[0]}")
    ask({"op": "load", "argv": run_argv}, {"op": "snapshot", "name": "start"})
    ask({"op": "input", "lines": lines})
    a = ask({"op": "run", "until_ms": end})
    s = {"ms": int(a[-1].get("ms", end)), "snaps": {"start": [0, 0]}, "shots": 0}
    open(LOG, "w").write("".join(l + "\n" for l in lines))
    ask({"op": "snapshot", "name": sys.argv[2]})
    s["snaps"][sys.argv[2]] = [s["ms"], len(lines)]
    save(s)
    print(f"resumed  {sys.argv[2]}: {len(chain)} sessions, {len(lines)} lines, at {s['ms']} ms")
    shot(s)
elif cmd == "prove":
    # A session cut from the play, recorded, ending at the machine's time: its run is the play's when the trace's
    # last line has the machine's cycle and state hash.
    session = tomllib.load(open(os.path.join(REPO, "sessions", sys.argv[2] + ".toml"), "rb"))
    trace = session["trace"]["hash"]
    with open(os.path.join(cache_dir(), "objects", trace[:2], trace[2:]), "rb") as f:
        f.seek(max(0, os.path.getsize(f.name) - 1_000_000))
        end = json.loads(f.read().decode(errors="replace").splitlines()[-1])
    regs, hashed = ask({"op": "regs"}, {"op": "hash"})
    print(f"session  {sys.argv[2]}: ends at cycle {end['cycles']}, state {end['state_hash']}")
    print(f"machine  at cycle {regs['cycles']}, state {hashed['state_hash']}")
    same = end["cycles"] == regs["cycles"] and end["state_hash"] == hashed["state_hash"]
    print("proved   the session's run is the play's" if same else "differs")
    sys.exit(0 if same else 1)
