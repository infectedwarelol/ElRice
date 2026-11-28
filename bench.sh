#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
baseline_commit="${BASELINE_COMMIT:-c52f0bb}"
runs="${RUNS:-300}"
warmup=20
elrice="$root/rust/target/release/elrice"

cargo build --release --quiet --manifest-path "$root/rust/Cargo.toml"

workspace="$(mktemp -d)"
trap 'rm -rf "$workspace"' EXIT
fake_home="$workspace/home"
fake_root="$fake_home/rices/gnome-macos"
fake_bin="$workspace/bin"
mkdir -p "$fake_root" "$fake_bin"

for stub in gnome-session sudo systemctl; do
  printf '#!/bin/sh\nexit 0\n' > "$fake_bin/$stub"
  chmod +x "$fake_bin/$stub"
done
cp -r "$root/gtk" "$root/fastfetch" "$root/dconf" "$root/share" "$fake_root/"
git -C "$root" show "$baseline_commit:session/start.sh" > "$workspace/start.sh"
git -C "$root" show "$baseline_commit:revert.sh" > "$workspace/revert.sh"

populate_config() {
  mkdir -p "$fake_home/.config/gtk-3.0" "$fake_home/.config/gtk-4.0" "$fake_home/.config/fastfetch"
  touch "$fake_home/.config/gtk-3.0/bookmarks"
  for index in $(seq 1 40); do
    mkdir -p "$fake_home/.config/app-$index"
  done
  touch "$fake_home/.config/.hidden-setting" "$fake_home/.config/mimeapps.list"
}

prepare_session() {
  rm -rf "$fake_home/.config-gnome-macos"
}

prepare_revert() {
  local state="$fake_root/.installed"
  local extensions="$fake_home/.local/share/gnome-shell/extensions"
  mkdir -p "$state" "$extensions" "$fake_home/.config/systemd/user" "$fake_home/.config/dconf" "$fake_home/.config-gnome-macos/fish"
  touch "$fake_home/.config/systemd/user/gnome-macos-env-cleanup.service" "$fake_home/.config/dconf/gnomemacos"
  ln -sfn "$fake_root" "$extensions/standby-glass@gnome-macos"
  : > "$state/extensions"
  for uuid in blur-my-shell@aunetx dash-to-dock@micxgx.gmail.com logomenu@aryan_k search-light@icedman.github.com; do
    mkdir -p "$extensions/$uuid/schemas"
    echo "$uuid 1" >> "$state/extensions"
  done
  echo "logomenu@aryan_k" > "$state/extensions-preexisting"
  printf '%s\n' gnome-shell nautilus ghostty curl git > "$state/pacman-requested"
  printf '%s\n' curl git > "$state/pacman-preexisting"
  printf '%s\n' whitesur-gtk-theme whitesur-icon-theme > "$state/aur-requested"
  : > "$state/aur-preexisting"
}

measure() {
  local prepare="$1"
  shift
  local samples=()
  local run start end
  for run in $(seq 1 $((warmup + runs))); do
    "$prepare"
    start=$EPOCHREALTIME
    env HOME="$fake_home" ELRICE_ROOT="$fake_root" PATH="$fake_bin:$PATH" "$@" >/dev/null 2>&1
    end=$EPOCHREALTIME
    (( run > warmup )) && samples+=("$(( (${end//[.,]/} - ${start//[.,]/}) ))")
  done
  printf '%s\n' "${samples[@]}" | sort -n | awk '{values[NR]=$1; total+=$1} END {printf "%.2f %.2f\n", values[int((NR+1)/2)]/1000, total/NR/1000}'
}

populate_config
read -r old_session_median old_session_mean < <(measure prepare_session sh "$workspace/start.sh")
read -r new_session_median new_session_mean < <(measure prepare_session "$elrice" session-start)
read -r old_revert_median old_revert_mean < <(measure prepare_revert bash "$workspace/revert.sh")
read -r new_revert_median new_revert_mean < <(measure prepare_revert "$elrice" revert)

ratio() { awk -v old="$1" -v new="$2" 'BEGIN {printf "%.1fx", old/new}'; }

echo "Shell scripts from $baseline_commit vs elrice, $runs runs each after $warmup warmup runs, times in ms."
echo
echo "| Task | Shell median | Shell mean | Rust median | Rust mean | Faster |"
echo "| --- | --- | --- | --- | --- | --- |"
echo "| Session start | $old_session_median | $old_session_mean | $new_session_median | $new_session_mean | $(ratio "$old_session_median" "$new_session_median") |"
echo "| Revert | $old_revert_median | $old_revert_mean | $new_revert_median | $new_revert_mean | $(ratio "$old_revert_median" "$new_revert_median") |"
