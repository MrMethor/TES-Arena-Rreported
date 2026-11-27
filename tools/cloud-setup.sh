#!/usr/bin/env bash
# Prepares a Claude Code cloud session (Ubuntu 24.04, run as root or with sudo) for this port: the Linux libraries
# the platform links, Rrecreate beside the port and its release build, the person's own copy of the game from the
# private arena-files release, Ghidra 12.1.4, rrc.local.toml and rrc's hooks. Run it at the start of every cloud
# session (notes/cloud.md); it skips what is already there. Not for the person's PC.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
parent="$(dirname "$here")"
tools="${HOME}/tools"
games="${HOME}/games"
mkdir -p "$tools" "$games"
sudo=""
[ "$(id -u)" -ne 0 ] && sudo="sudo"

say() { printf '%-10s%s\n' "$1" "$2"; }

# 1. What the platform (minifb, tinyaudio) links on Linux, as Rrecreate's CI installs it.
if ! dpkg -s libasound2-dev >/dev/null 2>&1; then
  $sudo apt-get update -qq
  $sudo apt-get install -y -qq libasound2-dev libudev-dev libx11-dev libxkbcommon-dev libxcursor-dev libxrandr-dev \
    libxi-dev libwayland-dev unzip >/dev/null
fi
say "libs" "installed"

# 2. Rust 1.85 or later (edition 2024).
version="$(rustc --version | awk '{print $2}')"
if [ "$(printf '%s\n1.85.0\n' "$version" | sort -V | head -1)" != "1.85.0" ]; then
  if command -v rustup >/dev/null; then rustup update stable; else
    curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal && . "$HOME/.cargo/env"
  fi
fi
say "rust" "$(rustc --version)"

# 3. Rrecreate beside the port (the port's crates are path dependencies, ../Rrecreate) and its release build.
if [ ! -d "$parent/Rrecreate/.git" ]; then
  git clone -q https://github.com/MrMethor/Rrecreate.git "$parent/Rrecreate"
else
  # Fast-forwarded to origin's main, by name: a cloud session checks out a branch of its own (claude/...) with no
  # upstream, where `git pull` stops the script (2026-11-27). Not fast-forwarded: built as it is, and said.
  { git -C "$parent/Rrecreate" fetch -q origin main && git -C "$parent/Rrecreate" merge -q --ff-only FETCH_HEAD; } ||
    say "rrecreate" "not fast-forwarded to origin's main: built as it is"
fi
(cd "$parent/Rrecreate" && cargo build --release -p rrc -p clockwork -j "$(nproc)" --quiet)
say "rrc" "$parent/Rrecreate/target/release/rrc ($(git -C "$parent/Rrecreate" log -1 --format=%h))"

# 4. The game: the person's own copy (CD 1.07, Steam) from the private release. Never committed anywhere (D33, D82).
# Through the REST API: the cloud's GitHub proxy refuses GraphQL, which `gh release download` uses first.
if [ ! -f "$games/ARENA/ACD.EXE" ]; then
  release=repos/MrMethor/arena-files/releases
  if ! asset="$(gh api "$release/tags/cd107-steam" --jq '.assets[] | select(.name == "arena-cd107-steam.zip") | .id')" ||
    [ -z "$asset" ]; then
    say "game" "MrMethor/arena-files isn't reachable: attach it to the session (notes/cloud.md)"
    exit 1
  fi
  gh api -H "Accept: application/octet-stream" "$release/assets/$asset" > "$games/arena-cd107-steam.zip"
  echo "925d956c0734b7f94de17057c13a3169b5f5dc13698c036e6a5e7b5cf538276c  $games/arena-cd107-steam.zip" | sha256sum -c --quiet -
  # The archive's paths use backslashes: unzip warns (status 1) and extracts them as folders all the same.
  (cd "$games" && { unzip -q -o arena-cd107-steam.zip || [ $? -eq 1 ]; } && rm arena-cd107-steam.zip)
fi
say "game" "$games/ARENA"

# 5. Ghidra 12.1.4, as on the person's PC (rrc analyze), with the JDK 21 the image has.
ghidra="$tools/ghidra_12.1.4_PUBLIC"
if [ ! -d "$ghidra" ]; then
  url=https://github.com/NationalSecurityAgency/ghidra/releases/download/Ghidra_12.1.4_build/ghidra_12.1.4_PUBLIC_20260921.zip
  if curl -fsSL -o "$tools/ghidra.zip" "$url"; then
    (cd "$tools" && unzip -q -o ghidra.zip && rm ghidra.zip)
  else
    say "ghidra" "not downloaded ($url refused): rrc analyze can't run here; the rest can"
  fi
fi
[ -d "$ghidra" ] && say "ghidra" "$ghidra"
java_home="${JAVA_HOME:-$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")}"

# 6. This machine's settings (git-ignored): the game's folder and the tools.
cat > "$here/rrc.local.toml" <<EOF
game = '$games/ARENA'

[tools]
ghidra = "$ghidra"
java = "$java_home"
EOF
say "local" "$here/rrc.local.toml"

# 7. The game's files are the version the port records (rrc.toml [[version]]).
export PATH="$parent/Rrecreate/target/release:$PATH"
(cd "$here" && rrc game | tail -3)

# 8. The hooks, which a fresh machine hasn't (.git/hooks and a git-ignored file): the commit refused while rrc check
# fails (D148), and rrc rules and rrc status at each start and after each summary (D155).
(cd "$here" && rrc hooks)
say "next" "export PATH=\"$parent/Rrecreate/target/release:\$PATH\"; rrc status; rrc work --run (records every session first)"
