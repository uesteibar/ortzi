---
name: testing
description: Use when you add, move, delete or run a test of the core or the phone. Put each test in the lowest layer that proves it, and keep the emulator suite small.
---

# Testing in Ortzi

An emulator test costs minutes, and every later change pays that cost again. So each test goes in
the lowest layer that can prove the behaviour. The emulator keeps only the critical path, the common
happy cases, and what only a real device can show.

## Pick the layer

Ask in this order, and take the first layer that can prove the behaviour:

1. **Core: `cargo test`.** Protocol, state, order, rules, view models. A rule of the core is tested
   in the core, once, and both apps get it. Do not prove it again in a screen test.
2. **Core against a rig: `just core-rig-test`.** What a real gateway does: sign-in, send, stream,
   steer, files. It runs through the CLI, not on a phone.
3. **Kotlin unit test: `android/app/src/test`, plain JUnit.** Shell logic with no screen: formats,
   swipe math, picture rules, how a patch applies, what an intent carries.
4. **Robolectric screen test: `android/app/src/test`, on the JVM.** The default for screen
   behaviour: what shows for a state, taps, swipes, long presses, typing, hardware keys, back,
   sheets, a flow over several screens, a narrow screen or a large font. It starts the demo app on
   the real fixture core.
5. **Emulator: `android/app/src/androidTest`.** Only what "What stays on the emulator" names. Each
   test there has a line in `android/app/src/androidTest/emulator-tests.txt`.

A screen test checks that the screen shows what the core gives, and sends what he does. It does not
check the core's rule again with other data.

## What stays on the emulator

These tests prove that the whole app works on a real Android: the native core through JNA, the real
activity, drawing and input. Keep their asserts coarse: what shows and what was sent. The details
are in the lower layers.

- **The critical path, one happy test each:** open the demo and see the bots; open a chat, send,
  see the reply come in, go back; start a new session from a place; answer an approval and a
  question from their cards.
- **The common happy cases, one test each:** stop, steer and queue in a turn; attach a picture and
  send it; a voice note; search and open a result; archive with a swipe and undo; change the model.
- **What needs a real device, one test per behaviour, not one for each screen that uses it:**
  - the soft keyboard: insets, the field in sight, composing text, the Enter of a soft keyboard;
  - the system's text selection, its "Copy" and the clipboard;
  - the Android Keystore: stored credentials after a restart, and gone after a disconnect;
  - Photos and Downloads, and opening a file in another app;
  - picture decoding: HEIC, very large pictures, the memory they take;
  - a network change, and the app in the background and back;
  - a share from another app that starts Ortzi, the camera, TalkBack;
  - the real microphone (`just android-audio-test`).
- **The gateway on a phone:** the rig cases of `just android-rig-test`.

Speed and frame timing are not in the suite. Measure them on demand.

## The limit

- `emulator-tests.txt` has one line per emulator test: `Class.method  # reason`. The reason names
  one of the groups above.
- `just android-test` fails when a test in `androidTest` has no line, when a line has no test, or
  when the list is longer than its limit.
- The limit is on the first line of the file. Only the owner raises it. To add a test at the limit,
  take one out, or ask him.
- To skip a rule on purpose, write one line in the pull request that says why.

## Move or delete a test

- A test leaves the emulator when another layer proves the same thing, or when another test already
  does. In the pull request, say where each assert went.
- Do not make an assert weaker so that it fits the JVM. If the JVM cannot prove it, and no kept test
  proves the same device behaviour, the test stays on the emulator and gets its line.
- Tests that walk the same way are one test. Each part keeps its asserts.

## What to run

- While you work: the tests that you write or break.
- Before the pull request: `just verify`, and `just android-test` when `android/` changed.
- Emulator tests only when you changed one, or the change touches what one of them proves (the
  keyboard, the Keystore, Photos or Downloads, the microphone, the lifecycle, the native library).
  Run only those classes: `just android-emulator-test <Class>`. Not `adb shell am instrument` on more
  than one test: it runs them in one process, where the demo app keeps what the test before did.
- The whole emulator suite and the rig suites run at a release, not for each pull request.

## Write a Robolectric screen test

- Start the app with `createDemoComposeRule()`, as on the emulator. The core is the real fixture
  core, from the host build that `just android-lib` makes.
- The defaults are in `android/app/src/test/resources/robolectric.properties`; a class adds none.
- The screen is the emulator's phone, 411 × 914 dp. Robolectric's own default is 320 × 470 dp, and
  a lazy list then leaves rows out of the tree, so a wait for them times out.
- Native graphics mode, so that text is measured and bounds are real.
- SDK 35: Robolectric runs SDK 36 and later only on Java 21, and the build uses JDK 17.
- Back is `rule.pressBack()`, not Espresso's. No keyboard is drawn: `awaitKeyboard` waits for the
  focus, and what the keyboard does is proven on the emulator.
- The app runs while the test waits. Wait for what you assert. To let time pass, use `giveTime`,
  not `Thread.sleep`. `docs/decisions/phone-tests-jvm.md` says where else the JVM is not a phone.
- A test that restarts the app, or depends on the timing of a gesture, can act differently on the
  JVM. Find out why. If the JVM cannot show it, the test stays on the emulator.

## Do not test

- Constants, the framework, or a fake of the core's rule.
- The same behaviour in two layers. The lower layer wins.
