# A reply that comes in one burst

Decided by the owner on 2027-01-01, from three demos: paced, with a soft edge. The rules are in `docs/design.md`, "Chat".

## Why

A provider can hold the text that follows a tool result and then send all of it at once. The core passes it on as many patches in one moment, so the whole reply appeared at once.

## How

- The shells do it; the core does not change. It is how a shell draws text that it already has.
- The Mac (`desktop/ui/src/core/reveals.ts`) and the phone (`android/…/Reveals.kt`) hold the same rules, each under unit tests with a fake clock. A change to one needs the other.
- The shell hears every patch, also when it applies a batch of them at once: else a reply that begins and ends within one batch would look like history.
- One linear rate from the shown point to the new end, worked out again each time text arrives. The shown point moves to the end of a word.
- The edge is counted in characters of the markdown and applied to the words as drawn.
- Only the reply that is coming in parses its markdown per frame, past the cache.
- On the Mac the list draws again at each step of a reveal and measures its rows before the frame is painted, as for a stream: else the rows below stand over the growing reply until the browser reports its new height.

## Scrolling

- At the end of the chat the view follows, as it follows a stream.
- Further up, a reply that is growing keeps its upper edge. The Mac stops the list from adjusting the scroll for its size; the phone asks the list to hold the item above it.

## Limits

- A word ends at white space only, so text in a script without spaces comes in at its spaces and breaks.
- List bullets, numbers and the grey behind inline code are not faded.
- On the phone a code block that is still coming in starts its copy check and its sideways scroll anew, as before, and a finger that is dragging is not moved.
