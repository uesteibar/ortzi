# A leaner phone test suite

- **The Android build meets a rig gateway in four cases:** password sign-in; connect, read, send
  and restart; editing and removing queued messages; and a draft opened right after connecting. The
  other cases repeated on the phone what `just core-rig-test` proves through the CLI and what the
  fixture tests prove on the screen. So a release needs `just core-rig-test` too.
- **A phone test is for what only the phone shows:** drawing, touch, the keyboard, lifecycle and the
  wiring of the shell. A rule that the core or a JVM test holds is not proven again on the emulator.
- **Tests that walk the same way are one test.** Each part starts from the state that it needs, and
  keeps its asserts.
- **Each test still has its own app process.**
- **The weekly drift job has no browser.** There `core-rig-test` says that a login and a code are not
  proven. Everywhere else it needs the Chromium of the desktop tests, and fails without it.
