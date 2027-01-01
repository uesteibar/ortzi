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
- **The sign-in is read on the core's worker, and the system's splash stays up meanwhile.** Whether one is stored is read at once, without the key store. Until the read answers (`SessionMode.Restoring`), `MainActivity` lets no frame out, so no blank or sign-in screen comes between the splash and Home. A read that fails, even by throwing, gives the sign-in screen. Android 9 to 11 have no system splash: their plain starting window stays instead.
- **The hold ends when the first real screen is composed, not when the state changes.** The state changes a frame before the screen is redrawn, and that frame is empty.
- **The read opens the session.** A share, a picked file or a camera photo that reaches the app during the read is part of that session, and stays when the core starts.

## The shrunk test build

`just android-shrunk-test` and `just android-rig-test "" shrunk` run the phone tests on a release. It differs from the shipped one:

- The application id ends in `.debug`, it is signed with the debug key, and it holds `x86_64` too.
- It does not look for an update of its own.
- It has the empty activity that Compose tests draw into.
- It keeps what the tests call in the app, its libraries included. R8's tracer reads these rules from the debug builds. Rules for `uniffi.**` and `com.sun.jna.**` are taken out, so that a product rule which misses one fails the tests. So R8 removes and inlines less here than in the shipped build, and a fault that only such a removal causes can pass.
- The test APK itself is not shrunk (`android/app/proguard-test-apk.pro`).

## The fonts

`just fonts` remakes both from `docs/mocks/r3/shared/fonts/AlloVariable.woff2`. Every character stays. Only axis ranges are cut.

- **Phone:** `opsz` 14, its default, as the phone never sets it. `wght` 400 to 700: it draws 400 to 640. `ROND` 40 to 100.
- **Mac:** `opsz` whole, as it follows the size of the text. `wght` whole: `bolder` can reach 900, and a drawing in a reply can ask for any weight. `ROND` 40 to 100.
- **The outlines are not exactly the original's.** The original is drawn at `ROND` 0, 50 and 100 and at `wght` 100, 400, 600 and 900. A range that ends between two of these is drawn again there, in whole units. Points move by at most 1.1 of 2048 units on the phone and 2.2 on the Mac, and widths by 0.8 and 1.2. That changes anti-aliasing, and where a screen rounds widths to whole pixels, now and then where a long line wraps.
- **The exact cut for the phone was not taken:** `wght` 400 to 900 with `ROND` whole is about 35 KB more. The Mac has no exact cut that saves anything.
- **The Mac preloads the font.** The content policy is as it was.
