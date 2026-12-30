# Decisions · bot-short-list

- **`BotRow.shortList` holds whole rows, in groups ready to draw.** Ids alone would make the phone join and order them. `sessions.total` is the number of "See all".
- **A session leaves at exactly 24 hours.** "In the last 24 hours" is less than a day old.
- **A session started here counts against the five when it is idle.** It is first in the order, not above the limit.
- **An idle session can leave with any later roster, and no timer runs for it.** The core reads its clock each time it publishes.
- **"See all" is state of the phone, under the chat or the draft that is on the screen.** It holds the bot, the filter and the place in the list. `BackTrail` still knows only chats: when it is empty, the list that he left is what shows.
- **The home keeps its place too when he comes back from a chat or a draft.** Before, it returned to its top. One rule for both lists is simpler than an exception for "See all".
- **Files shared from another app close "See all".** The bar that offers them is on the home.
- **While he filters, a header does not collapse,** as on the Mac. Its count stays that of the whole project.
- **A session that he opens is not hidden when he comes back:** its project opens in "See all", also when he found it with the filter in a collapsed project. This is the rule of the finder.
- **No hairline under the top bar of "See all".** The sunk field already ends it. The face is 24 dp, as in a chat.
- **The filter has no clear button.** Nothing asked for one.
