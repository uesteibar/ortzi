# Decisions · conversation-open-events

A turn that starts while a conversation is being taken up shows.

## Core

- **What a session says before its live id is known is kept, not fetched again.** It is kept while any take-up is in flight and goes to the take-up of its conversation once that id is known. The other way, to ask for the replay after every resume, needs a gateway call more and an `after` that the core does not always have.
