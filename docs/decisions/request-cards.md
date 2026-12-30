# Decisions · request-cards

Every request that a stock gateway can put to a viewer has a card of its own.

## Core

- **One type for each kind** (`view::Request`): an approval, a question, a secret (a key, the sudo password, a master password, a code), a login, and one that cannot be shown. A shell draws the type and never reads a method name of the gateway.
- **An approval without words is not an approval.** When it does not say what it is for, or offers no answer that Ortzi has, it shows as "waiting for you". The same card stands for every request that Ortzi does not know. Ortzi does not answer it, so another client still can.
- **What only the desktop app of Hermes can do is declined at once** with `-32601`: the tour, the theme, the preview, reading the terminal or the window, the device calls, the plugin calls and the setup steps. The gateway then goes on instead of waiting for its time limit.
- **An answer goes back the way the request came:** a prompt with its `*.respond` call, a question of a set with `clarify.lock`, any other server request with a response frame. The gateway does not confirm a response frame, so the core reads the session again and brings the card back when the request is still open.
- **`clarify.lock` names no session.** The gateway refuses the call when it does.
- **A set of questions is shown one at a time**, with its place ("1 of 3"). One that another client answered is passed over. Ortzi does not declare `clarify_batch` for its own messages, so it gets a set only when another client started the turn.
- **A card stays until its request settles**, also when the session is read again, so what he types in it is not lost.
- **An approval of scheduled jobs shows every job and allows every one that it shows.** He cannot allow only some of them.
- **An edit of a file shows its path and the changed lines** with three lines around them. 1.0.5 sends only the name of a guarded file, so there the card has only that.
- **Not shown:** `why`, `runs_on` and `boundary`, which 1.1.2 adds to an approval, and the time that is left.

## Values

- **A value has a type of its own** (`Secret`). It has no text form for a log, and an error about it does not repeat it. It goes from the masked field through the core to the gateway, and is in no view model, draft or stored file.
- **The composer never answers a card that asks for a value.** Its text is queued, as under an approval.
- **A card that asks for a value has the cursor while the composer is empty**, and the composer gets it back when the card goes. Otherwise a key that he types or pastes as the card comes would go to the bot. Nothing but his own press or Tab puts the cursor into the empty composer meanwhile. The phone does the same without opening a closed keyboard.
- **An empty value is refused.** For the gateway it means "skipped", so only Skip sends it.
- **Android opts the masked fields out of autofill**, so no password manager offers to save a sudo password.
- **The recorded fixtures hold `<value>`** in place of what was typed on the rig.

## Cards

- **Desktop has no second field for "Another answer".** The composer directly below the card already is that field for a question. On the phone the field is in the card, as before.
- **A tall card scrolls inside itself**, at most 60% of the window. In a low window, or beside an open list of running tasks, it gives way first, so the composer stays whole. On desktop what answers it stays in sight. On the phone only the actions of an approval do: with the keyboard open there is no room for more, and the field that he types in scrolls into view.
- **Two receipts beside those of the mock:** "Code sent" and "Login sent".

## Rig

- **No rig runs the real `sudo` or a real password manager.** Stand-ins are first on the `PATH`, and the processes run with `no_new_privs`. See `docs/rig.md`.
- **The fixture backend brings each card on a message** such as `ask key`, so both apps can test them without a gateway. Its sample conversations did not change.
