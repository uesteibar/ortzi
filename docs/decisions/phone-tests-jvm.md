# Phone tests on the JVM

- **Screen tests run on the JVM with Robolectric,** in `testDebugUnitTest`, against the real
  fixture core. `just android-test` builds the core for the machine first, and the tests load it
  from the cargo target folder (`CARGO_TARGET_DIR`, else `target/`).
- **One set of defaults,** in `android/app/src/test/resources/robolectric.properties`: SDK 35, the
  emulator's screen of 411 × 914 dp, native graphics, and no text magnifier.
- **What both test sets use is in `android/app/src/sharedTest/`.** Where the JVM and a phone need
  different code, each set has its own file of the same name: `Screens.kt` (Back and the keyboard),
  `Keys.kt` (key events) and `Process.kt` (what one app process per test would have forgotten).
- **A JVM test has no keyboard of its own.** It does not assert that the keyboard is shown, hidden
  or how tall it is. A comment names the emulator test that does.
- **To let time pass on the JVM, move the app's clock** (`giveTime`). A sleep alone stops the
  thread that the app runs on, so a check that something did not happen then proves nothing.
- **The two ticks are counted where the app asks its views for them,** not in the vibrator service.
- **The emulator runs one test per device behaviour.** `android/app/src/androidTest/emulator-tests.txt`
  names each test and its reason, and its first line is the limit. `just android-test` fails on a
  test without a line, on a line without a test and on a list over the limit. Only the owner raises
  the limit.
