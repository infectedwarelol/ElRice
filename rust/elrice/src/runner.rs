use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

pub struct Runner {
    dry_run: bool,
}

impl Runner {
    pub fn new(dry_run: bool) -> Self {
        Self { dry_run }
    }

    pub fn is_dry_run(&self) -> bool {
        self.dry_run
    }

    pub fn step(&self, message: &str) {
        println!("\n\x1b[1;34m==> {message}\x1b[0m");
    }

    pub fn run(&self, command: &mut Command) -> Result<()> {
        if self.dry_run {
            println!("{}", describe(command));
            return Ok(());
        }
        let status = command
            .status()
            .with_context(|| format!("cannot start {}", describe(command)))?;
        if !status.success() {
            bail!("{} failed with {status}", describe(command));
        }
        Ok(())
    }

    pub fn run_ignoring_failure(&self, command: &mut Command) {
        if self.dry_run {
            println!("{} || true", describe(command));
            return;
        }
        if let Err(error) = command.status() {
            eprintln!("skipped {}: {error}", describe(command));
        }
    }

    pub fn run_with_input(&self, command: &mut Command, input: &[u8], input_label: &str) -> Result<()> {
        if self.dry_run {
            println!("{} < {input_label}", describe(command));
            return Ok(());
        }
        let mut child = command
            .stdin(Stdio::piped())
            .spawn()
            .with_context(|| format!("cannot start {}", describe(command)))?;
        let mut stdin = child.stdin.take().context("child stdin unavailable")?;
        stdin
            .write_all(input)
            .with_context(|| format!("cannot write {input_label} to {}", describe(command)))?;
        drop(stdin);
        let status = child
            .wait()
            .with_context(|| format!("cannot wait for {}", describe(command)))?;
        if !status.success() {
            bail!("{} failed with {status}", describe(command));
        }
        Ok(())
    }

    pub fn query(&self, command: &mut Command) -> Result<(bool, String)> {
        let output = command
            .stderr(Stdio::null())
            .output()
            .with_context(|| format!("cannot start {}", describe(command)))?;
        Ok((output.status.success(), String::from_utf8_lossy(&output.stdout).into_owned()))
    }

    pub fn prompt_yes(&self, question: &str) -> Result<bool> {
        if self.dry_run {
            println!("{question}(dry run: assuming yes)");
            return Ok(true);
        }
        print!("{question}");
        io::stdout().flush().context("cannot flush stdout")?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer).context("cannot read answer")?;
        Ok(answer.to_lowercase().starts_with('y'))
    }

    pub fn exec(&self, command: &mut Command) -> Result<()> {
        if self.dry_run {
            println!("exec {}", describe(command));
            return Ok(());
        }
        let error = command.exec();
        Err(error).with_context(|| format!("cannot exec {}", describe(command)))
    }

    pub fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        if self.dry_run {
            println!("mkdir -p {}", path.display());
            return Ok(());
        }
        fs::create_dir_all(path)
    }

    pub fn symlink(&self, target: &Path, link: &Path) -> io::Result<()> {
        if self.dry_run {
            println!("ln -s {} {}", target.display(), link.display());
            return Ok(());
        }
        symlink(target, link)
    }

    pub fn symlink_force(&self, target: &Path, link: &Path) -> io::Result<()> {
        if self.dry_run {
            println!("ln -sfn {} {}", target.display(), link.display());
            return Ok(());
        }
        match fs::symlink_metadata(link) {
            Ok(metadata) if metadata.is_dir() => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("{} is a directory", link.display()),
                ));
            }
            Ok(_) => fs::remove_file(link)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        symlink(target, link)
    }

    pub fn remove_file(&self, path: &Path) -> io::Result<()> {
        if self.dry_run {
            println!("rm -f {}", path.display());
            return Ok(());
        }
        ignore_missing(fs::remove_file(path))
    }

    pub fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        if self.dry_run {
            println!("rm -rf {}", path.display());
            return Ok(());
        }
        ignore_missing(fs::remove_dir_all(path))
    }

    pub fn write(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        if self.dry_run {
            println!("write {} ({} bytes)", path.display(), contents.len());
            return Ok(());
        }
        fs::write(path, contents)
    }

    pub fn append_line(&self, path: &Path, line: &str) -> io::Result<()> {
        if self.dry_run {
            println!("echo {} >> {}", quote(OsStr::new(line)), path.display());
            return Ok(());
        }
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{line}")
    }

    pub fn install_file(&self, source: &Path, destination: &Path, mode: u32) -> io::Result<()> {
        if self.dry_run {
            println!("install -Dm{mode:o} {} {}", source.display(), destination.display());
            return Ok(());
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, destination)?;
        fs::set_permissions(destination, fs::Permissions::from_mode(mode))
    }
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

pub fn describe(command: &Command) -> String {
    let mut parts = Vec::new();
    for (key, value) in command.get_envs() {
        if let Some(value) = value {
            parts.push(format!("{}={}", key.to_string_lossy(), quote(value)));
        }
    }
    parts.push(quote(command.get_program()));
    parts.extend(command.get_args().map(quote));
    parts.join(" ")
}

fn quote(argument: &OsStr) -> String {
    let text = argument.to_string_lossy();
    let needs_quotes = text.is_empty()
        || text
            .chars()
            .any(|character| character.is_whitespace() || "'\"$`\\&|;<>()*?[]{}!#~".contains(character));
    if needs_quotes {
        format!("'{}'", text.replace('\'', "'\\''"))
    } else {
        text.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_commands_with_shell_quoting() {
        let mut command = Command::new("sudo");
        command.env("DCONF_PROFILE", "/a b").args(["tee", "it's", "plain"]);
        assert_eq!(describe(&command), "DCONF_PROFILE='/a b' sudo tee 'it'\\''s' plain");
    }
}
