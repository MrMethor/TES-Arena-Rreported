# Loops and ticks

## The 3D world: `world_loop` (ACD.EXE+0A26F)

The loop of the 3D view: the cell session's play runs in it (presumably towns and the wilderness too). One
pass:

- the loop top (+0A2AC) copies `timer_count` into `pass_start_count` (+0A2B7), then steps through the pass,
  setting `world_loop_step` to 0, 1, ... 0xE and calling `profile_mark` (a bare RET) with AX = 0x64..0x70
  between the steps;
- at the end it waits until `timer_count` passes `pass_start_count` (+0A428), and a second time unless
  `47D9A & 0400` (+0A431..+0A444): a pass takes at least one or two timer ticks;
- after the wait it counts `world_frame_count` (+0A446), clears two tables (`clear_pass_tables`, +0C019) and
  goes round again unless `47D98 & 0080` (+0A453), which leaves the loop (+0A45D).

**Sync point `play` at +0A446**, where the wait is over (D47). Nothing between it and the loop top reads input.

Timing: `timer_count` (ACD.EXE+3BB51) counts INT 08h at 18.2 Hz (`timer_interrupt`, +0018B, chained to the
BIOS). In Clockwork the passes are CPU-bound: about 4 timer ticks each (`cell`: 176 passes in the last ~45 s).

## Inputs (`rrc inputs cell --from-ms 340000`)

- `timer_count`: written by `timer_interrupt` only.
- `key_down` (ACD.EXE+466B5, 128 bytes): `keyboard_interrupt` (+0718A) sets `key_down[scan]` to FF on a press
  and 00 on a release (left shift is mirrored at +0C).
- `key_queue` (ACD.EXE+46646, 111 bytes): `keyboard_interrupt` also queues translated keys: overflow flag
  +AC46, write pointer +AC48, end +AC4A, ring +AC4C..+ACAF, count +ACB0, E0 flag +ACB2, last scan code +ACB4.
  The program takes keys from it.
- the mouse: INT 33h, 232 calls in 22 s of play.
- Not declared: INT 70h (the RTC, IRQ 8) has a handler at +1055C that writes ACD.EXE+45144.. and +4B46E..+4B4BC,
  which code at +65xxx (a loaded driver) writes too. It looks like the sound system (the music and digital
  sound drivers); not gameplay so far.

## Late reads (`rrc record cell`)

175 of 176 ticks read `timer_count` after it changed since the sync point, at **+04BB9** in ACD.EXE+0481E
(called through +0A8EF from `world_loop`): `if (timer_count - [884A] >= 90) { [884A] = timer_count;
call +0142D(1) }`, an action every 90 ticks (~5 s). By then rendering has moved the clock on by about three
ticks (`rrc watch cell timer_count --tick 150 --ticks 1 --reads`). How far it moved depends on how long the
original's rendering took, which the port can't compute, and no sync point can cover it: the loop top and the
wait read the clock too. The trace keeps what each such read saw (Rrecreate D68; `rrc trace cell --tick 150`:
`timer_count` 1013 at the tick, 1016 at +04BB9), and the port reads the clock there with
`tick.inputs.at_site("ACD.EXE+04BB9")`, and at +04BC5 (the read that keeps the new time, 7 ticks of `cell`)
with `at_site("ACD.EXE+04BC5")`.

Keys pressed during a pass are read late as well (`key_down` at +286ED in 6 ticks, +28737 in 4): with passes
of ~220 ms, a key often lands mid-pass. The port reads those with `at_site` too.
