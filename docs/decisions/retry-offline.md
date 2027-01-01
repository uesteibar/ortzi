# Decisions · retry-offline

A "Retry" button on the offline strip (`design.md`, "The connection").

## The core

- **A press is the gap of a return** (`connection-return.md`): the state is `returning`, for at most the same 3 s, and what he does waits, goes out in order and fails in the same way. `Connection.retry` (`offered`, `trying`) is the only thing that is new. So nothing that reads `returning` or `offline` had to change, and a shell that draws no button behaves as before.
- **The core says whether a press can help.** No button after a refused token or password (dialing has stopped), and none while the gateway asks to wait before another sign-in: the core holds the sign-in off for a minute, so a press could not get in. Every other reason keeps the button: the gateway cannot be reached, the connection was lost, an address that is wrong, a gateway that wants a password, a refusal of another kind. Some of these a press cannot fix by itself, but what is behind the address can change while the app is open.
- **A try that fails at once does not end the press.** "Connecting…" that flashes and goes would look as if nothing happened.
- **A press is not ended by a `wake`,** and a second press does not start the 3 s again.
- **A press on a connection that a `wake` just made `returning` is a press.** The window's focus can reach the core before the click does.
- **A pause ends a press** with what would be said when its time is over: paused, no timer runs, and "Connecting…" must not stay. Except when something waits for the gateway, as in any gap.
- **A press ends with what the try said.** A gateway that is still starting gives "Connecting" with that reason, as it does without a press.

## The shells

- **While it tries, the strip says it and the small sign does not show.**
- **Phone, no bots yet:** the empty place says "Loading bots…" during a press, not "No bots on this gateway".
- **A chat that is not loaded** says "Loading…" during a press, as in the 3 s after a loss.
- **Mac:** the ring of the strip has the values of the approved prototype (1.5 px, `#d6d6d6`), not those of the small sign.
- **Phone:** the ring is that of "Connecting…" as the strip had it. The strip grows only with a font so large that 48 dp does not hold its line.
