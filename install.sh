#!/bin/bash
# Installs SigmaOS Find from this checkout for the current user: binaries into ~/.local/bin, the engine via
# scripts/fetch-engine.sh, then the setup for the model, folders, daemon,
# keybinding and window rules: in the window on a first install from a desktop session, else `sigmaos-find setup` here.
# The AUR package does the same system-wide.
set -euo pipefail
cd "$(dirname "$0")"

bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
share="${XDG_DATA_HOME:-$HOME/.local/share}/sigmaos-find"

scripts/fetch-engine.sh
cargo build --profile dist
mkdir -p "$bin" "$share"
# The dist profile (Cargo.toml): LTO, stripped, third-party code built for size. The release profile keeps debug info
# for profiling, nine tenths of each binary; it isn't what gets installed.
install -m755 target/dist/sigmaos-find target/dist/sigmaos-findd target/dist/sigmaos-find-app "$bin/"
# Earlier versions drew the window from scripts kept here.
rm -rf "$share/ui"
mkdir -p "$HOME/.local/share/applications"
install -m644 packaging/sigmaos-find.desktop "$HOME/.local/share/applications/sigmaos-find.desktop"
if [[ ":$PATH:" != *":$bin:"* ]]; then
  echo "note: $bin isn't on your PATH; Hyprland bindings need it (uwsm reads ~/.config/environment.d)"
fi
# A running daemon or window keeps the old binary until restarted.
if systemctl --user is-active --quiet sigmaos-findd; then
  systemctl --user restart sigmaos-findd
fi
pkill -x sigmaos-find-app 2>/dev/null || true
echo "installed into $bin and $share"
config="${XDG_CONFIG_HOME:-$HOME/.config}/sigmaos-find/config.toml"
if (( $# == 0 )) && [[ -n ${WAYLAND_DISPLAY:-} && ! -f $config ]]; then
  "$bin/sigmaos-find" toggle
  echo "SigmaOS Find is open: set it up in its window (or run \`sigmaos-find setup\` here instead)"
else
  "$bin/sigmaos-find" setup "$@"
fi
