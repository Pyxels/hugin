#!/usr/bin/env bash
# Setup script of the Claude Code cloud environment (paste it into the environment's settings).
# Installs nix; a session then runs everything through `nix develop -c <command>`.
set -euo pipefail
mkdir -m 0755 -p /nix /etc/nix
cat > /etc/nix/nix.conf <<'CONF'
experimental-features = nix-command flakes
# Single-user install as root, in a container without user namespaces
build-users-group =
sandbox = false
CONF
curl -fsSL https://nixos.org/nix/install | sh -s -- --no-daemon
ln -sf /root/.nix-profile/bin/nix /usr/local/bin/nix
# The dev shell (toolchain, Android SDK and NDK), so that the environment's snapshot holds it.
# Stops before the five minutes after which a setup is no longer cached; a session fetches the rest.
timeout 250 nix build "github:Pyxels/hugin#devShells.x86_64-linux.default" --no-link || true
