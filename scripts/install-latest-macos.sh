#!/usr/bin/env bash
# Installs the newest StackWerk release on this Mac and removes older copies.
#
# Usage: scripts/install-latest-macos.sh [--quit-running]
#
# 1. Finds the latest release on GitHub (needs the gh CLI, signed in).
# 2. Downloads the disk image for this Mac and SHA256SUMS.txt into a fresh
#    temporary folder and verifies the checksum.
# 3. Refuses to replace a running StackWerk unless --quit-running is given.
# 4. Replaces /Applications/StackWerk.app, removes the quarantine flag of the
#    (unsigned) build and deletes older copies and downloads.
set -euo pipefail

REPO="Ujap1994/StackWerk"
APP="/Applications/StackWerk.app"
quit_running=false

for arg in "$@"; do
  case "$arg" in
    --quit-running) quit_running=true ;;
    -h | --help)
      sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

if [[ "$(uname -s)" != Darwin ]]; then
  echo "This script installs the macOS build; run it on a Mac." >&2
  exit 2
fi

case "$(uname -m)" in
  arm64) arch=arm64 ;;
  x86_64) arch=x64 ;;
  *)
    echo "unsupported architecture: $(uname -m)" >&2
    exit 2
    ;;
esac

# The newest release including pre-releases ("gh release view" without a tag
# would skip versions below 1.0.0, which are all pre-releases).
tag="$(gh release list -R "$REPO" --exclude-drafts --limit 1 --json tagName -q '.[0].tagName')"
if [[ -z "$tag" ]]; then
  echo "No release found." >&2
  exit 1
fi
version="${tag#v}"
dmg="StackWerk-${version}-mac-${arch}.dmg"
echo "Latest release: $tag ($dmg)"

tmp="$(mktemp -d)"
mount=""
cleanup() {
  if [[ -n "$mount" ]]; then
    hdiutil detach "$mount" -quiet || true
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT

gh release download "$tag" -R "$REPO" -p "$dmg" -p SHA256SUMS.txt -D "$tmp"
if ! (cd "$tmp" && grep -E "  ${dmg//./\\.}\$" SHA256SUMS.txt | shasum -a 256 -c -); then
  echo "Checksum mismatch: not installing." >&2
  exit 1
fi

if pgrep -x StackWerk > /dev/null; then
  if [[ "$quit_running" != true ]]; then
    echo "StackWerk is running. Quit it first, or run again with --quit-running." >&2
    exit 3
  fi
  osascript -e 'quit app "StackWerk"' || true
  for _ in $(seq 1 30); do
    pgrep -x StackWerk > /dev/null || break
    sleep 0.5
  done
fi

mount="$(hdiutil attach -nobrowse -readonly -noautoopen "$tmp/$dmg" | awk -F '\t' '/\/Volumes\// { print $NF }' | tail -n 1)"
rm -rf "$APP"
ditto "$mount/StackWerk.app" "$APP"
hdiutil detach "$mount" -quiet
mount=""
xattr -dr com.apple.quarantine "$APP" 2> /dev/null || true

# Exactly one version stays: remove downloads and older copies.
shopt -s nullglob
for old in "$HOME"/Downloads/StackWerk-* "$HOME"/Applications/StackWerk*.app; do
  rm -rf "$old"
  echo "Removed $old"
done

installed="$(defaults read "$APP/Contents/Info" CFBundleShortVersionString)"
echo "✓ StackWerk $installed installed in $APP"
