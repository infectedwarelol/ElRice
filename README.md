# ElRice

Created by [@infectedwarelol](https://github.com/infectedwarelol).

![The ElRice desktop with the StandBy clock, weather and widgets](screenshots/elrice-desktop.png)

ElRice is a liquid glass GNOME rice for Arch Linux. It takes its look from macOS and iPadOS without trying to clone them. The top bar, dock, Quick Settings, menus and apps sit on frosted glass over a purple wallpaper. A StandBy-style clock and a few widgets live on the bare desktop. It runs as its own GNOME session with its own settings, so any desktop you already have stays untouched.

| Terminal | Quick Settings | Overview |
| --- | --- | --- |
| ![Ghostty on glass with fastfetch](screenshots/elrice-terminal.png) | ![Quick Settings on glass](screenshots/elrice-quick-settings.png) | ![Overview with a blurred wallpaper](screenshots/elrice-overview.png) |

## Install

Clone the repo to `~/ELRICE`, then run the installer as your normal user. It asks for sudo when it needs it.

```bash
git clone https://github.com/infectedwarelol/ElRice ~/ELRICE
~/ELRICE/install.sh
```

The installer:

- installs GNOME (without GDM), the WhiteSur GTK, icon and cursor themes, Ghostty and the Inter font
- fetches the extensions that match your GNOME Shell version from extensions.gnome.org
- loads the rice settings into a separate dconf database
- adds the **GNOME (macOS rice)** session to SDDM
- asks whether to install the glass SDDM login theme

To install, select the rice in SDDM and log out in one step, run `switch.sh` instead. It asks before logging you out.

```bash
~/ELRICE/switch.sh
```

You need Arch or a derivative with `yay`, and SDDM as your display manager. Built and tested on GNOME 51.

## Use

At the SDDM login screen, pick **GNOME (macOS rice)**, not plain "GNOME". The rice keeps its own dconf database and its own config folder in `~/.config-gnome-macos`.

| Shortcut | Action |
| --- | --- |
| Super | Overview |
| Super+Space | Search |
| Super+Shift+S | Screenshot |

## What it does

- **StandBy.** An analog clock and weather card on the desktop, with Calendar, Now Playing and Battery widgets underneath. Now Playing follows any music player. The widgets sit behind your windows and only show on the bare desktop.
- **Glass.** The top bar, dock, Quick Settings, menus, notifications and GTK apps sit on translucent glass over a blur, tinted to match the purple wallpaper. Switches that are on turn solid white, like on iOS.
- **Overview.** Super blurs the wallpaper, but only when you have apps open.
- **Top bar.** Shows the name of the focused app next to the Apple logo.
- **Windows.** Rounded corners and a Magic Lamp minimise animation.
- **Terminal.** Ghostty on smoky glass, with a fastfetch Apple logo in purple.
- **Login screen.** A glass SDDM theme with a blurred wallpaper, a big clock and a pill-shaped password field.
- **Sounds.** A macOS-style sound theme for login, logout, screenshots and notifications.

## Rust

Installing, reverting and starting the session are all done by one small Rust binary, `elrice`, in `rust/elrice`. `install.sh` and `revert.sh` are just short bootstraps: they install `rustup` if `cargo` is missing, build `elrice` and run it.

| Command | Does |
| --- | --- |
| `elrice install` | Everything `install.sh` does |
| `elrice revert` | Everything `revert.sh` does |
| `elrice session-start` | Builds the isolated config folder and starts `gnome-session` |

Add `--dry-run` to any of them, or to `install.sh` or `revert.sh`. It prints every command and file change without running anything. It still runs the read-only lookups (installed packages, Shell version, extension versions) so the plan it prints is exact.

Session start runs on every login. It used to start `sh` and several helper programs. Now it starts nothing until it hands over to `gnome-session`, and is about 14 times faster (see Performance).

The login session runs `rust/target/release/elrice`, so keep that file in place. If you run `cargo clean`, rebuild before logging in:

```bash
cargo build --release --manifest-path ~/ELRICE/rust/Cargo.toml
```

## Make it yours

| What | Where |
| --- | --- |
| Weather city and unit | `standby.json` |
| Glass on the shell | `extensions/standby-glass@gnome-macos/stylesheet.css` |
| Glass on apps | `gtk/gtk-4.0/liquidglass.css` and `gtk/gtk-3.0/liquidglass.css` |
| Blur strength and tint | Blur my Shell preferences, pipelines "Classic Light Background" and "Overview Soft" |
| Accent colour | `accent-color` in `dconf/gnome-macos.ini` |
| Terminal transparency | `background-opacity` in `ghostty/config` |
| Terminal logo colours | `fastfetch/config.jsonc` |
| Wallpaper | `wallpaper/wallpaper.jpg` |

GNOME on Wayland only reloads extension code in a new session. Log out and back in after changing the extension files.

## Performance

- The top bar and dock use a static blur, computed once instead of every frame.
- The StandBy clock ticks exactly on each second and skips redrawing while it is off screen.
- If an app still feels heavy, add its window class to the Blur my Shell applications blacklist so it renders without glass.

### Shell vs Rust

`bench.sh` times the shell scripts from before the rewrite (`c52f0bb`) against `elrice`, in a throwaway home folder with `sudo`, `systemctl` and `gnome-session` stubbed out. It never touches your real system. Each run starts from a fresh state, 300 runs per task after 20 warmup runs. Measured on an i5-6500:

| Task | Shell median | Rust median | Faster |
| --- | --- | --- | --- |
| Session start (every login) | 48.33 ms | 3.35 ms | 14.4x |
| Revert | 31.26 ms | 9.15 ms | 3.4x |

Install is not in the table: the old script has no dry run, and almost all of its time is spent in pacman, yay and downloads anyway.

```bash
~/ELRICE/bench.sh
```

## Uninstall

```bash
~/ELRICE/revert.sh
```

This removes the session entry, the rice settings and config folder, the extensions it installed and the SDDM theme. It does not remove packages: it prints the ones it added, so you can remove them yourself.

## If something looks off

- **The weather card says "Weather unavailable".** The weather comes from wttr.in, so check that `curl https://wttr.in` works on your network.
- **The glass looks grey.** Make sure Blur my Shell is on and that you logged into the rice session.
- **The rice session drops you back to SDDM.** `rust/target/release/elrice` is missing. Rebuild it with the `cargo build` command above.
- **A change does not show up.** Log out and back in.

## Credits

Built on the [WhiteSur themes](https://github.com/vinceliuice) by vinceliuice, [Blur my Shell](https://github.com/aunetx/blur-my-shell), [Search Light](https://github.com/icedman/search-light), Dash to Dock, Logo Menu, OpenWeather Refined, Media Controls, Quick Settings Tweaks, Compiz alike Magic Lamp Effect, Rounded Window Corners Reborn, [Ghostty](https://ghostty.org) and [fastfetch](https://github.com/fastfetch-cli/fastfetch). Weather by [wttr.in](https://wttr.in).
