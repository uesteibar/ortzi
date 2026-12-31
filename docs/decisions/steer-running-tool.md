# Decisions · steer-running-tool

- **A steer is read at once.** It goes out as `session.redirect`, as in the official app. With `session.steer` the bot read it only when the running command ended, which can take ten minutes, and nothing on the screen said so.
- **A command that runs is not stopped.** The gateway moves it to the background, and the bot hears when it ends. This holds for the terminal only: any other tool still ends first.
- **A steer while the bot writes ends the reply there.** What was written stays above the steer, and the bot answers below it. Before, the bot wrote the whole reply first.
- **`session.steer` stays as the second try.** Between two steps of a turn, and before the bot is up, the gateway has nothing to redirect. It then keeps the text for the next step.
- **Text that arrives while the steer is on its way goes above it when the gateway takes the steer.** The stored rows have it there.
- **Steers that the bot read together become one bubble when the turn is stored.** The gateway keeps one row for them. They were shown as "Not sent" although the bot had read them.
