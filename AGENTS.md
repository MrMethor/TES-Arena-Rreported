# arena: a port made with Rrecreate

In a Claude Code cloud session (`CLAUDE_CODE_REMOTE` is `true`), first run `bash tools/cloud-setup.sh` and put
`../Rrecreate/target/release` on `PATH` (`notes/cloud.md`: how a session works there step by step, what it can't do
and the ways around it, what it costs, the person's rules from their PC).

Before anything else, and again whenever your context is summarised, run in this folder:

- `rrc rules`: the playbook's rules and this port's own (`RULES.md`), as they are written;
- `rrc status`: where the port stands and the next step.

**The first rule:** every bug of the original that changes what the game does is reproduced in the port and has a
switch, so that both the bug and its fix can be had. Register each the moment it is found (`rrc quirk NAME --at ID
--what TEXT --fix TEXT`) and branch on it (`rrc_runtime::keeps`). Every one, with no exception: a bug left out or
fixed by accident can't be found again by any comparison, and can cost the whole port. A bug that changes nothing the
game does (a value nothing reads, a drawing slip the game goes on the same through) is said so and left.

**The second rule:** the port plays the same as the original, at full performance. A pause or a transition the game
meant lasts as long as the original's, and its passes in the world come at the rate of the game's own wait between them,
found on a much faster PC (D279), not that of a recording; what only the old PC was slow at (loading, drawing) takes no
time. Which is which is measured (`rrc pace`), never guessed, and checked by playing the port (`rrc compare SESSION
--played`): a match in every field, frame and sound doesn't show it.

Then work by the playbook, Rrecreate's `docs/porting.md`: one workflow for every port, in stages, each done when the
toolkit says so. Where the work stands is what `rrc status` says, never what a note says; `notes/` holds what was
learned about the game and why. A session of work ends with `rrc check` passing and a commit. The game's files are
never committed, nor anything extracted from them.
