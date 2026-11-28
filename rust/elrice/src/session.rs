use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

use anyhow::Result;

use crate::paths::Paths;
use crate::runner::Runner;

const GTK_DIRECTORIES: [&str; 2] = ["gtk-3.0", "gtk-4.0"];
const GTK_STYLESHEETS: [&str; 2] = ["gtk.css", "liquidglass.css"];
const DEFAULT_DATA_DIRS: &str = "/usr/local/share:/usr/share";

pub fn run(runner: &Runner, paths: &Paths, session_arguments: &[OsString]) -> Result<()> {
    let shared_config = paths.home.join(".config");
    let rice_config = paths.home.join(".config-gnome-macos");
    prepare_config(runner, &paths.root, &shared_config, &rice_config);

    let inherited_data_dirs = env::var_os("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| OsString::from(DEFAULT_DATA_DIRS));
    let mut data_dirs = paths.root.join("share").into_os_string();
    data_dirs.push(":");
    data_dirs.push(&inherited_data_dirs);

    runner.exec(
        Command::new("gnome-session")
            .args(session_arguments)
            .env("XDG_CONFIG_HOME", &rice_config)
            .env("DCONF_PROFILE", paths.root.join("dconf/profile"))
            .env("XDG_DATA_DIRS", data_dirs)
            .env("GNOME_MACOS_RICE", "1"),
    )
}

fn prepare_config(runner: &Runner, root: &Path, shared_config: &Path, rice_config: &Path) {
    for gtk_directory in GTK_DIRECTORIES {
        let directory = rice_config.join(gtk_directory);
        report(runner.create_dir_all(&directory), "create", &directory);
    }

    match fs::read_dir(shared_config) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if is_rice_owned(&name) {
                    continue;
                }
                let source = entry.path();
                if fs::metadata(&source).is_err() {
                    continue;
                }
                let link = rice_config.join(&name);
                if fs::symlink_metadata(&link).is_ok() {
                    continue;
                }
                report(runner.symlink(&source, &link), "link", &link);
            }
        }
        Err(error) => eprintln!("elrice session-start: cannot read {}: {error}", shared_config.display()),
    }

    for gtk_directory in GTK_DIRECTORIES {
        for stylesheet in GTK_STYLESHEETS {
            let link = rice_config.join(gtk_directory).join(stylesheet);
            report(
                runner.symlink_force(&root.join("gtk").join(gtk_directory).join(stylesheet), &link),
                "link",
                &link,
            );
        }
        let shared_bookmarks = shared_config.join(gtk_directory).join("bookmarks");
        let rice_bookmarks = rice_config.join(gtk_directory).join("bookmarks");
        if shared_bookmarks.exists() && !rice_bookmarks.exists() {
            report(runner.symlink(&shared_bookmarks, &rice_bookmarks), "link", &rice_bookmarks);
        }
    }

    let fastfetch_directory = rice_config.join("fastfetch");
    if fs::symlink_metadata(&fastfetch_directory).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        report(runner.remove_file(&fastfetch_directory), "remove", &fastfetch_directory);
    }
    report(runner.create_dir_all(&fastfetch_directory), "create", &fastfetch_directory);
    let fastfetch_config = fastfetch_directory.join("config.jsonc");
    report(
        runner.symlink_force(&root.join("fastfetch/config.jsonc"), &fastfetch_config),
        "link",
        &fastfetch_config,
    );
}

fn is_rice_owned(name: &OsStr) -> bool {
    let bytes = name.as_bytes();
    bytes.starts_with(b"..") || matches!(bytes, b"gtk-3.0" | b"gtk-4.0" | b"fastfetch")
}

fn report(result: io::Result<()>, action: &str, path: &Path) {
    if let Err(error) = result {
        eprintln!("elrice session-start: cannot {action} {}: {error}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::is_rice_owned;
    use std::ffi::OsStr;

    #[test]
    fn skips_rice_owned_and_double_dot_entries() {
        assert!(is_rice_owned(OsStr::new("gtk-3.0")));
        assert!(is_rice_owned(OsStr::new("gtk-4.0")));
        assert!(is_rice_owned(OsStr::new("fastfetch")));
        assert!(is_rice_owned(OsStr::new("..hidden")));
        assert!(!is_rice_owned(OsStr::new(".hidden")));
        assert!(!is_rice_owned(OsStr::new("fish")));
    }
}
