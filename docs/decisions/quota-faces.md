# Decisions · quota-faces

The owner asked for a cleaner quota tally and approved a drawing of it (2027-01-01): "With all the bot
names it's super busy. We can use the bot avatars instead, semi stacked." and "Use color coding to
indicate which ones have lots of leeway and which ones are mid or tight."

- **Colour replaces "greys only" for the tally and the meter.** Amber from 50 % used, red from 75 %.
  Magenta still means only "needs you".
- **The bold percent moved from 80 to 75,** so that bold and red say the same moment. This changes the
  threshold that `quota-used.md` kept. The reset time is still bold at 100 %.
- **An old reading has no colour,** as it may not be so any more. Its percent stays bold from 75 %.
- **The core decides both rules.** A limit and a login carry their level, and a login that is told apart
  by bots carries the faces to draw and the number of the others. The shells only paint.
- **Faces stand only where bot names stood.** An account with a label of its own stays text, and a
  provider with one login shows neither. The names stay in the view model for the screen reader, the
  press that shows them and the CLI.
- **The meter's bar takes the level of the block's `used`,** which leaves out a limit of one model.
  A block can have a red row and an amber bar.
- **On the phone a line with faces is a little taller** than a line of words: 22 dp, the faces, against
  about 19 dp. The other lines stay as they were.
