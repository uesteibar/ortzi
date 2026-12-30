# Decisions · getting-around

- **The history is view state of each shell.** The desktop keeps it in the UI's store, the phone in `OrtziState`. It is about what one screen showed during one visit, so the core has nothing to order or keep. It is gone after a restart, a sign-out or a gateway change.
- **Keyboard layouts.** ⌘ with a typed `[` or `]` counts, also when Option was needed for it. ⌘ or Ctrl with a physical bracket key, without Option or Shift, also counts, unless the key types a text-size key (`+ = - _ 0`) or the character of another shortcut (`? / .`). Some layouts type `/` there. Ctrl+Alt is AltGr and is not matched.
- **Gone places are skipped, not deleted**, so a session that comes back with Undo is a place again. A draft that was left empty is dropped.
- **Sending a draft keeps the forward places.** Opening a draft is a new move and drops them.
- **A draft that the core answers late no longer replaces a place that was chosen after it.**
- **The finder reads keys on its panel, not only on its field**, so Tab keeps working after a click beside a row.
- **⌘. shows and hides the sessions, Esc stops the turn.** The owner chose this; ⌘\ is gone.
- **While a turn runs, a layer goes before the field.** So in the composer Esc ends the edit of a queued message, or closes the running tasks, without leaving the field first.
- **A voice recording does not hear Esc.** Esc during one neither discards it nor stops the turn.
- **The repeats of a held Esc that stopped a turn are dropped**, so the composer keeps its focus.
