# ElRice → Rust port plan

## Layout

```
rust/
  Cargo.toml                    workspace: members = ["elrice"]
  elrice/
    Cargo.toml                  deps: clap (derive), anyhow
    src/main.rs                 clap CLI, global --dry-run
    src/runner.rs               Runner: run/run_sudo/capture/prompt; dry-run prints plan instead of executing
    src/paths.rs                rice root detection, $HOME, fixed paths
    src/install.rs              install.sh
    src/revert.rs               revert.sh
    src/session.rs              session/start.sh
    src/json.rs                 minimal field reader for extensions.gnome.org info
```

Subcommands: `install`, `revert`, `session-start [args…]`.

## Root detection (paths.rs)

Root = `$HOME/ELRICE`. Binary verifies `current_exe()` resolves under `<root>/rust/target/` or `$ELRICE_ROOT` is set; otherwise error `clone this repo to ~/ELRICE first` (same as install.sh's location check, exit 1). Unit-tested with temp dirs.

## install.sh → install.rs (same order, same state files in `<root>/.installed/`)

1. Refuse root (`geteuid()==0` via `/proc/self/status` Uid, no libc dep) → "run as your user, not root", exit 1.
2. `@HOME@` replacement: walk repo (skip `.git`, skip binary files = contains NUL), replace in place. Pure std, no grep/sed.
3. `pacman -Qq <pkgs>` captured → sorted → `pacman-preexisting`; `sudo pacman -S --needed …`; write `pacman-requested`.
4. Same for AUR via `yay -S --needed`.
5. `gnome-shell --version` → first integer.
6. Extensions: for each uuid, preexisting bookkeeping identical; skip if under `/usr/share/gnome-shell/extensions`; `curl -fsSL` info JSON; parse `version` and `version_tag` with json.rs (drops python dependency); download zip with curl to temp file; `gnome-extensions install --force`; remove zip; `glib-compile-schemas` errors ignored; append `uuid version`.
7. Symlink standby-glass (std::os::unix::fs::symlink, replace existing = `ln -sfn`).
8. Wallpaper fallback: `git clone --depth 1`, pick file by same rules (std walk, case-insensitive), `magick` else copy.
9. `dconf load /` with `DCONF_PROFILE` env, stdin from ini file.
10. monitors.xml copied with mode 644 only if missing.
11. Cleanup unit symlink; `systemctl --user daemon-reload`, `enable`.
12. SDDM: if `/usr/share/sddm/themes` exists → same `[y/N]` prompt, `sudo cp -r`, `sudo tee` conf. Else "SDDM not found, skipped".
13. `sudo install -Dm644` session desktop.
14. Same done message. Colored `==>` step headers kept.

Exit codes: any failing required command → non-zero with context (matches `set -e`). The `|| true` spots stay ignored.
Idempotency: identical to bash (needed flags, symlink replace, preexisting dedupe, `@HOME@` already gone on rerun).

## revert.sh → revert.rs

Same steps and order, same `|| true` tolerance, same final package hint. Sudo points: `rm` session desktop, sddm conf, sddm theme.

## session/start.sh → session.rs (login hot path)

Zero child processes before exec: `read_dir` of `~/.config`, `symlink_metadata` checks, `symlink` calls, `create_dir_all`, then `Command::new("gnome-session").envs(...).exec()`. Same skip list (gtk-3.0, gtk-4.0, fastfetch), same bookmark rule, same fastfetch symlink→dir conversion, same 4 env vars (XDG_DATA_DIRS default `/usr/local/share:/usr/share`).
`session/gnome-macos.desktop` Exec → `@HOME@/ELRICE/rust/target/release/elrice session-start`.
Benchmark: `hyperfine` both with `gnome-session` swapped for `true` via `ELRICE_SESSION_EXEC` test override (dry-run safe, touches only a temp HOME).

## Bootstraps

`install.sh`, `revert.sh` become ~6-line wrappers:
`command -v cargo || sudo pacman -S --needed rustup && rustup default stable`; `cargo build --release --manifest-path <root>/rust/Cargo.toml`; `exec <bin> <sub> "$@"`.
`session/start.sh` kept as fallback wrapper `exec elrice session-start "$@"`.

## Stays non-Rust

- `extensions/standby-glass@gnome-macos/*.js` — GNOME Shell loads only GJS. Perf pass only (timers/polling/leaks), each fix with one-line reason.
- `gtk/*.css`, `sddm/*.qml`, `dconf/*.ini`, `ghostty/config`, `fastfetch/config.jsonc`, `.desktop`, systemd units — data, not code. Only path edits.

## Path migration

Every `ELRICE` → `ELRICE` in: install/revert/start (gone into Rust), `ghostty/config`, `dconf/gnome-macos.ini`, `share/applications/gnome-macos-ghostty.desktop`, `session/gnome-macos.desktop`, README.

## Decisions

- Edition 2024 for the new crate (matches the old workspace).
- Spotify debloat removed from the rice entirely (spotify-debloat/, rust/spotify-debloat-check, systemd/spotify-debloat.*).
- JSON field parser from the old crate moves into elrice (extension info), extended to bare numbers.

## Commits (no push)

1. Remove Spotify debloat from the rice, add PLAN.md
2. Add elrice crate skeleton and runner with dry-run
3. Port session start to Rust
4. Port install and revert to Rust
6. Replace scripts with Rust bootstraps and update units
7. Move rice root to ~/ELRICE
8. Reduce timer and polling overhead in standby-glass
