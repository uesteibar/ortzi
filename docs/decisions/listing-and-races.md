# Decisions · listing-and-races

## The kept roster at the end of a run

- **The first whole listing of a run is written at once.** Before, it waited for the 2 s gap of `kept-roster.md`: a quit or a kill in that time left no file, or the file of the run before.
- **A quit of the Mac app calls `finish`.** A quit ends the process and drops nothing, so "when the core is dropped" never happens there.
- **A partial first roster is still not written.** Until a first whole listing was ever in, a quit leaves no kept list.
