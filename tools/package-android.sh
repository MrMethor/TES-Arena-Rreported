#!/usr/bin/env bash
# Builds the port as an Android app on a Linux machine (a cloud session: notes/cloud.md), into dist/ (Rrecreate D318):
#
#   Arena-Rreported-NAME.apk        for phones of 64 bits (arm64), Android 8.1 or later. NAME as tools/package-windows.sh has
#                                   it: the release's, else this port's commit. Nothing of the game is in it (D33, D82): it
#                                   asks for the folder with the player's own copy and copies its files into the app's.
#
# An app is updated only by one signed with the same key: RRC_KEYSTORE is that file (alias `port`), never committed. Without
# it one is made for this machine's test builds, ~/.rrecreate/android-test.keystore, and an app signed with another has to be
# taken off the phone first, its saves with it.
#
# Needs Google's NDK (ANDROID_NDK_HOME; 27 was used: dl.google.com), the aarch64-linux-android target (rustup target add) and
# Ubuntu's android-sdk-platform-23, dalvik-exchange, aapt, apksigner, zipalign and a JDK; Rrecreate beside the port.
# ABIS="aarch64-linux-android x86_64-linux-android" builds the second for an emulator too.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
rrecreate="$(dirname "$here")/Rrecreate"
say() { printf '%-10s%s\n' "$1" "$2"; }

if [ -n "$(git -C "$here" status --porcelain -- core mods app Cargo.toml Cargo.lock standalone.json quirks.toml)" ]; then
  say "refused" "the port's code has changes not committed: a release is of a commit"
  exit 1
fi
rev="$(git -C "$here" rev-parse --short HEAD)"
name="Arena-Rreported-${1:-$rev}"
name="${name// /-}"
tools="$(echo "${ANDROID_NDK_HOME:?Google\'s NDK: its folder}"/toolchains/llvm/prebuilt/*/bin)"

libs=()
for target in ${ABIS:-aarch64-linux-android}; do
  as="$(echo "$target" | tr 'a-z-' 'A-Z_')"
  # Phones whose memory comes in pages of 16 KB load it too.
  (cd "$here" && env "CARGO_TARGET_${as}_LINKER=$tools/${target}27-clang" \
    "CARGO_TARGET_${as}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384 -C strip=symbols" \
    cargo build --release -p arena-android --target "$target" --quiet)
  case "$target" in aarch64-*) abi=arm64-v8a ;; x86_64-*) abi=x86_64 ;; esac
  libs+=("$abi=$here/target/$target/release/libport.so")
done
say "built" "the port ($rev) for ${ABIS:-aarch64-linux-android}"

key="${RRC_KEYSTORE:-$HOME/.rrecreate/android-test.keystore}"
if [ ! -f "$key" ]; then
  mkdir -p "$(dirname "$key")"
  keytool -genkeypair -keystore "$key" -alias port -storepass rrecreate -keypass rrecreate -keyalg RSA -keysize 3072 \
    -validity 20000 -dname "CN=Rrecreate test build" 2> /dev/null
  say "key" "$key, new: for test builds of this machine"
fi
# Each commit's number is past the last one's, as an update's has to be.
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
bash "$here/tools/licences.sh" "$work/licences" arena-android aarch64-linux-android "The app"
# The icon is the game's own, from the person's copy (ImageMagick makes its larger size): it goes into the app, never into the
# repository. A launcher cuts it to its shape, so its edges go on past it.
icon="$("$here/tools/game-icon.sh")"
convert "$icon" -background black -alpha remove -filter Lanczos -resize 288x288 \
  -set option:distort:viewport 432x432-72-72 -virtual-pixel Mirror -distort SRT 0 +repage "$work/whole.png"
convert "$icon" -filter Lanczos -resize 192x192 "$work/icon.png"
RRC_LICENCES="$work/licences" RRC_ICON_WHOLE="$work/whole.png" \
  "$rrecreate/platform/android/pack.sh" "$here/dist/$name.apk" rrecreate.arena "The Elder Scrolls I: Arena" arena ACD.EXE \
  "${1:-$rev}" "$(git -C "$here" rev-list --count HEAD)" "$work/icon.png" "$key" "${libs[@]}"
