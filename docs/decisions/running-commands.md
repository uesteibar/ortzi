# Decisions · running-commands

The status line says what runs now and opens the steps of the turn. `docs/design.md` ("Chat") has the look, `docs/seam.md` the steps, `docs/architecture.md` the sources. Here is why.

**The core**

- **A step is a call of a tool, and the core makes its words.** `StatusLine.steps` changed its contents; there is no second list beside it. A shell knows no tool.
- **What the chat shows in its own way is no step:** a subagent, a question to him, a message to another bot.
- **What the bot types in a browser is not told.** It can be a password. The line says "Using the browser". The content of a written file is not told either, only its path.
- **The rows are the list, what was seen live is a layer over it.** The order and the count come from the stored rows as soon as they are there. A row has no start, no duration and no failure, so a step of the history has no time and no cross. Nothing is estimated from the times of its neighbours.
- **A turn that the held page cuts says "Worked", without a number and a time.** Both would be wrong until the older page comes.
- **A steer that the gateway stores as a plain message does not end the turn.** It has no owner in its metadata, and the message that began the turn has one. A client that writes no owner at all, in the middle of a turn that has one, would be taken for such a steer.
- **A step that is over stays in the line for 3 seconds,** when no other begins. Between two quick steps nothing jumps, and the line does not claim a command that is long over.
- **200 characters of a line and 2,000 of a whole text.** A command can have 64 KB and a turn hundreds of steps, and an open chat holds all of them.
- **Two small changes, `statusSaid` and `stepsChanged`,** in place of the whole line. With the whole line, each call of a turn of 300 sent all the steps before it again.
- **The item comes before the status line goes.** The shells hide the line at once when the item has its steps, so the two never stand together.

**The shells**

- **The list is never higher than the room over the line when he presses it.** So the line stays where it is and the list does not leave the screen. Where not even three steps fit, three show and the line moves as far as it must.
- **The text of a step opens downwards, under the pointer.** The line below moves then: what he pressed is the step.
- **The Mac holds what he pressed for each frame while it opens.** The virtual list corrects its rows only after they were painted, and the line would shake.
- **A list keeps where he scrolled it to,** also when it goes out of sight and when the answer moves it to the line that stays.
- **Closed, the line says the thing; open, the kind of it.** The thing stands right over it then.
- **On the phone a chat shorter than the screen stands at the top,** so its line goes down into the free room, as in the approved pictures. Everywhere else it stays.
- **From a font scale of 1.3 the time goes under the words,** as in the rows of the subagents, also in the line. Beside it, "Running a command" was cut at 2.
- **The whole text on the phone has the size of a code block,** not of a message: it is code.
- **The fixture's past turn is in `s_harbor_bug`.** The tests take `s_mer366` as an idle session with no messages.
