# Decisions · phone-signs

- **An avatar is measured once, whatever its kind.** A flat shape and drawn paths are drawn on a small raster to find their visible box, an uploaded picture is read itself. The result is kept by the look of the bot, so a scroll or a new roster measures nothing.
- **A picture in which nothing can be seen falls back like one that cannot be read:** first to the drawn paths, then to the flat shape.
- **An uploaded picture is shrunk by halves to 192 px, with its corners, when it is read.** Shrinking it in one step while it is drawn left rough edges inside it.
- **The hole is cleared in a layer of the picture, and the capsule with its dots has a second layer.** The breath draws only the second one again.
- **The three dots and the "!" stand at the middle of the capsule at every moment.** In the mock they stand at the middle of the wide capsule, so they are outside it for a moment when it closes to the dot.
- **A sign that closes keeps its colour.** In the mock it goes to ink, which is a flash when a request is taken back.
- **The stem of the "!" is a row of circles.** A path of 7 px has rough edges on Android.
- **The name changes its weight at once.** A weight between two weights is a new font for each frame.
- **Every bot row is a sticky header, also when it is closed.** The header of the next bot releases it, so nothing sticks that did not before. The row stays the same one when it opens, so the number can give its place to the chevron in one movement.
- **Earlier rows are drawn over later ones.** A bot that moves up passes over the others.
- **The rows of "Needs you" are rows of the home, each on its part of the tray.** They fade while what is under them slides, in the same 320 ms as a bot that moves up. A tray that grows by itself would move the bots twice.
- **The home starts with an empty row of 1 dp.** A list at its top holds on to its first row, so what comes above the bots comes in sight without a special case.
- **The finder keeps the time next to the sign.** `design.md` gives a row of the finder both.
