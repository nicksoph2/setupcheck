//! The "get ready" script: one file that does, in order, every step the fix flow
//! could do for the items that are not ready.
//!
//! It is drawn from the one report model and contains only commands made by the
//! one install-command builder (system installers, Rust's installer, cargo
//! install, the fork-and-download and the app's build as a `RunnableCargo`), plus
//! three things done with the person: starting the GitHub sign-in, typing their
//! Git name and email, and the separate yes/no before the build. Steps that are
//! only shown to a person (starting the app, its tests) are never part of it.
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
    }
}

fn asks(cmd: &InstallCommand) -> String {
    if cmd.asks_for_password {
        return "Your computer's own password (nothing shows on the screen while you type it; that is normal), and \"Do you want to continue?\": type Y and press Enter.".into();
    }
    match cmd.installer {
        Installer::Winget => "Windows may ask \"Do you want to allow this app to make changes to your device?\": click Yes. The first time, winget may ask you to agree to its terms: type Y and press Enter.".into(),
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
                            "Whether to build now: yes or no. Building can take a long time."
                                .into(),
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
        } else if (item.id == "rustc" || item.id == "cargo")
            && p.steps.iter().any(|s| s.info.item_id == "rustup")
        {
            // Rust's installer comes earlier in this script; then Rust itself is installed.
            if let Ok(cmd) =
                crate::install::build(&crate::install::Need::DefaultStableRust, os, family)
            {
                if !seen.contains(&cmd.text) {
                    seen.push(cmd.text.clone());
                    p.steps.push(PlannedStep {
                        info: base(
                            "installing Rust (its compiler and build tool)".into(),
                            cmd.text.clone(),
                            how_long(cmd.installer),
                            asks(&cmd),
                        ),
                        action: Action::Run(cmd),
                    });
                }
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
                    asks: "Whether to build now: yes or no. Building can take a long time.".into(),
                    command: shown,
                },
                action: Action::Build(cmd.clone()),
            });
        }
    }
    if let Some(b) = build {
        p.steps.push(b);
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
    s.push_str("close_window() { echo; read -r -p 'Press Enter to close this window.' _ < /dev/tty || true; }\n");
    s.push_str("fail() {\n  say ''\n  say \"Step $1 did not work: $2.\"\n  say 'Nothing after it was done.'\n  say 'What to do: read the lines above to see what went wrong. Then start setupcheck again to see what is still missing.'\n  say \"You can also show this to an AI assistant: the whole record is in the file $LOG\"\n  close_window\n  exit 1\n}\n");
    s.push_str("refresh_path() {\n  # Make tools installed just now usable in this same run.\n  [ -f \"$HOME/.cargo/env\" ] && . \"$HOME/.cargo/env\"\n  for d in \"$HOME/.cargo/bin\" /opt/homebrew/bin /usr/local/bin; do\n    case \":$PATH:\" in *\":$d:\"*) ;; *) [ -d \"$d\" ] && PATH=\"$d:$PATH\" ;; esac\n  done\n  if command -v brew > /dev/null 2>&1; then\n    eval \"$(brew shellenv)\"\n    r=\"$(brew --prefix rustup 2>/dev/null)/bin\"\n    [ -d \"$r\" ] && PATH=\"$r:$PATH\"\n  fi\n  export PATH\n  hash -r\n}\n\n");
    s.push_str("refresh_path\n");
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
    say(
        &mut s,
        &format!("It will do these {total} steps, in this order:"),
    )?;
    for st in &plan.steps {
        say(
            &mut s,
            &format!("  {}. {}", st.info.number, capital(&st.info.title)),
        )?;
    }
    if !plan.not_done.is_empty() {
        say(
            &mut s,
            "It cannot do these; do them by hand (the results page explains how):",
        )?;
        for n in &plan.not_done {
            say(&mut s, &format!("  - {n}"))?;
        }
    }
    say(&mut s, "Some steps ask for your computer's own password. Nothing shows on the screen while you type it; that is normal. Type it and press Enter.")?;
    say(
        &mut s,
        "Some steps take a long time and print many lines. That is normal.",
    )?;
    s.push_str("echo\nread -r -p 'Press Enter to start, or close this window to cancel. ' _ < /dev/tty\n\n");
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
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str(&format!(
                    "mkdir -p {folder} && ( cd {folder} && {} ) || fail {n} {title}\n",
                    bash_command_bare(cmd)?
                ));
            }
            Action::Build(cmd) => {
                say(&mut s, &format!("What is normal: {}", cmd.what_happens))?;
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str(&format!(
                    "read -r -p {} build < /dev/tty\n",
                    q(&format!("Build {app} now? It can take from about 5 minutes to more than an hour. Type yes and press Enter to build, or just press Enter to leave it for later: "))?
                ));
                s.push_str("case \"$build\" in\n  yes|y|YES|Yes)\n    start=$SECONDS\n");
                s.push_str(&format!(
                    "    ( cd {folder} && {} ) || fail {n} {title}\n",
                    bash_command_bare(cmd)?
                ));
                s.push_str("    mins=$(( (SECONDS - start) / 60 ))\n");
                s.push_str(&format!("    say \"The build worked. It took about $mins minutes.\"\n    ;;\n  *) say {} ;;\nesac\n", q("The build was left for later.")?));
            }
        }
        s.push_str("refresh_path\n\n");
    }
    say(&mut s, "")?;
    say(&mut s, "All steps are done. setupcheck now checks this computer again, so you can see the new result.")?;
    let words: Result<Vec<String>, String> = rerun_words(report).iter().map(|w| q(w)).collect();
    s.push_str(&format!("{}\n", words?.join(" ")));
    s.push_str("close_window\n");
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
pub const CMD_LAUNCHER: &str = "<# :\r\n@echo off\r\nsetlocal\r\nset \"SETUPCHECK_SCRIPT=%~f0\"\r\npowershell -NoProfile -ExecutionPolicy Bypass -Command \"Invoke-Expression ([System.IO.File]::ReadAllText($env:SETUPCHECK_SCRIPT))\"\r\nexit /b %errorlevel%\r\n#>\r\n";

fn ps_command(cmd: &InstallCommand) -> Result<String, String> {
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
    s.push_str("function Close-Window { Write-Host ''; Read-Host 'Press Enter to close this window' | Out-Null }\n");
    s.push_str("function Stop-Failed($n, $title) {\n  Write-Host ''\n  Write-Host \"Step $n did not work: $title.\"\n  Write-Host 'Nothing after it was done.'\n  Write-Host 'What to do: read the lines above to see what went wrong. Then start setupcheck again to see what is still missing.'\n  Write-Host \"You can also show this to an AI assistant: the whole record is in the file $Log\"\n  Stop-Transcript | Out-Null\n  Close-Window\n  exit 1\n}\n");
    s.push_str("function Update-SearchPath {\n  # Make programs installed just now usable in this same window.\n  $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')\n  $cargoBin = Join-Path $env:USERPROFILE '.cargo\\bin'\n  if (Test-Path $cargoBin) { $env:Path = $cargoBin + ';' + $env:Path }\n}\n\n");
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
    say(
        &mut s,
        &format!("It will do these {total} steps, in this order:"),
    )?;
    for st in &plan.steps {
        say(
            &mut s,
            &format!("  {}. {}", st.info.number, capital(&st.info.title)),
        )?;
    }
    if !plan.not_done.is_empty() {
        say(
            &mut s,
            "It cannot do these; do them by hand (the results page explains how):",
        )?;
        for n in &plan.not_done {
            say(&mut s, &format!("  - {n}"))?;
        }
    }
    say(&mut s, "Some steps make Windows ask \"Do you want to allow this app to make changes to your device?\": click Yes.")?;
    say(
        &mut s,
        "Some steps take a long time and print many lines. That is normal.",
    )?;
    s.push_str("Read-Host 'Press Enter to start, or close this window to cancel' | Out-Null\n\n");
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
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str(&format!("New-Item -ItemType Directory -Force -Path {folder} | Out-Null\nPush-Location -LiteralPath {folder}\n{}\n$code = $LASTEXITCODE\nPop-Location\nif ($code -ne 0) {{ Stop-Failed {n} {title} }}\n", ps_command(cmd)?));
            }
            Action::Build(cmd) => {
                say(&mut s, &format!("What is normal: {}", cmd.what_happens))?;
                let folder = q(cmd.run_in.as_deref().unwrap_or("."))?;
                s.push_str(&format!(
                    "$build = Read-Host {}\n",
                    q(&format!("Build {app} now? It can take from about 5 minutes to more than an hour. Type yes and press Enter to build, or just press Enter to leave it for later"))?
                ));
                s.push_str("if ($build -match '^(y|yes)$') {\n  $started = Get-Date\n");
                for (k, v) in &cmd.env {
                    s.push_str(&format!("  $env:{k} = {}\n", q(v)?));
                }
                s.push_str(&format!("  Push-Location -LiteralPath {folder}\n  {}\n  $code = $LASTEXITCODE\n  Pop-Location\n", ps_command(cmd)?));
                for (k, _) in &cmd.env {
                    s.push_str(&format!("  Remove-Item Env:{k}\n"));
                }
                s.push_str(&format!(
                    "  if ($code -ne 0) {{ Stop-Failed {n} {title} }}\n  $mins = [int]((Get-Date) - $started).TotalMinutes\n  Write-Host \"The build worked. It took about $mins minutes.\"\n}} else {{ Write-Host {} }}\n",
                    q("The build was left for later.")?
                ));
            }
        }
        s.push_str("Update-SearchPath\n\n");
    }
    say(&mut s, "")?;
    say(&mut s, "All steps are done. setupcheck now checks this computer again, so you can see the new result.")?;
    let words = rerun_words(report);
    let mut line = vec!["&".to_string()];
    for w in &words {
        line.push(q(w)?);
    }
    s.push_str(&format!("{}\n", line.join(" ")));
    s.push_str("Stop-Transcript | Out-Null\nClose-Window\n");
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

    #[test]
    fn shown_only_steps_never_reach_the_script() {
        let text = format!(
            "{SAMPLE}\n[build]\n[[build.start]]\ncargo = [\"xtask\", \"models\"]\n[[build.start]]\ncargo = [\"run\", \"-p\", \"demo\"]\napp_words = [\"--sample\"]\n[[build.test]]\ncargo = [\"test\", \"-p\", \"demo\"]\n"
        );
        let app = parse(&text).unwrap();
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let s = FakeSystem::new(os);
            let r = run_checks(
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
            );
            let p = plan(&r);
            let script = render(&r, &p, os).unwrap();
            for bad in [
                "xtask",
                "'run'",
                "'test'",
                "--sample",
                "cargo run",
                "cargo test",
            ] {
                assert!(!script.contains(bad), "{os:?}: script contains {bad}");
            }
        }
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
            // The build is asked about separately, at the end.
            let build_q = text.find(&format!("Build {} now?", r.app.name)).unwrap();
            let last_step = text.rfind("Step ").unwrap();
            assert!(build_q > last_step, "{os:?}");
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
        let s = FakeSystem::new(OsKind::Macos);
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
        assert!(text.contains("Nothing after it was done."));
        assert!(text.contains("|| fail 1 "));
        let w = render(
            &report_for(OsKind::Windows, "C:\\src"),
            &plan(&report_for(OsKind::Windows, "C:\\src")),
            OsKind::Windows,
        )
        .unwrap();
        assert!(w.contains("Stop-Failed 1 "));
        assert!(w.contains("Start-Transcript"));
    }
}
