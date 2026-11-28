#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if ! command -v cargo >/dev/null; then
  sudo pacman -S --needed rustup
  rustup default stable
fi
cargo build --release --quiet --manifest-path "$root/rust/Cargo.toml"
exec "$root/rust/target/release/elrice" install "$@"
