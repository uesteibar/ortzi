# "Waiting for you" on top of the finder

Approved by the owner on a drawn demo, 2027-01-02. Before, an unread chat showed only as a sign on
its row, and an unread session that was not among the five "Recent" did not show until he typed.

- Without a query the finder starts with "Waiting for you": every chat that needs him, in the order
  of "Needs you", then every other unread chat, the latest active first. No limit, none archived.
- A chat in it is in no other group. "Recent" takes the five latest of the rest.
- Unread is the chat's unread mark, whatever its sign: one that works again is still unread.
- So the chat that is on screen is in the group when it was unread when he opened it: the core
  clears the mark when he leaves the chat, and its row in the sidebar keeps the sign until then.
- With a query nothing changes. The place picker does not change.
- The core decides it (`search` in `core/src/project.rs`), so both apps show the same.
- On the phone the list is at its top when the group matters: with a query and again without one,
  and when the group comes while he looks at the top. A lazy list would else keep its place on a
  row and put the group above it.
