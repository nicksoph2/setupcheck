//! The one place where the program touches the real computer.
//!
//! Every "run a command" or "read the system" call goes through the `System`
//! trait. The decisions for Windows, macOS and Linux are written elsewhere as
//! plain functions over this trait, so they can be tested on any computer with a
//! fake system (see `fake.rs`).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OsKind {
    Windows,
    Macos,
    Linux,
    Other,
}

impl OsKind {
    pub fn from_std(name: &str) -> OsKind {
        match name {
            "windows" => OsKind::Windows,
            "macos" => OsKind::Macos,
            "linux" => OsKind::Linux,
            _ => OsKind::Other,
        }
    }

    pub fn plain_name(self) -> &'static str {
        match self {
            OsKind::Windows => "Windows",
            OsKind::Macos => "macOS",
            OsKind::Linux => "Linux",
            OsKind::Other => "an operating system this checker does not know",
        }
    }
}

/// What a finished command printed and whether it succeeded.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CmdOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait System {
    fn os(&self) -> OsKind;
    /// Chip type as Rust names it (`x86_64`, `aarch64`, ...).
    fn arch(&self) -> String;
    /// Run a program and capture its output. `None` if it could not be started
    /// (usually: it is not installed).
    fn run(&self, program: &str, args: &[&str]) -> Option<CmdOutput>;
    /// Same as `run`, inside a folder.
    /// Same as `run`, inside a folder, with extra settings (environment variables).
    fn run_in(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> Option<CmdOutput>;
    /// Run a program connected to the person's terminal, so they can see it and
    /// answer it (used only for installs they said yes to). True if it succeeded.
    fn run_visible(&self, program: &str, args: &[&str]) -> bool;
    /// Same as `run_visible`, inside a folder.
    fn run_visible_in(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> bool;
    /// Run a program in a folder, connected to the person's terminal (its questions
    /// and password prompts work), and return its exit code. `None` if it could not
    /// be started. Used only to start the "get ready" script the person agreed to.
    fn run_attached(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> Option<i32>;
    fn read_file(&self, path: &str) -> Option<String>;
    /// Write a small text file, making its folder first. Used only for the
    /// checker's own settings file.
    fn write_file(&self, path: &str, contents: &str) -> bool;
    fn file_exists(&self, path: &str) -> bool;
    fn is_dir(&self, path: &str) -> bool;
    /// True when the file system marks this path read-only (used on Windows).
    fn is_readonly(&self, path: &str) -> bool;
    fn env(&self, name: &str) -> Option<String>;
    /// A plain TCP connection to `host:port`. No data is sent.
    fn can_connect(&self, host: &str, port: u16) -> bool;
    fn temp_dir(&self) -> PathBuf;
    fn make_dir(&self, path: &Path) -> bool;
    fn remove_dir(&self, path: &Path);
    /// Is a program with this name on the PATH? Only looks; never starts it.
    fn find_program(&self, name: &str) -> bool {
        crate::platform::find_on_path(self, name)
    }
    /// Is `cargo-<name>` on the PATH or in Cargo's own bin folder? Only looks.
    fn find_cargo_subcommand(&self, name: &str) -> bool {
        crate::platform::find_cargo_subcommand(self, name)
    }
    /// Show a line of text to the person.
    fn say(&self, text: &str);
    /// Ask a yes/no question. Anything but a clear yes counts as no.
    fn ask_yes_no(&self, question: &str) -> bool;
    /// Ask for a line of text. Pressing Enter gives `default`.
    fn ask_text(&self, question: &str, default: &str) -> String;
    /// Ask the one start question: true only when the person presses Enter on an
    /// empty line (or types yes). "no", anything else, or the end of input is false.
    fn ask_start(&self, question: &str) -> bool;
    /// True when a person can answer questions (input comes from a terminal).
    fn is_terminal(&self) -> bool;
    /// Show a message and wait until the person presses Enter.
    fn wait_for_enter(&self, message: &str);
}

/// The real computer.
pub struct RealSystem;

fn output_of(cmd: &mut Command) -> Option<CmdOutput> {
    let out = cmd.stdin(Stdio::null()).output().ok()?;
    Some(CmdOutput {
        success: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// On Windows, tools such as npm are `.cmd` files, which `Command` does not
/// find by bare name. Try the `.cmd` name when the bare name is not found.
fn command_for(program: &str) -> Vec<String> {
    if cfg!(windows) {
        vec![program.to_string(), format!("{program}.cmd")]
    } else {
        vec![program.to_string()]
    }
}

impl System for RealSystem {
    fn os(&self) -> OsKind {
        OsKind::from_std(std::env::consts::OS)
    }

    fn arch(&self) -> String {
        std::env::consts::ARCH.to_string()
    }

    fn run(&self, program: &str, args: &[&str]) -> Option<CmdOutput> {
        command_for(program)
            .iter()
            .find_map(|p| output_of(Command::new(p).args(args)))
    }

    fn run_in(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> Option<CmdOutput> {
        command_for(program).iter().find_map(|p| {
            output_of(
                Command::new(p)
                    .args(args)
                    .current_dir(dir)
                    .envs(env.iter().map(|(k, v)| (k, v))),
            )
        })
    }

    fn run_attached(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> Option<i32> {
        Command::new(program)
            .args(args)
            .current_dir(dir)
            .envs(env.iter().map(|(k, v)| (k, v)))
            .status()
            .ok()
            .map(|s| s.code().unwrap_or(-1))
    }

    fn run_visible(&self, program: &str, args: &[&str]) -> bool {
        command_for(program)
            .iter()
            .find_map(|p| Command::new(p).args(args).status().ok())
            .is_some_and(|s| s.success())
    }

    fn run_visible_in(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> bool {
        command_for(program)
            .iter()
            .find_map(|p| {
                Command::new(p)
                    .args(args)
                    .current_dir(dir)
                    .envs(env.iter().map(|(k, v)| (k, v)))
                    .status()
                    .ok()
            })
            .is_some_and(|s| s.success())
    }

    fn read_file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn write_file(&self, path: &str, contents: &str) -> bool {
        let p = Path::new(path);
        if let Some(parent) = p.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        std::fs::write(p, contents).is_ok()
    }

    fn is_dir(&self, path: &str) -> bool {
        Path::new(path).is_dir()
    }

    fn is_readonly(&self, path: &str) -> bool {
        std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
    }

    fn file_exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }

    fn can_connect(&self, host: &str, port: u16) -> bool {
        use std::net::{TcpStream, ToSocketAddrs};
        let Ok(addrs) = (host, port).to_socket_addrs() else {
            return false;
        };
        addrs
            .take(4)
            .any(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).is_ok())
    }

    fn temp_dir(&self) -> PathBuf {
        std::env::temp_dir()
    }

    fn make_dir(&self, path: &Path) -> bool {
        std::fs::create_dir_all(path).is_ok()
    }

    fn remove_dir(&self, path: &Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    fn say(&self, text: &str) {
        println!("{text}");
    }

    fn ask_yes_no(&self, question: &str) -> bool {
        print!("{question} (yes/no): ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() {
            return false;
        }
        matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
    }

    fn ask_text(&self, question: &str, default: &str) -> String {
        if default.is_empty() {
            print!("{question}: ");
        } else {
            print!("{question} [{default}]: ");
        }
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() || line.trim().is_empty() {
            return default.to_string();
        }
        line.trim().to_string()
    }

    fn ask_start(&self, question: &str) -> bool {
        print!("{question}: ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        match std::io::stdin().lock().read_line(&mut line) {
            Ok(n) if n > 0 => {
                let a = line.trim().to_lowercase();
                a.is_empty() || a == "y" || a == "yes"
            }
            _ => false,
        }
    }

    fn is_terminal(&self) -> bool {
        use std::io::IsTerminal;
        std::io::stdin().is_terminal()
    }

    fn wait_for_enter(&self, message: &str) {
        print!("{message}");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        let _ = std::io::stdin().lock().read_line(&mut line);
    }
}
