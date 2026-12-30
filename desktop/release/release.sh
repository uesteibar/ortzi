#!/usr/bin/env bash
# The parts of the release jobs that need no secret and no Mac. Tests: test.sh.
# macOS still ships bash 3.2.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
changelog="$root/changelog.json"
PLACEHOLDER='REPLACE_'

error() {
    echo "::error::$1" >&2
}

fail() {
    error "$1"
    exit 1
}

# changes <version> <jq string for one change>: a line for each change of that release.
changes() {
    jq -r --arg version "$1" ".releases[] | select(.version == \$version) | .changes[] | $2" "$changelog"
}

archive_name() {
    echo "Ortzi-$1-arm64.app.tar.gz"
}

archive_url() {
    echo "https://github.com/$GITHUB_REPOSITORY/releases/download/desktop-v$1/$(archive_name "$1")"
}

# plan <desktop|android> <tag>: the version and the asset names, as lines for $GITHUB_ENV.
plan() {
    local app="$1" tag="$2" number='(0|[1-9][0-9]*)' shape version
    shape="^$app-v($number\.$number\.$number)\$"
    [[ "$tag" =~ $shape ]] || fail "The tag must look like $app-v1.2.3, got $tag"
    version="${BASH_REMATCH[1]}"
    # The first step of a release job: a version that says nothing about itself stops here.
    [ -n "$(changes "$version" .title)" ] ||
        fail "changelog.json has no changes for $version: add them before tagging"
    echo "VERSION=$version"
    case "$app" in
    desktop)
        echo "DMG=Ortzi-$version-arm64.dmg"
        echo "ARCHIVE=$(archive_name "$version")"
        ;;
    android) echo "APK=Ortzi-$version.apk" ;;
    esac
}

# require <name>...: every named environment variable is set.
require() {
    local name missing=0
    for name in "$@"; do
        if [ -z "${!name:-}" ]; then
            error "Missing secret: $name"
            missing=1
        fi
    done
    return "$missing"
}

# require-key <tauri config>: the public half of the update key is in it.
require_key() {
    local key
    key="$(jq -r '.plugins.updater.pubkey // ""' "$1")"
    case "$key" in
    '' | "$PLACEHOLDER"*)
        fail 'The public half of the update key is not in desktop/app/tauri.release.conf.json (docs/release.md)'
        ;;
    esac
}

# notes <desktop|android> <version>: the notes of the GitHub release.
notes() {
    local about
    case "$1" in
    desktop) about='Ortzi for Mac, for Apple silicon. Download the dmg; an installed release updates itself.' ;;
    android) about='Ortzi for Android. Download the APK.' ;;
    *) fail "Unknown app: $1" ;;
    esac
    printf '%s\n\n%s\n' "$(changes "$2" '"- **\(.title)**: \(.text)"')" "$about"
}

# latest-json <version> <signature file>: what the updater of an installed app reads. `releases` is
# the whole changelog of the new release, for the notes of every version in between.
latest_json() {
    local version="$1" signature="$2"
    [ -s "$signature" ] || fail "No signature in $signature"
    jq --arg version "$version" --arg notes "$(changes "$version" '"• \(.title): \(.text)"')" \
        --arg signature "$(cat "$signature")" --arg url "$(archive_url "$version")" \
        '{version: $version, notes: $notes, releases: .releases,
          platforms: {"darwin-aarch64": {signature: $signature, url: $url}}}' "$changelog"
}

# check-latest <version> <latest.json>: it offers that version, from that tag.
check_latest() {
    local version="$1" file="$2"
    jq -e --arg version "$version" --arg url "$(archive_url "$version")" \
        '.version == $version and .platforms["darwin-aarch64"].url == $url' "$file" >/dev/null ||
        fail "$file does not offer version $version and its asset"
}

# check-signature <tauri config> <archive> <signature file> <version>: the updater in the app will
# accept this archive. The Tauri CLI only warns when the private key is not the pair of the public one.
check_signature() {
    local config="$1" archive="$2" signature="$3" version="$4" work
    work="$(mktemp -d)"
    jq -r '.plugins.updater.pubkey' "$config" | base64 --decode >"$work/key.pub"
    base64 --decode <"$signature" >"$work/archive.minisig"
    minisign -V -p "$work/key.pub" -x "$work/archive.minisig" -m "$archive" ||
        fail "$archive is not signed with the key of $config"
    grep -q "^trusted comment:.*$(printf '\t')version:${version//./\\.}\$" "$work/archive.minisig" ||
        fail "The signature of $archive does not name version $version"
    rm -r "$work"
}

command="${1:-}"
shift || true
case "$command" in
plan) plan "$@" ;;
require) require "$@" ;;
require-key) require_key "$@" ;;
notes) notes "$@" ;;
latest-json) latest_json "$@" ;;
check-latest) check_latest "$@" ;;
check-signature) check_signature "$@" ;;
*) fail "Unknown command: $command" ;;
esac
