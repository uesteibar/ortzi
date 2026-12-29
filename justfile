set shell := ["bash", "-euo", "pipefail", "-c"]

import? 'tools/rig/rig.just'

default:
    @just --list

# Format check, clippy, tests (the generated TypeScript types must be current) and the Kotlin bindings.
verify:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    just kotlin
    just desktop-check

# Rewrite the generated TypeScript types in core/bindings/ts.
bindings:
    ORTZI_WRITE_BINDINGS=1 cargo test -p ortzi-core --locked --test bindings

# Prove that the Kotlin bindings generate. The output goes to a temporary folder.
kotlin:
    cargo build -p ortzi-core --locked
    out="$(mktemp -d)"; trap 'rm -rf "$out"' EXIT; \
    cargo run -q -p ortzi-core --locked --features bindgen --bin uniffi-bindgen -- \
        generate --library "${CARGO_TARGET_DIR:-target}/debug/libortzi_core.so" --language kotlin --no-format --out-dir "$out"; \
    test -s "$out/uniffi/ortzi_core/ortzi_core.kt"; \
    echo "Kotlin bindings: $(wc -l < "$out/uniffi/ortzi_core/ortzi_core.kt") lines"

# The live proof: the CLI against a rig of its own, stopped at the end. Not part of verify.
core-rig-test ref="":
    name="core-test-$$"; trap 'just rig-down "$name"' EXIT; \
    ORTZI_RIG="$name" ORTZI_RIG_REF="{{ref}}" cargo test -p ortzi-cli --locked --test rig -- --ignored --nocapture

# A new branch in its own worktree.
worktree name:
    git worktree add -b {{name}} worktrees/{{name}}

# The desktop UI in a browser: the dev bridge and Vite. Ctrl+C stops both.
desktop-dev port="8787": desktop-deps
    cargo build -p ortzi-cli --locked
    cargo run -q -p ortzi-cli --locked -- serve --port {{port}} & \
    trap "kill $!" EXIT; \
    cd desktop/ui && VITE_ORTZI_BRIDGE=ws://127.0.0.1:{{port}} npm run dev

# Types, lint, unit tests and build of the desktop UI.
desktop-check: desktop-deps
    cd desktop/ui && npm run types && npm run lint && npm test && npm run build

# The desktop UI in a headless browser, each test file against its own `ortzi serve`.
desktop-e2e: desktop-deps
    cargo build -p ortzi-cli --locked
    cd desktop/ui && npm run e2e

# npm packages of the desktop UI, installed again only when the lock file changes.
[private]
desktop-deps:
    cd desktop/ui && { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci --no-audit --no-fund; }

# Build libortzi_core.so for x86_64 and arm64-v8a and generate the Kotlin UniFFI bindings.
android-lib:
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.1.12297006}"
    mkdir -p android/app/src/main/jniLibs android/app/src/generated/kotlin
    cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build -p ortzi-core --locked --release
    cargo build -p ortzi-core --locked
    cargo run -q -p ortzi-core --locked --features bindgen --bin uniffi-bindgen -- \
        generate --library "${CARGO_TARGET_DIR:-target}/debug/libortzi_core.so" \
        --language kotlin --no-format --out-dir android/app/src/generated/kotlin

# Android debug APK (android/app/build/outputs/apk/debug/app-debug.apk). Not part of verify.
android-build: android-lib
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    cd android && ./gradlew assembleDebug

# Android JVM unit tests and lint. Not part of verify.
android-test: android-lib
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    cd android && ./gradlew testDebugUnitTest lintDebug

# A headless emulator on port 5590 (serial emulator-5590), waited for until it has booted.
android-emulator avd="ortzi_pixel":
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export PATH="$ANDROID_HOME/emulator:$ANDROID_HOME/platform-tools:$PATH"
    if adb devices | grep -q '^emulator-5590[[:space:]]\+device$'; then
        echo "emulator-5590 is already up"
        exit 0
    fi
    log="${TMPDIR:-/tmp}/ortzi-emulator.log"
    nohup emulator -avd "{{avd}}" -port 5590 -no-window -no-audio -no-boot-anim -gpu swiftshader_indirect > "$log" 2>&1 &
    adb -s emulator-5590 wait-for-device
    until [ "$(adb -s emulator-5590 shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do sleep 1; done
    echo "emulator-5590 is up (log: $log)"

# Install the debug APK on emulator-5590.
android-install: android-build
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    "$ANDROID_HOME/platform-tools/adb" -s emulator-5590 install -r android/app/build/outputs/apk/debug/app-debug.apk

# A screenshot of emulator-5590 into android/captures/<name>.png (ignored by git).
android-shot name:
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    mkdir -p android/captures
    "$ANDROID_HOME/platform-tools/adb" -s emulator-5590 exec-out screencap -p > "android/captures/{{name}}.png"
    echo "android/captures/{{name}}.png"
