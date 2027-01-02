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
    just release-test

# The release script, on made-up tags and versions.
release-test:
    desktop/release/test.sh

# Remake the phone's font from the original, without what the phone never draws.
fonts:
    /usr/bin/python3 -m venv target/font-venv
    target/font-venv/bin/pip install --quiet --disable-pip-version-check fonttools==4.69.1 brotli==1.2.0
    target/font-venv/bin/python -I tools/fonts.py

# Push relay (relay/): typecheck, its tests and the deploy-script tests. Run `npm ci` in relay/ first. Not part of verify.
relay-test:
    cd relay && npm run typecheck && npm test
    tools/test_relay_scripts.sh

# Deploy the push relay to Cloudflare Workers on the host in ORTZI_PUSH_RELAY_HOST (deploy.env), then check GET /.
relay-deploy:
    tools/relay-deploy.sh

# Put SEAL_KEY (generated once) and FCM_SERVICE_ACCOUNT on the relay Worker. Run after relay-deploy.
relay-secrets:
    tools/relay-secrets.sh

# Rewrite the generated TypeScript types in core/bindings/ts.
bindings:
    ORTZI_WRITE_BINDINGS=1 cargo test -p ortzi-core --locked --test core bindings

# Prove that the Kotlin bindings generate. The output goes to a temporary folder.
kotlin:
    cargo build --workspace --lib --locked
    out="$(mktemp -d)"; trap 'rm -rf "$out"' EXIT; \
    cargo run -q --locked --features ortzi-core/bindgen --bin uniffi-bindgen -- \
        generate --library "${CARGO_TARGET_DIR:-target}/debug/libortzi_core.so" --language kotlin --no-format --out-dir "$out"; \
    test -s "$out/uniffi/ortzi_core/ortzi_core.kt"; \
    echo "Kotlin bindings: $(wc -l < "$out/uniffi/ortzi_core/ortzi_core.kt") lines"

# The live proof: the CLI against a rig of its own, stopped at the end. Not part of verify.
core-rig-test ref="":
    #!/usr/bin/env bash
    set -euo pipefail
    name="core-test-$$"
    trap 'just rig-down "$name"; just rig-down "$name-password"; just rig-down "$name-models"; just rig-down "$name-approvals"; just rig-down "$name-plans"; just rig-down "$name-compaction"' EXIT
    # A login to save and a one-time code need a browser on the rig: the one of the desktop tests.
    # CI installs none: there, without a value of its own, those two cases say that they are not proven.
    if [ -z "${ORTZI_RIG_BROWSER:-}" ] && [ -z "${CI:-}" ]; then
        just desktop-deps
        ORTZI_RIG_BROWSER="$(cd desktop/ui && node -p 'require("@playwright/test").chromium.executablePath()')"
        export ORTZI_RIG_BROWSER
    fi
    ORTZI_RIG="$name" ORTZI_RIG_REF="{{ref}}" cargo test -p ortzi-cli --locked --test rig -- --ignored --nocapture --test-threads=1

# The push daemon's live proof: the daemon between a rig of its own and the fake relay, the rig
# stopped at the end. The prompt hooks need Hermes 1.1.3 at least. Not part of verify.
daemon-rig-test ref="v1.1.3":
    #!/usr/bin/env bash
    set -euo pipefail
    name="daemon-test-$$"
    trap 'just rig-down "$name"' EXIT
    ORTZI_RIG="$name" ORTZI_RIG_REF="{{ref}}" cargo test -p ortzi-daemon --locked --test rig -- --ignored --nocapture

# Does Ortzi still work with a Hermes release (default: the newest)? See docs/upgrade.md.
drift *args:
    /usr/bin/python3 -B tools/drift.py {{args}}

# The tests of `just drift`: the contract diff and what the weekly run fails on.
drift-test:
    /usr/bin/python3 -B -m unittest discover -s contract

# A new branch in its own worktree, seeded from the warmest idle worktree.
worktree name base="origin/main":
    /usr/bin/python3 -B tools/dev.py worktree-create "{{name}}" "{{base}}"

# Stop a worktree's rigs and emulator, then remove the worktree and its branch.
worktree-rm name force="":
    /usr/bin/python3 -B tools/dev.py worktree-rm "{{name}}" "{{force}}"

# The desktop UI in a browser: the dev bridge and Vite on free ports (or `port`). Ctrl+C stops both.
desktop-dev port="": desktop-deps
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -p ortzi-cli --locked
    bridge_port="{{port}}"
    if [ -z "$bridge_port" ]; then
        bridge_port="$(/usr/bin/python3 -B tools/dev.py free-port)"
    fi
    ui_port="$(/usr/bin/python3 -B tools/dev.py free-port "$bridge_port")"
    cargo run -q -p ortzi-cli --locked -- serve --port "$bridge_port" &
    bridge_pid=$!
    trap 'kill "$bridge_pid" 2>/dev/null || true' EXIT
    echo "desktop-dev: http://127.0.0.1:${ui_port}/ (bridge ws://127.0.0.1:${bridge_port})"
    cd desktop/ui && VITE_ORTZI_BRIDGE="ws://127.0.0.1:${bridge_port}" npm run dev -- --port "$ui_port" --strictPort

# Types, lint, unit tests and build of the desktop UI.
desktop-check: desktop-deps
    cd desktop/ui && npm run types && npm run lint && npm test && npm run build

# The desktop UI in a headless browser, each test file against its own `ortzi serve`.
desktop-e2e: desktop-deps
    cargo build -p ortzi-cli --locked
    cd desktop/ui && npm run e2e

# Format check, clippy and tests of the desktop app crate. It embeds the built UI. On Linux it
# needs the Tauri 2 libraries. Not part of verify.
desktop-app-check: desktop-deps
    cd desktop/ui && npm run build -- --logLevel error
    cd desktop/app && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked
    cd desktop/app && cargo clippy --all-targets --features updater --locked -- -D warnings

# The desktop app in its window, the UI served by Vite. It needs a display.
desktop-app-dev: desktop-deps
    cd desktop/app && ../ui/node_modules/.bin/tauri dev

# A release bundle under desktop/app/target/release/bundle: a .app on macOS, a .deb on Linux.
desktop-app-build: desktop-deps
    cd desktop/app && ../ui/node_modules/.bin/tauri build --bundles {{ if os() == "macos" { "app" } else { "deb" } }}

# The Mac release build with its updater, compiled and not bundled: no secret is needed up to here.
desktop-release-compile version: desktop-deps
    cd desktop/app && ../ui/node_modules/.bin/tauri build --no-bundle --features updater \
        --config tauri.release.conf.json --config '{"version":"{{version}}"}' -- --locked

# The live proof of the app and the UI against a rig of its own, stopped also when a step fails.
# Not part of verify.
desktop-rig-e2e ref="": desktop-deps
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -p ortzi-cli -p ortzi-daemon --locked
    (cd desktop/ui && npm run build -- --logLevel error)
    name="desktop-rig-$$"
    trap 'just rig-down "$name" >/dev/null 2>&1 || true' EXIT
    # A login to save and a one-time code need a browser on the rig: the one of these tests.
    ORTZI_RIG_BROWSER="${ORTZI_RIG_BROWSER:-$(cd desktop/ui && node -p 'require("@playwright/test").chromium.executablePath()')}"
    export ORTZI_RIG_BROWSER
    rig="$(just rig-up "$name" "{{ref}}" | tail -n 1)"
    # The rig's token goes to the tests through the environment, never to the screen.
    field() {
        RIG="$rig" /usr/bin/python3 -I -c 'import functools, json, os, sys; print(functools.reduce(dict.get, sys.argv[1].split("."), json.loads(os.environ["RIG"])))' "$1"
    }
    ORTZI_GATEWAY="$(field http_url)"
    ORTZI_TOKEN="$(field auth.token)"
    export ORTZI_GATEWAY ORTZI_TOKEN ORTZI_RIG="$name" ORTZI_RIG_REF="{{ref}}"
    # The rig has no password sign-in, so that case is run by hand.
    (cd desktop/app && cargo test --locked -- --ignored --skip takes_a_password)
    (cd desktop/ui && npx playwright test -c playwright.rig.config.ts)

# npm packages of the desktop UI, installed again only when the lock file changes.
[private]
desktop-deps:
    cd desktop/ui && { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci --no-audit --no-fund; }

# Build libortzi_core.so for x86_64 and arm64-v8a and generate the Kotlin UniFFI bindings.
android-lib kind="dev":
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.1.12297006}"
    # `shipped` takes the release profile of Cargo.toml as it is. Its optimisation over the whole program
    # costs minutes after every change, so the builds for development and tests turn that part off.
    case "{{kind}}" in
        dev) export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 ;;
        shipped) ;;
        *)
            echo "kind must be dev or shipped, not {{kind}}" >&2
            exit 1
            ;;
    esac
    mkdir -p android/app/src/main/jniLibs android/app/src/generated/kotlin
    cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build -p ortzi-core --locked --release
    cargo build --workspace --lib --locked
    cargo run -q --locked --features ortzi-core/bindgen --bin uniffi-bindgen -- \
        generate --library "${CARGO_TARGET_DIR:-target}/debug/libortzi_core.{{ if os() == "macos" { "dylib" } else { "so" } }}" \
        --language kotlin --no-format --out-dir android/app/src/generated/kotlin

# Android debug APK (android/app/build/outputs/apk/debug/app-debug.apk). Not part of verify.
android-build: android-lib
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    cd android && ./gradlew assembleDebug

# The emulator test list, JVM unit and screen tests (they need the host core of android-lib), lint. Not part of verify.
android-test: android-lib
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    /usr/bin/python3 -B tools/emulator_tests.py
    cd android && ./gradlew testDebugUnitTest lintDebug

# This worktree's own headless read-only emulator on a free port, waited for until it has booted.
android-emulator avd="ortzi_pixel":
    /usr/bin/python3 -B tools/dev.py emulator-up "{{avd}}"

# Stop this worktree's emulator, and only that one.
android-emulator-stop:
    /usr/bin/python3 -B tools/dev.py emulator-stop

# Emulator tests, each in a process of its own with no data, on this worktree's emulator only.
# All of them, or one class or case: `OrtziAndroid2Test`, `OrtziAndroid2Test#name`.
android-emulator-test class="": android-lib android-emulator
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    export ANDROID_SERIAL="$(/usr/bin/python3 -B tools/dev.py emulator-serial)"
    class="{{class}}"
    cd android && ./gradlew :app:connectedDebugAndroidTest \
        ${class:+"-Pandroid.testInstrumentationRunnerArguments.class=com.uesteibar.ortzi.$class"}

# An emulator on port 5592 whose microphone hears a test sound, until Ctrl+C. See docs/rig.md.
android-emu-audio avd="ortzi_pixel":
    android/tools/audio-emulator.sh "{{avd}}"

# The real recorder with real sound, on an emulator of its own, stopped at the end.
android-audio-test avd="ortzi_pixel": android-lib
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    ADB="$ANDROID_HOME/platform-tools/adb"
    SERIAL="emulator-5592"
    SOURCE="ortzi_test_mic.monitor"

    (cd android && ./gradlew assembleDebug assembleDebugAndroidTest)

    up="$(mktemp)"
    android/tools/audio-emulator.sh "{{avd}}" > "$up" &
    emulator_pid=$!
    watcher_pid=""
    cleanup() {
        if [ -n "$watcher_pid" ]; then kill -- "-$watcher_pid" >/dev/null 2>&1 || true; fi
        kill "$emulator_pid" >/dev/null 2>&1 || true
        wait "$emulator_pid" 2>/dev/null || true
        rm -f "$up"
    }
    trap cleanup EXIT
    until grep -q "is up" "$up"; do
        kill -0 "$emulator_pid" 2>/dev/null || exit 1
        sleep 1
    done
    cat "$up"

    "$ADB" -s "$SERIAL" install -r -d android/app/build/outputs/apk/debug/app-debug.apk
    "$ADB" -s "$SERIAL" install -r -d android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
    "$ADB" -s "$SERIAL" shell pm clear com.uesteibar.ortzi.debug >/dev/null

    # The test starts in silence and says when the sound must play.
    pactl set-source-mute "$SOURCE" 1
    "$ADB" -s "$SERIAL" logcat -c
    setsid bash -c '
        "$0" -s "$1" logcat -s OrtziRealMicTest:I | while IFS= read -r line; do
            echo "$line"
            case "$line" in
                *SOUND_ON*) pactl set-source-mute "$2" 0 ;;
                *SOUND_OFF*) pactl set-source-mute "$2" 1 ;;
                *) continue ;;
            esac
            pactl get-source-mute "$2"
        done' "$ADB" "$SERIAL" "$SOURCE" &
    watcher_pid=$!

    out="$("$ADB" -s "$SERIAL" shell am instrument -w -e class com.uesteibar.ortzi.OrtziRealMicTest \
        -e ortzi_real_mic true com.uesteibar.ortzi.debug.test/androidx.test.runner.AndroidJUnitRunner 2>&1)"
    sleep 1
    echo "$out"
    printf '%s\n' "$out" | grep -q '^OK (1 test)'

# Install the debug APK on this worktree's emulator.
android-install: android-build
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    SERIAL="$(/usr/bin/python3 -B tools/dev.py emulator-serial)"
    "$ANDROID_HOME/platform-tools/adb" -s "$SERIAL" install -r android/app/build/outputs/apk/debug/app-debug.apk

# A screenshot of this worktree's emulator into android/captures/<name>.png (ignored by git).
android-shot name:
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    SERIAL="$(/usr/bin/python3 -B tools/dev.py emulator-serial)"
    mkdir -p android/captures
    "$ANDROID_HOME/platform-tools/adb" -s "$SERIAL" exec-out screencap -p > "android/captures/{{name}}.png"
    echo "android/captures/{{name}}.png"

# The debug builds come first: the extra keep rules of the test build are read from them.
# The release as phones get it (R8, resource shrinking), made testable on an emulator.
android-shrunk-build:
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    just android-lib shipped
    cd android
    ./gradlew :app:shrunkTestKeepRules
    ./gradlew -PortziShrunkTest :app:assembleRelease :app:assembleReleaseAndroidTest

# The phone tests on the shrunk build, on this worktree's emulator. Arguments go to Gradle (shards).
android-shrunk-test *args: android-shrunk-build android-emulator
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    export ANDROID_SERIAL="$(/usr/bin/python3 -B tools/dev.py emulator-serial)"
    cd android && ./gradlew -PortziShrunkTest :app:connectedReleaseAndroidTest {{args}}

# The releases address leads nowhere: the profile is made from the fixture, with nothing from outside.
# Make the baseline profile again on this worktree's emulator, then commit what changed.
android-profile: android-lib android-emulator
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    export ANDROID_SERIAL="$(/usr/bin/python3 -B tools/dev.py emulator-serial)"
    cd android && ./gradlew :app:generateReleaseBaselineProfile -PortziReleasesUrl=http://127.0.0.1:9/

# `build` is `debug` or `shrunk` (see `android-shrunk-build`).
# Live instrumented tests on this worktree's emulator against a throwaway rig, stopped at the end.
android-rig-test ref="" build="debug": android-emulator
    #!/usr/bin/env bash
    set -euo pipefail
    export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
    export JAVA_HOME="${JAVA_HOME:-$HOME/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2}"
    ADB="$ANDROID_HOME/platform-tools/adb"
    SERIAL="$(/usr/bin/python3 -B tools/dev.py emulator-serial)"

    case "{{build}}" in
        debug)
            just android-lib
            (cd android && ./gradlew assembleDebug assembleDebugAndroidTest)
            variant=debug
            ;;
        shrunk)
            just android-shrunk-build
            variant=release
            ;;
        *)
            echo "build must be debug or shrunk, not {{build}}" >&2
            exit 1
            ;;
    esac
    "$ADB" -s "$SERIAL" install -r "android/app/build/outputs/apk/$variant/app-$variant.apk"
    "$ADB" -s "$SERIAL" install -r "android/app/build/outputs/apk/androidTest/$variant/app-$variant-androidTest.apk"

    name="android-rig-$$"
    pw_name="android-rig-pw-$$"
    rig_port=""
    pw_port=""
    daemon_port=""
    relay_port=""
    daemon_pid=""
    relay_pid=""
    daemon_home=""
    cleanup() {
        if [ -n "$daemon_pid" ]; then kill "$daemon_pid" >/dev/null 2>&1 || true; wait "$daemon_pid" 2>/dev/null || true; fi
        if [ -n "$relay_pid" ]; then kill "$relay_pid" >/dev/null 2>&1 || true; wait "$relay_pid" 2>/dev/null || true; fi
        if [ -n "$daemon_home" ]; then rm -rf "$daemon_home" >/dev/null 2>&1 || true; fi
        if [ -n "$daemon_port" ]; then "$ADB" -s "$SERIAL" reverse --remove "tcp:$daemon_port" >/dev/null 2>&1 || true; fi
        if [ -n "$relay_port" ]; then "$ADB" -s "$SERIAL" reverse --remove "tcp:$relay_port" >/dev/null 2>&1 || true; fi
        if [ -n "$pw_port" ]; then "$ADB" -s "$SERIAL" reverse --remove "tcp:$pw_port" >/dev/null 2>&1 || true; fi
        if [ -n "$rig_port" ]; then "$ADB" -s "$SERIAL" reverse --remove "tcp:$rig_port" >/dev/null 2>&1 || true; fi
        just rig-down "$pw_name" >/dev/null 2>&1 || true
        just rig-down "$name" >/dev/null 2>&1 || true
    }
    trap cleanup EXIT

    cargo build -p ortzi-daemon --locked
    target_dir="${CARGO_TARGET_DIR:-target}"
    daemon_bin="$target_dir/debug/ortzi-daemon"
    relay_bin="$target_dir/debug/ortzi-fake-relay"

    pw_rig_json="$(just rig-up "$pw_name" "{{ref}}" password | tail -n 1)"
    readarray -t pw_info < <(
        RIG_JSON="$pw_rig_json" /usr/bin/python3 -c 'import json, os; from urllib.parse import urlparse; d = json.loads(os.environ["RIG_JSON"]); u = urlparse(d["http_url"]); auth = d["auth"]; print(d["http_url"]); print(str(u.port or "")); print(auth["username"]); print(auth["password"]); print("rig " + d["name"] + " (password): Hermes " + str(d["version"]) + " at " + str(d["sha"]))'
    )
    pw_url="${pw_info[0]}"
    pw_port="${pw_info[1]}"
    pw_username="${pw_info[2]}"
    pw_password="${pw_info[3]}"
    echo "${pw_info[4]}"
    "$ADB" -s "$SERIAL" reverse "tcp:$pw_port" "tcp:$pw_port" >/dev/null
    echo "emulator password gateway url: $pw_url (via adb reverse tcp:$pw_port)"

    # Start ortzi-fake-relay and ortzi-daemon against the password rig.
    daemon_home="$(mktemp -d)"
    chmod 700 "$daemon_home"
    relay_out="$daemon_home/relay.out"
    "$relay_bin" 127.0.0.1:0 > "$relay_out" &
    relay_pid=$!
    for _ in $(seq 1 50); do
        [ -s "$relay_out" ] && break
        sleep 0.1
    done
    readarray -t relay_info < <(
        /usr/bin/python3 -c 'import json, sys; from urllib.parse import urlparse; d = json.load(open(sys.argv[1])); u = urlparse(d["origin"]); print(d["origin"]); print(str(u.port))' "$relay_out"
    )
    relay_url="${relay_info[0]}"
    relay_port="${relay_info[1]}"
    hook_port="$(/usr/bin/python3 -B tools/dev.py free-port)"
    daemon_port="$(/usr/bin/python3 -B tools/dev.py free-port "$hook_port")"
    daemon_url="http://127.0.0.1:$daemon_port"

    umask 077
    cat > "$daemon_home/config.toml" <<EOF
    gateway = "$pw_url"
    hook_listen = "127.0.0.1:$hook_port"
    hook_secret = "android-rig-test-hook-secret-1234"
    app_listen = "127.0.0.1:$daemon_port"
    relay = "$relay_url"
    EOF
    printf '%s' "$pw_password" > "$daemon_home/pw"
    "$daemon_bin" --home "$daemon_home" sign-in --username "$pw_username" --password-file "$daemon_home/pw"
    rm -f "$daemon_home/pw"
    "$daemon_bin" --home "$daemon_home" run > "$daemon_home/daemon.log" 2>&1 &
    daemon_pid=$!
    for _ in $(seq 1 50); do
        grep -q "apps on" "$daemon_home/daemon.log" 2>/dev/null && break
        sleep 0.1
    done

    daemon_token="$(PW_URL="$pw_url" PW_USER="$pw_username" PW_PASS="$pw_password" /usr/bin/python3 - <<'PY'
    import base64, hashlib, json, os, urllib.parse, urllib.request, uuid
    base = os.environ["PW_URL"].rstrip("/")
    user = os.environ["PW_USER"]
    pw = os.environ["PW_PASS"]
    provs = json.loads(urllib.request.urlopen(f"{base}/api/auth/providers").read())
    prov = next(p["name"] for p in provs["providers"] if p.get("supports_password"))
    verifier = uuid.uuid4().hex + uuid.uuid4().hex
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    q = urllib.parse.urlencode({"provider": prov, "code_challenge": challenge, "code_challenge_method": "S256", "redirect_uri": "http://127.0.0.1:1/callback"})
    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, *a, **k): return None
    opener = urllib.request.build_opener(NoRedirect)
    try:
        r = opener.open(f"{base}/auth/native/authorize?{q}")
        hdrs = r.headers
    except urllib.error.HTTPError as e:
        hdrs = e.headers
    cookies = "; ".join(c.split(";")[0] for c in hdrs.get_all("Set-Cookie") or [])
    req = urllib.request.Request(f"{base}/auth/password-login", data=json.dumps({"provider": prov, "username": user, "password": pw}).encode(), headers={"Content-Type": "application/json", "Cookie": cookies})
    nxt = json.loads(urllib.request.urlopen(req).read())["next"]
    code = urllib.parse.parse_qs(urllib.parse.urlparse(nxt).query)["code"][0]
    req2 = urllib.request.Request(f"{base}/auth/native/token", data=json.dumps({"code": code, "code_verifier": verifier}).encode(), headers={"Content-Type": "application/json"})
    print(json.loads(urllib.request.urlopen(req2).read())["access_token"])
    PY
    )"

    "$ADB" -s "$SERIAL" reverse "tcp:$daemon_port" "tcp:$daemon_port" >/dev/null
    "$ADB" -s "$SERIAL" reverse "tcp:$relay_port" "tcp:$relay_port" >/dev/null
    echo "emulator push daemon: $daemon_url, fake relay: $relay_url (via adb reverse)"

    echo "=== connectWithPassword_refusedThenSignsInRestartsAndDisconnects ==="
    "$ADB" -s "$SERIAL" shell pm clear com.uesteibar.ortzi.debug >/dev/null
    pw_out="$("$ADB" -s "$SERIAL" shell am instrument -w \
        -e class "com.uesteibar.ortzi.OrtziRigTest#connectWithPassword_refusedThenSignsInRestartsAndDisconnects" \
        -e ortzi_rig_url "'$pw_url'" \
        -e ortzi_rig_username "'$pw_username'" \
        -e ortzi_rig_password "'$pw_password'" \
        -e ortzi_rig_daemon_url "'$daemon_url'" \
        -e ortzi_rig_relay_url "'$relay_url'" \
        -e ortzi_rig_daemon_token "'$daemon_token'" \
        com.uesteibar.ortzi.debug.test/androidx.test.runner.AndroidJUnitRunner 2>&1)"
    echo "$pw_out"
    if ! printf '%s\n' "$pw_out" | grep -q '^OK (1 test)'; then
        echo "FAILED: connectWithPassword_refusedThenSignsInRestartsAndDisconnects"
        exit 1
    fi
    kill "$daemon_pid" "$relay_pid" >/dev/null 2>&1 || true
    wait "$daemon_pid" "$relay_pid" 2>/dev/null || true
    daemon_pid=""
    relay_pid=""
    rm -rf "$daemon_home" >/dev/null 2>&1 || true
    daemon_home=""
    "$ADB" -s "$SERIAL" reverse --remove "tcp:$daemon_port" >/dev/null 2>&1 || true
    "$ADB" -s "$SERIAL" reverse --remove "tcp:$relay_port" >/dev/null 2>&1 || true
    "$ADB" -s "$SERIAL" reverse --remove "tcp:$pw_port" >/dev/null 2>&1 || true
    daemon_port=""
    relay_port=""
    pw_port=""
    just rig-down "$pw_name" >/dev/null 2>&1 || true

    rig_json="$(just rig-up "$name" "{{ref}}" | tail -n 1)"
    readarray -t rig_info < <(
        RIG_JSON="$rig_json" /usr/bin/python3 -c 'import json, os; from urllib.parse import urlparse; d = json.loads(os.environ["RIG_JSON"]); u = urlparse(d["http_url"]); print(d["http_url"]); print(str(u.port or "")); print(d["auth"]["token"]); print("rig " + d["name"] + ": Hermes " + str(d["version"]) + " at " + str(d["sha"]))'
    )
    emu_url="${rig_info[0]}"
    rig_port="${rig_info[1]}"
    rig_token="${rig_info[2]}"
    echo "${rig_info[3]}"
    "$ADB" -s "$SERIAL" reverse "tcp:$rig_port" "tcp:$rig_port" >/dev/null
    echo "emulator gateway url: $emu_url (via adb reverse tcp:$rig_port)"

    run_rig_case() {
        local method="$1"
        echo "=== $method ==="
        "$ADB" -s "$SERIAL" shell pm clear com.uesteibar.ortzi.debug >/dev/null
        local out
        out="$("$ADB" -s "$SERIAL" shell am instrument -w \
            -e class "com.uesteibar.ortzi.OrtziRigTest#$method" \
            -e ortzi_rig_url "'$emu_url'" \
            -e ortzi_rig_token "'$rig_token'" \
            com.uesteibar.ortzi.debug.test/androidx.test.runner.AndroidJUnitRunner 2>&1)"
        echo "$out"
        if ! printf '%s\n' "$out" | grep -q '^OK (1 test)'; then
            echo "FAILED: $method"
            return 1
        fi
    }

    run_rig_case "connectReadSendRestartAndDisconnect"
    run_rig_case "aStartShowsTheKeptRosterWhileTheGatewayIsAway_andDisconnectDeletesIt"
    run_rig_case "draft_openedAtOnceAfterConnectLearnsModelAndKeepsTypedText"
    run_rig_case "queue_twoMessagesEditFirstRemoveSecondRunsEditedOnly"
