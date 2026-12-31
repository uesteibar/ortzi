# Skills by "/"

- **The list is matched in the core from `commands.catalog`.** `complete.slash` ranks on the gateway
  with one call for each key, and mixes commands into the skills.
- **Skills only.** Commands run when he types them, and are not listed.
- **A skill or a command waits during a turn.** A steer reaches the bot as bare text and loads
  nothing. Other text that starts with "/", a path or an unknown name, still steers.
- **A command that the gateway answers itself is told by its events,** not by its name or its
  answer: no delta, no usage, no saved turn. Both versions end it so.
- **The quiet line lives on the device.** The gateway stores neither the command nor the answer, so
  the line is gone when the app closes. When the rows are written anew (`/compress`), the line that
  stood at the end stays at the end, and older ones go with their rows.
- **`/plan` and `/learn` read as he typed them.** The core takes his words from between the fixed
  parts of the gateway's prompt. A prompt of another shape shows whole. `/init` is not read back.
