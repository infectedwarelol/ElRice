use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use crate::paths::{Paths, read_lines};
use crate::runner::Runner;

pub const SESSION_ENTRY: &str = "/usr/share/wayland-sessions/gnome-macos.desktop";
pub const SDDM_THEME: &str = "/usr/share/sddm/themes/macos-glass";
pub const SDDM_CONFIG: &str = "/etc/sddm.conf.d/40-macos-glass.conf";
pub const CLEANUP_UNIT: &str = "gnome-macos-env-cleanup.service";
pub const PENDING_DIRECTORY: &str = "/var/lib/elrice";
pub const SDDM_CONFIG_CONTENTS: &str = "[Theme]\nCurrent=macos-glass\n\n[General]\nGreeterEnvironment=QML_XHR_ALLOW_FILE_READ=1\n";
pub const STANDBY_EXTENSION: &str = "standby-glass@gnome-macos";

pub fn run(runner: &Runner, paths: &Paths) -> Result<()> {
    let state = paths.root.join(".installed");
    let extension_directory = paths.home.join(".local/share/gnome-shell/extensions");

    runner.run(Command::new("sudo").args(["rm", "-f", SESSION_ENTRY]))?;
    runner.run(Command::new("sudo").args(["rm", "-rf", PENDING_DIRECTORY]))?;

    runner.run_ignoring_failure(
        Command::new("systemctl")
            .args(["--user", "disable", CLEANUP_UNIT])
            .stderr(Stdio::null()),
    );
    remove_file(runner, &paths.home.join(".config/systemd/user").join(CLEANUP_UNIT))?;
    runner.run(Command::new("systemctl").args(["--user", "daemon-reload"]))?;

    remove_file(runner, &paths.home.join(".config/dconf/gnomemacos"))?;
    remove_file(runner, &extension_directory.join(STANDBY_EXTENSION))?;
    remove_directory(runner, &paths.home.join(".config-gnome-macos"))?;

    let preexisting_extensions = read_lines(&state.join("extensions-preexisting"))?;
    for line in read_lines(&state.join("extensions"))? {
        let Some(uuid) = line.split_whitespace().next() else {
            continue;
        };
        if preexisting_extensions.iter().any(|existing| existing == uuid) || !is_plain_name(uuid) {
            continue;
        }
        remove_directory(runner, &extension_directory.join(uuid))?;
    }

    let mut added_packages = Vec::new();
    for list in ["pacman", "aur"] {
        let requested_file = state.join(format!("{list}-requested"));
        if !requested_file.is_file() {
            continue;
        }
        let preexisting = read_lines(&state.join(format!("{list}-preexisting")))?;
        for package in read_lines(&requested_file)? {
            if !package.is_empty() && !preexisting.contains(&package) {
                added_packages.push(package);
            }
        }
    }

    runner.run(Command::new("sudo").args(["rm", "-f", SDDM_CONFIG]))?;
    runner.run(Command::new("sudo").args(["rm", "-rf", SDDM_THEME]))?;
    remove_directory(runner, &state)?;

    println!("Rice config removed. Hyprland files were never touched.");
    if !added_packages.is_empty() {
        println!("Packages added by install.sh (not removed automatically). To remove:");
        println!("  sudo pacman -Rns {}", added_packages.join(" "));
    }
    Ok(())
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/')
}

fn remove_file(runner: &Runner, path: &Path) -> Result<()> {
    runner
        .remove_file(path)
        .with_context(|| format!("cannot remove {}", path.display()))
}

fn remove_directory(runner: &Runner, path: &Path) -> Result<()> {
    runner
        .remove_dir_all(path)
        .with_context(|| format!("cannot remove {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::is_plain_name;

    #[test]
    fn rejects_names_that_escape_the_extension_directory() {
        assert!(is_plain_name("blur-my-shell@aunetx"));
        assert!(!is_plain_name(""));
        assert!(!is_plain_name(".."));
        assert!(!is_plain_name("../outside"));
    }
}
