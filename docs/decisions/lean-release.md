# Decisions · lean-release

## The core

- **A release is optimised over the whole program** (`lto`, `codegen-units = 1`) and stripped, in both workspaces. A panic still unwinds.
- **`just android-lib` leaves that optimisation out; `just android-lib shipped` takes it.** With it, a one-line core change cost about five minutes instead of one. The phone release workflow and the shrunk test build use `shipped`. The Mac and Linux apps always have it.

## The phone, size

- **R8 shrinks the code and the resources of a release.** JNA and the UniFFI bindings are kept whole: both are reached by name.
- **Nothing is renamed** (`-dontobfuscate`). A stack trace of a release names its classes and methods. Renaming would save about 360 KB more. Line numbers need that build's `mapping.txt`, which the release workflow does not keep.
- **A release holds `arm64-v8a` only.** A device that cannot run that code cannot install it; an x86 device with ARM translation runs it translated. The builds that run on the emulator add `x86_64`.

## The phone, start

- **The baseline profile is made by hand** (`just android-profile`) on the fixture backend, and committed. A release build needs no device. It goes stale slowly: make it again after a large change of the start, Home or a chat. `androidx.profileinstaller` installs it, as no store does.
- **No startup profile.** It only orders the one DEX file, for 1.5 MB of text in the repository.
- **The sign-in is read on the core's worker.** Whether one is stored is read at once, without the key store. Until the read answers (`SessionMode.Restoring`) the screen is plain background: `docs/design.md` names no screen for this. It is outside the crossfade, so the first real screen comes whole. A read that fails, even by throwing, gives the sign-in screen.
- **The worker that reads the sign-in starts the core too.** Going back to the main thread first made the core wait for the first screen, and the kept roster came later than before.
- **The system's splash is not held during the read.** A pre-draw gate for that looped without end when a test recreated the activity, so it was taken out.
- **The read opens the session.** A share, a picked file or a camera photo that reaches the app during the read is part of that session, and stays when the core starts.

## The shrunk test build

`just android-shrunk-test` and `just android-rig-test "" shrunk` run the phone tests on a release. It differs from the shipped one:

- The application id ends in `.debug`, it is signed with the debug key, and it holds `x86_64` too.
- It does not look for an update of its own.
- It has the empty activity that Compose tests draw into.
- It keeps what the tests call in the app, its libraries included. R8's tracer reads these rules from the debug builds. Rules for `uniffi.**` and `com.sun.jna.**` are taken out, so that a product rule which misses one fails the tests. So R8 removes and inlines less here than in the shipped build, and a fault that only such a removal causes can pass.
- The test APK itself is not shrunk (`android/app/proguard-test-apk.pro`).

## The fonts

`just fonts` remakes the phone's font from `docs/mocks/r3/shared/fonts/AlloVariable.woff2`. Every character stays.

- **Phone:** `opsz` 14, its default, as the phone never sets it. `wght` 400 to 900: it draws 400 to 640, and 900 is the next weight above that the original is drawn at. `ROND` whole.
- **Nothing that stays is redrawn.** The script keeps the original's own variation data, where fontTools' instancer would write it anew, rounded to whole units. Outlines, widths and kerning are the original's.
- **The Mac ships the font uncut.** Its text sets `opsz` and can reach weight 900, and a drawing in a reply can ask for any weight. The one cut left, of `ROND`, saved 51 KB and moved outlines.
- **The Mac preloads the font.** The content policy is as it was.
