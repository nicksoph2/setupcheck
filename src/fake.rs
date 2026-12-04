//! A pretend computer for tests. Every answer is set up by the test.

use crate::system::{CmdOutput, OsKind, System};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub struct FakeSystem {
    pub os: OsKind,
    pub arch: String,
    /// Key: the program and its arguments joined by single spaces.
    pub commands: HashMap<String, CmdOutput>,
    pub files: HashMap<String, String>,
    pub env: HashMap<String, String>,
    pub reachable: HashSet<String>,
    pub answers: RefCell<VecDeque<bool>>,
    /// Every command run, in order, with `run`, `run_in` or `run_visible`.
    pub ran: RefCell<Vec<String>>,
    /// Commands run with `run_visible` (installs).
    pub ran_visible: RefCell<Vec<String>>,
    /// Commands that `run_visible` should report as failed.
    pub visible_fails: HashSet<String>,
    /// After a visible command succeeds, these command answers change.
    pub after_install: HashMap<String, Vec<(String, CmdOutput)>>,
    pub said: RefCell<Vec<String>>,
    pub questions: RefCell<Vec<String>>,
    pub dynamic: RefCell<HashMap<String, CmdOutput>>,
    /// Answers for any command starting with the given text.
    pub prefix_commands: Vec<(String, CmdOutput)>,
    pub dirs: HashSet<String>,
    /// After a visible command succeeds, these folders (content `None`) and
    /// files appear.
    pub after_install_paths: HashMap<String, Vec<(String, Option<String>)>>,
    pub appeared: RefCell<HashMap<String, Option<String>>>,
    pub readonly: HashSet<String>,
    pub terminal: bool,
    pub text_answers: RefCell<VecDeque<String>>,
    pub written: RefCell<HashMap<String, String>>,
    pub made_dirs: RefCell<Vec<String>>,
    /// Visible commands run inside a folder: (folder, command).
    pub ran_visible_in: RefCell<Vec<(String, String)>>,
    /// Programs run attached to the terminal: (folder, settings and command).
    pub attached: RefCell<Vec<(String, String)>>,
    /// The exit code each attached run gives; `None` means it cannot start.
    pub attached_code: Option<i32>,
}

pub fn ok(stdout: &str) -> CmdOutput {
    CmdOutput {
        success: true,
        stdout: stdout.to_string(),
        stderr: String::new(),
    }
}

pub fn fail(stderr: &str) -> CmdOutput {
    CmdOutput {
        success: false,
        stdout: String::new(),
        stderr: stderr.to_string(),
    }
}

fn key(program: &str, args: &[&str]) -> String {
    let mut k = program.to_string();
    for a in args {
        k.push(' ');
        k.push_str(a);
    }
    k
}

impl FakeSystem {
    pub fn new(os: OsKind) -> FakeSystem {
        FakeSystem {
            os,
            arch: "x86_64".into(),
            commands: HashMap::new(),
            files: HashMap::new(),
            env: HashMap::new(),
            reachable: HashSet::new(),
            answers: RefCell::new(VecDeque::new()),
            ran: RefCell::new(Vec::new()),
            ran_visible: RefCell::new(Vec::new()),
            visible_fails: HashSet::new(),
            after_install: HashMap::new(),
            said: RefCell::new(Vec::new()),
            questions: RefCell::new(Vec::new()),
            dynamic: RefCell::new(HashMap::new()),
            prefix_commands: Vec::new(),
            dirs: HashSet::new(),
            after_install_paths: HashMap::new(),
            appeared: RefCell::new(HashMap::new()),
            readonly: HashSet::new(),
            terminal: false,
            text_answers: RefCell::new(VecDeque::new()),
            written: RefCell::new(HashMap::new()),
            made_dirs: RefCell::new(Vec::new()),
            ran_visible_in: RefCell::new(Vec::new()),
            attached: RefCell::new(Vec::new()),
            attached_code: None,
        }
    }

    pub fn cmd(&mut self, line: &str, out: CmdOutput) -> &mut Self {
        self.commands.insert(line.to_string(), out);
        self
    }

    /// A folder that exists. On Linux and macOS it is writable unless `writable` is
    /// false (answered through `test -w`); on Windows through the read-only mark.
    pub fn dir(&mut self, path: &str, writable: bool) -> &mut Self {
        self.dirs.insert(path.to_string());
        if self.os == OsKind::Windows {
            if !writable {
                self.readonly.insert(path.to_string());
            }
        } else {
            let out = if writable { ok("") } else { fail("") };
            self.commands.insert(format!("test -w {path}"), out);
        }
        self
    }

    pub fn answer(&self, yes: bool) {
        self.answers.borrow_mut().push_back(yes);
    }

    fn lookup(&self, k: &str) -> Option<CmdOutput> {
        if let Some(o) = self.dynamic.borrow().get(k) {
            return Some(o.clone());
        }
        self.commands.get(k).cloned().or_else(|| {
            self.prefix_commands
                .iter()
                .find(|(p, _)| k.starts_with(p.as_str()))
                .map(|(_, o)| o.clone())
        })
    }
}

impl System for FakeSystem {
    fn os(&self) -> OsKind {
        self.os
    }
    fn arch(&self) -> String {
        self.arch.clone()
    }
    fn run(&self, program: &str, args: &[&str]) -> Option<CmdOutput> {
        let k = key(program, args);
        self.ran.borrow_mut().push(k.clone());
        self.lookup(&k)
    }
    fn run_in(
        &self,
        _dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> Option<CmdOutput> {
        // Settings are written in front, as a person would see them on Linux.
        let mut words: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
        if words.is_empty() {
            return self.run(program, args);
        }
        words.push(program.to_string());
        let rest: Vec<&str> = words[1..]
            .iter()
            .map(|s| s.as_str())
            .chain(args.iter().copied())
            .collect();
        self.run(&words[0], &rest)
    }
    fn run_visible(&self, program: &str, args: &[&str]) -> bool {
        let k = key(program, args);
        self.ran.borrow_mut().push(k.clone());
        self.ran_visible.borrow_mut().push(k.clone());
        if self.visible_fails.contains(&k) {
            return false;
        }
        if let Some(paths) = self.after_install_paths.get(&k) {
            for (p, c) in paths {
                self.appeared.borrow_mut().insert(p.clone(), c.clone());
            }
        }
        if let Some(changes) = self.after_install.get(&k) {
            for (c, o) in changes {
                self.dynamic.borrow_mut().insert(c.clone(), o.clone());
            }
        }
        true
    }
    fn read_file(&self, path: &str) -> Option<String> {
        self.files
            .get(path)
            .cloned()
            .or_else(|| self.appeared.borrow().get(path).cloned().flatten())
    }
    fn file_exists(&self, path: &str) -> bool {
        self.files.contains_key(path) || self.dirs.contains(path)
    }
    fn is_dir(&self, path: &str) -> bool {
        self.dirs.contains(path) || matches!(self.appeared.borrow().get(path), Some(None))
    }
    fn is_readonly(&self, path: &str) -> bool {
        self.readonly.contains(path)
    }
    fn write_file(&self, path: &str, contents: &str) -> bool {
        self.written
            .borrow_mut()
            .insert(path.to_string(), contents.to_string());
        true
    }
    fn run_attached(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> Option<i32> {
        let mut words: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
        words.push(program.to_string());
        words.extend(args.iter().map(|a| a.to_string()));
        self.attached
            .borrow_mut()
            .push((dir.to_string_lossy().to_string(), words.join(" ")));
        self.attached_code
    }
    fn run_visible_in(
        &self,
        dir: &Path,
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> bool {
        if !env.is_empty() {
            let mut words: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
            words.push(program.to_string());
            let rest: Vec<&str> = words[1..]
                .iter()
                .map(|s| s.as_str())
                .chain(args.iter().copied())
                .collect();
            let ok = self.run_visible(&words[0], &rest);
            self.ran_visible_in
                .borrow_mut()
                .push((dir.to_string_lossy().to_string(), key(&words[0], &rest)));
            return ok;
        }
        let ok = self.run_visible(program, args);
        self.ran_visible_in
            .borrow_mut()
            .push((dir.to_string_lossy().to_string(), key(program, args)));
        ok
    }
    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }
    fn can_connect(&self, host: &str, _port: u16) -> bool {
        self.reachable.contains(host)
    }
    fn temp_dir(&self) -> PathBuf {
        PathBuf::from("/fake-tmp")
    }
    fn make_dir(&self, path: &Path) -> bool {
        self.made_dirs
            .borrow_mut()
            .push(path.to_string_lossy().to_string());
        true
    }
    fn remove_dir(&self, _path: &Path) {}
    fn say(&self, text: &str) {
        self.said.borrow_mut().push(text.to_string());
    }
    fn ask_yes_no(&self, question: &str) -> bool {
        self.questions.borrow_mut().push(question.to_string());
        self.answers.borrow_mut().pop_front().unwrap_or(false)
    }
    fn ask_start(&self, question: &str) -> bool {
        self.questions.borrow_mut().push(question.to_string());
        // No answer left counts as the end of input: no.
        match self.text_answers.borrow_mut().pop_front() {
            Some(a) => {
                let a = a.trim().to_lowercase();
                a.is_empty() || a == "y" || a == "yes"
            }
            None => false,
        }
    }
    fn ask_text(&self, question: &str, default: &str) -> String {
        self.questions.borrow_mut().push(question.to_string());
        match self.text_answers.borrow_mut().pop_front() {
            Some(a) if !a.trim().is_empty() => a,
            _ => default.to_string(),
        }
    }
    fn is_terminal(&self) -> bool {
        self.terminal
    }
    fn wait_for_enter(&self, message: &str) {
        self.said.borrow_mut().push(message.to_string());
    }
}

/// A fake computer with everything a typical Rust app needs, for each system.
/// Tests then remove or change single answers.
pub fn healthy(os: OsKind) -> FakeSystem {
    let mut s = FakeSystem::new(os);
    s.reachable.insert("github.com".into());
    s.reachable.insert("index.crates.io".into());
    s.cmd("git --version", ok("git version 2.43.0\n"))
        .cmd("git config --global --get user.name", ok("Sam Example\n"))
        .cmd(
            "git config --global --get user.email",
            ok("sam@example.com\n"),
        )
        .cmd("gh --version", ok("gh version 2.60.0 (2024-10-01)\n"))
        .cmd(
            "gh auth status",
            ok("Logged in to github.com account sam\n"),
        )
        .cmd("gh api user --jq .login", ok("sam\n"))
        .cmd("gh api repos/sam/demo --jq .fork", ok("true\n"))
        .cmd("rustup --version", ok("rustup 1.28.2 (2025-01-01)\n"))
        .cmd(
            "cargo --version",
            ok("cargo 1.97.0 (c980f4866 2026-06-30)\n"),
        )
        .cmd(
            "rustc --version",
            ok("rustc 1.97.0 (2d8144b78 2026-07-07)\n"),
        )
        .cmd(
            "rustup component list --installed",
            ok("cargo-x86_64\nclippy-x86_64-unknown-linux-gnu\nrustfmt-x86_64-unknown-linux-gnu\n"),
        )
        .cmd(
            "rustup target list --installed",
            ok("x86_64-unknown-linux-gnu\nwasm32-unknown-unknown\n"),
        )
        .cmd(
            "rustup toolchain list",
            ok("stable-x86_64-unknown-linux-gnu (default)\n"),
        )
        .cmd("node --version", ok("v24.13.0\n"))
        .cmd("trunk --version", ok("trunk 0.21.4\n"));
    match os {
        OsKind::Linux => {
            s.files.insert(
                "/etc/os-release".into(),
                "PRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\nID=ubuntu\nID_LIKE=debian\n".into(),
            );
            s.files.insert(
                "/proc/meminfo".into(),
                "MemTotal:       16384000 kB\n".into(),
            );
            s.env.insert("HOME".into(), "/home/sam".into());
            s.dir("/home/sam", true);
            s.cmd(
                "df -Pk /home/sam",
                ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 500000000 100000000 400000000 20% /\n"),
            )
            .cmd("cc --version", ok("cc (Ubuntu 13.2.0) 13.2.0\n"))
            .cmd("pkg-config --version", ok("1.8.1\n"))
            .cmd("dpkg-query -W -f=${Status} libssl-dev", ok("install ok installed"));
        }
        OsKind::Macos => {
            s.arch = "aarch64".into();
            s.env.insert("HOME".into(), "/Users/sam".into());
            s.dir("/Users/sam", true);
            s.cmd("sw_vers -productVersion", ok("15.2\n"))
                .cmd("sysctl -n hw.memsize", ok("17179869184\n"))
                .cmd(
                    "df -Pk /Users/sam",
                    ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s1 500000000 100000000 400000000 20% /\n"),
                )
                .cmd("xcode-select -p", ok("/Library/Developer/CommandLineTools\n"))
                .cmd("brew --version", ok("Homebrew 4.4.0\n"));
        }
        OsKind::Windows => {
            s.env.insert("USERPROFILE".into(), "C:\\Users\\sam".into());
            s.env
                .insert("APPDATA".into(), "C:\\Users\\sam\\AppData\\Roaming".into());
            s.dir("C:\\Users\\sam", true);
            s.cmd("cmd /C ver", ok("\r\nMicrosoft Windows [Version 10.0.22631.4602]\r\n"))
                .cmd(
                    "powershell -NoProfile -NonInteractive -Command (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory",
                    ok("17179869184\r\n"),
                )
                .cmd(
                    "powershell -NoProfile -NonInteractive -Command (Get-PSDrive -Name C).Free",
                    ok("400000000000\r\n"),
                )
                .cmd("winget --version", ok("v1.9.25200\r\n"))
                .cmd(
                    &format!("{} {}", crate::platform::VSWHERE, crate::platform::VSWHERE_ARGS.join(" ")),
                    ok("C:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools\r\n"),
                );
            s.files
                .insert(crate::platform::VSWHERE.into(), String::new());
        }
        OsKind::Other => {}
    }
    s
}

/// A completely fresh computer of each kind: nothing installed (no Git, no gh, no
/// Rust, no compiler tools, no Homebrew), not signed in, no Git name. Fresh Windows 11
/// has winget; a fresh Ubuntu desktop has wget but not curl.
pub fn fresh(os: OsKind) -> FakeSystem {
    let mut s = FakeSystem::new(os);
    s.reachable.insert("github.com".into());
    s.reachable.insert("index.crates.io".into());
    match os {
        OsKind::Linux => {
            s.files.insert(
                "/etc/os-release".into(),
                "PRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\nID=ubuntu\nID_LIKE=debian\n".into(),
            );
            s.files.insert(
                "/proc/meminfo".into(),
                "MemTotal:       16384000 kB\n".into(),
            );
            s.env.insert("HOME".into(), "/home/sam".into());
            s.env.insert("PATH".into(), "/usr/bin:/bin".into());
            s.files.insert("/usr/bin/wget".into(), String::new());
            s.files.insert("/usr/bin/apt-get".into(), String::new());
            s.dir("/home/sam", true);
            s.cmd(
                "df -Pk /home/sam",
                ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 500000000 100000000 400000000 20% /\n"),
            )
            .cmd("apt-get --version", ok("apt 2.7.14 (amd64)\n"));
        }
        OsKind::Macos => {
            s.arch = "aarch64".into();
            s.env.insert("HOME".into(), "/Users/sam".into());
            s.env
                .insert("PATH".into(), "/usr/bin:/bin:/usr/sbin:/sbin".into());
            s.files.insert("/usr/bin/curl".into(), String::new());
            s.dir("/Users/sam", true);
            s.cmd("sw_vers -productVersion", ok("15.2\n"))
                .cmd("sysctl -n hw.memsize", ok("17179869184\n"))
                .cmd(
                    "df -Pk /Users/sam",
                    ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s1 500000000 100000000 400000000 20% /\n"),
                )
                .cmd("xcode-select -p", fail("unable to get active developer directory"))
                .cmd("git --version", fail("xcrun: error: invalid active developer path"));
        }
        OsKind::Windows => {
            s.env.insert("USERPROFILE".into(), "C:\\Users\\sam".into());
            s.env
                .insert("APPDATA".into(), "C:\\Users\\sam\\AppData\\Roaming".into());
            s.dir("C:\\Users\\sam", true);
            s.cmd("cmd /C ver", ok("\r\nMicrosoft Windows [Version 10.0.26100.2605]\r\n"))
                .cmd(
                    "powershell -NoProfile -NonInteractive -Command (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory",
                    ok("17179869184\r\n"),
                )
                .cmd(
                    "powershell -NoProfile -NonInteractive -Command (Get-PSDrive -Name C).Free",
                    ok("400000000000\r\n"),
                )
                .cmd("winget --version", ok("v1.9.25200\r\n"));
        }
        OsKind::Other => {}
    }
    s
}
