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
- **CI installs no browser.** When `CI` is set and `ORTZI_RIG_BROWSER` is not, `core-rig-test` calls
  no npm and says that a login and a code are not proven. Without `CI` it installs the desktop
  packages and uses their Chromium.
