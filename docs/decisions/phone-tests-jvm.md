# Phone tests on the JVM

- **Screen tests run on the JVM with Robolectric 4.18,** in `testDebugUnitTest`, against the real
  fixture core. `just android-test` builds the core for the machine first, and the tests load it
  from the cargo target folder (`CARGO_TARGET_DIR`, else `target/`).
- **One set of defaults,** in `android/app/src/test/resources/robolectric.properties`: SDK 35, the
  emulator's screen of 411 × 914 dp, native graphics, and no text magnifier.
- **One JVM for each four cores, four at most.** Each JVM starts an Android of its own. On 16 cores
  four take half the time of one.
- **What both test sets use is in `android/app/src/sharedTest/`.** Where the JVM and a phone need
  different code, each set has its own file of the same name: `Screens.kt` (Back and the keyboard),
  `Keys.kt` (key events) and `Process.kt` (what a phone does by itself).
- **The emulator runs one test per device behaviour.** `android/app/src/androidTest/emulator-tests.txt`
  names each test and its reason, and its first line is the limit. `just android-test` fails on a
  test without a line, on a line without a test and on a list over the limit. Only the owner raises
  the limit.

## Where Robolectric is not a phone

The setup makes up for these. None of them is a change of the app.

- **The app runs only when a test asks,** and its clock stands still. The rule of
  `createDemoComposeRule` moves both as far as Compose's test clock goes, so `waitUntil` also brings
  what the app does later.
- **A dialog with a text field leaves Compose's layout pending,** and a wait for idle never ends. An
  Espresso idling resource finishes the layout.
- **The manifest's `android:enableOnBackInvokedCallback` is not read,** and no callback over the
  screen then hears Back. The setup sets the flag.
- **Espresso's Back goes past those callbacks.** `rule.pressBack()` calls the top one of the top
  window that takes the focus, as a phone does. Robolectric does not move the focus to a sheet or a
  menu, and key events are sent to that window too.
- **Any intent starts,** also one that no app takes. A test of the refusal turns the check on
  (`checkActivities`).
- **An answer to a picker is sent only to the activity that asked.** The test of a camera that
  outlives the activity gives the answer to the new one.
- **No keyboard is drawn.** A screen test waits for the focus, and does not assert that the keyboard
  is shown, hidden or how tall it is. A comment names the emulator test that does.
- **The two haptic ticks are counted where the app asks its views for them,** not in the vibrator
  service.
- **The system's text magnifier throws,** so it is left out.

## Waits

- **A test waits for what it asserts.** The core is called on its own thread, so what the screen says
  can come before the call.
- **To let time pass, move the app's clock** (`giveTime`). A sleep alone stops the thread that the
  app runs on, and a check that something did not happen then proves nothing.

## What is gone

The timing benchmark of a long conversation: speed is not in the suite. Its one assert that is not
about time, that 600 patches come in few batches, is a test of its own.
