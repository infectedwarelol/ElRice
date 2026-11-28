#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
session_entry="/usr/share/wayland-sessions/gnome-macos.desktop"
sddm_state="/var/lib/sddm/state.conf"

"$root/install.sh" "$@"

[[ " $* " == *" --dry-run "* ]] && { echo "dry run: not touching SDDM or logging out"; exit 0; }
[[ -f "$session_entry" ]] || { echo "switch: $session_entry missing, install did not finish" >&2; exit 1; }

if sudo test -f "$sddm_state"; then
  if sudo grep -q '^Session=' "$sddm_state"; then
    sudo sed -i "s|^Session=.*|Session=$session_entry|" "$sddm_state"
  elif sudo grep -q '^\[Last\]' "$sddm_state"; then
    sudo sed -i "/^\[Last\]/a Session=$session_entry" "$sddm_state"
  else
    printf '[Last]\nSession=%s\n' "$session_entry" | sudo tee -a "$sddm_state" >/dev/null
  fi
else
  printf '[Last]\nSession=%s\n' "$session_entry" | sudo install -Dm644 -o sddm -g sddm /dev/stdin "$sddm_state"
fi
echo "SDDM will preselect GNOME (macOS rice)."

read -rp "Log out now? Unsaved work in open apps is lost. [y/N] " answer
[[ "${answer,,}" == y* ]] || { echo "Log out yourself when ready."; exit 0; }

if [[ -n "${XDG_SESSION_ID:-}" ]]; then
  loginctl terminate-session "$XDG_SESSION_ID"
else
  loginctl terminate-user "$USER"
fi
