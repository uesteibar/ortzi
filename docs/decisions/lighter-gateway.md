# Decisions · lighter-gateway

The rules are in `docs/architecture.md` and `docs/seam.md`. These are the choices behind them.

## Taking up and letting go

- **A new connection lets go at once** of what is not in use: it is attached no more, so what is held of it can be out of date.
- **A look for what to let go runs every minute,** so a conversation goes after 10 to 11 minutes.
- **A request on screen keeps its conversation.** What was asked of the gateway for a conversation before it was let go is dropped when it arrives.
- **Only what was taken up is let go.** Rows that the listing read of a conversation that was never opened stay, as before.
- **`session.detach` is not used.** Stock 1.0.5 has it. A session that was let go changes nothing here, so a detach would only save traffic. It is a follow-up.
- **A line that still works keeps no step.** No end of one is heard any more. The times and failures of the turns that were watched stay with the chat.

## The pause

- **What an event asks for is left for the resume:** the rows and the marks. A lost link drops it, as the next connection reads what is in use.
- **A link lost while paused stays `returning`** until he asks for something or comes back. What he asks for dials once, through the usual gap.
- **A `resume()` without a `pause()` is a `wake()`.**
- **A step that ends while paused leaves the status line at once,** so that no timer starts for a line that nobody reads.
- **The phone pauses a core that is made while the app is away,** such as for a share.
- **The Mac goes by the visibility of the page,** not by its focus.

## Reading the roster

- **`projects.changed` reads all bots:** the gateway always sets `full_refresh` on it, although it names `profiles`.
- **Full is full:** while the listed rows of all bots are 500 or more, every change reads the listing of all bots. A bot that is new, or whose bot chat is new, is read along.
- **The poll still asks one bot after the other,** as `first-roster` decided.

## Writes

- **A read mark, a pin, a name and an archive do not take the session up.** They go one at a time, and a refusal for old numbers is tried once more with the gateway's.
- **Idle REST connections are held for 4 seconds,** less than the gateway keeps them, so one client can stay for the life of the engine and no call goes out on a dead connection.
