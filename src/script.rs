//! The "get ready" script: one file that does, in order, every step the fix flow
//! could do for the items that are not ready.
//!
//! It is drawn from the one report model and contains only commands made by the
//! one install-command builder (system installers, Rust's installer, cargo
//! install, the fork-and-download and the app's build as a `RunnableCargo`), plus
//! three things done with the person: starting the GitHub sign-in, typing their
//! Git name and email, and the separate yes/no before the build. The app's test
//! steps are never part of it. Its start steps are, in one place only: after a
//! build that worked in this run, after the last check, it asks once "Start <App>
//! now?" and on yes runs them in order (`appbuild::start_commands`, which gives
//! none when a start step keeps running). The two official installers (Homebrew's
//! and Rust's) are written as their fixed commands.
//!
//! Every value in the script is quoted for its language: single quotes in bash
//! (macOS `.command`, Linux `.sh`) and in PowerShell (Windows `.cmd`, which starts
//! PowerShell and runs the rest of itself).

use crate::install::{InstallCommand, Installer};
use crate::report::{items_in_order, Report, ScriptStepInfo};
use crate::system::OsKind;

/// What one step of the script does.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// A command from the built-in installers.
    Run(InstallCommand),
    /// `xcode-select --install`, then wait until the tools are there.
    WaitForXcode(InstallCommand),
    /// Start the GitHub sign-in and wait for the person to finish it.
    SignIn,
    /// Ask the person for their name and/or email and set them in Git.
    GitIdentity { name: bool, email: bool },
    /// Make the person's copy on GitHub and download the code (runs in a folder).
    Download(InstallCommand),
    /// Build the app in its folder; asked about separately.
    Build(InstallCommand),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedStep {
    pub info: ScriptStepInfo,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub steps: Vec<PlannedStep>,
    /// Names and advice of items the script cannot do.
    pub not_done: Vec<String>,
}

fn how_long(installer: Installer) -> &'static str {
    match installer {
        Installer::Rustup => "about 2 to 10 minutes",
        Installer::Cargo => "about 5 to 20 minutes",
        Installer::Winget | Installer::Homebrew => "about 1 to 10 minutes",
        Installer::XcodeSelect => "about 10 to 30 minutes",
        Installer::Apt | Installer::Dnf | Installer::Pacman => "about 1 to 10 minutes",
        Installer::GhFork => "from under a minute to several minutes",
        Installer::CargoBuild => "from about 5 minutes to more than an hour",
        Installer::HomebrewOfficial => "about 5 to 20 minutes",
        Installer::RustupOfficial => "about 2 to 10 minutes",
    }
}

fn asks(cmd: &InstallCommand) -> String {
    if cmd.asks_for_password {
        return "Your computer's own password (nothing shows on the screen while you type it; that is normal).".into();
    }
    match cmd.installer {
        Installer::Winget => "Windows may ask \"Do you want to allow this app to make changes to your device?\": click Yes. The first time, winget may ask whether you agree to the terms of its source: read them and answer yourself (setupcheck never agrees for you).".into(),
        Installer::HomebrewOfficial => "It asks you to press Return to go on, and for the password you use to log in to this Mac (nothing shows on the screen while you type it; that is normal).".into(),
        Installer::XcodeSelect => "A window asks whether to install the tools: click Install, then Agree.".into(),
        _ => "Nothing.".into(),
    }
}

/// Work out the script's steps from the report, in the order they must be done.
pub fn plan(report: &Report) -> Plan {
    let mut p = Plan::default();
    let os = report.computer.system;
    let family = report.computer.linux_type;
    let mut seen: Vec<String> = Vec::new();
    let mut identity: Option<usize> = None;
    let mut build: Option<PlannedStep> = None;
    let gh_will_be_there = report
        .items()
        .any(|i| i.id == "gh" && i.status == crate::report::Status::Ready)
        || items_in_order(&report.groups)
            .iter()
            .any(|i| i.id == "gh" && i.fix.as_ref().is_some_and(|f| f.install.is_some()));
    for item in items_in_order(&report.groups) {
        let Some(fix) = &item.fix else { continue };
        let base = |title: String, command: String, how: &str, asked: String| ScriptStepInfo {
            number: 0,
            item_id: item.id.clone(),
            title,
            what: item.what.clone(),
            why: item.why.clone(),
            how_long: how.to_string(),
            asks: asked,
            command,
        };
        if let Some(cmd) = &fix.install {
            if seen.contains(&cmd.text) {
                continue;
            }
            seen.push(cmd.text.clone());
            let shown = fix.command_to_copy(os).unwrap_or_else(|| cmd.text.clone());
            let step = match cmd.installer {
                Installer::CargoBuild => {
                    build = Some(PlannedStep {
                        info: base(
                            format!("building {}", report.app.name),
                            shown,
                            how_long(cmd.installer),
                            "Nothing. Leave the window open until it finishes.".into(),
                        ),
                        action: Action::Build(cmd.clone()),
                    });
                    continue;
                }
                Installer::GhFork => PlannedStep {
                    info: base(
                        format!(
                            "making your own public copy of {} on GitHub and downloading its code",
                            report.app.name
                        ),
                        shown,
                        how_long(cmd.installer),
                        "Nothing.".into(),
                    ),
                    action: Action::Download(cmd.clone()),
                },
                Installer::XcodeSelect => PlannedStep {
                    info: base(
                        format!("installing {}", item.name),
                        shown,
                        how_long(cmd.installer),
                        asks(cmd),
                    ),
                    action: Action::WaitForXcode(cmd.clone()),
                },
                Installer::HomebrewOfficial => PlannedStep {
                    info: base(
                        "installing Homebrew, the installer many Mac tools come through, from Homebrew's own website".into(),
                        shown,
                        how_long(cmd.installer),
                        asks(cmd),
                    ),
                    action: Action::Run(cmd.clone()),
                },
                Installer::RustupOfficial => PlannedStep {
                    info: base(
                        "installing Rust with Rust's own installer".into(),
                        shown,
                        how_long(cmd.installer),
                        asks(cmd),
                    ),
                    action: Action::Run(cmd.clone()),
                },
                Installer::Apt | Installer::Dnf | Installer::Pacman => {
                    // The person agreed once: refresh apt's list before its first
                    // install, and install without asking again.
                    if cmd.installer == Installer::Apt
                        && !p.steps.iter().any(|s| s.info.item_id == "apt-update")
                    {
                        let u = crate::install::apt_update();
                        p.steps.push(PlannedStep {
                            info: ScriptStepInfo {
                                number: 0,
                                item_id: "apt-update".into(),
                                title: "refreshing the list of programs this computer can install".into(),
                                what: "Your system keeps a list of the programs it can install. This fetches the newest one.".into(),
                                why: "With an old list, installing can fail because a package cannot be found.".into(),
                                how_long: "about a minute".into(),
                                asks: asks(&u),
                                command: u.text.clone(),
                            },
                            action: Action::Run(u),
                        });
                    }
                    let c = crate::install::for_script(cmd);
                    PlannedStep {
                        info: base(
                            format!("installing {}", item.name),
                            c.text.clone(),
                            how_long(c.installer),
                            asks(&c),
                        ),
                        action: Action::Run(c),
                    }
                }
                _ => PlannedStep {
                    info: base(
                        format!("installing {}", item.name),
                        shown,
                        how_long(cmd.installer),
                        asks(cmd),
                    ),
                    action: Action::Run(cmd.clone()),
                },
            };
            p.steps.push(step);
        } else if let (Some(cmd), true) = (
            &fix.then_install,
            p.steps.iter().any(|s| s.info.item_id == "rustup"),
        ) {
            // Rust's installer comes earlier in this script; then this can be done.
            if !seen.contains(&cmd.text) {
                seen.push(cmd.text.clone());
                let title = if item.id == "rustc" || item.id == "cargo" {
                    "setting up Rust's compiler and build tool".to_string()
                } else {
                    format!("installing {}", item.name)
                };
                p.steps.push(PlannedStep {
                    info: base(title, cmd.text.clone(), how_long(cmd.installer), asks(cmd)),
                    action: Action::Run(cmd.clone()),
                });
            }
        } else if item.id == "source-code"
            && p.steps.iter().any(|s| matches!(s.action, Action::SignIn))
        {
            // The sign-in comes earlier in this script; then the copy can be made.
            let repo = crate::validate::github_repo_parts(&report.app.repository);
            if let (Some((owner, repo)), Some(folder)) = (repo, report.source_folder.clone()) {
                if let Ok(cmd) = crate::install::build(
                    &crate::install::Need::ForkAndClone {
                        owner,
                        repo,
                        folder,
                    },
                    os,
                    family,
                ) {
                    let shown = fix.command_to_copy(os).unwrap_or_else(|| cmd.text.clone());
                    p.steps.push(PlannedStep {
                        info: base(
                            format!("making your own public copy of {} on GitHub and downloading its code", report.app.name),
                            shown,
                            how_long(cmd.installer),
                            "Nothing.".into(),
                        ),
                        action: Action::Download(cmd),
                    });
                }
            }
        } else if item.id == "gh-signed-in" && gh_will_be_there {
            p.steps.push(PlannedStep {
                info: base(
                    "signing in to GitHub".into(),
                    "gh auth login --web --git-protocol https".into(),
                    "a few minutes",
                    "You finish the sign-in yourself in your web browser: you need a GitHub account (make one at https://github.com/signup if you have none).".into(),
                ),
                action: Action::SignIn,
            });
        } else if item.id == "git-name" || item.id == "git-email" {
            let is_name = item.id == "git-name";
            match identity {
                Some(k) => {
                    if let Action::GitIdentity { name, email } = &mut p.steps[k].action {
                        *name |= is_name;
                        *email |= !is_name;
                    }
                }
                None => {
                    identity = Some(p.steps.len());
                    p.steps.push(PlannedStep {
                        info: base(
                            "telling Git your name and email".into(),
                            "git config --global user.name \"Your Name\"\ngit config --global user.email \"you@example.com\"".into(),
                            "about a minute",
                            "Your name and your email address, typed by you.".into(),
                        ),
                        action: Action::GitIdentity { name: is_name, email: !is_name },
                    });
                }
            }
        } else if item.fix.as_ref().is_some_and(|f| f.covered_by.is_none()) && item.id != "build" {
            p.not_done.push(format!("{}: {}", item.name, fix.advice));
        }
    }
    // The build comes last. If the code is downloaded by this script, the build can follow.
    let downloads = p
        .steps
        .iter()
        .any(|s| matches!(s.action, Action::Download(_)));
    if build.is_none() && downloads {
        if let Some(cmd) = &report.build_command {
            let shown = match &cmd.run_in {
                Some(f) => format!("{}\n{}", crate::platform::cd_line(os, f), cmd.text),
                None => cmd.text.clone(),
            };
            build = Some(PlannedStep {
                info: ScriptStepInfo {
                    number: 0,
                    item_id: "build".into(),
                    title: format!("building {}", report.app.name),
                    what: format!("Building turns {}'s code into a program on this computer.", report.app.name),
                    why: format!("Without a build that works, you cannot try {} or check that your changes work.", report.app.name),
                    how_long: how_long(Installer::CargoBuild).into(),
                    asks: "Nothing. Leave the window open until it finishes.".into(),
                    command: shown,
                },
                action: Action::Build(cmd.clone()),
            });
        }
    }
    if let Some(b) = build {
        p.steps.push(b);
    }
    // Homebrew's own installer also installs Apple's command line tools.
    if p.steps
        .iter()
        .any(|s| matches!(&s.action, Action::Run(c) if c.installer == Installer::HomebrewOfficial))
    {
        p.steps
            .retain(|s| !matches!(s.action, Action::WaitForXcode(_)));
    }
    for (k, s) in p.steps.iter_mut().enumerate() {
        s.info.number = k + 1;
    }
    p
}

/// A value quoted for bash: inside single quotes, with each `'` written as `'\''`.
/// Control characters are refused.
pub fn bash_quote(s: &str) -> Result<String, String> {
    if s.chars().any(|c| c.is_control()) {
        return Err(format!(
            "\"{}\" has a control character in it",
            s.escape_debug()
        ));
    }
    Ok(format!("'{}'", s.replace('\'', "'\\''")))
}

/// A value quoted for PowerShell: inside single quotes, with every kind of single
/// quote PowerShell knows (' ‘ ’ ‚ ‛) doubled. Control characters are refused.
pub fn ps_quote(s: &str) -> Result<String, String> {
    if s.chars().any(|c| c.is_control()) {
        return Err(format!(
            "\"{}\" has a control character in it",
            s.escape_debug()
        ));
    }
    let mut out = String::from("'");
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    Ok(out)
}

/// The script's file name for this system, from the app's name.
pub fn file_name(app: &str, os: OsKind) -> String {
    let clean: String = app
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let ext = match os {
        OsKind::Windows => "cmd",
        OsKind::Macos => "command",
        _ => "sh",
    };
    format!("Get ready for {}.{ext}", clean.trim())
}

/// How a person starts the script on this system, and the whole command to paste.
pub fn how_to_start(os: OsKind, path: &str, folder: &str, name: &str) -> (Vec<String>, String) {
    match os {
        OsKind::Windows => (
            vec![
                format!("Open the folder {folder} in File Explorer."),
                format!("Double-click the file \"{name}\". A window opens and explains what it will do."),
                "If Windows says \"Windows protected your PC\", click \"More info\", then \"Run anyway\". The file was made on this computer by setupcheck.".into(),
                "Or, as a second way: open a terminal window (PowerShell) and paste the command below, then press Enter.".into(),
            ],
            format!("& {}", ps_quote(path).unwrap_or_default()),
        ),
        OsKind::Macos => (
            vec![
                format!("Open the folder {folder} in Finder."),
                format!("Double-click the file \"{name}\". A Terminal window opens and explains what it will do."),
                "If the Mac says the file cannot be opened, right-click it (or Control-click it), choose Open, then click Open again.".into(),
                "Or, as a second way: open a terminal window and paste the command below, then press Return.".into(),
            ],
            format!("bash {}", bash_quote(path).unwrap_or_default()),
        ),
        _ => (
            vec![
                "Open a terminal window (how to do this is explained under \"How to paste a command\").".into(),
                "Copy the command below and paste it into the terminal window.".into(),
                "Press Enter. The script explains what it will do before it does anything.".into(),
            ],
            format!("bash {}", bash_quote(path).unwrap_or_default()),
        ),
    }
}

/// The words that run the checker again at the end of the script.
fn rerun_words(report: &Report) -> Vec<String> {
    let mut w = report.rerun_words.clone();
    if w.is_empty() {
        w.push("setupcheck".into());
    }
    w.push("--check-only".into());
    if let Some(f) = &report.source_folder {
        w.push("--source-folder".into());
        w.push(f.clone());
    }
    w
}

/// The fixed setting the checker gives the script when it starts the script itself,
/// after the person has agreed in the checker's window. It means: do not ask the
/// start question again, and leave the window's last line to the checker.
pub const STARTED_BY_CHECKER: &str = "SETUPCHECK_STARTED_BY_CHECKER";

/// The fixed setting the script gives the check it runs at its end (either way it
/// was started): that check offers nothing and leaves the last lines to the script.
pub const FROM_SCRIPT: &str = "SETUPCHECK_FROM_SCRIPT";

/// The numbered list of steps, what the script cannot do, and what is normal:
/// the same lines in the script and in the checker's own window.
pub fn step_list_lines(plan: &Plan, os: OsKind) -> Vec<String> {
    let mut v = vec![format!(
        "It will do these {} steps, in this order:",
        plan.steps.len()
    )];
    for st in &plan.steps {
        if matches!(st.action, Action::Build(_)) {
            v.push(format!(
                "  {}. {} (the longest step: {})",
                st.info.number,
                capital(&st.info.title),
                st.info.how_long
            ));
        } else {
            v.push(format!("  {}. {}", st.info.number, capital(&st.info.title)));
        }
    }
    if !plan.not_done.is_empty() {
        v.push("It cannot do these; do them by hand (the results page explains how):".into());
        for n in &plan.not_done {
            v.push(format!("  - {n}"));
        }
    }
    v.push(if os == OsKind::Windows {
        "Some steps make Windows ask \"Do you want to allow this app to make changes to your device?\": click Yes.".into()
    } else {
        "Some steps ask for your computer's own password. Nothing shows on the screen while you type it; that is normal. Type it and press Enter.".into()
    });
    if plan
        .steps
        .iter()
        .any(|s| matches!(&s.action, Action::Run(c) if c.installer == Installer::HomebrewOfficial))
    {
        v.push("Installing Homebrew asks you to press Return to go on, and for the password you use to log in to this Mac. If Apple's command line tools are missing, it installs them too, which can take several minutes. On a Mac with an Apple chip, the script also adds one line to your own settings file for terminal windows, so that new windows can find the programs Homebrew installs.".into());
    }
    v.push("Some steps take a long time and print many lines. That is normal.".into());
    v
}

/// How the checker starts the script in its own window, with the terminal attached:
/// `cmd /D /C call <file>` for the Windows `.cmd`, `bash <file>` for the others.
pub fn checker_start(os: OsKind, path: &str) -> (&'static str, Vec<String>) {
    match os {
        OsKind::Windows => (
            "cmd",
            vec!["/D".into(), "/C".into(), "call".into(), path.to_string()],
        ),
        _ => ("bash", vec![path.to_string()]),
    }
}

/// Write the script for this system. `Err` when a value cannot be made safe.
pub fn render(report: &Report, plan: &Plan, os: OsKind) -> Result<String, String> {
    match os {
        OsKind::Windows => render_powershell(report, plan),
        _ => render_bash(report, plan, os),
    }
}

// ---------------------------------------------------------------- bash

fn render_bash(report: &Report, plan: &Plan, os: OsKind) -> Result<String, String> {
    let q = bash_quote;
    let app = &report.app.name;
    let total = plan.steps.len();
    let mut s = String::new();
    let say = |s: &mut String, text: &str| -> Result<(), String> {
        s.push_str(&format!("say {}\n", q(text)?));
        Ok(())
    };
    s.push_str("#!/bin/bash\n");
    s.push_str(&format!(
        "# Get ready for {app}: made by setupcheck {} for this computer.\n",
        crate::DISPLAY_VERSION
    ));
    s.push_str(
        "# It runs only commands that setupcheck made itself. Its log is kept beside it.\n\n",
    );
    // The whole script is one block: bash reads all of it before running any of it,
    // so the check at the end can write a new copy of this file safely.
    s.push_str("{\n");
    s.push_str("HERE=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\n");
    s.push_str(&format!(
        "LOG=\"$HERE/\"{}\n",
        q(&file_name(app, os).replace(
            if os == OsKind::Macos {
                ".command"
            } else {
                ".sh"
            },
            ".log"
        ))?
    ));
    s.push_str("exec > >(tee -a \"$LOG\") 2>&1\n\n");
    s.push_str("say() { printf '%s\\n' \"$1\"; }\n");
    s.push_str(&format!("close_window() {{\n  # Started by setupcheck in its own window: setupcheck says the last line.\n  [ \"${{{STARTED_BY_CHECKER}:-}}\" = 1 ] && return 0\n  echo; read -r -p 'Press Enter to close this window.' _ < /dev/tty || true\n}}\n"));
    let (kept, again, help) = stop_words(report);
    s.push_str(&room_functions_bash(report)?);
    s.push_str(&format!(
        "fail() {{\n  say ''\n  say \"Step $1 did not work: $2.\"\n  say {}\n{}  say {}\n  say {}\n  say \"$LOG\"\n  closing_failed\n  close_window\n  exit 3\n}}\n",
        q(&kept)?,
        disk_finding_bash()?,
        q(&again)?,
        q(&help)?
    ));
    s.push_str("refresh_path() {\n  # Make tools installed just now usable in this same run.\n  [ -f \"$HOME/.cargo/env\" ] && . \"$HOME/.cargo/env\"\n  for d in \"$HOME/.cargo/bin\" /opt/homebrew/bin /usr/local/bin; do\n    case \":$PATH:\" in *\":$d:\"*) ;; *) [ -d \"$d\" ] && PATH=\"$d:$PATH\" ;; esac\n  done\n  if command -v brew > /dev/null 2>&1; then\n    eval \"$(brew shellenv)\"\n    r=\"$(brew --prefix rustup 2>/dev/null)/bin\"\n    [ -d \"$r\" ] && PATH=\"$r:$PATH\"\n  fi\n  export PATH\n  hash -r\n}\n\n");
    let words: Result<Vec<String>, String> = rerun_words(report).iter().map(|w| q(w)).collect();
    let again = format!("{} '--out' \"$HERE\"", words?.join(" "));
    s.push_str(&format!("last_check() {{\n  {FROM_SCRIPT}=1 {again}\n}}\n"));
    s.push_str(&closing_functions_bash(report)?);
    s.push_str(&format!(
        "stop_here() {{\n  # The person chose not to download the code: not a failed step.\n  say {}\n  last_check\n  closing_nodownload\n  close_window\n  exit 4\n}}\n",
        q(&download_no_words(app))?
    ));
    s.push_str("gb_text() { awk -v b=\"$1\" 'BEGIN { g = b / 1e9; if (g < 10) printf \"%.1f GB\", g; else printf \"%.0f GB\", g }'; }\n");
    s.push_str("refresh_path\nbuilt=''\n");
    s.push_str(&format!(
        "if [ \"${{{STARTED_BY_CHECKER}:-}}\" != 1 ]; then\n"
    ));
    say(
        &mut s,
        &format!(
            "This is the \"get ready\" script for {app}, made by setupcheck for this computer."
        ),
    )?;
    if let Some(w) = &report.app_file.warning {
        say(&mut s, &format!("Warning: {w}"))?;
        s.push_str("read -r -p 'Type yes and press Enter if you trust where this app file came from. Anything else stops here: ' trust < /dev/tty\n");
        s.push_str("case \"$trust\" in yes|y|YES|Yes) ;; *) say 'Stopped. Nothing was done.'; close_window; exit 0 ;; esac\n");
    }
    for line in step_list_lines(plan, os) {
        say(&mut s, &line)?;
    }
    s.push_str(&room_at_start_bash()?);
    s.push_str("echo\nread -r -p 'Press Enter to start, or close this window to cancel. ' _ < /dev/tty\nfi\n\n");
    for st in &plan.steps {
        let n = st.info.number;
        let title = q(&st.info.title)?;
        s.push_str(&format!("# ---- step {n}\n"));
        say(&mut s, "")?;
        say(&mut s, &format!("Step {n} of {total}: {}", st.info.title))?;
        say(&mut s, &format!("What it is: {}", st.info.what))?;
        say(&mut s, &format!("Why: {}", st.info.why))?;
        say(&mut s, &format!("It takes {}.", st.info.how_long))?;
        match &st.action {
            Action::Run(cmd) => {
                say(&mut s, &format!("What is normal: {}", cmd.what_happens))?;
                s.push_str(&format!("{} || fail {n} {title}\n", bash_command(cmd)?));
                if cmd.installer == Installer::HomebrewOfficial {
                    // Homebrew's "Next steps": on Apple-chip Macs, new terminal
                    // windows find Homebrew's programs only with this line.
                    s.push_str("if [ -x /opt/homebrew/bin/brew ] && ! grep -qs 'brew shellenv' \"$HOME/.zprofile\"; then\n  printf '\\neval \"$(/opt/homebrew/bin/brew shellenv)\"\\n' >> \"$HOME/.zprofile\"\nfi\n");
                }
            }
            Action::WaitForXcode(cmd) => {
                say(&mut s, &format!("What is normal: {}", cmd.what_happens))?;
                s.push_str(&format!("{} || true\n", bash_command(cmd)?));
                say(&mut s, "Waiting until the installation in the other window has finished. This window checks once a minute.")?;
                s.push_str("until xcode-select -p > /dev/null 2>&1; do sleep 60; say 'Still waiting for the command line tools to finish installing...'; done\n");
            }
            Action::SignIn => {
                say(&mut s, "You need a GitHub account. If you have none, make one first at https://github.com/signup, then come back here.")?;
                say(&mut s, "It shows a one-time code and asks you to press Enter to open github.com in your web browser. In the browser, sign in if asked, type the code and click Authorize.")?;
                s.push_str(&format!(
                    "gh auth login --web --git-protocol https < /dev/tty || fail {n} {title}\n"
                ));
                s.push_str(&format!(
                    "gh auth status > /dev/null 2>&1 || fail {n} {title}\n"
                ));
            }
            Action::GitIdentity { name, email } => {
                if *name {
                    s.push_str("gitname=''\nwhile [ -z \"$gitname\" ]; do read -r -p 'Type your name (as you want it shown on your changes) and press Enter: ' gitname < /dev/tty; done\n");
                    s.push_str(&format!(
                        "git config --global user.name \"$gitname\" || fail {n} {title}\n"
                    ));
                }
                if *email {
                    say(&mut s, "Your email is shown publicly with your changes. GitHub can give you a private address to use instead: on github.com, open Settings, then Emails.")?;
                    s.push_str("gitemail=''\nwhile [ -z \"$gitemail\" ]; do read -r -p 'Type your email address and press Enter: ' gitemail < /dev/tty; done\n");
                    s.push_str(&format!(
                        "git config --global user.email \"$gitemail\" || fail {n} {title}\n"
                    ));
                }
            }
            Action::Download(cmd) => {
                say(&mut s, &format!("This makes a public copy of {app} under your GitHub account (if you have none yet) and downloads the code."))?;
                say(&mut s, &format!("What is normal: {}", cmd.what_happens))?;
                s.push_str(&download_check_bash(report, cmd)?);
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str(&format!(
                    "mkdir -p {folder} && ( cd {folder} && {} ) || fail {n} {title}\n",
                    bash_command_bare(cmd)?
                ));
            }
            Action::Build(cmd) => {
                // An ordinary last step: the person agreed to it with the one Enter.
                for line in before_build_lines() {
                    say(&mut s, &line)?;
                }
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str("start=$SECONDS\n");
                s.push_str(&format!(
                    "( cd {folder} && {} ) || fail {n} {title}\n",
                    bash_command_bare(cmd)?
                ));
                s.push_str("built=1\nmins=$(( (SECONDS - start) / 60 ))\n");
                s.push_str("say \"The build worked. It took about $mins minutes.\"\n");
            }
        }
        s.push_str("refresh_path\n\n");
    }
    say(&mut s, "")?;
    say(&mut s, "All steps are done. setupcheck now checks this computer again, so you can see the new result.")?;
    s.push_str("last_check\nresult=$?\n");
    s.push_str(&start_offer_bash(report, plan)?);
    s.push_str("if [ \"$result\" = 0 ] && [ \"$built\" = 1 ]; then closing_built_now; elif [ \"$result\" = 0 ]; then closing_ready; else closing_things_to_do; fi\n");
    // 20 is added to the exit code when the app was built in this run, so that
    // setupcheck (when it started the script) knows.
    s.push_str(
        "close_window\nif [ \"$built\" = 1 ]; then exit $((result + 20)); fi\nexit $result\n}\n",
    );
    Ok(s)
}

/// What is said just before the build, which runs without a question.
pub fn before_build_lines() -> Vec<String> {
    vec![
        format!("This is the longest step. It can take {}, depending on the app and the computer.", how_long(Installer::CargoBuild)),
        "The computer may be busy and its fan loud, and many lines scroll past (lines starting with \"warning\" are normal).".into(),
        "There is nothing to do but leave this window open until it finishes.".into(),
    ]
}

/// What is said before the download, in order. `free` and `size` are the figures
/// already written as text ("12 GB"), or `None` when they are not known.
pub fn download_words(
    app: &str,
    target: &str,
    free: Option<&str>,
    size: Option<&str>,
    disk_gb: Option<f64>,
) -> Vec<String> {
    let mut v = vec![format!("{app}'s code will go in {target}.")];
    v.push(match free {
        Some(f) => format!("The drive of that folder has {f} free now."),
        None => "How much space is free on that drive could not be found out.".into(),
    });
    v.push(match size {
        Some(z) => format!("The download is up to about {z}: that is the size of {app}'s code on GitHub. It is usually less, because only the current version of each file comes down."),
        None => format!("How big {app}'s code is could not be found out from GitHub, so the size of the download is not known."),
    });
    v.push(match disk_gb {
        Some(g) => format!("Building {app} needs a good deal more room than the code itself: the app file says to allow about {g:.0} GB in all."),
        None => format!("Building {app} needs a good deal more room than the code itself."),
    });
    v
}

/// Said before the download question when the free space looks too small.
pub fn short_of_room_words(app: &str, free: &str, need: &str) -> String {
    format!(
        "There may not be enough room: the drive has {free} free, and {app} needs about {need}."
    )
}

/// The download question, and what is said on no.
pub fn download_question(app: &str) -> String {
    format!("Download {app}'s code now?")
}

pub fn download_no_words(app: &str) -> String {
    format!("The code was not downloaded. {app} cannot be built without it. When you are ready, start setupcheck again: it carries on from here.")
}

const FREE: &str = "@@FREE@@";
const SIZE: &str = "@@SIZE@@";
const NEED: &str = "@@NEED@@";

/// The words before the download, with the figures left as markers that the
/// script fills in when it runs: `(lines, free unknown, size unknown, short)`.
fn download_texts(report: &Report, cmd: &InstallCommand) -> (Vec<String>, String, String, String) {
    let app = &report.app.name;
    let folder = cmd.run_in.clone().unwrap_or_default();
    let target = report
        .build_command
        .as_ref()
        .and_then(|b| b.run_in.clone())
        .unwrap_or_else(|| folder.clone());
    let known = download_words(app, &target, Some(FREE), Some(SIZE), report.disk_gb);
    let unknown = download_words(app, &target, None, None, report.disk_gb);
    (
        vec![
            known[0].clone(),
            known[1].clone(),
            known[2].clone(),
            known[3].clone(),
        ],
        unknown[1].clone(),
        unknown[2].clone(),
        short_of_room_words(app, FREE, NEED),
    )
}

fn disk_bytes(report: &Report) -> u64 {
    report.disk_gb.map(|g| (g * 1e9) as u64).unwrap_or(0)
}

fn repo_api_path(report: &Report) -> Result<String, String> {
    crate::install::repo_size_args(&report.app.repository)
        .map(|a| a[1].clone())
        .ok_or_else(|| "the repository link is not a plain GitHub link".to_string())
}

/// Before the download (bash): the free space now and the code's size on GitHub
/// (the same fixed `gh api` question setupcheck asks), then the download question.
fn download_check_bash(report: &Report, cmd: &InstallCommand) -> Result<String, String> {
    let q = bash_quote;
    let fill = |t: &str| -> Result<String, String> {
        Ok(q(t)?
            .replace(FREE, "'\"$free_text\"'")
            .replace(SIZE, "'\"$size_text\"'")
            .replace(NEED, "'\"$need_text\"'"))
    };
    let (lines, free_unknown, size_unknown, short) = download_texts(report, cmd);
    let app = &report.app.name;
    let mut s = String::new();
    s.push_str(&format!(
        "d={}\nwhile [ ! -d \"$d\" ]; do d=\"$(dirname \"$d\")\"; done\n",
        q(cmd.run_in.as_deref().unwrap_or("."))?
    ));
    s.push_str("free_kb=\"$(df -Pk \"$d\" 2>/dev/null | awk 'NR==2 {print $4}')\"\n");
    s.push_str(&format!(
        "size_kb=\"$(gh api {} --jq .size 2>/dev/null)\"\n",
        q(&repo_api_path(report)?)?
    ));
    s.push_str("case \"$free_kb\" in ''|*[!0-9]*) free_b='' ;; *) free_b=$((free_kb * 1024)); free_text=\"$(gb_text \"$free_b\")\" ;; esac\n");
    s.push_str("case \"$size_kb\" in ''|*[!0-9]*) size_b='' ;; *) size_b=$((size_kb * 1024)); size_text=\"$(gb_text \"$size_b\")\" ;; esac\n");
    s.push_str(&format!("say {}\n", fill(&lines[0])?));
    s.push_str(&format!(
        "if [ -n \"$free_b\" ]; then say {}; else say {}; fi\n",
        fill(&lines[1])?,
        q(&free_unknown)?
    ));
    s.push_str(&format!(
        "if [ -n \"$size_b\" ]; then say {}; else say {}; fi\n",
        fill(&lines[2])?,
        q(&size_unknown)?
    ));
    s.push_str(&format!("say {}\n", fill(&lines[3])?));
    s.push_str(&format!(
        "need_b={}\nif [ -n \"$size_b\" ] && [ \"$size_b\" -gt \"$need_b\" ]; then need_b=$size_b; fi\n",
        disk_bytes(report)
    ));
    s.push_str(&format!(
        "if [ -n \"$free_b\" ] && [ \"$need_b\" -gt 0 ] && [ \"$free_b\" -lt \"$need_b\" ]; then need_text=\"$(gb_text \"$need_b\")\"; say {}; fi\n",
        fill(&short)?
    ));
    s.push_str(&format!(
        "read -r -p {} download < /dev/tty\ncase \"$download\" in yes|y|YES|Yes) ;; *) stop_here ;; esac\n",
        q(&format!(
            "{} Type yes and press Enter to download it, or just press Enter to stop here: ",
            download_question(app)
        ))?
    ));
    Ok(s)
}

/// The same for the Windows script, in PowerShell.
fn download_check_ps(report: &Report, cmd: &InstallCommand) -> Result<String, String> {
    let q = ps_quote;
    let fill = |t: &str| -> Result<String, String> {
        Ok(format!(
            "({})",
            q(t)?
                .replace(FREE, "' + $freeText + '")
                .replace(SIZE, "' + $sizeText + '")
                .replace(NEED, "' + $needText + '")
        ))
    };
    let (lines, free_unknown, size_unknown, short) = download_texts(report, cmd);
    let app = &report.app.name;
    let mut s = String::new();
    s.push_str(&format!(
        "$freeB = $null\ntry {{ $freeB = [double]([System.IO.DriveInfo]::new([System.IO.Path]::GetPathRoot({}))).AvailableFreeSpace }} catch {{}}\n",
        q(cmd.run_in.as_deref().unwrap_or("."))?
    ));
    s.push_str(&format!(
        "$sizeB = $null\n$sizeOut = & gh api {} --jq .size 2>$null\nif ($LASTEXITCODE -eq 0 -and \"$sizeOut\".Trim() -match '^[0-9]+$') {{ $sizeB = [double](\"$sizeOut\".Trim()) * 1024 }}\n",
        q(&repo_api_path(report)?)?
    ));
    s.push_str("if ($freeB -ne $null) { $freeText = Format-GB $freeB }\nif ($sizeB -ne $null) { $sizeText = Format-GB $sizeB }\n");
    s.push_str(&format!("Write-Host {}\n", fill(&lines[0])?));
    s.push_str(&format!(
        "if ($freeB -ne $null) {{ Write-Host {} }} else {{ Write-Host {} }}\n",
        fill(&lines[1])?,
        q(&free_unknown)?
    ));
    s.push_str(&format!(
        "if ($sizeB -ne $null) {{ Write-Host {} }} else {{ Write-Host {} }}\n",
        fill(&lines[2])?,
        q(&size_unknown)?
    ));
    s.push_str(&format!("Write-Host {}\n", fill(&lines[3])?));
    s.push_str(&format!(
        "$needB = [double]{}\nif ($sizeB -ne $null -and $sizeB -gt $needB) {{ $needB = $sizeB }}\nif ($freeB -ne $null -and $needB -gt 0 -and $freeB -lt $needB) {{ $needText = Format-GB $needB; Write-Host {} }}\n",
        disk_bytes(report),
        fill(&short)?
    ));
    s.push_str(&format!(
        "$download = Read-Host {}\nif ($download -notmatch '^(y|yes)$') {{ Stop-Here }}\n",
        q(&format!(
            "{} Type yes and press Enter to download it, or just press Enter to stop here",
            download_question(app)
        ))?
    ));
    Ok(s)
}

// ---------------------------------------------------------------- closing block

use crate::closing::{Ending, When};

const SCRIPT_ENDINGS: [(Ending, &str, &str); 6] = [
    (
        Ending::BuiltNow,
        "closing_built_now",
        "Show-ClosingBuiltNow",
    ),
    (Ending::Ready, "closing_ready", "Show-ClosingReady"),
    (
        Ending::ThingsToDo,
        "closing_things_to_do",
        "Show-ClosingThingsToDo",
    ),
    (
        Ending::NoDownload,
        "closing_nodownload",
        "Show-ClosingNoDownload",
    ),
    (
        Ending::StepFailed,
        "closing_failed",
        "Show-ClosingStepFailed",
    ),
    (
        Ending::DiskTooLow,
        "closing_disk_too_low",
        "Show-ClosingDiskTooLow",
    ),
];

/// One bash function per ending, printing the closing block (the same lines
/// setupcheck prints). Nothing is printed when setupcheck started the script:
/// setupcheck prints the block itself, last.
fn closing_functions_bash(report: &Report) -> Result<String, String> {
    let q = bash_quote;
    let code = crate::closing::code_folder(report);
    let app = crate::closing::built_app_path(report);
    let message = report.assistant_message_file.clone();
    let mut s = String::new();
    for (ending, name, _) in SCRIPT_ENDINGS {
        s.push_str(&format!(
            "{name}() {{\n  [ \"${{{STARTED_BY_CHECKER}:-}}\" = 1 ] && return 0\n  n=0\n"
        ));
        for l in crate::closing::block(report, ending, Some(crate::closing::LOG_MARKER)) {
            let text = q(&l.text)?.replace(crate::closing::LOG_MARKER, "'\"$LOG\"'");
            let cond = match l.when {
                When::Always => String::new(),
                When::CodeThere => match &code {
                    Some(c) => format!("[ -d {} ] && ", q(c)?),
                    None => continue,
                },
                When::AppBuilt => match &app {
                    Some((p, true)) => format!("{{ [ \"$built\" = 1 ] || [ -e {} ]; }} && ", q(p)?),
                    _ => "[ \"$built\" = 1 ] && ".into(),
                },
                When::MessageThere => match &message {
                    Some(m) => format!("[ -e {} ] && ", q(m)?),
                    None => continue,
                },
                When::CodeWithoutMessage => match (&code, &message) {
                    (Some(c), Some(m)) => format!("[ -d {} ] && [ ! -e {} ] && ", q(c)?, q(m)?),
                    (Some(c), None) => format!("[ -d {} ] && ", q(c)?),
                    _ => continue,
                },
            };
            if l.numbered {
                s.push_str(&format!(
                    "  {cond}{{ n=$((n + 1)); say \"  $n. \"{text}; }}\n"
                ));
            } else {
                s.push_str(&format!("  {cond}say {text}\n"));
            }
        }
        s.push_str("  return 0\n}\n");
    }
    Ok(s)
}

fn closing_functions_ps(report: &Report) -> Result<String, String> {
    let q = ps_quote;
    let code = crate::closing::code_folder(report);
    let app = crate::closing::built_app_path(report);
    let message = report.assistant_message_file.clone();
    let mut s = String::new();
    for (ending, _, name) in SCRIPT_ENDINGS {
        s.push_str(&format!(
            "function {name} {{\n  if ($env:{STARTED_BY_CHECKER} -eq '1') {{ return }}\n  $n = 0\n"
        ));
        for l in crate::closing::block(report, ending, Some(crate::closing::LOG_MARKER)) {
            let text = format!(
                "({})",
                q(&l.text)?.replace(crate::closing::LOG_MARKER, "' + $Log + '")
            );
            let cond = match l.when {
                When::Always => None,
                When::CodeThere => match &code {
                    Some(c) => Some(format!(
                        "Test-Path -LiteralPath {} -PathType Container",
                        q(c)?
                    )),
                    None => continue,
                },
                When::AppBuilt => match &app {
                    Some((p, true)) => {
                        Some(format!("$built -or (Test-Path -LiteralPath {})", q(p)?))
                    }
                    _ => Some("$built".into()),
                },
                When::MessageThere => match &message {
                    Some(m) => Some(format!("Test-Path -LiteralPath {}", q(m)?)),
                    None => continue,
                },
                When::CodeWithoutMessage => match (&code, &message) {
                    (Some(c), Some(m)) => Some(format!(
                        "(Test-Path -LiteralPath {} -PathType Container) -and -not (Test-Path -LiteralPath {})",
                        q(c)?,
                        q(m)?
                    )),
                    (Some(c), None) => Some(format!("Test-Path -LiteralPath {} -PathType Container", q(c)?)),
                    _ => continue,
                },
            };
            let body = if l.numbered {
                format!("$n++; Write-Host ('  ' + $n + '. ' + {text})")
            } else {
                format!("Write-Host {text}")
            };
            match cond {
                Some(c) => s.push_str(&format!("  if ({c}) {{ {body} }}\n")),
                None => s.push_str(&format!("  {body}\n")),
            }
        }
        s.push_str("}\n");
    }
    Ok(s)
}

// ---------------------------------------------------------------- disk room

const FIG: &str = "@@FIGURES@@";

/// The warning above the start question when a drive is below the upper floor.
pub fn low_room_warning(figures: &str) -> String {
    format!(
        "Warning: there may not be enough disk space: {figures}. {}",
        crate::checks::ROOM_WHY
    )
}

/// What is said instead of starting when a drive is below the lower floor.
pub fn too_little_room_lines(figures: &str, last: &str) -> Vec<String> {
    let mut v = vec![
        format!(
            "setupcheck will not start the steps: there is not enough disk space ({figures}). {}",
            crate::checks::ROOM_WHY
        ),
        "What to do:".to_string(),
    ];
    for (k, step) in crate::checks::room_steps().iter().enumerate() {
        v.push(format!("  {}. {step}", k + 1));
    }
    v.push(last.to_string());
    v
}

/// Said after a failed step when the disk is full or the output says so. The
/// free space now (`free_now_line`) comes after the first line, when it is known.
pub fn out_of_space_lines() -> Vec<String> {
    let mut v =
        vec!["This computer has run out of disk space: that is why this step failed.".to_string()];
    v.push("What to do:".into());
    for (k, step) in crate::checks::room_steps().iter().enumerate() {
        v.push(format!("  {}. {step}", k + 1));
    }
    v
}

/// Said after a failed step otherwise, so a reader can rule out the disk.
pub fn free_now_line(figures: &str) -> String {
    format!("Free disk space now: {figures}.")
}

fn room_limits(report: &Report) -> (u64, u64) {
    let b = |g: f64| (g * 1e9) as u64;
    match report.disk_gb {
        Some(g) => (b(g), b(g)),
        None => (
            b(crate::platform::DISK_ATTENTION_GB),
            b(crate::platform::DISK_MISSING_GB),
        ),
    }
}

/// bash: `room_figures` measures the code's drive and the home drive now and sets
/// `$figures`, `$level` (0 room, 1 may not be enough, 2 not enough) and `$full`.
fn room_functions_bash(report: &Report) -> Result<String, String> {
    let q = bash_quote;
    let (att, min) = room_limits(report);
    let b = |g: f64| (g * 1e9) as u64;
    let mut s = String::from(
        "drive_of() { d=\"$1\"; while [ ! -d \"$d\" ]; do d=\"$(dirname \"$d\")\"; done; df -Pk \"$d\" 2>/dev/null | awk 'NR==2 { printf \"%.0f %s\\n\", $4 * 1024, $6 }'; }\n",
    );
    s.push_str("room_level() { if [ \"$1\" -lt \"$3\" ]; then echo 2; elif [ \"$1\" -lt \"$2\" ]; then echo 1; else echo 0; fi; }\n");
    s.push_str("room_figures() {\n  figures=''; level=0; full=0; src_m=''\n");
    if let Some(f) = &report.source_folder {
        s.push_str(&format!(
            "  set -- $(drive_of {})\n  if [ -n \"$1\" ]; then\n    src_m=\"$2\"; figures=\"$(gb_text \"$1\")\"{}\n    level=$(room_level \"$1\" {att} {min})\n    [ \"$1\" -lt {} ] && full=1\n  fi\n",
            q(f)?,
            q(&format!(" free on the drive of {f}"))?,
            b(crate::platform::DISK_FULL_GB)
        ));
    }
    s.push_str(&format!(
        "  set -- $(drive_of \"$HOME\")\n  if [ -n \"$1\" ] && [ \"$2\" != \"$src_m\" ]; then\n    [ -n \"$figures\" ] && figures=\"$figures; \"\n    figures=\"$figures$(gb_text \"$1\") free on the drive of your home folder ($HOME)\"\n    l=$(room_level \"$1\" {} {}); [ \"$l\" -gt \"$level\" ] && level=$l\n    [ \"$1\" -lt {} ] && full=1\n  fi\n}}\n",
        b(crate::platform::DISK_ATTENTION_GB),
        b(crate::platform::DISK_MISSING_GB),
        b(crate::platform::DISK_FULL_GB)
    ));
    let _ = (att, min);
    Ok(s)
}

fn fill_fig_bash(t: &str) -> Result<String, String> {
    Ok(bash_quote(t)?.replace(FIG, "'\"$figures\"'"))
}

/// bash, inside `fail`: the disk finding, from the end of the log and the free space now.
fn disk_finding_bash() -> Result<String, String> {
    let patterns = crate::platform::OUT_OF_SPACE_MESSAGES.join("|");
    let mut s = format!(
        "  sleep 1\n  room_figures\n  if [ \"$full\" = 1 ] || tail -c 20000 \"$LOG\" 2>/dev/null | grep -qiE {}; then\n",
        bash_quote(&patterns)?
    );
    for (k, line) in out_of_space_lines().iter().enumerate() {
        s.push_str(&format!("    say {}\n", bash_quote(line)?));
        if k == 0 {
            s.push_str(&format!(
                "    [ -n \"$figures\" ] && say {}\n",
                fill_fig_bash(&free_now_line(FIG))?
            ));
        }
    }
    s.push_str(&format!(
        "  elif [ -n \"$figures\" ]; then\n    say {}\n  fi\n",
        fill_fig_bash(&free_now_line(FIG))?
    ));
    Ok(s)
}

/// bash, before the start question when started by double-click.
fn room_at_start_bash() -> Result<String, String> {
    let mut s = String::from("room_figures\nif [ \"$level\" = 2 ]; then\n");
    for line in too_little_room_lines(FIG, "Then start this script again.") {
        s.push_str(&format!("  say {}\n", fill_fig_bash(&line)?));
    }
    s.push_str("  closing_disk_too_low\n  close_window\n  exit 5\nfi\n");
    s.push_str(&format!(
        "if [ \"$level\" = 1 ]; then say {}; fi\n",
        fill_fig_bash(&low_room_warning(FIG))?
    ));
    Ok(s)
}

/// PowerShell: `Get-Room` sets `$script:figures`, `$script:level` and `$script:full`.
fn room_functions_ps(report: &Report) -> Result<String, String> {
    let q = ps_quote;
    let (att, min) = room_limits(report);
    let b = |g: f64| (g * 1e9) as u64;
    let mut s = String::from("function Get-Level($free, $att, $min) { if ($free -lt $min) { 2 } elseif ($free -lt $att) { 1 } else { 0 } }\n");
    s.push_str("function Get-Room {\n  $parts = @(); $script:level = 0; $script:full = $false; $srcRoot = $null\n");
    if let Some(f) = &report.source_folder {
        s.push_str(&format!(
            "  try {{\n    $srcRoot = [System.IO.Path]::GetPathRoot({f})\n    $free = [double]([System.IO.DriveInfo]::new($srcRoot)).AvailableFreeSpace\n    $parts += ((Format-GB $free) + {w})\n    $script:level = Get-Level $free {att} {min}\n    if ($free -lt {full}) {{ $script:full = $true }}\n  }} catch {{}}\n",
            f = q(f)?,
            w = q(&format!(" free on the drive of {f}"))?,
            full = b(crate::platform::DISK_FULL_GB)
        ));
    }
    s.push_str(&format!(
        "  try {{\n    $homeRoot = [System.IO.Path]::GetPathRoot($env:USERPROFILE)\n    if ($homeRoot -ne $srcRoot) {{\n      $free = [double]([System.IO.DriveInfo]::new($homeRoot)).AvailableFreeSpace\n      $parts += ((Format-GB $free) + ' free on the drive of your home folder (' + $env:USERPROFILE + ')')\n      $l = Get-Level $free {} {}\n      if ($l -gt $script:level) {{ $script:level = $l }}\n      if ($free -lt {}) {{ $script:full = $true }}\n    }}\n  }} catch {{}}\n  $script:figures = $parts -join '; '\n}}\n",
        b(crate::platform::DISK_ATTENTION_GB),
        b(crate::platform::DISK_MISSING_GB),
        b(crate::platform::DISK_FULL_GB)
    ));
    Ok(s)
}

fn fill_fig_ps(t: &str) -> Result<String, String> {
    Ok(format!(
        "({})",
        ps_quote(t)?.replace(FIG, "' + $script:figures + '")
    ))
}

fn disk_finding_ps() -> Result<String, String> {
    let patterns = crate::platform::OUT_OF_SPACE_MESSAGES.join("|");
    let mut s = format!(
        "  Start-Sleep -Seconds 1\n  Get-Room\n  $tail = ''\n  try {{ $tail = (Get-Content -LiteralPath $Log -Tail 200 -ErrorAction Stop) -join \"`n\" }} catch {{}}\n  if ($script:full -or $tail -match {}) {{\n",
        ps_quote(&format!("(?i)({patterns})"))?
    );
    for (k, line) in out_of_space_lines().iter().enumerate() {
        s.push_str(&format!("    Write-Host {}\n", ps_quote(line)?));
        if k == 0 {
            s.push_str(&format!(
                "    if ($script:figures) {{ Write-Host {} }}\n",
                fill_fig_ps(&free_now_line(FIG))?
            ));
        }
    }
    s.push_str(&format!(
        "  }} elseif ($script:figures) {{\n    Write-Host {}\n  }}\n",
        fill_fig_ps(&free_now_line(FIG))?
    ));
    Ok(s)
}

fn room_at_start_ps() -> Result<String, String> {
    let mut s = String::from("Get-Room\nif ($script:level -eq 2) {\n");
    for line in too_little_room_lines(FIG, "Then start this script again.") {
        s.push_str(&format!("  Write-Host {}\n", fill_fig_ps(&line)?));
    }
    s.push_str(
        "  Show-ClosingDiskTooLow\n  Stop-Transcript | Out-Null\n  Close-Window\n  exit 5\n}\n",
    );
    s.push_str(&format!(
        "if ($script:level -eq 1) {{ Write-Host {} }}\n",
        fill_fig_ps(&low_room_warning(FIG))?
    ));
    Ok(s)
}

/// The stop message after a failed step, after "Step N did not work: ...", in
/// order: what is kept, that setupcheck carries on, and where the log is (its
/// full path is printed on the next line).
pub fn stop_words(report: &Report) -> (String, String, String) {
    (
        "Everything before it is done and kept.".into(),
        "Start setupcheck again at any time: it checks this computer and carries on from what is still missing.".into(),
        format!(
            "For help, show this file to an AI assistant, or attach it to a report on {}'s Issues page ({}):",
            report.app.name, report.app.issues
        ),
    )
}

fn app_stopped_words(report: &Report) -> String {
    format!(
        "{} stopped with an error. For help, show this file to an AI assistant, or attach it to a report on {}'s Issues page ({}):",
        report.app.name, report.app.name, report.app.issues
    )
}

/// The words said before the one question about starting the app.
fn start_words(app: &str) -> (String, String) {
    (
        format!("{app} opens in a window of its own. This window waits until {app} is closed."),
        format!("Start {app} now? Type yes and press Enter to start it, or just press Enter to leave it"),
    )
}

/// Whether the script offers to start the app: only when it builds the app (the
/// offer is made only after that build worked) and the start steps can be run.
fn offers_start<'a>(report: &'a Report, plan: &Plan) -> Option<&'a crate::report::AppStart> {
    let builds = plan
        .steps
        .iter()
        .any(|s| matches!(s.action, Action::Build(_)));
    report.app_start.as_ref().filter(|_| builds)
}

/// The offer to start the app, last of all, after the last check and its page.
fn start_offer_bash(report: &Report, plan: &Plan) -> Result<String, String> {
    let Some(start) = offers_start(report, plan) else {
        return Ok(String::new());
    };
    let q = bash_quote;
    let app = &report.app.name;
    let (before, question) = start_words(app);
    let mut cmds = Vec::new();
    for c in &start.commands {
        let mut words = Vec::new();
        for (k, v) in c.env() {
            words.push(format!("{k}={}", q(v)?));
        }
        words.push(q(c.program())?);
        for a in c.args() {
            words.push(q(a)?);
        }
        cmds.push(words.join(" "));
    }
    Ok(format!(
        "if [ \"$built\" = 1 ]; then\n  say ''\n  say {}\n  read -r -p {} startapp < /dev/tty\n  case \"$startapp\" in\n    yes|y|YES|Yes)\n      ( cd {} && {} ) || {{ say {}; say \"$LOG\"; }} ;;\n  esac\nfi\n",
        q(&before)?,
        q(&format!("{question}: "))?,
        q(&start.folder)?,
        cmds.join(" && "),
        q(&app_stopped_words(report))?
    ))
}

fn start_offer_ps(report: &Report, plan: &Plan) -> Result<String, String> {
    let Some(start) = offers_start(report, plan) else {
        return Ok(String::new());
    };
    let q = ps_quote;
    let app = &report.app.name;
    let (before, question) = start_words(app);
    let mut s = format!(
        "if ($built) {{\n  Write-Host ''\n  Write-Host {}\n  $startApp = Read-Host {}\n  if ($startApp -match '^(y|yes)$') {{\n    Push-Location -LiteralPath {}\n    $ok = $true\n",
        q(&before)?,
        q(&question)?,
        q(&start.folder)?
    );
    for c in &start.commands {
        let mut line = vec!["&".to_string(), q(c.program())?];
        for a in c.args() {
            line.push(q(a)?);
        }
        s.push_str("    if ($ok) {\n");
        for (k, v) in c.env() {
            s.push_str(&format!("      $env:{k} = {}\n", q(v)?));
        }
        s.push_str(&format!(
            "      {}\n      $ok = ($LASTEXITCODE -eq 0)\n",
            line.join(" ")
        ));
        for (k, _) in c.env() {
            s.push_str(&format!("      Remove-Item Env:{k}\n"));
        }
        s.push_str("    }\n");
    }
    s.push_str(&format!(
        "    Pop-Location\n    if (-not $ok) {{ Write-Host {}; Write-Host $Log }}\n  }}\n}}\n",
        q(&app_stopped_words(report))?
    ));
    Ok(s)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A command for bash, with its settings in front. Runs in its folder when it has one.
fn bash_command(cmd: &InstallCommand) -> Result<String, String> {
    let bare = bash_command_bare(cmd)?;
    match &cmd.run_in {
        Some(f) => Ok(format!("( cd {} && {bare} )", bash_quote(f)?)),
        None => Ok(bare),
    }
}

fn bash_command_bare(cmd: &InstallCommand) -> Result<String, String> {
    if matches!(
        cmd.installer,
        Installer::HomebrewOfficial | Installer::RustupOfficial
    ) {
        // One of the two official installers: its fixed command, written as it is.
        return crate::install::OFFICIAL_INSTALLS
            .iter()
            .find(|c| **c == cmd.text)
            .map(|c| c.to_string())
            .ok_or_else(|| "not one of the fixed installer commands".to_string());
    }
    let mut words = Vec::new();
    for (k, v) in &cmd.env {
        words.push(format!("{k}={}", bash_quote(v)?));
    }
    words.push(bash_quote(&cmd.program)?);
    for a in &cmd.args {
        words.push(bash_quote(a)?);
    }
    Ok(words.join(" "))
}

// ---------------------------------------------------------------- PowerShell (Windows .cmd)

/// The first lines of the `.cmd` file. cmd.exe reads only these: they start
/// PowerShell, which reads the whole file (the lines here are a comment to it).
/// The file's own path reaches PowerShell through a setting, never as text.
/// `& exit /b` is on the same line, so cmd.exe reads nothing more from the file
/// after PowerShell ends (the check at the end may have written a new copy), and
/// it keeps PowerShell's exit code.
pub const CMD_LAUNCHER: &str = "<# :\r\n@echo off\r\nsetlocal\r\nset \"SETUPCHECK_SCRIPT=%~f0\"\r\npowershell -NoProfile -ExecutionPolicy Bypass -Command \"Invoke-Expression ([System.IO.File]::ReadAllText($env:SETUPCHECK_SCRIPT))\" & exit /b\r\n#>\r\n";

fn ps_command(cmd: &InstallCommand) -> Result<String, String> {
    if matches!(
        cmd.installer,
        Installer::HomebrewOfficial | Installer::RustupOfficial
    ) {
        return Err("this installer is not for Windows".into());
    }
    let mut words = vec!["&".to_string(), ps_quote(&cmd.program)?];
    for a in &cmd.args {
        words.push(ps_quote(a)?);
    }
    Ok(words.join(" "))
}

fn render_powershell(report: &Report, plan: &Plan) -> Result<String, String> {
    let q = ps_quote;
    let app = &report.app.name;
    let total = plan.steps.len();
    let mut s = String::from(CMD_LAUNCHER);
    let say = |s: &mut String, text: &str| -> Result<(), String> {
        s.push_str(&format!("Write-Host {}\n", q(text)?));
        Ok(())
    };
    s.push_str(&format!(
        "# Get ready for {app}: made by setupcheck {} for this computer.\n",
        crate::DISPLAY_VERSION
    ));
    s.push_str("# It runs only commands that setupcheck made itself. Its log is kept beside it.\n");
    s.push_str("$Log = [System.IO.Path]::ChangeExtension($env:SETUPCHECK_SCRIPT, '.log')\n");
    s.push_str("Start-Transcript -Path $Log -Append | Out-Null\n");
    s.push_str(&format!("function Close-Window {{\n  # Started by setupcheck in its own window: setupcheck says the last line.\n  if ($env:{STARTED_BY_CHECKER} -eq '1') {{ return }}\n  Write-Host ''; Read-Host 'Press Enter to close this window' | Out-Null\n}}\n"));
    let (kept, again, help) = stop_words(report);
    s.push_str(&room_functions_ps(report)?);
    s.push_str(&format!(
        "function Stop-Failed($n, $title) {{\n  Write-Host ''\n  Write-Host \"Step $n did not work: $title.\"\n  Write-Host {}\n{}  Write-Host {}\n  Write-Host {}\n  Write-Host $Log\n  Show-ClosingStepFailed\n  Stop-Transcript | Out-Null\n  Close-Window\n  exit 3\n}}\n",
        q(&kept)?,
        disk_finding_ps()?,
        q(&again)?,
        q(&help)?
    ));
    {
        let words = rerun_words(report);
        let mut line = vec!["&".to_string()];
        for w in &words {
            line.push(q(w)?);
        }
        line.push("'--out'".into());
        line.push("(Split-Path -Parent $env:SETUPCHECK_SCRIPT)".into());
        s.push_str(&format!(
            "function Last-Check {{\n  $env:{FROM_SCRIPT} = '1'\n  {}\n  $code = $LASTEXITCODE\n  Remove-Item Env:{FROM_SCRIPT}\n  $global:LASTEXITCODE = $code\n}}\n",
            line.join(" ")
        ));
    }
    s.push_str(&closing_functions_ps(report)?);
    s.push_str(&format!(
        "function Stop-Here {{\n  # The person chose not to download the code: not a failed step.\n  Write-Host {}\n  Last-Check\n  Show-ClosingNoDownload\n  Stop-Transcript | Out-Null\n  Close-Window\n  exit 4\n}}\n",
        q(&download_no_words(app))?
    ));
    s.push_str("function Format-GB($b) { $g = $b / 1e9; if ($g -lt 10) { '{0:0.0} GB' -f $g } else { '{0:0} GB' -f $g } }\n");
    s.push_str("function Update-SearchPath {\n  # Make programs installed just now usable in this same window.\n  $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')\n  $cargoBin = Join-Path $env:USERPROFILE '.cargo\\bin'\n  if (Test-Path $cargoBin) { $env:Path = $cargoBin + ';' + $env:Path }\n}\n\n");
    s.push_str(&format!("if ($env:{STARTED_BY_CHECKER} -ne '1') {{\n"));
    s.push_str("$built = $false\n");
    say(
        &mut s,
        &format!(
            "This is the \"get ready\" script for {app}, made by setupcheck for this computer."
        ),
    )?;
    if let Some(w) = &report.app_file.warning {
        say(&mut s, &format!("Warning: {w}"))?;
        s.push_str("$trust = Read-Host 'Type yes and press Enter if you trust where this app file came from. Anything else stops here'\n");
        s.push_str("if ($trust -notmatch '^(y|yes)$') { Write-Host 'Stopped. Nothing was done.'; Stop-Transcript | Out-Null; Close-Window; exit 0 }\n");
    }
    for line in step_list_lines(plan, OsKind::Windows) {
        say(&mut s, &line)?;
    }
    s.push_str(&room_at_start_ps()?);
    s.push_str(
        "Read-Host 'Press Enter to start, or close this window to cancel' | Out-Null\n}\n\n",
    );
    for st in &plan.steps {
        let n = st.info.number;
        let title = q(&st.info.title)?;
        s.push_str(&format!("# ---- step {n}\n"));
        say(&mut s, "")?;
        say(&mut s, &format!("Step {n} of {total}: {}", st.info.title))?;
        say(&mut s, &format!("What it is: {}", st.info.what))?;
        say(&mut s, &format!("Why: {}", st.info.why))?;
        say(&mut s, &format!("It takes {}.", st.info.how_long))?;
        match &st.action {
            Action::Run(cmd) | Action::WaitForXcode(cmd) => {
                say(&mut s, &format!("What is normal: {}", cmd.what_happens))?;
                if cmd
                    .args
                    .iter()
                    .any(|a| a == "Microsoft.VisualStudio.2022.BuildTools")
                {
                    say(&mut s, "This window may sit quiet for a long time while this step works; that is normal. A small window of its own shows the progress.")?;
                }
                s.push_str(&format!(
                    "{}\nif ($LASTEXITCODE -ne 0) {{ Stop-Failed {n} {title} }}\n",
                    ps_command(cmd)?
                ));
            }
            Action::SignIn => {
                say(&mut s, "You need a GitHub account. If you have none, make one first at https://github.com/signup, then come back here.")?;
                say(&mut s, "It shows a one-time code and asks you to press Enter to open github.com in your web browser. In the browser, sign in if asked, type the code and click Authorize.")?;
                s.push_str(&format!("& gh auth login --web --git-protocol https\n& gh auth status *> $null\nif ($LASTEXITCODE -ne 0) {{ Stop-Failed {n} {title} }}\n"));
            }
            Action::GitIdentity { name, email } => {
                if *name {
                    s.push_str("$gitName = ''\nwhile ($gitName.Trim() -eq '' -or $gitName.Contains('\"')) { $gitName = Read-Host 'Type your name (as you want it shown on your changes, without quote marks) and press Enter' }\n");
                    s.push_str(&format!("& git config --global user.name $gitName\nif ($LASTEXITCODE -ne 0) {{ Stop-Failed {n} {title} }}\n"));
                }
                if *email {
                    say(&mut s, "Your email is shown publicly with your changes. GitHub can give you a private address to use instead: on github.com, open Settings, then Emails.")?;
                    s.push_str("$gitEmail = ''\nwhile ($gitEmail.Trim() -eq '' -or $gitEmail.Contains('\"')) { $gitEmail = Read-Host 'Type your email address and press Enter' }\n");
                    s.push_str(&format!("& git config --global user.email $gitEmail\nif ($LASTEXITCODE -ne 0) {{ Stop-Failed {n} {title} }}\n"));
                }
            }
            Action::Download(cmd) => {
                say(&mut s, &format!("This makes a public copy of {app} under your GitHub account (if you have none yet) and downloads the code."))?;
                say(&mut s, &format!("What is normal: {}", cmd.what_happens))?;
                s.push_str(&download_check_ps(report, cmd)?);
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str(&format!("New-Item -ItemType Directory -Force -Path {folder} | Out-Null\nPush-Location -LiteralPath {folder}\n{}\n$code = $LASTEXITCODE\nPop-Location\nif ($code -ne 0) {{ Stop-Failed {n} {title} }}\n", ps_command(cmd)?));
            }
            Action::Build(cmd) => {
                // An ordinary last step: the person agreed to it with the one Enter.
                for line in before_build_lines() {
                    say(&mut s, &line)?;
                }
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str("$started = Get-Date\n");
                for (k, v) in &cmd.env {
                    s.push_str(&format!("$env:{k} = {}\n", q(v)?));
                }
                s.push_str(&format!("Push-Location -LiteralPath {folder}\n{}\n$code = $LASTEXITCODE\nPop-Location\n", ps_command(cmd)?));
                for (k, _) in &cmd.env {
                    s.push_str(&format!("Remove-Item Env:{k}\n"));
                }
                s.push_str(&format!(
                    "if ($code -ne 0) {{ Stop-Failed {n} {title} }}\n$built = $true\n$mins = [int]((Get-Date) - $started).TotalMinutes\nWrite-Host \"The build worked. It took about $mins minutes.\"\n"
                ));
            }
        }
        s.push_str("Update-SearchPath\n\n");
    }
    say(&mut s, "")?;
    say(&mut s, "All steps are done. setupcheck now checks this computer again, so you can see the new result.")?;
    s.push_str("Last-Check\n$result = $LASTEXITCODE\n");
    s.push_str(&start_offer_ps(report, plan)?);
    s.push_str("if ($result -eq 0 -and $built) { Show-ClosingBuiltNow } elseif ($result -eq 0) { Show-ClosingReady } else { Show-ClosingThingsToDo }\n");
    // 20 is added to the exit code when the app was built in this run.
    s.push_str("Stop-Transcript | Out-Null\nClose-Window\nif ($built) { exit ($result + 20) }\nexit $result\n");
    Ok(s.replace("\r\n", "\n").replace('\n', "\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appfile::{parse, SAMPLE};
    use crate::checks::{run_checks, Options};
    use crate::fake::{fail, FakeSystem};

    fn report_for(os: OsKind, folder: &str) -> Report {
        let mut s = FakeSystem::new(os);
        s.files.insert(
            "/etc/os-release".into(),
            "ID=ubuntu\nID_LIKE=debian\n".into(),
        );
        s.cmd("gh --version", crate::fake::ok("gh version 2.60.0\n"));
        s.cmd("gh auth status", fail("not logged in"));
        s.cmd("git --version", crate::fake::ok("git version 2.43.0\n"));
        let opts = Options {
            source_folder: Some(folder.into()),
            rerun_words: vec![
                "/opt/setup check/setupcheck".into(),
                "/apps/demo.toml".into(),
            ],
            ..Options::default()
        };
        run_checks(&s, &parse(SAMPLE).unwrap(), &opts)
    }

    #[test]
    fn quoting_handles_every_awkward_character() {
        let nasty = "/home/sam/My 'odd' \"folder\" $HOME `id` ; & % ! end";
        let b = bash_quote(nasty).unwrap();
        assert_eq!(
            b,
            "'/home/sam/My '\\''odd'\\'' \"folder\" $HOME `id` ; & % ! end'"
        );
        let p = ps_quote("C:\\Users\\sam\\My 'odd' ‘x’ $env:PATH `n ; & % !").unwrap();
        assert_eq!(p, "'C:\\Users\\sam\\My ''odd'' ‘‘x’’ $env:PATH `n ; & % !'");
        assert!(bash_quote("a\nb").is_err());
        assert!(ps_quote("a\rb").is_err());
    }

    #[test]
    fn bash_quoting_survives_a_real_shell_parse() {
        // Run bash only to parse and print the quoted word (no script is run).
        let nasty = "/tmp/x 'y' \"z\" $HOME `id` ; & % ! \\ end";
        let out = std::process::Command::new("bash")
            .arg("-c")
            .arg(format!("printf '%s' {}", bash_quote(nasty).unwrap()))
            .output();
        if let Ok(o) = out {
            assert_eq!(String::from_utf8_lossy(&o.stdout), nasty);
        }
    }

    #[test]
    fn steps_follow_the_order_and_only_use_built_in_commands() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\Users\\sam\\Projects"
            } else {
                "/home/sam/Projects"
            };
            let r = report_for(os, folder);
            let plan = plan(&r);
            let ids: Vec<&str> = plan.steps.iter().map(|s| s.info.item_id.as_str()).collect();
            let pos = |id: &str| {
                ids.iter()
                    .position(|x| *x == id)
                    .unwrap_or_else(|| panic!("{os:?}: {id} missing from {ids:?}"))
            };
            assert!(pos("rustup") < pos("tool-node"), "{ids:?}");
            assert!(pos("gh-signed-in") < pos("source-code"));
            assert_eq!(ids.last(), Some(&"build"), "{os:?} {ids:?}");
            for st in &plan.steps {
                match &st.action {
                    Action::Run(c)
                    | Action::WaitForXcode(c)
                    | Action::Download(c)
                    | Action::Build(c) => {
                        if ["/bin/bash", "sh"].contains(&c.program.as_str()) {
                            assert!(crate::install::OFFICIAL_INSTALLS.contains(&c.text.as_str()));
                            continue;
                        }
                        assert!(
                            [
                                "rustup",
                                "cargo",
                                "winget",
                                "brew",
                                "xcode-select",
                                "sudo",
                                "gh"
                            ]
                            .contains(&c.program.as_str()),
                            "{}",
                            c.text
                        );
                        if let Action::Build(b) = &st.action {
                            assert_eq!(b.args[0], "build");
                        }
                    }
                    Action::SignIn | Action::GitIdentity { .. } => {}
                }
            }
        }
    }

    fn report_with(text: &str, os: OsKind) -> Report {
        let app = parse(text).unwrap();
        let mut s = crate::fake::fresh(os);
        s.cmd("winget --version", crate::fake::ok("v1.9\r\n"));
        run_checks(
            &s,
            &app,
            &Options {
                source_folder: Some(if os == OsKind::Windows {
                    "C:\\src".into()
                } else {
                    "/src".into()
                }),
                ..Options::default()
            },
        )
    }

    #[test]
    fn test_steps_never_reach_the_script_and_start_steps_only_in_the_last_offer() {
        let text = format!(
            "{SAMPLE}\n[build]\n[[build.start]]\ncargo = [\"xtask\", \"models\"]\n[[build.start]]\ncargo = [\"run\", \"-p\", \"demo\"]\napp_words = [\"--sample\"]\n[[build.test]]\ncargo = [\"test\", \"-p\", \"demo\"]\n[[build.test]]\ncargo = [\"nextest\", \"run\"]\n"
        );
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let r = report_with(&text, os);
            let p = plan(&r);
            assert!(
                p.steps.iter().any(|s| matches!(s.action, Action::Build(_))),
                "{os:?}"
            );
            let script = render(&r, &p, os).unwrap().replace("\r\n", "\n");
            // Test steps: never.
            for bad in ["'test'", "nextest", "cargo test"] {
                assert!(!script.contains(bad), "{os:?}: script contains {bad}");
            }
            // Start steps: only in the offer at the very end, after the last check,
            // and only when the build in this run worked.
            let offer = script
                .find("Start Demo now?")
                .unwrap_or_else(|| panic!("{os:?}: no start offer"));
            let last_check = script.rfind("'--check-only'").unwrap();
            assert!(last_check < offer, "{os:?}");
            for start_word in ["'xtask' 'models'", "'run' '-p' 'demo' '--' '--sample'"] {
                let at = script
                    .find(start_word)
                    .unwrap_or_else(|| panic!("{os:?}: {start_word}"));
                assert!(at > offer, "{os:?}: {start_word} before the offer");
            }
            if os == OsKind::Windows {
                assert!(script.contains("if ($built) {"));
                assert!(script.contains("\n$built = $true\n"));
            } else {
                assert!(script.contains("if [ \"$built\" = 1 ]; then"));
                assert!(script.contains("\nbuilt=1\n"));
                assert_eq!(script.matches("built=1").count(), 1);
            }
        }
    }

    fn fresh_plan(os: OsKind, s: FakeSystem) -> Plan {
        let app = parse(include_str!("../apps/vectorcraft.toml")).unwrap();
        let folder = match os {
            OsKind::Windows => "C:\\Users\\sam\\Projects",
            OsKind::Macos => "/Users/sam/Projects",
            _ => "/home/sam/Projects",
        };
        let r = run_checks(
            &s,
            &app,
            &Options {
                source_folder: Some(folder.into()),
                ..Options::default()
            },
        );
        let p = plan(&r);
        // The script can be written for it.
        render(&r, &p, os).unwrap();
        p
    }

    fn titles(p: &Plan) -> Vec<String> {
        p.steps
            .iter()
            .map(|s| format!("{}. {}", s.info.number, capital(&s.info.title)))
            .collect()
    }

    #[test]
    fn a_fresh_computer_gets_a_step_for_everything_vectorcraft_needs() {
        let mac = fresh_plan(OsKind::Macos, crate::fake::fresh(OsKind::Macos));
        assert_eq!(
            titles(&mac),
            [
                "1. Installing Homebrew, the installer many Mac tools come through, from Homebrew's own website",
                "2. Installing Git",
                "3. Telling Git your name and email",
                "4. Installing GitHub command tool (gh)",
                "5. Signing in to GitHub",
                "6. Installing Rust with Rust's own installer",
                "7. Setting up Rust's compiler and build tool",
                "8. Making your own public copy of VectorCraft on GitHub and downloading its code",
                "9. Building VectorCraft",
            ]
        );
        let win = fresh_plan(OsKind::Windows, crate::fake::fresh(OsKind::Windows));
        assert_eq!(
            titles(&win),
            [
                "1. Installing Microsoft C++ Build Tools",
                "2. Installing Git",
                "3. Telling Git your name and email",
                "4. Installing GitHub command tool (gh)",
                "5. Signing in to GitHub",
                "6. Installing Rust installer (rustup)",
                "7. Setting up Rust's compiler and build tool",
                "8. Making your own public copy of VectorCraft on GitHub and downloading its code",
                "9. Building VectorCraft",
            ]
        );
        let linux = fresh_plan(OsKind::Linux, crate::fake::fresh(OsKind::Linux));
        assert_eq!(
            titles(&linux),
            [
                "1. Refreshing the list of programs this computer can install",
                "2. Installing C compiler",
                "3. Installing Git",
                "4. Telling Git your name and email",
                "5. Installing GitHub command tool (gh)",
                "6. Signing in to GitHub",
                "7. Installing Rust with Rust's own installer",
                "8. Setting up Rust's compiler and build tool",
                "9. Installing pkg-config",
                "10. Installing System libraries",
                "11. Making your own public copy of VectorCraft on GitHub and downloading its code",
                "12. Building VectorCraft",
            ]
        );
        // Nothing is left to do by hand on any of them.
        for p in [&mac, &win, &linux] {
            assert!(p.not_done.is_empty(), "{:?}", p.not_done);
        }
        // Ubuntu has wget but not curl: Rust's installer is fetched with wget.
        assert_eq!(
            linux.steps[6].info.command,
            crate::install::RUSTUP_INSTALL_WGET
        );
        assert_eq!(
            mac.steps[5].info.command,
            crate::install::RUSTUP_INSTALL_CURL
        );
        // System installs in the script do not ask again; apt's list is refreshed first.
        assert_eq!(linux.steps[0].info.command, "sudo apt-get update");
        assert_eq!(linux.steps[2].info.command, "sudo apt-get install -y git");
        // With neither curl nor wget, curl is installed first.
        let mut bare = crate::fake::fresh(OsKind::Linux);
        bare.files.remove("/usr/bin/wget");
        let p = fresh_plan(OsKind::Linux, bare);
        let ids: Vec<&str> = p.steps.iter().map(|s| s.info.item_id.as_str()).collect();
        let curl = ids.iter().position(|i| *i == "curl").unwrap();
        let rustup = ids.iter().position(|i| *i == "rustup").unwrap();
        assert!(curl < rustup, "{ids:?}");
        assert_eq!(p.steps[curl].info.command, "sudo apt-get install -y curl");
        assert_eq!(
            p.steps[rustup].info.command,
            crate::install::RUSTUP_INSTALL_CURL
        );
    }

    #[test]
    fn start_steps_that_keep_running_are_never_run() {
        // Like ArtCraft on Windows: two start steps, one keeps running.
        let text = format!(
            "{SAMPLE}\n[build]\n[[build.start]]\nscript = \"script/demo/frontend.ps1\"\nkeeps_running = true\n[[build.start]]\ncargo = [\"run\", \"-p\", \"demo\"]\n"
        );
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let r = report_with(&text, os);
            assert!(r.app_start.is_none());
            let script = render(&r, &plan(&r), os).unwrap();
            assert!(!script.contains("Start Demo now?"), "{os:?}");
            assert!(!script.contains("frontend"), "{os:?}");
            assert!(!script.contains("'run' '-p' 'demo'"), "{os:?}");
        }
    }

    #[test]
    fn fresh_mac_installs_homebrew_first_with_its_own_command() {
        let r = report_with(SAMPLE, OsKind::Macos);
        let p = plan(&r);
        assert_eq!(
            p.steps[0].info.title,
            "installing Homebrew, the installer many Mac tools come through, from Homebrew's own website"
        );
        // Homebrew's installer brings Apple's command line tools: no second step.
        assert!(!p
            .steps
            .iter()
            .any(|s| matches!(s.action, Action::WaitForXcode(_))));
        let text = render(&r, &p, OsKind::Macos).unwrap();
        assert!(text.contains(&format!(
            "\n{} || fail 1 'installing Homebrew, the installer many Mac tools come through, from Homebrew'\\''s own website'\n",
            crate::install::HOMEBREW_INSTALL
        )));
        assert!(text.contains(
            "printf '\\neval \"$(/opt/homebrew/bin/brew shellenv)\"\\n' >> \"$HOME/.zprofile\""
        ));
        assert!(text.contains(&format!(
            "\n{} || fail ",
            crate::install::RUSTUP_INSTALL_CURL
        )));
        assert!(
            !p.not_done
                .iter()
                .any(|n| n.contains("Homebrew") || n.contains("rustup")),
            "{:?}",
            p.not_done
        );
    }

    #[test]
    fn linux_script_quotes_paths_and_passes_bash_syntax_check() {
        let folder = "/home/sam/My 'odd' \"folder\" $HOME `id` ; & % !";
        let r = report_for(OsKind::Linux, folder);
        let p = plan(&r);
        let text = render(&r, &p, OsKind::Linux).unwrap();
        assert!(text.starts_with("#!/bin/bash\n"));
        assert!(text.contains(&bash_quote(folder).unwrap()));
        assert!(!text.contains(&format!("cd {folder}")));
        assert!(
            text.contains("read -r -p 'Press Enter to start, or close this window to cancel. '")
        );
        // Permission is asked once: the only other questions are typed answers and the build.
        assert_eq!(text.matches("Press Enter to start").count(), 1);
        assert!(text.contains(
            "'/opt/setup check/setupcheck' '/apps/demo.toml' '--check-only' '--source-folder'"
        ));
        let dir = std::env::temp_dir().join(format!("setupcheck-script-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("check.sh");
        std::fs::write(&f, &text).unwrap();
        // Syntax check only: bash -n reads the script and runs nothing.
        if let Ok(o) = std::process::Command::new("bash")
            .arg("-n")
            .arg(&f)
            .output()
        {
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn windows_script_is_a_cmd_that_starts_powershell_with_quoted_values() {
        let folder = "C:\\Users\\sam\\My 'odd' $env:x `n ; & % ! folder";
        let r = report_for(OsKind::Windows, folder);
        let p = plan(&r);
        let text = render(&r, &p, OsKind::Windows).unwrap();
        assert!(text.starts_with(CMD_LAUNCHER));
        assert!(text.contains("\r\n"));
        assert!(
            !text.replace("\r\n", "").contains('\n'),
            "only Windows line endings"
        );
        assert!(text.contains(&ps_quote(folder).unwrap()));
        // The cmd part holds no value from the app file or the folder.
        assert!(!CMD_LAUNCHER.contains("sam"));
        assert!(text.contains("Update-SearchPath"));
        assert!(text.contains("Read-Host 'Press Enter to start, or close this window to cancel'"));
    }

    #[test]
    fn folder_with_quote_marks_is_safe_in_every_script() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\Users\\sam\\Sam's Projects & more"
            } else {
                "/home/sam/Sam's \"Projects\" & more"
            };
            let r = report_for(os, folder);
            let text = render(&r, &plan(&r), os).unwrap();
            if os == OsKind::Windows {
                let q = "'C:\\Users\\sam\\Sam''s Projects & more'";
                assert_eq!(ps_quote(folder).unwrap(), q);
                assert!(
                    text.contains(&format!("Push-Location -LiteralPath {q}")),
                    "{os:?}"
                );
                assert!(text.contains(&format!("'--source-folder' {q}")), "{os:?}");
                continue;
            }
            let q = r#"'/home/sam/Sam'\''s "Projects" & more'"#;
            assert!(text.contains(&format!("cd {q}")), "{os:?}");
            assert!(text.contains(&format!("'--source-folder' {q}")), "{os:?}");
            assert!(!text.contains(&format!("cd {folder}")));
            // Syntax check only, then let bash read back the quoted folder.
            let dir =
                std::env::temp_dir().join(format!("setupcheck-sams-{os:?}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let f = dir.join("check.sh");
            std::fs::write(&f, &text).unwrap();
            if let Ok(o) = std::process::Command::new("bash")
                .arg("-n")
                .arg(&f)
                .output()
            {
                assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            }
            if let Ok(o) = std::process::Command::new("bash")
                .arg("-c")
                .arg(format!("printf '%s' {q}"))
                .output()
            {
                assert_eq!(String::from_utf8_lossy(&o.stdout), folder);
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn the_download_step_works_out_room_and_size_then_asks() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\src"
            } else {
                "/src"
            };
            let r = report_for(os, folder);
            let text = render(&r, &plan(&r), os).unwrap().replace("\r\n", "\n");
            let fork = text
                .find("'fork' 'example/demo' '--clone' '--' '--filter=blob:none' '--progress'")
                .unwrap_or_else(|| panic!("{os:?}"));
            let size = text
                .find("gh api 'repos/example/demo' --jq .size")
                .unwrap_or_else(|| panic!("{os:?}"));
            let ask = text
                .find("code now? Type yes and press Enter to download it, or just press Enter to stop here")
                .unwrap();
            assert!(size < ask && ask < fork, "{os:?}");
            assert!(text.contains(
                "could not be found out from GitHub, so the size of the download is not known."
            ));
            assert!(text.contains("needs a good deal more room than the code itself: the app file says to allow about 10 GB in all."));
            if os == OsKind::Windows {
                assert!(text.contains("Write-Host ('The download is up to about ' + $sizeText + ': that is the size of Demo'"));
                assert!(text.contains("$needB = [double]10000000000\n"));
                assert!(text.contains("if ($download -notmatch '^(y|yes)$') { Stop-Here }"));
                assert!(text.contains("  exit 4\n"));
            } else {
                assert!(text.contains("then say 'The download is up to about '\"$size_text\"': that is the size of Demo'\\''s code on GitHub."));
                assert!(text.contains("need_b=10000000000\n"));
                assert!(
                    text.contains("case \"$download\" in yes|y|YES|Yes) ;; *) stop_here ;; esac")
                );
                assert!(text.contains("  exit 4\n}"));
                // The fixed figure-to-GB helper, run alone (not the script).
                let helper = text.lines().find(|l| l.starts_with("gb_text() ")).unwrap();
                if let Ok(o) = std::process::Command::new("bash")
                    .arg("-c")
                    .arg(format!("{helper}\ngb_text 1500000000; echo; gb_text 410000000000; echo; gb_text 400000000"))
                    .output()
                {
                    assert_eq!(String::from_utf8_lossy(&o.stdout), "1.5 GB\n410 GB\n0.4 GB");
                }
            }
        }
    }

    #[test]
    fn the_script_checks_room_at_its_start_and_after_a_failed_step() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\src"
            } else {
                "/src"
            };
            let r = report_for(os, folder);
            let text = render(&r, &plan(&r), os).unwrap().replace("\r\n", "\n");
            // At the start, only when started by double-click: inside the guard,
            // before the start question.
            let (guard, check, start) = if os == OsKind::Windows {
                (
                    text.find("if ($env:SETUPCHECK_STARTED_BY_CHECKER -ne '1') {")
                        .unwrap(),
                    text.find("Get-Room\nif ($script:level -eq 2) {").unwrap(),
                    text.find("Read-Host 'Press Enter to start").unwrap(),
                )
            } else {
                (
                    text.find("if [ \"${SETUPCHECK_STARTED_BY_CHECKER:-}\" != 1 ]; then")
                        .unwrap(),
                    text.find("room_figures\nif [ \"$level\" = 2 ]; then")
                        .unwrap(),
                    text.find("read -r -p 'Press Enter to start").unwrap(),
                )
            };
            assert!(guard < check && check < start, "{os:?}");
            assert!(text
                .contains("setupcheck will not start the steps: there is not enough disk space ("));
            assert!(text.contains("Then start this script again."));
            assert!(text.contains("Warning: there may not be enough disk space: "));
            // After a failed step: the log's last part and the free space now.
            assert!(text.contains(
                "This computer has run out of disk space: that is why this step failed."
            ));
            assert!(text.contains("Free disk space now: "));
            if os == OsKind::Windows {
                assert!(text.contains("$tail -match '(?i)(No space left on device|Disk quota exceeded|There is not enough space on the disk|not enough space)'"));
                assert!(text.contains("  exit 5\n"));
            } else {
                assert!(text.contains("tail -c 20000 \"$LOG\" 2>/dev/null | grep -qiE 'No space left on device|Disk quota exceeded|There is not enough space on the disk|not enough space'"));
                // SAMPLE asks for 10 GB on the drive of the code; 10 and 3 GB for home.
                assert!(text.contains("level=$(room_level \"$1\" 10000000000 10000000000)"));
                assert!(text.contains("l=$(room_level \"$1\" 10000000000 3000000000)"));
                // The finding comes after "kept" and before "start setupcheck again".
                let kept = text
                    .find("  say 'Everything before it is done and kept.'")
                    .unwrap();
                let finding = text.find("  room_figures\n  if [ \"$full\" = 1 ]").unwrap();
                let again = text
                    .find("  say 'Start setupcheck again at any time")
                    .unwrap();
                assert!(kept < finding && finding < again);
            }
        }
    }

    #[test]
    fn the_script_ends_every_way_with_the_closing_block() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\src"
            } else {
                "/src"
            };
            let r = report_for(os, folder);
            let text = render(&r, &plan(&r), os).unwrap().replace("\r\n", "\n");
            let first = |e| crate::closing::first_line(e, "Demo");
            for e in [
                crate::closing::Ending::BuiltNow,
                crate::closing::Ending::Ready,
                crate::closing::Ending::ThingsToDo,
                crate::closing::Ending::NoDownload,
                crate::closing::Ending::StepFailed,
                crate::closing::Ending::DiskTooLow,
            ] {
                let q = if os == OsKind::Windows {
                    ps_quote(&first(e)).unwrap()
                } else {
                    bash_quote(&first(e)).unwrap()
                };
                assert!(text.contains(&q), "{os:?} {e:?}");
            }
            if os == OsKind::Windows {
                assert!(text.contains("  Show-ClosingStepFailed\n  Stop-Transcript | Out-Null\n  Close-Window\n  exit 3"));
                assert!(text.contains("  Show-ClosingNoDownload\n  Stop-Transcript"));
                assert!(text.contains("  Show-ClosingDiskTooLow\n  Stop-Transcript"));
                assert!(text.contains("if ($result -eq 0 -and $built) { Show-ClosingBuiltNow } elseif ($result -eq 0) { Show-ClosingReady } else { Show-ClosingThingsToDo }\nStop-Transcript | Out-Null\nClose-Window\nif ($built) { exit ($result + 20) }"));
                assert!(text.contains("function Show-ClosingReady {\n  if ($env:SETUPCHECK_STARTED_BY_CHECKER -eq '1') { return }"));
                assert!(text.contains("$env:SETUPCHECK_FROM_SCRIPT = '1'"));
            } else {
                assert!(text.contains("  closing_failed\n  close_window\n  exit 3"));
                assert!(text.contains("  closing_nodownload\n  close_window\n  exit 4"));
                assert!(text.contains("  closing_disk_too_low\n  close_window\n  exit 5"));
                assert!(text.contains("then closing_built_now; elif [ \"$result\" = 0 ]; then closing_ready; else closing_things_to_do; fi\nclose_window\n"));
                assert!(text.contains("closing_ready() {\n  [ \"${SETUPCHECK_STARTED_BY_CHECKER:-}\" = 1 ] && return 0\n"));
                assert!(text.contains("  SETUPCHECK_FROM_SCRIPT=1 '/opt/setup check/setupcheck'"));
                // Lines known only at the end are looked at then.
                assert!(text.contains("{ [ \"$built\" = 1 ] || [ -e '/src/demo/target/debug/demo' ]; } && say '  The built app: /src/demo/target/debug/demo'"), "{text}");
                assert!(text.contains("  say '  The record of this run: '\"$LOG\"''"));
            }
        }
    }

    #[test]
    fn started_by_the_checker_the_start_question_is_skipped_and_double_click_still_asks() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\src"
            } else {
                "/src"
            };
            let r = report_for(os, folder);
            let text = render(&r, &plan(&r), os).unwrap().replace("\r\n", "\n");
            let (open_guard, start, close_guard) = if os == OsKind::Windows {
                (
                    "if ($env:SETUPCHECK_STARTED_BY_CHECKER -ne '1') {\n",
                    "Read-Host 'Press Enter to start, or close this window to cancel' | Out-Null\n}\n",
                    "  if ($env:SETUPCHECK_STARTED_BY_CHECKER -eq '1') { return }\n",
                )
            } else {
                (
                    "if [ \"${SETUPCHECK_STARTED_BY_CHECKER:-}\" != 1 ]; then\n",
                    "read -r -p 'Press Enter to start, or close this window to cancel. ' _ < /dev/tty\nfi\n",
                    "  [ \"${SETUPCHECK_STARTED_BY_CHECKER:-}\" = 1 ] && return 0\n",
                )
            };
            // The list and the one start question are inside the guard: asked on a
            // double-click (no setting), skipped when the checker started the script.
            let g = text.find(open_guard).unwrap_or_else(|| panic!("{os:?}"));
            let st = text.find(start).unwrap_or_else(|| panic!("{os:?}"));
            assert!(g < st);
            assert!(text[g..st].contains("It will do these"));
            assert_eq!(text.matches("Press Enter to start").count(), 1);
            // Closing the window: only when not started by the checker.
            assert!(text.contains(close_guard), "{os:?}");
            // A failed step ends with 3; the last check writes into the script's own
            // folder and opens its page (setupcheck passes --no-open on through a
            // setting, never by changing the script).
            assert!(!text.contains("--no-open"));
            if os == OsKind::Windows {
                assert!(text.contains("  exit 3\n"));
                assert!(text.contains("'--out' (Split-Path -Parent $env:SETUPCHECK_SCRIPT)\n  $code = $LASTEXITCODE\n"));
                assert!(text.contains("\nLast-Check\n$result = $LASTEXITCODE\n"));
                assert!(text.contains("exit $result\n"));
                assert!(CMD_LAUNCHER.contains("& exit /b\r\n#>"));
            } else {
                assert!(text.contains("  exit 3\n}"));
                assert!(text.contains("'--out' \"$HERE\"\n}\n"));
                assert!(text.contains("\nlast_check\nresult=$?\n"));
                assert!(text.ends_with("close_window\nif [ \"$built\" = 1 ]; then exit $((result + 20)); fi\nexit $result\n}\n"));
                assert!(text.contains("\n{\nHERE="));
            }
        }
    }

    #[test]
    fn how_the_checker_starts_each_script() {
        assert_eq!(
            checker_start(OsKind::Windows, "C:\\r\\Get ready for Demo.cmd"),
            (
                "cmd",
                vec![
                    "/D".to_string(),
                    "/C".into(),
                    "call".into(),
                    "C:\\r\\Get ready for Demo.cmd".into()
                ]
            )
        );
        assert_eq!(
            checker_start(OsKind::Macos, "/r/Get ready for Demo.command"),
            ("bash", vec!["/r/Get ready for Demo.command".to_string()])
        );
        assert_eq!(
            checker_start(OsKind::Linux, "/r/Get ready for Demo.sh"),
            ("bash", vec!["/r/Get ready for Demo.sh".to_string()])
        );
    }

    #[test]
    fn a_value_that_cannot_be_made_safe_is_refused() {
        let r = report_for(OsKind::Windows, "C:\\bad\u{7}folder");
        let p = plan(&r);
        assert!(render(&r, &p, OsKind::Windows).is_err());
        let r = report_for(OsKind::Linux, "/bad\u{1b}folder");
        assert!(render(&r, &plan(&r), OsKind::Linux).is_err());
    }

    #[test]
    fn file_names_per_system() {
        assert_eq!(
            file_name("VectorCraft", OsKind::Macos),
            "Get ready for VectorCraft.command"
        );
        assert_eq!(
            file_name("VectorCraft", OsKind::Windows),
            "Get ready for VectorCraft.cmd"
        );
        assert_eq!(
            file_name("Vector/Craft", OsKind::Linux),
            "Get ready for Vector-Craft.sh"
        );
    }

    #[test]
    fn the_person_is_asked_only_for_what_they_must_give() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\src"
            } else {
                "/src"
            };
            let r = report_for(os, folder);
            let text = render(&r, &plan(&r), os).unwrap();
            // One permission question at the start.
            assert_eq!(
                text.matches("Press Enter to start, or close this window to cancel")
                    .count(),
                1,
                "{os:?}"
            );
            // Typed by the person: name and email.
            assert!(text.contains("Type your name"), "{os:?}");
            assert!(text.contains("Type your email address"), "{os:?}");
            // The sign-in is started and checked afterwards.
            assert!(
                text.contains("gh auth login --web --git-protocol https"),
                "{os:?}"
            );
            assert!(text.contains("gh auth status"), "{os:?}");
            // The build is not asked about: it is an ordinary last step, with
            // plain words before it and its rough time in the list of steps.
            assert!(
                !text.contains(&format!("Build {} now?", r.app.name)),
                "{os:?}"
            );
            assert!(!text.contains("leave it for later"), "{os:?}");
            let t = text.replace("\r\n", "\n");
            let list = t
                .find("Building Demo (the longest step: from about 5 minutes to more than an hour)")
                .unwrap_or_else(|| panic!("{os:?}"));
            let words = t
                .find("This is the longest step. It can take from about 5 minutes to more than an hour, depending on the app and the computer.")
                .unwrap();
            let nothing = t
                .find("There is nothing to do but leave this window open until it finishes.")
                .unwrap();
            let build = t
                .find("'build' '-p' 'demo'")
                .unwrap_or_else(|| panic!("{os:?}"));
            assert!(list < words && words < nothing && nothing < build, "{os:?}");
            // Tools installed in this run are made usable straight away.
            let refresh = if os == OsKind::Windows {
                "Update-SearchPath"
            } else {
                "refresh_path"
            };
            assert!(
                text.matches(refresh).count() >= plan(&r).steps.len(),
                "{os:?}"
            );
            // It ends by checking again.
            assert!(text.contains("--check-only"), "{os:?}");
        }
    }

    #[test]
    fn macos_waits_for_apples_installer() {
        let mut s = FakeSystem::new(OsKind::Macos);
        s.cmd("brew --version", crate::fake::ok("Homebrew 4.4.0\n"));
        let r = run_checks(
            &s,
            &parse(SAMPLE).unwrap(),
            &Options {
                source_folder: Some("/src".into()),
                ..Options::default()
            },
        );
        let text = render(&r, &plan(&r), OsKind::Macos).unwrap();
        assert!(text.contains("'xcode-select' '--install' || true"));
        assert!(text.contains("until xcode-select -p"));
        assert!(text.contains("brew shellenv"));
    }

    #[test]
    fn the_trust_warning_comes_before_the_list() {
        let mut r = report_for(OsKind::Linux, "/src");
        r.app_file.warning =
            Some("This app file does not come from Demo's own project on GitHub.".into());
        let text = render(&r, &plan(&r), OsKind::Linux).unwrap();
        let warn = text.find("Warning: This app file").unwrap();
        let list = text.find("It will do these").unwrap();
        assert!(warn < list);
        assert!(text.contains("if you trust where this app file came from"));
    }

    #[test]
    fn a_failed_step_stops_the_script_and_says_so() {
        let r = report_for(OsKind::Linux, "/src");
        let text = render(&r, &plan(&r), OsKind::Linux).unwrap();
        // In order: which step, that what came before is kept, that setupcheck
        // carries on, and the log's full path for an AI assistant or the Issues page.
        let at = |t: &str| text.find(t).unwrap_or_else(|| panic!("{t}"));
        let a = at("say \"Step $1 did not work: $2.\"");
        let b = at("say 'Everything before it is done and kept.'");
        let c = at("say 'Start setupcheck again at any time: it checks this computer and carries on from what is still missing.'");
        let d = at("say 'For help, show this file to an AI assistant, or attach it to a report on Demo'\\''s Issues page (https://github.com/");
        let e = at("say \"$LOG\"\n  closing_failed\n  close_window\n  exit 3");
        assert!(a < b && b < c && c < d && d < e);
        assert!(!text.contains("lines above"));
        assert!(text.contains("|| fail 1 "));
        let w = render(
            &report_for(OsKind::Windows, "C:\\src"),
            &plan(&report_for(OsKind::Windows, "C:\\src")),
            OsKind::Windows,
        )
        .unwrap();
        assert!(w.contains("Stop-Failed 1 "));
        assert!(w.contains("Write-Host 'Everything before it is done and kept.'"));
        assert!(w.contains("  Write-Host $Log\r\n"));
        assert!(!w.contains("lines above"));
        assert!(w.contains("Start-Transcript"));
    }
}
