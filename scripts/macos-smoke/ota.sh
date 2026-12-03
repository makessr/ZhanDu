#!/usr/bin/env bash
set -Eeuo pipefail

image="$1"
arch="$2"
baseline="$3"
target="$4"
test "$(uname -m)" = "$arch"

work="$(mktemp -d "$RUNNER_TEMP/zdshell-ota.XXXXXX")"
mount="$work/mount"
app="$work/ZDshell.app"
mkdir "$mount"
hdiutil attach "$image" -mountpoint "$mount" -nobrowse -readonly
app_pid=''
cleanup() {
    if [[ -n "$app_pid" ]]; then kill "$app_pid" 2>/dev/null || true; fi
    hdiutil detach "$mount" || printf '%s\n' 'Could not detach the test disk image.' >&2
}
trap cleanup EXIT
baseline_app="$mount/ZDshell.app"
if [[ ! -d "$baseline_app" ]]; then
    # 兼容：旧版本产物在 DMG 中仍为 FineShell.app
    baseline_app="$mount/FineShell.app"
fi
ditto "$baseline_app" "$app"

bundle_meta() {
    /usr/libexec/PlistBuddy -c "Print :$1" "$app/Contents/Info.plist"
}

verify_bundle() {
    test "$(bundle_meta CFBundleShortVersionString)" = "$1"
    test "$(bundle_meta CFBundleIdentifier)" = com.zdshell.app
    test "$(lipo -archs "$app/Contents/MacOS/$(bundle_meta CFBundleExecutable)")" = "$arch"
    codesign --verify --deep --strict "$app"
}

verify_bundle "$baseline"
swiftc scripts/macos-smoke/verify-window.swift -o "$work/verify-window"
open -n "$app"
app_pid="$("$work/verify-window" "$app" 0)"

profile="$HOME/Library/WebKit/$(bundle_meta CFBundleIdentifier)"
for ((attempt=0; attempt<20; attempt++)); do
    if [[ -d "$profile" ]]; then break; fi
    sleep 1
done
test -d "$profile"
marker="$(uuidgen)"
printf '%s\n' "$marker" > "$profile/zdshell-ota-test-marker"

echo "Requesting update to $target from PID $app_pid."
osascript scripts/macos-smoke/press-update.applescript "$app_pid"
for ((attempt=0; attempt<120; attempt++)); do
    if [[ "$(bundle_meta CFBundleShortVersionString 2>/dev/null || true)" == "$target" ]] &&
       ! kill -0 "$app_pid" 2>/dev/null; then
        break
    fi
    sleep 1
done
verify_bundle "$target"
if kill -0 "$app_pid" 2>/dev/null; then
    printf 'Previous process %s did not exit.\n' "$app_pid" >&2
    exit 1
fi
app_pid="$("$work/verify-window" "$app" "$app_pid")"
test "$(cat "$profile/zdshell-ota-test-marker")" = "$marker"
printf 'Installed %s, opened a visible window, and preserved the WebKit profile marker.\n' "$target"
