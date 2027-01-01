# Decisions · kept-roster

## The core

- **A start with a kept roster is the gap of a return** (`connection-return.md`): the same state, signs, held orders and end. There is no second mechanism.
- **`online` waits for a listing, not for the greeting.** What he did in the gap goes out then: only a listing says that a session or project still has a place, and where a project's folder is.
- **Greeted but not listed when the three seconds end is `connecting`,** and what he asked for waits on.
- **The kept roster does not count as the first listing.** The start time, what was read and the marks are as on a start without it.
- **Only what the gateway listed is written.** A conversation that came from the file is written again only once a listing has it.
- **The folder of a new session in a project is read when the order goes out,** not when he sends it.
- **One file per app, not per gateway.** It says which gateway and user it is of, as a hash. Another one is no file, and the next write takes its place.
- **A bot's picture is kept with its content.** A face names it by id only (`pictures-by-id.md`), and a start must show it before the gateway answers. It is at most 512 KiB for each bot.
- **Written beside and renamed, mode 0600, outside the core's lock,** at most every 2 s and when the core is dropped. An unchanged roster is not written.
- **A pause writes it too,** as no timer runs from then on and the app can be killed. What the events of a pause bring is written once he is back.
- **A pause or a wake before the first listing keeps the start a return:** what he asks for waits, as it does after a listing.
- **Letting a chat's rows go (`lighter-gateway.md`) does not take it out of the file.**

## The shells

- **A shell that finds its open chat gone from the roster asks for it once more** and leaves only when it is refused.
- **Gone, it gives way to what is nearest:** the bot's chat on the Mac, Home on the phone.
- **"Loading…" stays while the core may still get there** (`returning`, `connecting`). The sentence about the gateway shows only while `offline`.
- **The phone deletes the file on Disconnect also when it holds no core yet** (`forgetKeptRoster`), and again behind a core that came too late, which writes as it closes.
