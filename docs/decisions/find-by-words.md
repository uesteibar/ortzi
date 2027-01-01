# Decisions · find-by-words

## The core

- **The messages come as a push, not as the answer of `search`.** The local rows stay at once, and a shell cannot wait for the gateway by mistake.
- **The rows are told once for all the bots, and once more for the chats behind tool output.** A group that grows bot by bot would move under his finger. A bot that does not answer holds the rest up for 5 s at most.
- **A tool's output takes the only row of a chat, so for those chats the core reads the newest messages:** at most 5 per bot, one read each, after the other rows. An old mention behind tool output is missed.
- **The arguments of a tool call look like words of the bot.** The gateway stores them in the same row. A snippet with the signs of JSON is treated as tool output.
- **One rule says what a message holds, for the finder and for the find in a chat:** the text that it shows, without its Markdown signs, folded as the finder folds. So a counted message always has a mark.
- **Every word counts, anywhere in the message, also inside a word.** The gateway only knows the start of a word. What it finds, the rule in the chat finds too.
- **`findOlder` waits for its answer.** A shell needs one thing, "where is it", and the core has the pages, the order and the end of the chat. It is the only call that waits.
- **A cut message of his can show without "You: ".** When neither the row nor the read settles whose words they are, the core does not claim them for him.
- **A chat that already stands above opens at its end.** It is there for its title, and it is not repeated.

## The Mac

- **The marks are CSS highlights.** They change no node, so React, the selection and the heights of the rows do not know of them. WebKit has them from Safari 17.2; before that the bar works and nothing is marked.
- **The view looks where the words are after each paint until they are in sight, a few times at most.** The transcript draws only the rows near the screen, and the height of the others is a guess.
- **Going to a match ends the follow of the tail,** as scrolling does. When the words are already in sight nothing moves and the tail goes on.
- **At the very top of a chat the find makes room for its bar,** else the first message of his would stay under it.
- **The finder keeps its highlight by row, not by place in the list,** as rows come later.

## The phone

- **Only the message that he came for is marked.** There is no bar that counts the others.
- **The search for it runs on a thread of its own,** so a message that he sends meanwhile does not wait.
- **The words grow by a line while the match is cut off.** A fixed limit by font size missed narrow screens.
