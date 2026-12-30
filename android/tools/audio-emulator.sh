#!/usr/bin/env bash
# An emulator whose microphone hears a test sound of the host: see docs/rig.md.
# It runs until Ctrl+C or TERM, and then stops everything that it started.
# The host's default sink and source are not changed.
set -euo pipefail

avd="${1:-ortzi_pixel}"
port=5592
sink=ortzi_test_mic
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
adb="$ANDROID_HOME/platform-tools/adb"
log="${TMPDIR:-/tmp}/ortzi-emulator-audio.log"

if grep -qE "^emulator-$port\b" < <("$adb" devices); then
    echo "emulator-$port is already running: one sound emulator at a time" >&2
    exit 1
fi
if grep -qw "$sink" < <(pactl list short sinks); then
    echo "the sink $sink exists already: is another run alive?" >&2
    exit 1
fi

work="$(mktemp -d)"
module=""
player=""
emulator=""
cleanup() {
    trap - EXIT INT TERM
    # The emulator goes first: with its source gone it would be moved to the host's microphone.
    if [ -n "$emulator" ]; then
        "$adb" -s "emulator-$port" emu kill >/dev/null 2>&1 || kill "$emulator" 2>/dev/null || true
        wait "$emulator" 2>/dev/null || true
    fi
    if [ -n "$player" ]; then kill -- "-$player" 2>/dev/null || true; fi
    if [ -n "$module" ]; then pactl unload-module "$module" || true; fi
    rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 0' INT TERM

/usr/bin/python3 -I "$(dirname "$0")/make_test_sound.py" "$work/sound.wav"
module="$(pactl load-module module-null-sink "sink_name=$sink")"
pactl set-source-mute "$sink.monitor" 0
# A process group of its own, so that the loop and its paplay stop together.
setsid bash -c 'while paplay --device="$0" "$1"; do :; done' "$sink" "$work/sound.wav" &
player=$!

# `-no-window` cannot be used: that binary has its own PulseAudio client, which fails on PipeWire.
# The windowed one uses the system's, and draws to nowhere. It plays nothing on the host.
env -u DISPLAY -u WAYLAND_DISPLAY QT_QPA_PLATFORM=offscreen \
    PULSE_SOURCE="$sink.monitor" QEMU_AUDIO_DRV=pa QEMU_AUDIO_OUT_DRV=none \
    "$ANDROID_HOME/emulator/emulator" -avd "$avd" -port "$port" -read-only -qt-hide-window -allow-host-audio \
    -no-snapshot -no-boot-anim -gpu swiftshader_indirect > "$log" 2>&1 &
emulator=$!

until [ "$("$adb" -s "emulator-$port" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do
    kill -0 "$emulator" 2>/dev/null || { echo "the emulator stopped: see $log" >&2; exit 1; }
    sleep 1
done
echo "emulator-$port is up with sound from $sink (log: $log)"
wait "$emulator"
