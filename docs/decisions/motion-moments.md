# Decisions · motion-moments

## The core

- **The core names the rows that came live** (`Conversation.came`, `cameChanged`): his message sent from this device (a steer too), the receipt of his answer here, and the "Worked" line of a turn that ends, while the chat is open. The opening snapshot, older pages, the rest of a long history and what came while the chat was closed are history. A patch alone cannot say it: the rest of a history also comes as `itemsInserted`, at the end of an empty snapshot.
- **It is named before its row comes**, in its own patch, and is cleared when the chat opens again.
- **A sign-in is the shell's:** the core starts the same way at a start and after the Connect screen, so each shell keeps the one fact "he signed in on Connect in this run". The demo from Connect counts.

## The shells

- **A row moves once, the first time it is drawn, and only at the end of the chat.** Further up nothing moves; a row that comes back into view stands still.
- **A fold or an exit moves only when he opens or closes it** while it is drawn, not when its row comes back into view or the chat changes.
- **The next card of a series only fades in:** the smallest fit that the demo allows; its room changes at once.
- **Mac:** what leaves is a copy that stays where it stood, takes no press, focus or reading, and goes when its motion ends; React has already taken the real one away, so input never waits. A row of the transcript moves inside its slot, never the list's own transform, and the gap above it opens and closes with it.
- **Mac:** the status line of a turn that ended keeps its slot while it goes, so the reply under the "Worked" line does not jump.
- **Reduced motion** (`prefers-reduced-motion`, the phone's animator scale 0) makes every one of them instant.
- **Phone:** a row that came is the core's `came` together with the pending rows that the phone matched to their message. A row that leaves stays drawn while it goes and takes no press.
- **Phone, gaps the demo left open** (the owner approves looks): the "/" list comes in as on the Mac (140 ms from 0.97, from its lower left); the snackbar comes up 6 dp in 200 ms; the spinner of a save shares the icon's place; a fold's fade follows its height; on Home, section headings and pinned rows join the cascade after a sign-in.
- **Tokens:** the phone's `OrtziMotion` gains `QUICK_MS` (120, what leaves and icon swaps) and `FOLD_MS` (220); the Mac's `motion.ts` names `T1_MS`, `T2_MS` and `FOLD_MS` from `--t1`, `--t2` and the fold of the request card.
