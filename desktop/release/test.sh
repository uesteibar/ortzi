#!/usr/bin/env bash
# Tests of release.sh with fake values, on a copy of it beside a made-up changelog. Run by
# `just release-test`. macOS still ships bash 3.2.
set -uo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0

mkdir -p "$work/desktop/release"
cp "$root/desktop/release/release.sh" "$work/desktop/release/"
release="$work/desktop/release/release.sh"
jq -n '{releases: [
    {version: "1.20.3", date: "2026-05-02", changes: [{title: "Later thing", text: "It does more."}]},
    {version: "1.2.3", date: "2026-05-01",
        changes: [{title: "First thing", text: "It works."}, {title: "Second thing", text: "It waits."}]},
    {version: "1.0.0", date: "2026-04-01", changes: []}
]}' >"$work/changelog.json"

# check <name> <expected status> <expected output, stdout and stderr together> <args of release.sh...>
check() {
    local name="$1" status="$2" expected="$3" output actual
    shift 3
    output="$("$release" "$@" 2>&1)"
    actual=$?
    if [ "$actual" != "$status" ] || [ "$output" != "$expected" ]; then
        printf 'FAIL %s\n  expected (%s): %s\n  got      (%s): %s\n' "$name" "$status" "$expected" "$actual" "$output"
        failures=$((failures + 1))
    fi
}

check 'a Mac tag names the version and the assets' 0 'VERSION=1.20.3
DMG=Ortzi-1.20.3-arm64.dmg
ARCHIVE=Ortzi-1.20.3-arm64.app.tar.gz' plan desktop desktop-v1.20.3

check 'a phone tag names the version and the APK' 0 'VERSION=1.2.3
APK=Ortzi-1.2.3.apk' plan android android-v1.2.3

for tag in desktop-1.2.3 desktop-v1.2 desktop-v1.2.3.4 desktop-v1.2.3-rc1 desktop-v01.2.3 android-v1.2.3 v1.2.3 main; do
    check "$tag is no Mac release" 1 "::error::The tag must look like desktop-v1.2.3, got $tag" plan desktop "$tag"
done
for tag in android-1.2.3 android-vnext desktop-v1.2.3; do
    check "$tag is no phone release" 1 "::error::The tag must look like android-v1.2.3, got $tag" plan android "$tag"
done

check 'a version with no entry is refused' 1 '::error::changelog.json has no changes for 1.3.0: add them before tagging' \
    plan desktop desktop-v1.3.0
check 'an entry with no changes is refused' 1 '::error::changelog.json has no changes for 1.0.0: add them before tagging' \
    plan android android-v1.0.0

export ONE=set TWO='' THREE=set
unset FOUR
check 'present secrets pass' 0 '' require ONE THREE
check 'every missing secret is named' 1 '::error::Missing secret: TWO
::error::Missing secret: FOUR' require ONE TWO THREE FOUR

echo '{"plugins":{"updater":{"pubkey":"REPLACE_WITH_THE_UPDATE_PUBLIC_KEY"}}}' >"$work/placeholder.json"
echo '{"plugins":{"updater":{}}}' >"$work/none.json"
echo '{"plugins":{"updater":{"pubkey":"c29tZSBwdWJsaWMga2V5"}}}' >"$work/set.json"
unset_key='::error::The public half of the update key is not in desktop/app/tauri.release.conf.json (docs/release.md)'
check 'the placeholder stops the release' 1 "$unset_key" require-key "$work/placeholder.json"
check 'no key stops the release' 1 "$unset_key" require-key "$work/none.json"
check 'a key passes' 0 '' require-key "$work/set.json"

export GITHUB_REPOSITORY=someone/something
printf 'c2lnbmF0dXJl\n' >"$work/archive.sig"
check 'latest.json offers this tag to Apple silicon, with the changelog of the new release' 0 '{
  "version": "1.2.3",
  "notes": "• First thing: It works.\n• Second thing: It waits.",
  "releases": [
    {
      "version": "1.20.3",
      "date": "2026-05-02",
      "changes": [
        {
          "title": "Later thing",
          "text": "It does more."
        }
      ]
    },
    {
      "version": "1.2.3",
      "date": "2026-05-01",
      "changes": [
        {
          "title": "First thing",
          "text": "It works."
        },
        {
          "title": "Second thing",
          "text": "It waits."
        }
      ]
    },
    {
      "version": "1.0.0",
      "date": "2026-04-01",
      "changes": []
    }
  ],
  "platforms": {
    "darwin-aarch64": {
      "signature": "c2lnbmF0dXJl",
      "url": "https://github.com/someone/something/releases/download/desktop-v1.2.3/Ortzi-1.2.3-arm64.app.tar.gz"
    }
  }
}' latest-json 1.2.3 "$work/archive.sig"

: >"$work/empty.sig"
check 'an empty signature is refused' 1 "::error::No signature in $work/empty.sig" latest-json 1.2.3 "$work/empty.sig"

"$release" latest-json 1.2.3 "$work/archive.sig" >"$work/latest.json"
check 'latest.json of this tag passes' 0 '' check-latest 1.2.3 "$work/latest.json"
check 'latest.json of another tag is refused' 1 \
    "::error::$work/latest.json does not offer version 1.20.3 and its asset" check-latest 1.20.3 "$work/latest.json"

check 'the notes of a Mac release are its changes' 0 '- **First thing**: It works.
- **Second thing**: It waits.

Ortzi for Mac, for Apple silicon. Download the dmg; an installed release updates itself.' notes desktop 1.2.3

check 'the notes of a phone release are the same changes' 0 '- **First thing**: It works.
- **Second thing**: It waits.

Ortzi for Android. Download the APK.' notes android 1.2.3

if [ "$failures" -gt 0 ]; then
    echo "release.sh: $failures failed"
    exit 1
fi
echo 'release.sh: all passed'
