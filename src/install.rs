//! The one install-command builder.
//!
//! Every install command the program shows or runs is built here, from a fixed
//! set of installers that are part of the program. An app file only ever
//! supplies package names and versions; each one is checked again here against
//! the allowlist before it goes into a command.

use crate::platform::LinuxFamily;
use crate::system::OsKind;
use crate::validate::{
    is_apt_name, is_brew_name, is_crate_name, is_dnf_or_pacman_name, is_rustup_name, is_toolchain,
    is_version, is_winget_id,
};
use serde::Serialize;

/// The fixed, built-in set of installers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Installer {
    Rustup,
    Cargo,
    Winget,
    Homebrew,
    XcodeSelect,
    Apt,
    Dnf,
    Pacman,
    /// `gh repo fork <owner>/<repo> --clone`, run in the source folder.
    GhFork,
    /// `cargo check` or `cargo build`, run in the app's downloaded source folder.
    CargoBuild,
    /// Homebrew's own installer, downloaded from Homebrew's fixed address and run
    /// (macOS only). The whole command is `HOMEBREW_INSTALL`.
    HomebrewOfficial,
    /// Rust's own installer, downloaded from `https://sh.rustup.rs` and run (macOS
    /// and Linux). The whole command is `RUSTUP_INSTALL_CURL` or `RUSTUP_INSTALL_WGET`.
    RustupOfficial,
}

/// Homebrew's own install command, exactly as shown on https://brew.sh.
pub const HOMEBREW_INSTALL: &str =
    "/bin/bash -c \"$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\"";
/// Rust's own install command, as shown on https://rustup.rs, with `-y` so that it
/// installs the usual choices without asking.
pub const RUSTUP_INSTALL_CURL: &str =
    "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y";
/// The same with `wget`, for systems without `curl` (a fresh Ubuntu desktop).
pub const RUSTUP_INSTALL_WGET: &str = "wget -qO- https://sh.rustup.rs | sh -s -- -y";
/// The only commands ever downloaded and run: the two official installers.
pub const OFFICIAL_INSTALLS: [&str; 3] =
    [HOMEBREW_INSTALL, RUSTUP_INSTALL_CURL, RUSTUP_INSTALL_WGET];

/// How Rust's installer is downloaded on macOS and Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fetch {
    Curl,
    Wget,
}

/// A finished install command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstallCommand {
    pub installer: Installer,
    /// The program that is started.
    pub program: String,
    /// Its arguments, one by one (never passed through a shell).
    pub args: Vec<String>,
    /// True when the system will ask for the computer's password (sudo).
    /// The checker itself never reads, asks for or stores a password.
    pub asks_for_password: bool,
    /// The whole command as a person would type it.
    pub text: String,
    /// The folder the command runs in (made first if needed). `None`: anywhere.
    pub run_in: Option<String>,
    /// What will happen when it runs, in plain words.
    pub what_happens: String,
    /// How to tell it worked.
    pub how_to_tell: String,
    /// Settings (environment variables) the command runs with, from the built-in list.
    pub env: Vec<(String, String)>,
}

/// Something that can be installed.
#[derive(Debug, Clone, PartialEq)]
pub enum Need {
    /// Rust's own installer, rustup: Rust's official installer on macOS and Linux
    /// (fetched with `fetch`), winget on Windows.
    Rustup {
        fetch: Fetch,
    },
    /// Homebrew, with Homebrew's own installer (macOS).
    Homebrew,
    /// Make the latest stable Rust the one used by default.
    DefaultStableRust,
    /// Update the stable Rust to the latest release.
    UpdateStableRust,
    /// A specific Rust version, with components and targets.
    Toolchain {
        name: String,
        components: Vec<String>,
        targets: Vec<String>,
    },
    Component {
        name: String,
        toolchain: Option<String>,
    },
    Target {
        name: String,
        toolchain: Option<String>,
    },
    /// A tool published as a Rust crate, built with `cargo install --locked`.
    CargoCrate {
        name: String,
        version: Option<String>,
    },
    /// One package, named per installer. Empty names mean "not available there".
    Package(PackageNames),
    /// Several system packages for this system's installer.
    SystemPackages(Vec<String>),
    XcodeTools,
    MsvcBuildTools,
    /// Make the person's copy of the app on GitHub and download it into `folder`.
    ForkAndClone {
        owner: String,
        repo: String,
        folder: String,
    },
    /// Check or build the app in its downloaded source folder. Only `check` and
    /// `build`, with the allowlisted flags.
    CargoInFolder {
        cargo: crate::appbuild::RunnableCargo,
        folder: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackageNames {
    pub winget: Option<String>,
    pub brew: Option<String>,
    pub apt: Option<String>,
    pub dnf: Option<String>,
    pub pacman: Option<String>,
}

/// Why no command could be built, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub struct NoCommand(pub String);

fn quote(arg: &str) -> String {
    if arg.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

fn make(installer: Installer, args: Vec<String>) -> InstallCommand {
    let (program, args, sudo): (&str, Vec<String>, bool) = match installer {
        Installer::Rustup => ("rustup", args, false),
        Installer::Cargo => ("cargo", args, false),
        Installer::Winget => ("winget", args, false),
        Installer::Homebrew => ("brew", args, false),
        Installer::XcodeSelect => ("xcode-select", args, false),
        Installer::Apt => ("sudo", [vec!["apt-get".to_string()], args].concat(), true),
        Installer::Dnf => ("sudo", [vec!["dnf".to_string()], args].concat(), true),
        Installer::Pacman => ("sudo", [vec!["pacman".to_string()], args].concat(), true),
        Installer::GhFork => ("gh", args, false),
        Installer::CargoBuild => ("cargo", args, false),
        Installer::HomebrewOfficial => ("/bin/bash", args, false),
        Installer::RustupOfficial => ("sh", args, false),
    };
    let mut text = program.to_string();
    for a in &args {
        text.push(' ');
        text.push_str(&quote(a));
    }
    // The official installers are shown as their own fixed command.
    if matches!(
        installer,
        Installer::HomebrewOfficial | Installer::RustupOfficial
    ) {
        text = args.last().cloned().unwrap_or_default();
    }
    let (what_happens, how_to_tell) = plain_words(installer);
    InstallCommand {
        installer,
        program: program.to_string(),
        args,
        asks_for_password: sudo,
        text,
        run_in: None,
        what_happens: what_happens.to_string(),
        how_to_tell: how_to_tell.to_string(),
        env: Vec::new(),
    }
}

/// What each installer does when it runs, and how to tell it worked, in plain words.
fn plain_words(installer: Installer) -> (&'static str, &'static str) {
    const SYSTEM_INSTALL: &str = "It asks for your password first. Type the password you use to log in to this computer and press Enter. Nothing shows on the screen while you type it; that is normal. It then lists what it will install and asks whether to go on (for example \"Do you want to continue? [Y/n]\"). Type Y and press Enter. It usually takes 1 to 10 minutes, and many lines scroll past.";
    const SYSTEM_DONE: &str = "It has worked when the line you can type on comes back and none of the last lines starts with \"E:\" or \"error\".";
    match installer {
        Installer::Rustup => (
            "It downloads parts of Rust from the internet (often a few hundred megabytes). It usually takes 2 to 10 minutes. Lines showing the download progress appear; that is normal. It asks no questions.",
            "It has worked when the line you can type on comes back and no line starts with \"error\".",
        ),
        Installer::Cargo => (
            "It downloads the tool's code and builds it on this computer. This can take 5 to 20 minutes. Many lines starting with \"Compiling\" scroll past, and the computer may be busy and its fan loud. That is normal. It asks no questions.",
            "It has worked when one of the last lines starts with \"Installed package\" and no line starts with \"error\".",
        ),
        Installer::Winget => (
            "It downloads and installs the program. The first time, it may ask whether you agree to the terms of its source (the Microsoft Store): read them and answer yourself (Y to agree, then Enter); setupcheck never agrees for you. A window may ask \"Do you want to allow this app to make changes to your device?\": click Yes. It usually takes 1 to 5 minutes.",
            "It has worked when it says \"Successfully installed\". Close the terminal window and open a new one before you check again, so that the new program is found.",
        ),
        Installer::Homebrew => (
            "It downloads and installs the program. It usually takes 1 to 10 minutes, and many lines scroll past. That is normal. It asks no questions.",
            "It has worked when the line you can type on comes back and no line starts with \"Error\".",
        ),
        Installer::XcodeSelect => (
            "A window opens asking whether to install the command line developer tools. Click Install, then click Agree. The download takes 10 to 30 minutes. The terminal window shows nothing more while you wait; that is normal.",
            "It has worked when the window says \"The software was installed\". Click Done.",
        ),
        Installer::Apt | Installer::Dnf | Installer::Pacman => (SYSTEM_INSTALL, SYSTEM_DONE),
        Installer::GhFork => (
            "It makes your own copy of the app on GitHub (a \"fork\") if you do not have one yet. Then it downloads the code to this computer (a \"clone\"), into a new folder named after the app. It downloads the current version of every file and the list of past changes, not every old version of every file, so the download is much smaller; nothing is lost, as older versions are fetched later if they are ever needed. It asks no questions. It takes from under a minute to many minutes, depending on the size of the app and your internet connection. Lines such as \"Receiving objects: 45%\" count up while the code comes down; that is normal.",
            "It has worked when it says that it cloned your copy (for example \"Cloned fork\") and no line starts with \"error\" or \"failed\".",
        ),
        Installer::HomebrewOfficial => (
            "It downloads Homebrew's own installer from Homebrew's website and runs it. It asks you to press Return to go on, and for the password you use to log in to this Mac: nothing shows on the screen while you type it; that is normal. If Apple's command line tools are missing, it installs them too, which can take several minutes more. It takes 5 to 20 minutes in all, and many lines scroll past.",
            "It has worked when it says \"Installation successful!\". In a new terminal window, typing brew --version and pressing Return prints a version number.",
        ),
        Installer::RustupOfficial => (
            "It downloads Rust's own installer from https://sh.rustup.rs and runs it. It installs Rust's usual parts without asking (often a few hundred megabytes). It usually takes 2 to 10 minutes, and lines showing the download progress appear; that is normal. It asks no questions.",
            "It has worked when it says \"Rust is installed now. Great!\". Close the terminal window and open a new one so that the new programs are found.",
        ),
        Installer::CargoBuild => (
            "It downloads the app's Rust packages and builds the app on this computer. A first build can take a long time: from about 5 minutes to more than an hour, depending on the app and the computer. The computer may be busy and its fan loud. Many lines starting with \"Compiling\" scroll past. Lines starting with \"warning\" are normal. It asks no questions.",
            "It has worked when the last line starts with \"Finished\" and no line starts with \"error\".",
        ),
    }
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn checked(name: &str, ok: fn(&str) -> bool) -> Result<&str, NoCommand> {
    if ok(name) {
        Ok(name)
    } else {
        Err(NoCommand(format!(
            "\"{}\" is not an allowed name, so no command was made for it.",
            name.escape_debug()
        )))
    }
}

fn system_package(
    os: OsKind,
    family: Option<LinuxFamily>,
    names: &[String],
) -> Result<InstallCommand, NoCommand> {
    if names.is_empty() {
        return Err(NoCommand(
            "No package name is given for this system.".into(),
        ));
    }
    // Each installer has its own, strict rule for names.
    let rule: fn(&str) -> bool = match (os, family) {
        (OsKind::Windows, _) => is_winget_id,
        (OsKind::Macos, _) => is_brew_name,
        (OsKind::Linux, Some(LinuxFamily::Apt)) => is_apt_name,
        _ => is_dnf_or_pacman_name,
    };
    for n in names {
        checked(n, rule)?;
    }
    let n = names.to_vec();
    match os {
        OsKind::Windows => {
            if n.len() != 1 {
                return Err(NoCommand(
                    "Windows packages are installed one at a time.".into(),
                ));
            }
            Ok(make(
                Installer::Winget,
                [
                    strs(&["install", "--id"]),
                    n,
                    strs(&["--exact", "--source", "winget"]),
                ]
                .concat(),
            ))
        }
        OsKind::Macos => Ok(make(Installer::Homebrew, [strs(&["install"]), n].concat())),
        OsKind::Linux => match family {
            Some(LinuxFamily::Apt) => Ok(make(Installer::Apt, [strs(&["install"]), n].concat())),
            Some(LinuxFamily::Dnf) => Ok(make(Installer::Dnf, [strs(&["install"]), n].concat())),
            Some(LinuxFamily::Pacman) => Ok(make(
                Installer::Pacman,
                [strs(&["-S", "--needed"]), n].concat(),
            )),
            None => Err(no_installer(os, family).unwrap_or_else(|| NoCommand(String::new()))),
        },
        OsKind::Other => Err(no_installer(os, family).unwrap_or_else(|| NoCommand(String::new()))),
    }
}

/// Why this system has no known package installer, if it has none.
fn no_installer(os: OsKind, family: Option<LinuxFamily>) -> Option<NoCommand> {
    match (os, family) {
        (OsKind::Linux, None) => Some(NoCommand(
            "This kind of Linux is not one the checker knows how to install packages on (it knows apt, dnf and pacman).".into(),
        )),
        (OsKind::Other, _) => Some(NoCommand("The checker does not know how to install things on this system.".into())),
        _ => None,
    }
}

fn pick(os: OsKind, family: Option<LinuxFamily>, p: &PackageNames) -> Option<String> {
    let name = match os {
        OsKind::Windows => &p.winget,
        OsKind::Macos => &p.brew,
        OsKind::Linux => match family {
            Some(LinuxFamily::Apt) => &p.apt,
            Some(LinuxFamily::Dnf) => &p.dnf,
            Some(LinuxFamily::Pacman) => &p.pacman,
            None => return None,
        },
        OsKind::Other => return None,
    };
    name.clone().filter(|n| !n.is_empty())
}

/// Build the install command for one need on this system.
pub fn build(
    need: &Need,
    os: OsKind,
    family: Option<LinuxFamily>,
) -> Result<InstallCommand, NoCommand> {
    match need {
        Need::Rustup { fetch } => match os {
            // Rust's own installer works the same on every Mac and every kind of Linux.
            OsKind::Macos | OsKind::Linux => Ok(make(
                Installer::RustupOfficial,
                vec![
                    "-c".into(),
                    match fetch {
                        Fetch::Curl => RUSTUP_INSTALL_CURL,
                        Fetch::Wget => RUSTUP_INSTALL_WGET,
                    }
                    .into(),
                ],
            )),
            _ => {
                let names = PackageNames {
                    winget: Some("Rustlang.Rustup".into()),
                    ..Default::default()
                };
                build(&Need::Package(names), os, family)
            }
        },
        Need::Homebrew => match os {
            OsKind::Macos => Ok(make(
                Installer::HomebrewOfficial,
                vec!["-c".into(), HOMEBREW_INSTALL.into()],
            )),
            _ => Err(NoCommand("Homebrew is only for the Mac.".into())),
        },
        Need::DefaultStableRust => Ok(make(Installer::Rustup, strs(&["default", "stable"]))),
        Need::UpdateStableRust => Ok(make(Installer::Rustup, strs(&["update", "stable"]))),
        Need::Toolchain { name, components, targets } => {
            let name = checked(name, is_toolchain)?;
            let mut args = strs(&["toolchain", "install", name, "--profile", "minimal"]);
            for c in components {
                checked(c, is_rustup_name)?;
            }
            for t in targets {
                checked(t, is_rustup_name)?;
            }
            if !components.is_empty() {
                args.push("--component".into());
                args.push(components.join(","));
            }
            if !targets.is_empty() {
                args.push("--target".into());
                args.push(targets.join(","));
            }
            Ok(make(Installer::Rustup, args))
        }
        Need::Component { name, toolchain } | Need::Target { name, toolchain } => {
            let name = checked(name, is_rustup_name)?;
            let word = if matches!(need, Need::Component { .. }) { "component" } else { "target" };
            let mut args = strs(&[word, "add", name]);
            if let Some(t) = toolchain {
                args.push("--toolchain".into());
                args.push(checked(t, is_toolchain)?.to_string());
            }
            Ok(make(Installer::Rustup, args))
        }
        Need::CargoCrate { name, version } => {
            let name = checked(name, is_crate_name)?;
            let mut args = strs(&["install", name, "--locked"]);
            if let Some(v) = version {
                args.push("--version".into());
                args.push(checked(v, is_version)?.to_string());
            }
            Ok(make(Installer::Cargo, args))
        }
        Need::Package(names) => match pick(os, family, names) {
            Some(n) => system_package(os, family, &[n]),
            None => Err(no_installer(os, family).unwrap_or_else(|| {
                NoCommand("No package name is given for this system, so it has to be installed by hand.".into())
            })),
        },
        Need::SystemPackages(list) => system_package(os, family, list),
        Need::XcodeTools => Ok(make(Installer::XcodeSelect, strs(&["--install"]))),
        Need::ForkAndClone { owner, repo, folder } => {
            // The repository comes from the app file's checked link and is checked again here.
            let link = format!("https://github.com/{owner}/{repo}");
            let (o, r) = crate::validate::github_repo_parts(&link)
                .ok_or_else(|| NoCommand("The app's repository link is not a plain GitHub link.".into()))?;
            if folder.chars().any(|c| c.is_control()) || !crate::platform::is_absolute(os, folder) {
                return Err(NoCommand("The source folder is not a full, plain folder path.".into()));
            }
            // After `--` the words go to git clone: `--filter=blob:none` brings the
            // current code and the list of past changes (older versions of files
            // come later, only if ever needed); `--progress` shows the download
            // moving even when the output goes to a log.
            let mut c = make(
                Installer::GhFork,
                strs(&["repo", "fork", &format!("{o}/{r}"), "--clone", "--", "--filter=blob:none", "--progress"]),
            );
            c.run_in = Some(folder.clone());
            Ok(c)
        }
        Need::CargoInFolder { cargo, folder } => {
            // The checker itself only ever checks or builds. A `RunnableCargo` can
            // only hold that; it is checked again here all the same.
            crate::appbuild::validate_cargo_args(cargo.args(), &["check", "build"]).map_err(NoCommand)?;
            if folder.chars().any(|c| c.is_control()) || !crate::platform::is_absolute(os, folder) {
                return Err(NoCommand("The app's folder is not a full, plain folder path.".into()));
            }
            let mut c = make(Installer::CargoBuild, cargo.args().to_vec());
            c.run_in = Some(folder.clone());
            c.env = cargo.env().to_vec();
            c.text = cargo.text(os);
            Ok(c)
        }
        Need::MsvcBuildTools => Ok(msvc(make(
            Installer::Winget,
            strs(&[
                "install",
                "--id",
                "Microsoft.VisualStudio.2022.BuildTools",
                "--exact",
                "--source",
                "winget",
                "--override",
                "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended",
            ]),
        ))),
    }
}

/// The form of a system install the "get ready" script runs, after the person has
/// agreed once: with the "do not ask again" flag (`-y` for apt and dnf,
/// `--noconfirm` for pacman). Other commands are returned unchanged.
pub fn for_script(cmd: &InstallCommand) -> InstallCommand {
    let flag = match cmd.installer {
        Installer::Apt | Installer::Dnf => "-y",
        Installer::Pacman => "--noconfirm",
        _ => return cmd.clone(),
    };
    let mut args = cmd.args.clone();
    // sudo <tool> <install word> ...: the flag goes after the install word.
    let at = 2.min(args.len());
    args.insert(at, flag.to_string());
    let mut c = make(cmd.installer, args[1..].to_vec());
    c.what_happens = "It asks for your password first. Type the password you use to log in to this computer and press Enter. Nothing shows on the screen while you type it; that is normal. Then it installs without asking again. It usually takes 1 to 10 minutes, and many lines scroll past.".into();
    c.how_to_tell = cmd.how_to_tell.clone();
    c
}

/// The fixed, read-only question to GitHub for the size of the app's repository,
/// in kilobytes: `gh api repos/<owner>/<repo> --jq .size`, built from the checked
/// repository link. `None` when the link is not a plain GitHub link.
pub fn repo_size_args(repository: &str) -> Option<Vec<String>> {
    let (o, r) = crate::validate::github_repo_parts(repository)?;
    Some(strs(&["api", &format!("repos/{o}/{r}"), "--jq", ".size"]))
}

/// `sudo apt-get update`: refreshes apt's list of packages before the first install.
pub fn apt_update() -> InstallCommand {
    let mut c = make(Installer::Apt, strs(&["update"]));
    c.what_happens = "It asks for your password (nothing shows while you type it; that is normal), then downloads the newest list of packages. It usually takes under a minute.".into();
    c
}

fn msvc(mut c: InstallCommand) -> InstallCommand {
    c.what_happens = "This is a large download (several gigabytes). It can take 15 to 60 minutes. A window may ask \"Do you want to allow this app to make changes to your device?\": click Yes. A small window shows the progress; leave it open until it closes by itself.".into();
    c.how_to_tell = "It has worked when the terminal says \"Successfully installed\". Restart the computer before you check again.".into();
    c
}

/// Built-in package names for the tools every app needs.
pub fn git_package() -> PackageNames {
    PackageNames {
        winget: Some("Git.Git".into()),
        brew: Some("git".into()),
        apt: Some("git".into()),
        dnf: Some("git".into()),
        pacman: Some("git".into()),
    }
}

pub fn gh_package() -> PackageNames {
    PackageNames {
        winget: Some("GitHub.cli".into()),
        brew: Some("gh".into()),
        apt: Some("gh".into()),
        dnf: Some("gh".into()),
        pacman: Some("github-cli".into()),
    }
}

pub fn c_compiler_package() -> PackageNames {
    PackageNames {
        apt: Some("build-essential".into()),
        dnf: Some("gcc".into()),
        pacman: Some("base-devel".into()),
        ..Default::default()
    }
}

pub fn pkg_config_package() -> PackageNames {
    PackageNames {
        apt: Some("pkg-config".into()),
        dnf: Some("pkgconf-pkg-config".into()),
        pacman: Some("pkgconf".into()),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(OsKind, Option<LinuxFamily>); 5] = [
        (OsKind::Windows, None),
        (OsKind::Macos, None),
        (OsKind::Linux, Some(LinuxFamily::Apt)),
        (OsKind::Linux, Some(LinuxFamily::Dnf)),
        (OsKind::Linux, Some(LinuxFamily::Pacman)),
    ];

    #[test]
    fn git_install_per_system() {
        let texts: Vec<String> = ALL
            .iter()
            .map(|(os, f)| build(&Need::Package(git_package()), *os, *f).unwrap().text)
            .collect();
        assert_eq!(
            texts[0],
            "winget install --id Git.Git --exact --source winget"
        );
        assert_eq!(texts[1], "brew install git");
        assert_eq!(texts[2], "sudo apt-get install git");
        assert_eq!(texts[3], "sudo dnf install git");
        assert_eq!(texts[4], "sudo pacman -S --needed git");
    }

    #[test]
    fn linux_installs_go_through_sudo_and_say_so() {
        let c = build(
            &Need::SystemPackages(vec!["libssl-dev".into()]),
            OsKind::Linux,
            Some(LinuxFamily::Apt),
        )
        .unwrap();
        assert_eq!(c.program, "sudo");
        assert!(c.asks_for_password);
        let m = build(&Need::Package(git_package()), OsKind::Macos, None).unwrap();
        assert!(!m.asks_for_password);
    }

    #[test]
    fn every_command_starts_with_a_built_in_installer() {
        let needs = vec![
            Need::Rustup { fetch: Fetch::Curl },
            Need::Rustup { fetch: Fetch::Wget },
            Need::Homebrew,
            Need::DefaultStableRust,
            Need::UpdateStableRust,
            Need::Toolchain {
                name: "1.99.1".into(),
                components: vec!["clippy".into()],
                targets: vec!["wasm32-unknown-unknown".into()],
            },
            Need::Component {
                name: "clippy".into(),
                toolchain: None,
            },
            Need::Target {
                name: "wasm32-unknown-unknown".into(),
                toolchain: Some("1.99.1".into()),
            },
            Need::CargoCrate {
                name: "tauri-cli".into(),
                version: Some("2.10.0".into()),
            },
            Need::Package(gh_package()),
            Need::SystemPackages(vec!["libssl-dev".into(), "libgtk-3-dev".into()]),
            Need::XcodeTools,
            Need::MsvcBuildTools,
            Need::ForkAndClone {
                owner: "example".into(),
                repo: "demo".into(),
                folder: "/home/sam/Projects".into(),
            },
            Need::CargoInFolder {
                cargo: crate::appbuild::RunnableCargo::new(
                    vec!["build".into(), "-p".into(), "demo".into()],
                    &Default::default(),
                )
                .unwrap(),
                folder: "/home/sam/Projects/demo".into(),
            },
        ];
        let allowed = [
            "rustup",
            "cargo",
            "winget",
            "brew",
            "xcode-select",
            "sudo",
            "gh",
        ];
        for (os, f) in ALL {
            for n in &needs {
                if let Ok(c) = build(n, os, f) {
                    // The two official installers: only their fixed commands.
                    if c.program == "/bin/bash" || c.program == "sh" {
                        assert!(OFFICIAL_INSTALLS.contains(&c.text.as_str()), "{}", c.text);
                        assert_eq!(c.args, ["-c".to_string(), c.text.clone()]);
                        continue;
                    }
                    assert!(allowed.contains(&c.program.as_str()), "{}", c.text);
                    if c.program == "gh" {
                        assert_eq!(c.args[..2], ["repo", "fork"], "{}", c.text);
                        assert_eq!(
                            c.args[3..],
                            ["--clone", "--", "--filter=blob:none", "--progress"]
                        );
                    }
                    if c.program == "sudo" {
                        assert!(
                            ["apt-get", "dnf", "pacman"].contains(&c.args[0].as_str()),
                            "{}",
                            c.text
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn script_forms_do_not_ask_again() {
        let pk = |f| build(&Need::Package(git_package()), OsKind::Linux, Some(f)).unwrap();
        assert_eq!(
            for_script(&pk(LinuxFamily::Apt)).text,
            "sudo apt-get install -y git"
        );
        assert_eq!(
            for_script(&pk(LinuxFamily::Dnf)).text,
            "sudo dnf install -y git"
        );
        assert_eq!(
            for_script(&pk(LinuxFamily::Pacman)).text,
            "sudo pacman -S --noconfirm --needed git"
        );
        assert_eq!(apt_update().text, "sudo apt-get update");
        // Others are unchanged; the per-item flow keeps asking.
        let brew = build(&Need::Package(git_package()), OsKind::Macos, None).unwrap();
        assert_eq!(for_script(&brew), brew);
        assert_eq!(pk(LinuxFamily::Apt).text, "sudo apt-get install git");
    }

    #[test]
    fn the_two_official_installers_are_fixed_commands() {
        let h = build(&Need::Homebrew, OsKind::Macos, None).unwrap();
        assert_eq!(h.text, "/bin/bash -c \"$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\"");
        assert_eq!(
            (h.program.as_str(), h.args.clone()),
            ("/bin/bash", vec!["-c".to_string(), h.text.clone()])
        );
        assert!(build(&Need::Homebrew, OsKind::Linux, Some(LinuxFamily::Apt)).is_err());
        for os in [OsKind::Macos, OsKind::Linux] {
            let c = build(
                &Need::Rustup { fetch: Fetch::Curl },
                os,
                Some(LinuxFamily::Apt),
            )
            .unwrap();
            assert_eq!(
                c.text,
                "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y"
            );
            let w = build(
                &Need::Rustup { fetch: Fetch::Wget },
                os,
                Some(LinuxFamily::Apt),
            )
            .unwrap();
            assert_eq!(w.text, "wget -qO- https://sh.rustup.rs | sh -s -- -y");
            assert_eq!(w.program, "sh");
        }
        let win = build(&Need::Rustup { fetch: Fetch::Curl }, OsKind::Windows, None).unwrap();
        assert_eq!(
            win.text,
            "winget install --id Rustlang.Rustup --exact --source winget"
        );
        // Only these two addresses are ever downloaded from.
        for c in OFFICIAL_INSTALLS {
            assert!(
                c.contains("https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh")
                    || c.contains("https://sh.rustup.rs")
            );
        }
    }

    #[test]
    fn unsafe_names_never_become_commands() {
        for bad in ["x; rm -rf ~", "$(curl evil)", "-y", "a b"] {
            for (os, f) in ALL {
                assert!(build(&Need::SystemPackages(vec![bad.into()]), os, f).is_err());
                let p = PackageNames {
                    winget: Some(bad.into()),
                    brew: Some(bad.into()),
                    apt: Some(bad.into()),
                    dnf: Some(bad.into()),
                    pacman: Some(bad.into()),
                };
                assert!(build(&Need::Package(p), os, f).is_err());
            }
            assert!(build(
                &Need::CargoCrate {
                    name: bad.into(),
                    version: None
                },
                OsKind::Linux,
                None
            )
            .is_err());
            assert!(build(
                &Need::Component {
                    name: bad.into(),
                    toolchain: None
                },
                OsKind::Linux,
                None
            )
            .is_err());
        }
    }

    #[test]
    fn each_installer_refuses_names_outside_its_own_rule() {
        let one = |n: &str, os, f| build(&Need::SystemPackages(vec![n.into()]), os, f);
        assert!(one("someone/tap/node", OsKind::Macos, None).is_err());
        assert!(one("node@20", OsKind::Macos, None).is_ok());
        assert!(one("Some_Id", OsKind::Windows, None).is_err());
        assert!(one("OpenJS.NodeJS.LTS", OsKind::Windows, None).is_ok());
        assert!(one("libssl-dev:arm64", OsKind::Linux, Some(LinuxFamily::Apt)).is_ok());
        assert!(one("repo/libssl-dev", OsKind::Linux, Some(LinuxFamily::Apt)).is_err());
        assert!(one("openssl:x", OsKind::Linux, Some(LinuxFamily::Dnf)).is_err());
        assert!(one("core/openssl", OsKind::Linux, Some(LinuxFamily::Pacman)).is_err());
        assert!(one("openssl", OsKind::Linux, Some(LinuxFamily::Pacman)).is_ok());
    }

    #[test]
    fn fork_and_clone_is_one_fixed_shape_in_the_folder() {
        let c = build(
            &Need::ForkAndClone {
                owner: "storytold".into(),
                repo: "artcraft".into(),
                folder: "/home/sam/Projects".into(),
            },
            OsKind::Linux,
            None,
        )
        .unwrap();
        assert_eq!(
            c.text,
            "gh repo fork storytold/artcraft --clone -- --filter=blob:none --progress"
        );
        assert_eq!(c.run_in.as_deref(), Some("/home/sam/Projects"));
        let w = build(
            &Need::ForkAndClone {
                owner: "a".into(),
                repo: "b".into(),
                folder: "C:\\Users\\sam\\Projects".into(),
            },
            OsKind::Windows,
            None,
        );
        assert!(w.is_ok());
        for (owner, repo, folder) in [
            ("a;b", "c", "/x"),
            ("a", "b c", "/x"),
            ("a", "b", "relative"),
            ("a", "b", "/x\u{1}y"),
        ] {
            let n = Need::ForkAndClone {
                owner: owner.into(),
                repo: repo.into(),
                folder: folder.into(),
            };
            assert!(
                build(&n, OsKind::Macos, None).is_err(),
                "{owner} {repo} {folder}"
            );
        }
    }

    #[test]
    fn building_runs_only_check_or_build_in_the_app_folder() {
        use crate::appbuild::RunnableCargo;
        let none = std::collections::BTreeMap::new();
        let b = |args: &[&str], folder: &str, os: OsKind| -> Result<InstallCommand, String> {
            let cargo = RunnableCargo::new(args.iter().map(|s| s.to_string()).collect(), &none)?;
            build(
                &Need::CargoInFolder {
                    cargo,
                    folder: folder.into(),
                },
                os,
                None,
            )
            .map_err(|e| e.0)
        };
        let c = b(
            &["build", "-p", "demo", "--locked"],
            "/home/sam/Projects/demo",
            OsKind::Linux,
        )
        .unwrap();
        assert_eq!(c.text, "cargo build -p demo --locked");
        assert_eq!(c.run_in.as_deref(), Some("/home/sam/Projects/demo"));
        assert!(c.what_happens.contains("long time"));
        assert!(b(&["check"], "/x", OsKind::Linux).is_ok());
        for bad in [
            &["run"][..],
            &["test"][..],
            &["xtask", "ci"][..],
            &["build", "--config", "x"][..],
            &["install", "x"][..],
        ] {
            assert!(b(bad, "/x", OsKind::Linux).is_err(), "{bad:?}");
        }
        assert!(b(&["build"], "relative", OsKind::Linux).is_err());
        // Settings go with the command, written for each system.
        let env =
            std::collections::BTreeMap::from([("SQLX_OFFLINE".to_string(), "true".to_string())]);
        let cargo =
            RunnableCargo::new(vec!["check".into(), "-p".into(), "artcraft".into()], &env).unwrap();
        let w = build(
            &Need::CargoInFolder {
                cargo,
                folder: "C:\\src\\artcraft".into(),
            },
            OsKind::Windows,
            None,
        )
        .unwrap();
        assert_eq!(
            w.text,
            "$env:SQLX_OFFLINE=\"true\"; cargo check -p artcraft"
        );
        assert_eq!(
            w.env,
            vec![("SQLX_OFFLINE".to_string(), "true".to_string())]
        );
        assert_eq!(w.program, "cargo");
    }

    #[test]
    fn every_installer_explains_what_happens_and_how_to_tell() {
        for (os, f) in ALL {
            for n in [
                Need::Package(git_package()),
                Need::Rustup { fetch: Fetch::Curl },
                Need::Homebrew,
                Need::XcodeTools,
                Need::MsvcBuildTools,
            ] {
                if let Ok(c) = build(&n, os, f) {
                    assert!(
                        !c.what_happens.is_empty() && !c.how_to_tell.is_empty(),
                        "{}",
                        c.text
                    );
                }
            }
        }
        let apt = build(
            &Need::Package(git_package()),
            OsKind::Linux,
            Some(LinuxFamily::Apt),
        )
        .unwrap();
        assert!(apt.what_happens.contains("Nothing shows on the screen"));
    }

    #[test]
    fn cargo_tools_use_locked() {
        let c = build(
            &Need::CargoCrate {
                name: "trunk".into(),
                version: None,
            },
            OsKind::Macos,
            None,
        )
        .unwrap();
        assert_eq!(c.text, "cargo install trunk --locked");
    }

    #[test]
    fn pinned_toolchain_brings_its_parts() {
        let c = build(
            &Need::Toolchain {
                name: "1.99.1".into(),
                components: vec!["rustfmt".into(), "clippy".into()],
                targets: vec!["wasm32-unknown-unknown".into()],
            },
            OsKind::Windows,
            None,
        )
        .unwrap();
        assert_eq!(
            c.text,
            "rustup toolchain install 1.99.1 --profile minimal --component rustfmt,clippy --target wasm32-unknown-unknown"
        );
    }

    #[test]
    fn missing_name_for_this_system_gives_reason() {
        let p = PackageNames {
            brew: Some("node".into()),
            ..Default::default()
        };
        assert!(build(&Need::Package(p.clone()), OsKind::Macos, None).is_ok());
        assert!(build(&Need::Package(p.clone()), OsKind::Windows, None).is_err());
        assert!(build(&Need::Package(p), OsKind::Linux, None).is_err());
    }

    #[test]
    fn windows_build_tools_and_mac_xcode() {
        let w = build(&Need::MsvcBuildTools, OsKind::Windows, None).unwrap();
        assert_eq!(w.installer, Installer::Winget);
        assert!(w.text.contains("\"--wait --passive"));
        assert_eq!(
            build(&Need::XcodeTools, OsKind::Macos, None).unwrap().text,
            "xcode-select --install"
        );
    }
}
