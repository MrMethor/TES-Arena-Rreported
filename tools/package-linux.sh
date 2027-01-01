#!/usr/bin/env bash
# Builds the port as a program for Linux desktops, into dist/ (Rrecreate D325):
#
#   Arena-Rreported-NAME-linux-x64.tar.gz   arena alone, as the Windows release has it (tools/package-windows.sh, which says what
#                                   NAME is), with its licences and a README.txt. Nothing of the game is in it (D33, D82) but its
#                                   icon.
#
# It runs where there are glibc 2.34 or later (Ubuntu 22.04, Debian 12, Fedora 35, SteamOS 3) and ALSA's library, which
# every desktop has, and shows itself on X11, on a Wayland desktop through its X server. Built on Ubuntu 24.04.
#
# Needs ImageMagick and libasound2-dev; Rrecreate beside the port.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
rrecreate="$(dirname "$here")/Rrecreate"
target=x86_64-unknown-linux-gnu
dist="$here/dist"
newest_glibc=2.34
say() { printf '%-10s%s\n' "$1" "$2"; }

if [ -n "$(git -C "$here" status --porcelain -- core mods app Cargo.toml Cargo.lock standalone.json quirks.toml)" ]; then
  say "refused" "the port's code has changes not committed: a release is of a commit"
  exit 1
fi
port_rev="$(git -C "$here" rev-parse --short HEAD)"
rrecreate_rev="$(git -C "$rrecreate" rev-parse --short HEAD)"
release="${1:-}"
name="Arena-Rreported-${release:-$port_rev}-linux-x64"
name="${name// /-}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Linux programs carry no icon of their own: the window is given the one Steam shows for the game, which goes into the release,
# never into the repository.
bash "$here/tools/window-icon.sh" "$("$here/tools/game-icon.sh")" "$work/icon.argb"
# Rust's library starts other programs by two functions of glibc 2.39 where there are any, and by older ones where not; but
# linked against a newer glibc it asks for them, and an older system wouldn't start it. They are said to be none.
none="-C link-arg=-Wl,--defsym=pidfd_spawnp=0,--defsym=pidfd_getpid=0"
# In a folder of its own, by its target's name: the program the sessions play isn't built anew.
(cd "$here" && PORT_ICON="$work/icon.argb" CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="$none" cargo build --release --target "$target" -p arena-port --quiet)
program="$here/target/$target/release/arena"
needs="$(objdump -T "$program" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)"
if [ "$(printf '%s\n' "${needs#GLIBC_}" "$newest_glibc" | sort -V | tail -1)" != "$newest_glibc" ]; then
  say "refused" "the program needs $needs: older systems than this one wouldn't start it"
  exit 1
fi
links="$(objdump -p "$program" | sed -n 's/^ *NEEDED *//p' | tr '\n' ' ')"
for library in $links; do
  case "$library" in libasound.so.2 | libgcc_s.so.1 | libm.so.6 | libc.so.6 | ld-linux-x86-64.so.2) ;; *)
    say "refused" "the program needs $library"
    exit 1
  esac
done
say "built" "arena ($port_rev, Rrecreate $rrecreate_rev): $needs, $links"

one="$work/$name"
mkdir -p "$one" "$dist"
strip --strip-debug -o "$one/arena" "$program"
chmod 755 "$one/arena"
bash "$here/tools/licences.sh" "$one/licences" arena-port "$target" arena
printf '%s\n' \
  "The Elder Scrolls I: Arena Rreported${release:+, $release} (build $port_rev, Rrecreate $rrecreate_rev), for Linux x64." \
  "" \
  "Start arena. The settings (display, controls, keys, mods, the original's bugs) are in the game: the gear on the" \
  "main menu and on the pause screen (Esc)." \
  "" \
  "It needs your copy of Arena (CD 1.07, as on Steam) and asks for its folder once if it can't find it. Your saves" \
  "are in saves/, your settings in arena.toml: delete it to start over." \
  "" \
  "It needs glibc $newest_glibc or later (Ubuntu 22.04, Debian 12, Fedora 35, SteamOS 3, or newer) and a desktop with X11 or" \
  "Wayland with Xwayland." \
  "" \
  "More options: ./arena play [--game DIR] [--no-sound | --sound-buffer FRAMES] [--fix QUIRK]... [--mod MOD]... [--loads]" \
  "[--ips N] [--settings FILE]; ./arena play --actions lists the actions for the [keys] of arena.toml." \
  > "$one/README.txt"
tar -C "$work" --owner=0 --group=0 -czf "$dist/$name.tar.gz" "$name"
say "release" "$dist/$name.tar.gz"
