# Recipes found on Arena

Routes found the hard way, for `rrc how WORD` (the playbook's "Recipes, by problem").

| Problem | Route | Cost |
|---|---|---|
| A frame that differs only by the mouse pointer at a screen's first wait | `rrc watch SESSION MEM+<screen pixel> --tick N --chain 6`: the copy that put it there (`+09466`) and its caller; then the same on the buffer's pixel (the copy's source) for who drew it (`+077EC`); the port's step before the box (`pointer_polled`) | two watches |
| A text a code fills that reads as its code (`%nt`) | The handler's address in the port's `unported` note in `port.jsonl` (`a template's code's text (+XXXXX)`); `rrc show ID --listing` | seconds |
| A list the port makes in a town that a transplant inside a building lacks | `rrc peek SESSION --tick N` of the list's pointer and its block; `rrc data` the pointer; `[[carry]]` it `via` the pointer; `rrc work --run` records again (the knowledge changed) | about a second a session |
| A colour a screen's text is drawn in | Who sets DS:9288 before it (the Ghidra export's `DAT_4ba0_9288 =`, then `rrc show ID --listing`); a box's caller often sets it just before (`+1BE40`) | seconds |
| A field that differs in lockstep only (a transplant gives other than the run carried) | `rrc watch SESSION FIELD --tick N --chain 4` for its writer; the table the writer reads (`rrc show` of the writer's code); `rrc peek` of it at the tick and `rrc watch` of its writes at the load; name it and carry or map it (a table with values the port can't make: `[[carry]]`) | a watch and a recording |
| A click that picks nothing (or the wrong flat) from a transplant | Log the port's flats under the click (their rectangles) against the original's `+0C4BB` (`rrc watch SESSION picked --chain 6`); a picture of the wrong size means the wrong file: check the port's own state a transplant doesn't give (the INF's name was one: now `inf_name`, mapped) | a watch and a comparison |
| A far pointer read from the run's memory (a table the code reads through one) | `rrc show @SEG:OFF --session NAME` names its ID (the run loads ACD.EXE at segment 118h, Ghidra at 1000h: never by hand); `rrc show ID --session NAME` the other way (Rrecreate D220) | seconds |
| A frame that differs past a wall's edge on a level's first pass | Who wrote the buffer's pixels there (`rrc watch SESSION ACD.EXE+<buffer pixel> --tick N`): the floor's half and the walls may be drawn with different tables, a task between them putting the fog on (`+0A33E`); the port's frame state is the pass's end, so give the walls their own (`Scene::walls_lit`) | three watches |
