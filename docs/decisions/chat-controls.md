# Chat controls: approvals, running tasks, composer focus

Decided on 2026-12-30 while building the three, within what the owner asked.

## Approvals

- **The core holds the rule.** `composer.approvals` says the title, the rows, the one in use and why
  one is disabled. A shell keeps one thing: an Off chosen for a draft.
- **The mode is kept per bot, the switch per chat, and neither is guessed.** Both are unknown, so
  there is no selector, until `config.get` answered. They are dropped with the connection, and the
  switch is read again on each open. `yolo` in `session.info` is ignored: it says `false` after a
  gateway restart while the chat still runs without asking. `approval_mode` in it is taken only for
  a bot whose mode no change is in flight for.
- **A change that fails reads the value back** instead of restoring the old one, so what shows is
  what the gateway holds, also when the answer was lost after the change took.
- **Off, picked in a session of a bot that is Off, changes nothing.** That row is in use already. As a
  choice of the chat it would keep the chat from asking after the bot asks again, and nothing would
  have said so.
- **An Off chosen for a draft does not go along to another bot.** He chose it for the first one.
- **In a narrow window the composer drops its key hint.** With a third chip the row no longer fits in
  the smallest window while he types into a running turn. The buttons beside the hint do the same.
- **Desktop key: `⇧⌘A`.** It was free. The effort chip's popover moved into `ChipMenu`, which both
  use, so they take the same keys.
- **`just rig-restart <name>`** restarts a rig's gateway on its home, for the test of the switch
  after a restart.
- **The phone has one name and one sheet**, decided by the owner on 2026-12-31. Three chips and
  the buttons of a running turn needed two rows of controls. The composer now opens from one row to
  two, and the second holds one row of buttons at any width. The Mac keeps its three chips.
- **One text field in both layouts of the phone's composer.** A custom layout moves it between the
  row and the line above the buttons, so the text, the caret and the focus stay.
- **The phone's sheet says a refused choice too**, and asks before a guarded model, as it covers
  the lines of the composer.
- **The line under the approvals explains a disabled part first**, else the part in use: where to
  change it matters more than what is in use.
- **The core still forgets the approval modes when the connection is lost**, also within the 3 s
  in which the loss is not shown, so the phone's sheet may say "Not read yet" for a moment.

## Running tasks in the header

- **The desktop popover is drawn on `body`**, not in the header: the header drags the window, and a
  press on a row would drag it. Tab out of the list closes it, as a popover.
- **The phone's bottom sheet replaces the tray's sizing rule** (60 % of the room above the
  composer, in `task-full-command.md`). The sheet takes its height from its rows and scrolls.
- **An archived chat keeps its running tasks in the header**, as every chat does. The line that
  `sessions-pin-restore.md` kept above the archived foot is gone with the others.
- **An opened command is sunk grey on the white sheet**, as on the desktop. On the grey tray it was
  white.

## Composer focus

- The desktop composer keeps the ink border and loses the 1 px ring, which the foot cut at the top.
  The phone's composer draws no ring, so it is unchanged.
