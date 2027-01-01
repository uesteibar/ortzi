# Decisions · time-on-screen

- **The usual spot wins while he can see it.** A reply's time stands at its top, that of his own message at its middle. Only a spot outside what he sees moves, to the nearest visible edge of the message, 8 dp (phone) or 8 px (Mac) inside it. The owner decided the rule and the gap on 2027-01-01.
- **What floats over the transcript is not room.** Phone: Go to bottom and the notice bar at the bottom. Mac: the find bar, Go to bottom and the list of skills over the composer. Bars, composer and keyboard stand beside the transcript, not over it. On the Mac a floating thing counts only where it crosses the time's column.
- **A message with too little in view beside a floating control shows no time.** The time never leaves its message and never stands under a control.
- **The Mac moves the time from code, not with `position: sticky`.** The rows of the virtual list are placed by transforms, which sticky positioning does not follow, in WebKit least of all.
