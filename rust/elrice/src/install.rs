use std::env;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::json::top_level_field;
use crate::paths::{self, Paths, read_lines};
use crate::revert::{CLEANUP_UNIT, PENDING_DIRECTORY, SDDM_CONFIG, SESSION_ENTRY, STANDBY_EXTENSION};
use crate::runner::Runner;

const EXTENSIONS: [&str; 10] = [
    "user-theme@gnome-shell-extensions.gcampax.github.com",
    "dash-to-dock@micxgx.gmail.com",
    "blur-my-shell@aunetx",
    "search-light@icedman.github.com",
    "logomenu@aryan_k",
    "openweather-extension@penguin-teal.github.io",
    "mediacontrols@cliffniff.github.com",
    "compiz-alike-magic-lamp-effect@hermes83.github.com",
    "rounded-window-corners@fxgn",
    "quick-settings-tweaks@qwreey",
];

const PACMAN_PACKAGES: [&str; 16] = [
    "gnome-shell",
    "gnome-session",
    "gnome-control-center",
    "gnome-settings-daemon",
    "gnome-keyring",
    "nautilus",
    "xdg-desktop-portal-gnome",
    "gnome-backgrounds",
    "gnome-tweaks",
    "extension-manager",
    "gnome-browser-connector",
    "inter-font",
    "ghostty",
    "unzip",
    "curl",
    "git",
];

const AUR_PACKAGES: [&str; 3] = ["whitesur-gtk-theme", "whitesur-icon-theme", "whitesur-cursor-theme-git"];

const HOME_PLACEHOLDER: &[u8] = b"@HOME@";
const SYSTEM_EXTENSION_DIRECTORY: &str = "/usr/share/gnome-shell/extensions";
const SDDM_THEMES_DIRECTORY: &str = "/usr/share/sddm/themes";
const SDDM_CONFIG_SOURCES: [&str; 3] = ["/usr/lib/sddm/sddm.conf.d", "/etc/sddm.conf", "/etc/sddm.conf.d"];
const SDDM_GREETER_VARIABLES: [&str; 1] = ["QML_XHR_ALLOW_FILE_READ=1"];
const WALLPAPER_REPOSITORY: &str = "https://github.com/vinceliuice/WhiteSur-wallpapers.git";

pub fn run(runner: &Runner, paths: &Paths) -> Result<()> {
    if effective_user_is_root()? {
        bail!("run as your user, not root");
    }
    let executable = env::current_exe().context("cannot locate the elrice binary")?;
    if !paths::is_inside(&executable, &paths.root) {
        bail!("clone this repo to {} first", paths.root.display());
    }
    let root = &paths.root;
    let home = &paths.home;
    let state = root.join(".installed");
    let extension_directory = home.join(".local/share/gnome-shell/extensions");
    create_directory(runner, &state)?;

    runner.step(&format!("Pointing rice files at {}", home.display()));
    replace_home_placeholder(runner, root, home)?;

    runner.step("Installing GNOME core (no gdm, display manager untouched)");
    record_preexisting_packages(runner, &PACMAN_PACKAGES, &state.join("pacman-preexisting"))?;
    runner.run(Command::new("sudo").args(["pacman", "-S", "--needed"]).args(PACMAN_PACKAGES))?;
    write_file(runner, &state.join("pacman-requested"), package_lines(&PACMAN_PACKAGES).as_bytes())?;

    runner.step("Installing WhiteSur themes (AUR)");
    record_preexisting_packages(runner, &AUR_PACKAGES, &state.join("aur-preexisting"))?;
    runner.run(Command::new("yay").args(["-S", "--needed"]).args(AUR_PACKAGES))?;
    write_file(runner, &state.join("aur-requested"), package_lines(&AUR_PACKAGES).as_bytes())?;

    let shell_version = shell_major_version(runner)?;
    runner.step(&format!("GNOME Shell major version: {shell_version}"));

    runner.step(&format!("Installing extensions compatible with Shell {shell_version}"));
    install_extensions(runner, &state, &extension_directory, &shell_version)?;
    let standby_link = extension_directory.join(STANDBY_EXTENSION);
    runner
        .symlink_force(&root.join("extensions").join(STANDBY_EXTENSION), &standby_link)
        .with_context(|| format!("cannot link {}", standby_link.display()))?;

    runner.step("Wallpaper");
    ensure_wallpaper(runner, root)?;

    runner.step("Loading isolated dconf database (~/.config/dconf/gnomemacos)");
    let settings_file = root.join("dconf/gnome-macos.ini");
    let settings = fs::read(&settings_file).with_context(|| format!("cannot read {}", settings_file.display()))?;
    runner.run_with_input(
        Command::new("dconf")
            .args(["load", "/"])
            .env("DCONF_PROFILE", root.join("dconf/profile")),
        &settings,
        &settings_file.display().to_string(),
    )?;

    let monitors = home.join(".config/monitors.xml");
    if !monitors.is_file() {
        runner
            .install_file(&root.join("monitors.xml"), &monitors, 0o644)
            .with_context(|| format!("cannot install {}", monitors.display()))?;
    }

    runner.step("Session cleanup unit");
    let user_units = home.join(".config/systemd/user");
    create_directory(runner, &user_units)?;
    let unit_link = user_units.join(CLEANUP_UNIT);
    runner
        .symlink_force(&root.join("systemd").join(CLEANUP_UNIT), &unit_link)
        .with_context(|| format!("cannot link {}", unit_link.display()))?;
    runner.run(Command::new("systemctl").args(["--user", "daemon-reload"]))?;
    runner.run(Command::new("systemctl").args(["--user", "enable", CLEANUP_UNIT]))?;

    runner.step("Pending notification store for the login screen");
    let user_name = env::var("USER").context("USER is not set")?;
    runner.run(
        Command::new("sudo")
            .args(["install", "-d", "-m", "755", "-o", &user_name, "-g", &user_name, PENDING_DIRECTORY]),
    )?;

    runner.step("Login screen theme (SDDM)");
    if Path::new(SDDM_THEMES_DIRECTORY).is_dir() {
        if runner.prompt_yes("Install the macOS Glass SDDM theme and make it active? [y/N] ")? {
            runner.run(
                Command::new("sudo")
                    .args(["cp", "-r"])
                    .arg(root.join("sddm/macos-glass"))
                    .arg(format!("{SDDM_THEMES_DIRECTORY}/")),
            )?;
            let contents = sddm_config_contents(inherited_greeter_environment().as_deref());
            runner.run_with_input(
                Command::new("sudo").args(["tee", SDDM_CONFIG]).stdout(Stdio::null()),
                contents.as_bytes(),
                &contents,
            )?;
        }
    } else {
        println!("  SDDM not found, skipped");
    }

    runner.step("Session entry for the display manager");
    runner.run(
        Command::new("sudo")
            .args(["install", "-Dm644"])
            .arg(root.join("session/gnome-macos.desktop"))
            .arg(SESSION_ENTRY),
    )?;

    runner.step("Done. Log out, pick 'GNOME (macOS rice)' in SDDM. Avoid plain 'GNOME': it uses the shared dconf db.");
    Ok(())
}

fn effective_user_is_root() -> Result<bool> {
    let status = fs::read_to_string("/proc/self/status").context("cannot read /proc/self/status")?;
    let effective_uid = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .and_then(|ids| ids.split_whitespace().nth(1))
        .context("no Uid line in /proc/self/status")?;
    Ok(effective_uid == "0")
}

fn replace_home_placeholder(runner: &Runner, root: &Path, home: &Path) -> Result<()> {
    let replacement = home.as_os_str().as_bytes();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = fs::read_dir(&directory).with_context(|| format!("cannot read {}", directory.display()))?;
        for entry in entries {
            let entry = entry.with_context(|| format!("cannot read {}", directory.display()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .with_context(|| format!("cannot stat {}", path.display()))?;
            if file_type.is_dir() {
                if !matches!(entry.file_name().as_bytes(), b".git" | b"rust") {
                    pending.push(path);
                }
                continue;
            }
            if !file_type.is_file() || entry.file_name().as_bytes().ends_with(b".md") {
                continue;
            }
            let contents = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
            if contents.contains(&0) || !contains_placeholder(&contents) {
                continue;
            }
            write_file(runner, &path, &replace_placeholder(&contents, replacement))?;
        }
    }
    Ok(())
}

fn contains_placeholder(contents: &[u8]) -> bool {
    contents.windows(HOME_PLACEHOLDER.len()).any(|window| window == HOME_PLACEHOLDER)
}

fn replace_placeholder(contents: &[u8], replacement: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(contents.len() + replacement.len() * 4);
    let mut index = 0;
    while index < contents.len() {
        if contents[index..].starts_with(HOME_PLACEHOLDER) {
            result.extend_from_slice(replacement);
            index += HOME_PLACEHOLDER.len();
        } else {
            result.push(contents[index]);
            index += 1;
        }
    }
    result
}

fn record_preexisting_packages(runner: &Runner, packages: &[&str], destination: &Path) -> Result<()> {
    let (_, output) = runner.query(Command::new("pacman").arg("-Qq").args(packages))?;
    let mut installed: Vec<&str> = output.lines().filter(|line| !line.is_empty()).collect();
    installed.sort_unstable();
    let mut contents = installed.join("\n");
    if !contents.is_empty() {
        contents.push('\n');
    }
    write_file(runner, destination, contents.as_bytes())
}

fn package_lines(packages: &[&str]) -> String {
    let mut lines = packages.join("\n");
    lines.push('\n');
    lines
}

fn shell_major_version(runner: &Runner) -> Result<String> {
    let (succeeded, output) = runner.query(Command::new("gnome-shell").arg("--version"))?;
    if !succeeded {
        bail!("gnome-shell --version failed");
    }
    first_number(&output).with_context(|| format!("no version number in {output:?}"))
}

fn first_number(text: &str) -> Option<String> {
    let start = text.find(|character: char| character.is_ascii_digit())?;
    let digits: String = text[start..].chars().take_while(char::is_ascii_digit).collect();
    Some(digits)
}

fn install_extensions(runner: &Runner, state: &Path, extension_directory: &Path, shell_version: &str) -> Result<()> {
    create_directory(runner, extension_directory)?;
    let installed_list = state.join("extensions");
    let preexisting_list = state.join("extensions-preexisting");
    write_file(runner, &installed_list, b"")?;
    let mut preexisting = read_lines(&preexisting_list)?;

    for uuid in EXTENSIONS {
        if extension_directory.join(uuid).is_dir() && !preexisting.iter().any(|line| line == uuid) {
            append_line(runner, &preexisting_list, uuid)?;
            preexisting.push(uuid.to_owned());
        }
        if Path::new(SYSTEM_EXTENSION_DIRECTORY).join(uuid).is_dir() {
            println!("  {uuid}: provided by system package");
            continue;
        }
        let info_url = format!("https://extensions.gnome.org/extension-info/?uuid={uuid}&shell_version={shell_version}");
        let (found, info) = runner.query(Command::new("curl").args(["-fsSL", &info_url]))?;
        if !found {
            println!("  {uuid}: NOT compatible with Shell {shell_version}, skipped");
            continue;
        }
        let version = top_level_field(&info, "version").with_context(|| format!("no version in {uuid} info"))?;
        let version_tag =
            top_level_field(&info, "version_tag").with_context(|| format!("no version_tag in {uuid} info"))?;

        let archive = env::temp_dir().join(format!("elrice-{}-{uuid}.zip", process::id()));
        runner.run(
            Command::new("curl")
                .args(["-fsSL", "-o"])
                .arg(&archive)
                .arg(format!(
                    "https://extensions.gnome.org/download-extension/{uuid}.shell-extension.zip?version_tag={version_tag}"
                )),
        )?;
        let installed = runner.run(Command::new("gnome-extensions").args(["install", "--force"]).arg(&archive));
        runner
            .remove_file(&archive)
            .with_context(|| format!("cannot remove {}", archive.display()))?;
        installed?;
        runner.run_ignoring_failure(
            Command::new("glib-compile-schemas")
                .arg(extension_directory.join(uuid).join("schemas"))
                .stderr(Stdio::null()),
        );
        append_line(runner, &installed_list, &format!("{uuid} {version}"))?;
        println!("  {uuid}: v{version}");
    }
    Ok(())
}

fn ensure_wallpaper(runner: &Runner, root: &Path) -> Result<()> {
    let wallpaper = root.join("wallpaper/wallpaper.jpg");
    if wallpaper.is_file() {
        return Ok(());
    }
    let clone_parent = env::temp_dir().join(format!("elrice-wallpapers-{}", process::id()));
    let clone_directory = clone_parent.join("w");
    runner.run(
        Command::new("git")
            .args(["clone", "--depth", "1", WALLPAPER_REPOSITORY])
            .arg(&clone_directory),
    )?;
    if runner.is_dry_run() {
        println!(
            "pick the last *monterey*dark* jpg/png (else the first jpg/png), then magick or cp it to {}",
            wallpaper.display()
        );
    } else {
        let mut images = image_files(&clone_directory)?;
        images.sort();
        let pick = images
            .iter()
            .rev()
            .find(|image| is_monterey_dark(image))
            .or_else(|| images.first())
            .context("no wallpaper image in WhiteSur-wallpapers")?;
        let converted = Command::new("magick")
            .arg(pick)
            .arg(&wallpaper)
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !converted {
            fs::copy(pick, &wallpaper)
                .with_context(|| format!("cannot copy {} to {}", pick.display(), wallpaper.display()))?;
        }
    }
    runner
        .remove_dir_all(&clone_parent)
        .with_context(|| format!("cannot remove {}", clone_parent.display()))
}

fn image_files(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut images = Vec::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current).with_context(|| format!("cannot read {}", current.display()))? {
            let entry = entry.with_context(|| format!("cannot read {}", current.display()))?;
            let file_type = entry.file_type().with_context(|| format!("cannot stat {}", entry.path().display()))?;
            let name = entry.file_name();
            if file_type.is_dir() && name != ".git" {
                pending.push(entry.path());
            } else if file_type.is_file() && is_image_name(&name.to_string_lossy()) {
                images.push(entry.path());
            }
        }
    }
    Ok(images)
}

fn is_image_name(name: &str) -> bool {
    name.ends_with(".jpg") || name.ends_with(".png")
}

fn is_monterey_dark(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let name = name.to_string_lossy().to_lowercase();
    name.find("monterey")
        .is_some_and(|position| name[position + "monterey".len()..].contains("dark"))
}

fn create_directory(runner: &Runner, path: &Path) -> Result<()> {
    runner
        .create_dir_all(path)
        .with_context(|| format!("cannot create {}", path.display()))
}

fn write_file(runner: &Runner, path: &Path, contents: &[u8]) -> Result<()> {
    runner
        .write(path, contents)
        .with_context(|| format!("cannot write {}", path.display()))
}

fn append_line(runner: &Runner, path: &Path, line: &str) -> Result<()> {
    runner
        .append_line(path, line)
        .with_context(|| format!("cannot append to {}", path.display()))
}

fn inherited_greeter_environment() -> Option<String> {
    let mut files = Vec::new();
    for source in SDDM_CONFIG_SOURCES {
        let path = Path::new(source);
        if path.is_file() {
            files.push(path.to_path_buf());
        } else if let Ok(entries) = fs::read_dir(path) {
            let mut directory_files: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|file| file.extension().is_some_and(|extension| extension == "conf"))
                .filter(|file| file != Path::new(SDDM_CONFIG))
                .collect();
            directory_files.sort();
            files.extend(directory_files);
        }
    }
    files
        .iter()
        .filter_map(|file| fs::read_to_string(file).ok())
        .filter_map(|text| greeter_environment_in(&text))
        .next_back()
}

fn greeter_environment_in(text: &str) -> Option<String> {
    let mut in_general = false;
    let mut found = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_general = line == "[General]";
        } else if in_general && let Some((key, value)) = line.split_once('=') && key.trim() == "GreeterEnvironment" {
            found = Some(value.trim().to_string());
        }
    }
    found
}

fn sddm_config_contents(inherited: Option<&str>) -> String {
    let mut variables: Vec<&str> = inherited
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|variable| !variable.is_empty())
        .collect();
    for required in SDDM_GREETER_VARIABLES {
        let name = required.split_once('=').map_or(required, |(name, _)| name);
        variables.retain(|variable| variable.split_once('=').map_or(*variable, |(key, _)| key) != name);
        variables.push(required);
    }
    format!("[Theme]\nCurrent=macos-glass\n\n[General]\nGreeterEnvironment={}\n", variables.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_every_home_placeholder() {
        assert_eq!(
            replace_placeholder(b"file://@HOME@/ELRICE/a @HOME@", b"/home/jules"),
            b"file:///home/jules/ELRICE/a /home/jules"
        );
        assert!(!contains_placeholder(b"@HOM"));
        assert!(contains_placeholder(b"x@HOME@"));
    }

    #[test]
    fn extracts_shell_major_version() {
        assert_eq!(first_number("GNOME Shell 51.1\n").as_deref(), Some("51"));
        assert_eq!(first_number("no digits"), None);
    }

    #[test]
    fn matches_wallpaper_names_like_find() {
        assert!(is_monterey_dark(Path::new("/w/Monterey-Dark.jpg")));
        assert!(is_monterey_dark(Path::new("/w/monterey_night_dark.png")));
        assert!(!is_monterey_dark(Path::new("/w/dark-monterey.jpg")));
        assert!(is_image_name("a.png"));
        assert!(!is_image_name("a.JPG"));
    }

    #[test]
    fn sddm_config_keeps_inherited_greeter_environment() {
        let inherited = greeter_environment_in(
            "[Theme]\nCurrent=x\n[General]\nGreeterEnvironment=QT_WAYLAND_SHELL_INTEGRATION=layer-shell,QML_XHR_ALLOW_FILE_READ=0\n",
        );
        assert_eq!(
            sddm_config_contents(inherited.as_deref()),
            "[Theme]\nCurrent=macos-glass\n\n[General]\nGreeterEnvironment=QT_WAYLAND_SHELL_INTEGRATION=layer-shell,QML_XHR_ALLOW_FILE_READ=1\n"
        );
        assert_eq!(greeter_environment_in("[Wayland]\nGreeterEnvironment=A=1\n"), None);
        assert_eq!(
            sddm_config_contents(None),
            "[Theme]\nCurrent=macos-glass\n\n[General]\nGreeterEnvironment=QML_XHR_ALLOW_FILE_READ=1\n"
        );
    }
}
