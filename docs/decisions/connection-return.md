# Decisions · connection-return

## The core

- **`returning` is a state of its own, and `offline` keeps its meaning.** Every reader asks "is it offline?", so the first three seconds after a loss need no change where nothing is to be said.
- **The three seconds count from the loss, or from the `wake` when he was away or the app was offline.** He came back, so the sign has its time before the strip. A `wake` inside three seconds that a `wake` began does not make them longer: else a network that comes and goes would keep "Offline" away for ever.
- **The question of a `wake` is a WebSocket ping.** Every gateway answers it, it costs a few bytes, and no call of the protocol is needed. Any byte that arrives is an answer, so a slow line that still brings a long answer is not called dead.
- **A silent link is given up after 10 s, and 2 s after a `wake`.** The regular question of what works is asked every 2 s, so an answer is always due soon.
- **The core notices a sleep by itself:** more than 2 s between two ticks. A shell that forgets `wake`, or is late with it, still gets the short check.
- **A try to connect that hangs gets another beside it after 0.8 s, and the first that is greeted wins.** The others are dropped before the winner is used, so there are never two links. After the three seconds a new one begins every 3 s.
- **`online` is said when the gateway greets, if a roster is held.** The new list comes a moment later. Without a roster there would be nothing to show, so a first start still waits for it.
- **What he does in the three seconds waits in the core and goes out in his order.** When they end without a gateway, each fails as it does while offline: a message stays in the chat as "Not sent".
- **What went out before the loss is never sent again.** A message whose answer was lost says "Not sent" until the transcript shows that it arrived, as before.
- **The mark "read" of a conversation that runs is not kept over a loss.** The conversation is open, and is marked again when its turn ends.
- **A refused token or password ends the gap at once.** Waiting does not make it right.
- **A lost connection is "Offline" after the gap, also while a try hangs.** A gateway that takes a connection and says nothing gave "Connecting…" with no button for the 30 s of the try. Before the first list of a run it stays "Connecting…": nothing was lost yet. The reason is "Connection lost" until a try has failed.
- **Known limit:** a sign-in with a password that hangs holds up the tries beside it. A `wake` drops it.

## The shells

- **The phone wakes the core in `onStart` and from the callback of the default network,** which listens only while the app is in front. It reads "a network is there" and "its addresses changed": Wi-Fi to mobile, and a VPN that comes up.
- **The phone's `wake` waits its turn behind the other intents** on the one thread that talks to the core. When one of them is slow, the core's own checks find the sleep and the silence.
- **The Mac wakes the core on the window's focus and on `online`.** A focus with a good connection costs one ping and shows nothing.
- **"See all", a new session, a chat that loads and the search show the sign too.** They fill the screen, so the title "Ortzi" is not in sight.
- **The sign lies over the end of a long path on the phone, and of a long title on the Mac.** To make room for it would move the header, and it is there for less than three seconds.
- **Older rows that were asked for when the connection fell are asked for again.** Their answer never comes, and the list would wait for it.
