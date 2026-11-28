use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub const ROOT_DIRECTORY_NAME: &str = "ELRICE";
pub const ROOT_OVERRIDE_VARIABLE: &str = "ELRICE_ROOT";

pub struct Paths {
    pub home: PathBuf,
    pub root: PathBuf,
}

impl Paths {
    pub fn from_environment() -> Result<Self> {
        let home = env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .context("HOME is not set")?;
        let root = resolve_root(&home, env::var_os(ROOT_OVERRIDE_VARIABLE));
        Ok(Self { home, root })
    }
}

pub fn resolve_root(home: &Path, override_value: Option<OsString>) -> PathBuf {
    match override_value {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => home.join(ROOT_DIRECTORY_NAME),
    }
}

pub fn is_inside(candidate: &Path, root: &Path) -> bool {
    match (candidate.canonicalize(), root.canonicalize()) {
        (Ok(candidate), Ok(root)) => candidate.starts_with(root),
        _ => false,
    }
}

pub fn read_lines(path: &Path) -> Result<Vec<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::process;

    fn scratch_directory(name: &str) -> PathBuf {
        let directory = env::temp_dir().join(format!("elrice-test-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).expect("scratch directory");
        directory
    }

    #[test]
    fn root_defaults_to_home_elrice() {
        assert_eq!(resolve_root(Path::new("/home/user"), None), PathBuf::from("/home/user/ELRICE"));
        assert_eq!(
            resolve_root(Path::new("/home/user"), Some(OsString::new())),
            PathBuf::from("/home/user/ELRICE")
        );
    }

    #[test]
    fn root_override_wins() {
        assert_eq!(
            resolve_root(Path::new("/home/user"), Some(OsString::from("/srv/rice"))),
            PathBuf::from("/srv/rice")
        );
    }

    #[test]
    fn detects_binary_inside_root_through_symlinks() {
        let scratch = scratch_directory("inside");
        let root = scratch.join("ELRICE");
        let binary_directory = root.join("rust/target/release");
        fs::create_dir_all(&binary_directory).expect("binary directory");
        let binary = binary_directory.join("elrice");
        fs::write(&binary, b"").expect("binary");
        let linked_root = scratch.join("linked");
        symlink(&root, &linked_root).expect("root link");
        let outside = scratch.join("elsewhere");
        fs::write(&outside, b"").expect("outside file");

        assert!(is_inside(&binary, &root));
        assert!(is_inside(&linked_root.join("rust/target/release/elrice"), &root));
        assert!(is_inside(&binary, &linked_root));
        assert!(!is_inside(&outside, &root));
        assert!(!is_inside(&binary, &scratch.join("missing")));

        fs::remove_dir_all(&scratch).expect("cleanup");
    }

    #[test]
    fn missing_state_file_reads_as_empty() {
        let scratch = scratch_directory("lines");
        assert!(read_lines(&scratch.join("absent")).expect("absent").is_empty());
        fs::write(scratch.join("present"), "a\nb 1\n").expect("present");
        assert_eq!(read_lines(&scratch.join("present")).expect("present"), ["a", "b 1"]);
        fs::remove_dir_all(&scratch).expect("cleanup");
    }
}
