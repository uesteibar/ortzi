# Phone tests wait for what they depend on

Some phone tests went on after a fixed signal that a slow run can overtake. Each now waits for the thing itself.

- **"Copy":** the system offers the pressed action for a moment. The test waits until it is gone, so the next press does not land on the old toolbar.
- **The keyboard:** it is a window of its own, outside Compose's clock, and the app calls it open from the request until it has slid away. A test waits for that window to be there or gone, and closes a draft's keyboard before it sends.
- **The controls sheet:** it closes by a tap above it. A Back press can still go to a keyboard that has just closed.
- **A new session's "Working":** a long turn stays running until the test is at Home.
- **Fixture timers (JVM):** a task ends 4 s after its chat opens and a file arrives in under a second. The test starts the first when it is ready, and holds the second until it is stopped.

## One process for the whole suite: not done

We tried it (no orchestrator, no cleared package data). On a suite of 269 phone tests, three runs saved 0.6 to 0.9 s per test against one run with the orchestrator, which was on a busier machine. With 36 tests on the emulator that is about half a minute, and one process needs a reset between tests that has to be kept right. The orchestrator stays.
