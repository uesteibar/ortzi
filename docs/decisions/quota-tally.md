# Decisions · quota-tally

What is left of the quota of each AI provider: the core, the Mac and the phone.

**The core**

- **The source is `model.options`**, which the core asks for anyway. Its answer starts the gateway's read and does not wait for it, so the core asks again after 2 s, and once more 5 s later for the bots that still have a provider with no reading. `picker_usage` goes out only when a row says `on_demand`.
- **`usage_pending` is not read.** 1.0.5 has no such field, and the rule of time ("reading", then "none") works on both versions.
- **An answer without a reading keeps the one before.** It is old after 15 minutes and gone after 6 hours, the longest that the gateway keeps one.
- **A provider that never answered is not waited for again** in later rounds.
- **After the first round the fewest bots that cover the blocks are asked.** When the set of bots changes, the next round asks all of them.
- **The same login on two bots** is found by its limits and reset times, since the gateway gives a single login no id. The higher use of each limit wins.
- **`noteUntilMs` stands beside `note`**, because the core knows no time zone.
- A shape of `usage` that the core does not know is left out and never breaks the model list.

**The Mac**

- **The panel of the foot is drawn in the body of the page.** The foot is sticky, so it is a layer of its own, and a panel inside it is under the sessions column whatever its `z-index`.
- The panel takes the focus when keys or the finder open it. Else Esc would go to the composer.
- It closes when the side or the mode of the column changes.
- With a meter the foot always sticks, so the Ortzi mark and its "Connecting" sign are in sight in a low window too.

**The phone**

- The columns are as wide as their widest text at the font of the system. When the strokes would get under 60 dp they go; when a word of a name or the title does not fit, it takes its own line.

**Where `docs/design.md` leaves it open**

- "left" and "resets" are not shown when no block has a limit.
- One login used by several bots shows no names. Logins of one provider that cannot be told apart by a label show the names of their bots.
