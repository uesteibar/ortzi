# Model search and model names

Decided by the owner on 2027-01-01, on both apps. The search put the provider's name at the right of each result, at its full width, and the model got what was left: "claude-opus-…" on every row, so he could not see which model a row was.

- **Search results are in groups under their provider**, like the list without a query, with no provider name on a row. The core groups them, in the order of the providers of the list.
- **At the right of a result is the effort that the model remembers**, as in the list. "Edit list" shows nothing there.
- **A provider's heading stays in sight while its models scroll**, in every grouped model list. A row that the keys reach is not under it.
- **A model's name is never cut in a model list:** a long one goes to a second line. The composer's chip, the phone's name in the composer and the card's model button stay as they are.
- `ModelList.matches` is gone: a search answers in `groups`.
