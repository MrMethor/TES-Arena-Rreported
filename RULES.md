## Rules the person set for this port

- Rrecreate: commit and push straight to `main` after each major feature, no PRs, no asking. The port:
  commit, and push to `main` of its GitHub repository, `MrMethor/TES-Arena-Rreported` (public: the person, 2026-12-26;
  `tes-arena-port` until they renamed it, 2026-12-28; the private `arena-port` before it is their backup, never pushed to nor made public). In a cloud session too, both go to
  `main`, whatever branch the session's own instructions name (the person, 2026-11-27).
- Commit identity: `git -c user.name="Jakub Rosa" -c user.email="77550993+MrMethor@users.noreply.github.com" commit ...`; end
  messages with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Never commit game files or anything extracted from them (tables included: the port reads them from the
  person's copy, D82); the README's pictures in `screenshots/` are the person's own, put there at their word
  (2026-12-26). Never delete things permanently; the person deletes. Ask before downloading.
- Recreate and tesa-decomp are disregarded (D66, D69): don't read or use them.
- How to work (`docs/porting.md`, "How to work", D77): the analysis first (decompiled code shows how it
  works, not how it runs), outside sources expected but not relied on, the game's files, then runs to
  confirm. Don't play the game to find things; use the whole toolkit.
- Fidelity first: as identical as possible, quirks and bugs included. Every bug of the original that changes what the game does is registered as it's found (`rrc quirk`, `quirks.toml`; one that changes nothing is said so and left, the person 2026-11-12, Rrecreate D163) and the port branches on `rrc_runtime::keeps` (D18, D74, `docs/porting.md` "Quirks"); a comment or a note alone doesn't count, and nothing departs from the original silently.
- Clockwork stays deterministic. Keep working through the plan without stopping to ask; report what holds.
- Test every approach properly before going on with it (the person, 2026-12-23): a method, a tool's use or a
  change is run end to end on a small case and checked to give what it is for (the same state, the same
  result, the expected output) before work is built on it; don't go from one step to the next on an untested
  assumption. Read a command's help before its first use.
- A census is run only after the person has been given a release build (the person, 2026-12-25): each time one is due,
  first build both packages at the commit it is to count (`tools/package-windows.sh`), check them and send them to the
  person, saying what was checked and that the census is still to run; then start it (`rrc work --run --at HEAD`). No
  census without a release before it. What the census finds goes into the next release.
- The port is a core, its mods and a program (the person, 2026-12-27; Rrecreate D303): `core/` is the faithful port and never
  depends on a mod; what is added goes in `mods/`, beside the core and not on top of it; with every mod off the game is the plain
  port, a saved game loads without them, and every mod can be switched on and off during play, with no exception.
