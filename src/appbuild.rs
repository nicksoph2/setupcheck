//! The app's own commands: checking, building, starting and testing it.
//!
//! There are two kinds, kept apart by their types:
//! - `RunnableCargo`: a `cargo check` or `cargo build` the checker itself may run,
//!   built only from allowlisted pieces and allowlisted settings.
//! - `Shown`: a step only shown to the person (running the app's tests, or a
//!   start step that cannot be started). It has no way to become something the
//!   checker runs: the install-command builder accepts only `RunnableCargo`.
//! - `StartStep`: one of the app file's start steps for this system. Only
//!   `app_commands` makes these, and only from start steps. `start_commands` turns
//!   a whole list of them into `StartCommand`s, the one way a command that starts
//!   the app is made; test steps are `Shown` and cannot be passed to it.

use crate::appfile::{AppFile, StepSpec};
use crate::platform;
use crate::system::OsKind;
use crate::validate::is_crate_name;
use std::collections::BTreeMap;

/// Flags with no value that a command the checker runs may carry.
pub const FLAGS: [&str; 5] = [
    "--release",
    "--locked",
    "--workspace",
    "--all-features",
    "--no-default-features",
];

/// The settings (environment variables) an app file may give, each with the
/// values it may have. A setting whose value would be a path is never allowed.
pub const SETTINGS: [(&str, &str); 2] = [
    ("SQLX_OFFLINE", "true or false"),
    ("CARGO_BUILD_JOBS", "a whole number from 1 to 256"),
];

fn setting_value_ok(name: &str, value: &str) -> bool {
    match name {
        "SQLX_OFFLINE" => value == "true" || value == "false",
        "CARGO_BUILD_JOBS" => {
            value.parse::<u32>().is_ok_and(|n| (1..=256).contains(&n)) && !value.starts_with('0')
        }
        _ => false,
    }
}

/// Check settings against the built-in list of names and values.
pub fn validate_settings(env: &BTreeMap<String, String>) -> Result<(), String> {
    for (name, value) in env {
        match SETTINGS.iter().find(|(n, _)| n == name) {
            None => {
                return Err(format!(
                    "the setting \"{}\" is not one setupcheck allows; allowed: {}",
                    name.escape_debug(),
                    SETTINGS
                        .iter()
                        .map(|(n, _)| *n)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }
            Some((_, allowed)) if !setting_value_ok(name, value) => {
                return Err(format!(
                    "{name} must be {allowed}, not \"{}\"",
                    value.escape_debug()
                ))
            }
            _ => {}
        }
    }
    Ok(())
}

fn is_profile_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn is_feature_list(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.split(',').all(|f| {
            !f.is_empty()
                && !f.starts_with('-')
                && f.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/'))
        })
}

/// Check the words of a command the checker may run: the first must be one of
/// `subcommands`; after it only `-p <name>` (any number of times), `--bin <name>`,
/// `--profile <name>`, `--features <names>` and the flags in `FLAGS`.
pub fn validate_cargo_args(args: &[String], subcommands: &[&str]) -> Result<(), String> {
    let Some(first) = args.first() else {
        return Err(format!(
            "it is empty; it must start with {}",
            subcommands.join(" or ")
        ));
    };
    if !subcommands.contains(&first.as_str()) {
        return Err(format!(
            "it must start with {}, not \"{}\"",
            subcommands.join(" or "),
            first.escape_debug()
        ));
    }
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        let value = args.get(i + 1);
        let ok_value = |check: fn(&str) -> bool, what: &str| -> Result<(), String> {
            match value {
                Some(v) if check(v) => Ok(()),
                Some(v) => Err(format!("\"{}\" after {a} is not {what}", v.escape_debug())),
                None => Err(format!("{a} must be followed by {what}")),
            }
        };
        match a {
            _ if FLAGS.contains(&a) => i += 1,
            "-p" | "--bin" => {
                ok_value(is_crate_name, "a package name")?;
                i += 2;
            }
            "--profile" => {
                ok_value(is_profile_name, "a profile name (lower-case letters, digits, - and _)")?;
                i += 2;
            }
            "--features" => {
                ok_value(is_feature_list, "a list of feature names separated by commas")?;
                i += 2;
            }
            _ => {
                return Err(format!(
                    "\"{}\" is not allowed; only -p <name>, --bin <name>, --profile <name>, --features <names>, {} are",
                    a.escape_debug(),
                    FLAGS.join(", ")
                ))
            }
        }
    }
    Ok(())
}

/// A plain flag such as `--sample` or `-p`.
fn is_plain_flag(s: &str) -> bool {
    let rest = s
        .strip_prefix("--")
        .or_else(|| s.strip_prefix('-'))
        .unwrap_or("");
    !rest.is_empty()
        && s.len() <= 60
        && rest
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A plain word or number such as `models`, `ci` or `7990`.
fn is_plain_word(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 60
        && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ','))
        && !s.contains("..")
}

/// Cargo subcommands that may be SHOWN to a person (never run by the checker).
pub const SHOWN_SUBCOMMANDS: [&str; 5] = ["run", "test", "xtask", "nextest", "tauri"];

/// Check the words of a shown cargo step: a subcommand from `SHOWN_SUBCOMMANDS`,
/// then plain flags and plain words only. Words for the app go in `app_words`.
pub fn validate_shown_cargo(args: &[String]) -> Result<(), String> {
    let Some(first) = args.first() else {
        return Err("it is empty".into());
    };
    if !SHOWN_SUBCOMMANDS.contains(&first.as_str()) {
        return Err(format!(
            "it must start with one of {}, not \"{}\"",
            SHOWN_SUBCOMMANDS.join(", "),
            first.escape_debug()
        ));
    }
    for a in &args[1..] {
        if !(is_plain_flag(a) || is_plain_word(a)) {
            return Err(format!(
                "\"{}\" is not a plain flag or word (put words for the app itself in app_words)",
                a.escape_debug()
            ));
        }
    }
    Ok(())
}

/// Check the words given to the app itself (after `--`).
pub fn validate_app_words(words: &[String]) -> Result<(), String> {
    for w in words {
        if !(is_plain_flag(w) || is_plain_word(w)) {
            return Err(format!(
                "\"{}\" is not a plain flag, word or number",
                w.escape_debug()
            ));
        }
    }
    Ok(())
}

/// Check a script path: relative to the app's own folder, plain characters, no `..`.
pub fn validate_script(path: &str) -> Result<(), String> {
    let ok = !path.is_empty()
        && path.len() <= 200
        && !path.starts_with('/')
        && !path.starts_with('.')
        && path
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'));
    if ok {
        Ok(())
    } else {
        Err(format!(
            "\"{}\" must be a path inside the app's own folder, such as script/app/start.sh (letters, digits, / _ - . only; no .. and no leading / or ./)",
            path.escape_debug()
        ))
    }
}

/// Check a list of shown steps from an app file.
pub fn validate_steps(steps: &[StepSpec]) -> Result<(), String> {
    for (i, s) in steps.iter().enumerate() {
        let at = |e: String| format!("step {}: {e}", i + 1);
        match (&s.cargo, &s.script) {
            (Some(c), None) => validate_shown_cargo(c).map_err(at)?,
            (None, Some(p)) => {
                validate_script(p).map_err(at)?;
                if s.app_words.is_some() || s.env.is_some() {
                    return Err(at("app_words and env go only with a cargo step".into()));
                }
            }
            _ => return Err(at("give exactly one of cargo or script".into())),
        }
        if let Some(w) = &s.app_words {
            validate_app_words(w).map_err(at)?;
        }
        if let Some(e) = &s.env {
            validate_settings(e).map_err(at)?;
        }
        if let Some(n) = &s.note {
            if !crate::validate::is_display_text(n, 300) {
                return Err(at(
                    "the note must be plain text of up to 300 characters".into()
                ));
            }
        }
        for sys in s.systems.iter().flatten() {
            if !matches!(sys.as_str(), "windows" | "macos" | "linux") {
                return Err(at(format!(
                    "\"{}\" is not a system; use windows, macos or linux",
                    sys.escape_debug()
                )));
            }
        }
    }
    Ok(())
}

/// Settings written the way this system's terminal expects, in front of a command.
fn with_settings(os: OsKind, env: &[(String, String)], command: &str) -> String {
    if env.is_empty() {
        return command.to_string();
    }
    if os == OsKind::Windows {
        let set: Vec<String> = env
            .iter()
            .map(|(n, v)| format!("$env:{n}=\"{v}\""))
            .collect();
        format!("{}; {command}", set.join("; "))
    } else {
        let set: Vec<String> = env.iter().map(|(n, v)| format!("{n}={v}")).collect();
        format!("{} {command}", set.join(" "))
    }
}

/// A `cargo check` or `cargo build` the checker itself may run. Its fields are
/// private: it can only be made by `RunnableCargo::new`, which checks everything.
#[derive(Debug, Clone, PartialEq)]
pub struct RunnableCargo {
    args: Vec<String>,
    env: Vec<(String, String)>,
}

impl RunnableCargo {
    pub fn new(args: Vec<String>, env: &BTreeMap<String, String>) -> Result<RunnableCargo, String> {
        validate_cargo_args(&args, &["check", "build"])?;
        validate_settings(env)?;
        Ok(RunnableCargo {
            args,
            env: env.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        })
    }
    pub fn args(&self) -> &[String] {
        &self.args
    }
    pub fn env(&self) -> &[(String, String)] {
        &self.env
    }
    pub fn is_build(&self) -> bool {
        self.args.first().map(String::as_str) == Some("build")
    }
    /// The command as a person types it on this system (settings included).
    pub fn text(&self, os: OsKind) -> String {
        with_settings(
            os,
            &self.env,
            &platform::command_line(OsKind::Linux, "cargo", &self.args),
        )
    }
}

/// One step only SHOWN to the person. There is deliberately no way to turn it
/// into a command the checker runs.
#[derive(Debug, Clone, PartialEq)]
pub enum ShownStep {
    Cargo {
        args: Vec<String>,
        env: Vec<(String, String)>,
        app_words: Vec<String>,
    },
    Script {
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub step: ShownStep,
    pub note: Option<String>,
    /// True when the step keeps running (for example a server the next step needs).
    pub keeps_running: bool,
}

impl Shown {
    /// The line a person types for this step, on this system.
    pub fn line(&self, os: OsKind) -> String {
        match &self.step {
            ShownStep::Cargo {
                args,
                env,
                app_words,
            } => {
                let mut words = args.clone();
                if !app_words.is_empty() {
                    words.push("--".into());
                    words.extend(app_words.iter().cloned());
                }
                with_settings(
                    os,
                    env,
                    &platform::command_line(OsKind::Linux, "cargo", &words),
                )
            }
            ShownStep::Script { path } => {
                if os == OsKind::Windows {
                    format!(".\\{}", path.replace('/', "\\"))
                } else {
                    format!("./{path}")
                }
            }
        }
    }
}

/// One of the app file's start steps for this system. Its field is private: only
/// `app_commands` makes one, from a start step (never from a test step).
#[derive(Debug, Clone, PartialEq)]
pub struct StartStep(Shown);

impl std::ops::Deref for StartStep {
    type Target = Shown;
    fn deref(&self) -> &Shown {
        &self.0
    }
}

/// A command that starts the app, in the app's own folder. Its fields are private:
/// it is made only by `start_commands`, from start steps.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StartCommand {
    program: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
    /// The command as a person would type it.
    text: String,
}

impl StartCommand {
    pub fn program(&self) -> &str {
        &self.program
    }
    pub fn args(&self) -> &[String] {
        &self.args
    }
    pub fn env(&self) -> &[(String, String)] {
        &self.env
    }
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Cargo subcommands a start step may run. A start step with any other (for
/// example `test`) is only shown.
pub const START_SUBCOMMANDS: [&str; 3] = ["run", "xtask", "tauri"];

/// The commands that start the app, in order: all of this system's start steps,
/// or `None` when there are none, when any of them keeps running (then they need
/// windows of their own and are only shown), or when one cannot be started here.
pub fn start_commands(steps: &[StartStep], os: OsKind) -> Option<Vec<StartCommand>> {
    if steps.is_empty() || steps.iter().any(|s| s.keeps_running) {
        return None;
    }
    steps.iter().map(|s| startable(&s.0, os)).collect()
}

fn startable(step: &Shown, os: OsKind) -> Option<StartCommand> {
    let text = step.line(os);
    match &step.step {
        ShownStep::Cargo {
            args,
            env,
            app_words,
        } => {
            // Checked again here, as when the app file was read.
            validate_shown_cargo(args).ok()?;
            validate_app_words(app_words).ok()?;
            let env_map: BTreeMap<String, String> = env.iter().cloned().collect();
            validate_settings(&env_map).ok()?;
            if !START_SUBCOMMANDS.contains(&args.first()?.as_str()) {
                return None;
            }
            let mut words = args.clone();
            if !app_words.is_empty() {
                words.push("--".into());
                words.extend(app_words.iter().cloned());
            }
            Some(StartCommand {
                program: "cargo".into(),
                args: words,
                env: env.clone(),
                text,
            })
        }
        ShownStep::Script { path } => {
            validate_script(path).ok()?;
            let (program, args): (&str, Vec<String>) = match os {
                OsKind::Windows => {
                    let p = format!(".\\{}", path.replace('/', "\\"));
                    if path.ends_with(".ps1") {
                        (
                            "powershell",
                            vec![
                                "-NoProfile".into(),
                                "-ExecutionPolicy".into(),
                                "Bypass".into(),
                                "-File".into(),
                                p,
                            ],
                        )
                    } else if path.ends_with(".cmd") || path.ends_with(".bat") {
                        ("cmd", vec!["/D".into(), "/C".into(), "call".into(), p])
                    } else {
                        return None;
                    }
                }
                _ if path.ends_with(".sh") => ("bash", vec![format!("./{path}")]),
                _ => (".", vec![]),
            };
            let (program, args) = if program == "." {
                (format!("./{path}"), Vec::new())
            } else {
                (program.to_string(), args)
            };
            Some(StartCommand {
                program,
                args,
                env: Vec::new(),
                text,
            })
        }
    }
}

/// All of an app's commands, for this system.
#[derive(Debug, Clone, PartialEq)]
pub struct AppCommands {
    pub check: RunnableCargo,
    pub build: RunnableCargo,
    pub start: Vec<StartStep>,
    pub test: Vec<Shown>,
}

impl AppCommands {
    /// The start steps, to be shown.
    pub fn start_shown(&self) -> Vec<Shown> {
        self.start.iter().map(|s| s.0.clone()).collect()
    }
}

fn os_name(os: OsKind) -> &'static str {
    match os {
        OsKind::Windows => "windows",
        OsKind::Macos => "macos",
        _ => "linux",
    }
}

fn shown_from(spec: &StepSpec) -> Shown {
    let step = match (&spec.cargo, &spec.script) {
        (_, Some(p)) => ShownStep::Script { path: p.clone() },
        (c, None) => ShownStep::Cargo {
            args: c.clone().unwrap_or_default(),
            env: spec.env.clone().unwrap_or_default().into_iter().collect(),
            app_words: spec.app_words.clone().unwrap_or_default(),
        },
    };
    Shown {
        step,
        note: spec.note.clone(),
        keeps_running: spec.keeps_running.unwrap_or(false),
    }
}

fn plain_cargo(args: Vec<String>) -> Shown {
    Shown {
        step: ShownStep::Cargo {
            args,
            env: Vec::new(),
            app_words: Vec::new(),
        },
        note: None,
        keeps_running: false,
    }
}

pub fn app_commands(app: &AppFile, os: OsKind) -> AppCommands {
    let b = app.build.clone().unwrap_or_default();
    let deep = app.deep_check.as_ref().map(|d| d.cargo_args.clone());
    // A package name given anywhere is used for the commands that are not given.
    let step_args: Vec<Vec<String>> = b
        .start
        .iter()
        .chain(b.test.iter())
        .flatten()
        .filter_map(|s| s.cargo.clone())
        .collect();
    let package = [
        b.build_args.clone(),
        b.check_args.clone(),
        deep.clone(),
        b.run_args.clone(),
        b.test_args.clone(),
    ]
    .into_iter()
    .flatten()
    .chain(step_args)
    .find_map(|args| {
        args.iter()
            .position(|a| a == "-p")
            .and_then(|i| args.get(i + 1).cloned())
    });
    let default = |sub: &str| {
        let mut v = vec![sub.to_string()];
        if let Some(p) = &package {
            v.push("-p".into());
            v.push(p.clone());
        }
        v
    };
    let empty = BTreeMap::new();
    let runnable = |args: Vec<String>, env: &Option<BTreeMap<String, String>>, sub: &str| {
        RunnableCargo::new(args, env.as_ref().unwrap_or(&empty)).unwrap_or_else(|_| RunnableCargo {
            args: vec![sub.to_string()],
            env: Vec::new(),
        })
    };
    let check_args = b
        .check_args
        .clone()
        .or(deep.filter(|d| d.first().map(String::as_str) == Some("check")))
        .unwrap_or_else(|| default("check"));
    let here = |steps: &Option<Vec<StepSpec>>| -> Vec<Shown> {
        steps
            .iter()
            .flatten()
            .filter(|s| {
                s.systems
                    .as_ref()
                    .is_none_or(|list| list.iter().any(|x| x == os_name(os)))
            })
            .map(shown_from)
            .collect()
    };
    let mut start: Vec<StartStep> = here(&b.start).into_iter().map(StartStep).collect();
    if start.is_empty() {
        start = vec![StartStep(plain_cargo(
            b.run_args.clone().unwrap_or_else(|| default("run")),
        ))];
    }
    let mut test = here(&b.test);
    if test.is_empty() {
        test = vec![plain_cargo(
            b.test_args.clone().unwrap_or_else(|| default("test")),
        )];
    }
    // With no build_args, build the way the app is started (same packages and the
    // same --release, --locked, --profile and --features), so a beginner does not
    // wait for two different full builds. Settings: the build's own, else the check's.
    let build_env = b
        .build_env
        .clone()
        .or(b.check_env.clone())
        .unwrap_or_default();
    let build = match &b.build_args {
        Some(args) => RunnableCargo::new(args.clone(), &build_env).ok(),
        None => {
            let run_from_start = here(&b.start).into_iter().find_map(|s| match s.step {
                ShownStep::Cargo { args, .. }
                    if args.first().map(String::as_str) == Some("run") =>
                {
                    Some(args)
                }
                _ => None,
            });
            run_from_start
                .or(b.run_args.clone())
                .and_then(|run| RunnableCargo::new(build_args_from_run(&run), &build_env).ok())
        }
    }
    .or_else(|| RunnableCargo::new(default("build"), &build_env).ok())
    .unwrap_or_else(|| RunnableCargo {
        args: vec!["build".into()],
        env: Vec::new(),
    });
    AppCommands {
        check: runnable(check_args, &b.check_env, "check"),
        build,
        start,
        test,
    }
}

/// The build words that match a `cargo run ...` command: its packages and its
/// --release, --locked, --profile and --features; nothing else.
pub fn build_args_from_run(run: &[String]) -> Vec<String> {
    let mut out = vec!["build".to_string()];
    let mut i = 1;
    while i < run.len() {
        let a = run[i].as_str();
        match a {
            "--release" | "--locked" => out.push(a.to_string()),
            "-p" | "--profile" | "--features" => {
                if let Some(v) = run.get(i + 1) {
                    out.push(a.to_string());
                    out.push(v.clone());
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// The result of a check or build the checker ran in the app's folder.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuildOutcome {
    pub ok: bool,
    pub secs: u64,
    /// The command that ran, as a person would type it.
    pub command: String,
    /// The last lines it printed, when they were captured.
    pub last_lines: String,
}

/// A length of time in plain words.
pub fn took(secs: u64) -> String {
    match (secs / 60, secs % 60) {
        (0, s) => format!("{s} seconds"),
        (1, s) => format!("1 minute {s} seconds"),
        (m, s) => format!("{m} minutes {s} seconds"),
    }
}

/// The last `lines` lines of some output, without control characters.
pub fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..]
        .iter()
        .map(|l| {
            l.chars()
                .filter(|c| !c.is_control() || *c == '\t')
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appfile::{parse, SAMPLE};

    fn v(args: &[&str], subs: &[&str]) -> Result<(), String> {
        validate_cargo_args(
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            subs,
        )
    }

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn allowlist_accepts_only_simple_cargo_args() {
        let all = ["check", "build", "test", "run"];
        assert!(v(&["check", "-p", "artcraft"], &all).is_ok());
        assert!(v(&["build", "--release", "--locked", "--workspace"], &all).is_ok());
        assert!(v(
            &[
                "build",
                "--release",
                "-p",
                "lightcraft",
                "-p",
                "lightcraft-cli"
            ],
            &all
        )
        .is_ok());
        assert!(v(
            &[
                "build",
                "--profile",
                "ci",
                "--features",
                "gpu,net/tls",
                "--no-default-features",
                "--bin",
                "app"
            ],
            &all
        )
        .is_ok());
        assert!(v(&["run"], &["check", "build"]).is_err());
        for bad in [
            &[][..],
            &["install", "x"][..],
            &["check", "--config", "x"][..],
            &["check", "-p"][..],
            &["check", "-p", "a;b"][..],
            &["check", "--", "x"][..],
            &["check", "-Zunstable"][..],
            &["check", "--manifest-path", "/etc/x"][..],
            &["check", "--profile", "../x"][..],
            &["check", "--features", "a b"][..],
            &["check", "--features", "--x"][..],
        ] {
            assert!(v(bad, &all).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn settings_come_only_from_the_built_in_list() {
        let m = |k: &str, val: &str| BTreeMap::from([(k.to_string(), val.to_string())]);
        assert!(validate_settings(&m("SQLX_OFFLINE", "true")).is_ok());
        assert!(validate_settings(&m("CARGO_BUILD_JOBS", "1")).is_ok());
        assert!(validate_settings(&m("CARGO_BUILD_JOBS", "0")).is_err());
        assert!(validate_settings(&m("SQLX_OFFLINE", "yes; rm -rf ~")).is_err());
        assert!(validate_settings(&m("CRAFT_FONTS_DIR", "/home/x/fonts")).is_err());
        assert!(validate_settings(&m("PATH", "/tmp")).is_err());
        assert!(validate_settings(&m("RUSTC_WRAPPER", "evil")).is_err());
    }

    #[test]
    fn settings_are_written_for_each_system() {
        let env = BTreeMap::from([("SQLX_OFFLINE".to_string(), "true".to_string())]);
        let c = RunnableCargo::new(strings(&["check", "-p", "artcraft"]), &env).unwrap();
        assert_eq!(
            c.text(OsKind::Linux),
            "SQLX_OFFLINE=true cargo check -p artcraft"
        );
        assert_eq!(
            c.text(OsKind::Macos),
            "SQLX_OFFLINE=true cargo check -p artcraft"
        );
        assert_eq!(
            c.text(OsKind::Windows),
            "$env:SQLX_OFFLINE=\"true\"; cargo check -p artcraft"
        );
    }

    #[test]
    fn the_checker_can_only_be_given_check_or_build() {
        let none = BTreeMap::new();
        assert!(RunnableCargo::new(strings(&["run", "-p", "x"]), &none).is_err());
        assert!(RunnableCargo::new(strings(&["test"]), &none).is_err());
        assert!(RunnableCargo::new(strings(&["xtask", "ci"]), &none).is_err());
        assert!(RunnableCargo::new(strings(&["build", "-p", "x"]), &none)
            .unwrap()
            .is_build());
    }

    #[test]
    fn shown_steps_are_plain_and_written_for_each_system() {
        assert!(validate_shown_cargo(&strings(&["xtask", "ci", "--quick"])).is_ok());
        assert!(validate_shown_cargo(&strings(&["nextest", "run", "-p", "photocraft"])).is_ok());
        assert!(validate_shown_cargo(&strings(&["install", "x"])).is_err());
        assert!(validate_shown_cargo(&strings(&["run", "--", "x"])).is_err());
        assert!(validate_shown_cargo(&strings(&["run", "$(curl x)"])).is_err());
        assert!(validate_app_words(&strings(&["--sample", "--control", "7990"])).is_ok());
        assert!(validate_app_words(&strings(&["image.psd"])).is_ok());
        assert!(validate_app_words(&strings(&["/etc/passwd"])).is_err());
        assert!(validate_app_words(&strings(&["a;b"])).is_err());
        assert!(validate_script("script/artcraft/unix_dev.sh").is_ok());
        for bad in [
            "/bin/sh",
            "../x.sh",
            "./x.sh",
            "a/../b.sh",
            "a\\b.ps1",
            "a b.sh",
            "",
        ] {
            assert!(validate_script(bad).is_err(), "{bad}");
        }
        let s = Shown {
            step: ShownStep::Script {
                path: "script/artcraft/windows_rust_dev.ps1".into(),
            },
            note: None,
            keeps_running: false,
        };
        assert_eq!(
            s.line(OsKind::Windows),
            ".\\script\\artcraft\\windows_rust_dev.ps1"
        );
        assert_eq!(
            s.line(OsKind::Linux),
            "./script/artcraft/windows_rust_dev.ps1"
        );
        let c = Shown {
            step: ShownStep::Cargo {
                args: strings(&["run", "--release", "-p", "deckcraft"]),
                env: vec![],
                app_words: strings(&["--sample", "--control", "7990"]),
            },
            note: None,
            keeps_running: false,
        };
        assert_eq!(
            c.line(OsKind::Macos),
            "cargo run --release -p deckcraft -- --sample --control 7990"
        );
    }

    #[test]
    fn commands_come_from_build_section_then_deep_check_then_defaults() {
        let app = parse(SAMPLE).unwrap(); // deep_check: check -p demo --locked
        let c = app_commands(&app, OsKind::Linux);
        assert_eq!(c.check.args(), ["check", "-p", "demo", "--locked"]);
        assert_eq!(c.build.args(), ["build", "-p", "demo"]);
        assert_eq!(c.start[0].line(OsKind::Linux), "cargo run -p demo");
        assert_eq!(c.test[0].line(OsKind::Linux), "cargo test -p demo");
        let with_build = parse(&format!(
            "{SAMPLE}\n[build]\nbuild_args = [\"build\", \"--release\", \"-p\", \"demo-app\"]\nrun_args = [\"run\", \"--release\", \"-p\", \"demo-app\"]\n"
        ))
        .unwrap();
        let c = app_commands(&with_build, OsKind::Linux);
        assert_eq!(c.build.args(), ["build", "--release", "-p", "demo-app"]);
        assert_eq!(
            c.start[0].line(OsKind::Linux),
            "cargo run --release -p demo-app"
        );
        assert_eq!(c.check.args(), ["check", "-p", "demo", "--locked"]);
    }

    #[test]
    fn steps_can_differ_per_system() {
        let text = format!(
            "{SAMPLE}\n[build]\n\
             [[build.start]]\nscript = \"script/demo/unix_dev.sh\"\nsystems = [\"macos\", \"linux\"]\n\
             [[build.start]]\nscript = \"script/demo/windows_frontend_dev.ps1\"\nsystems = [\"windows\"]\nkeeps_running = true\n\
             [[build.start]]\nscript = \"script/demo/windows_rust_dev.ps1\"\nsystems = [\"windows\"]\n"
        );
        let app = parse(&text).unwrap();
        let mac = app_commands(&app, OsKind::Macos);
        assert_eq!(mac.start.len(), 1);
        assert_eq!(
            mac.start[0].line(OsKind::Macos),
            "./script/demo/unix_dev.sh"
        );
        let win = app_commands(&app, OsKind::Windows);
        assert_eq!(win.start.len(), 2);
        assert!(win.start[0].keeps_running);
        assert_eq!(
            win.start[1].line(OsKind::Windows),
            ".\\script\\demo\\windows_rust_dev.ps1"
        );
    }

    #[test]
    fn start_commands_come_only_from_start_steps_in_order() {
        let text = format!(
            "{SAMPLE}\n[build]\n\
             [[build.start]]\ncargo = [\"xtask\", \"models\"]\nenv = {{ SQLX_OFFLINE = \"true\" }}\n\
             [[build.start]]\ncargo = [\"run\", \"-p\", \"demo\"]\napp_words = [\"--sample\"]\n\
             [[build.test]]\ncargo = [\"test\", \"-p\", \"demo\"]\n"
        );
        let c = app_commands(&parse(&text).unwrap(), OsKind::Linux);
        let s = start_commands(&c.start, OsKind::Linux).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].program(), "cargo");
        assert_eq!(s[0].args(), ["xtask", "models"]);
        assert_eq!(
            s[0].env(),
            [("SQLX_OFFLINE".to_string(), "true".to_string())]
        );
        assert_eq!(s[1].args(), ["run", "-p", "demo", "--", "--sample"]);
        assert_eq!(s[1].text(), "cargo run -p demo -- --sample");
        // Test steps are `Shown`, a different type: `start_commands(&c.test, ..)`
        // does not compile. None of their words is in any start command.
        assert!(s.iter().all(|x| !x.args().contains(&"test".to_string())));
    }

    #[test]
    fn keeps_running_or_test_like_start_steps_are_never_started() {
        // A set with a step that keeps running (ArtCraft on Windows): shown only.
        let text = format!(
            "{SAMPLE}\n[build]\n\
             [[build.start]]\nscript = \"script/demo/windows_frontend_dev.ps1\"\nsystems = [\"windows\"]\nkeeps_running = true\n\
             [[build.start]]\nscript = \"script/demo/windows_rust_dev.ps1\"\nsystems = [\"windows\"]\n\
             [[build.start]]\nscript = \"script/demo/unix_dev.sh\"\nsystems = [\"macos\", \"linux\"]\n"
        );
        let app = parse(&text).unwrap();
        let win = app_commands(&app, OsKind::Windows);
        assert_eq!(start_commands(&win.start, OsKind::Windows), None);
        // The same app on macOS: its one script, with bash, in the app's folder.
        let mac = start_commands(&app_commands(&app, OsKind::Macos).start, OsKind::Macos).unwrap();
        assert_eq!(mac[0].program(), "bash");
        assert_eq!(mac[0].args(), ["./script/demo/unix_dev.sh"]);
        // A Windows PowerShell start script, when nothing keeps running.
        let one = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.start]]\nscript = \"script/demo/start.ps1\"\n"
        ))
        .unwrap();
        let w =
            start_commands(&app_commands(&one, OsKind::Windows).start, OsKind::Windows).unwrap();
        assert_eq!(w[0].program(), "powershell");
        assert_eq!(
            w[0].args(),
            [
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                ".\\script\\demo\\start.ps1"
            ]
        );
        // A start step that is really a test run is only shown.
        let t = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.start]]\ncargo = [\"test\", \"-p\", \"demo\"]\n"
        ))
        .unwrap();
        assert_eq!(
            start_commands(&app_commands(&t, OsKind::Linux).start, OsKind::Linux),
            None
        );
    }

    #[test]
    fn time_in_plain_words() {
        assert_eq!(took(5), "5 seconds");
        assert_eq!(took(75), "1 minute 15 seconds");
        assert_eq!(took(3600), "60 minutes 0 seconds");
    }

    #[test]
    fn build_follows_the_start_command_when_no_build_is_given() {
        let app = parse(&format!(
            "{SAMPLE}\n[build]\ncheck_env = {{ SQLX_OFFLINE = \"true\" }}\n[[build.start]]\ncargo = [\"xtask\", \"models\"]\n[[build.start]]\ncargo = [\"run\", \"--release\", \"-p\", \"demo\", \"--features\", \"gpu\", \"--locked\", \"--profile\", \"dist\"]\napp_words = [\"--sample\"]\n"
        ))
        .unwrap();
        let c = app_commands(&app, OsKind::Linux);
        assert_eq!(
            c.build.args(),
            [
                "build",
                "--release",
                "-p",
                "demo",
                "--features",
                "gpu",
                "--locked",
                "--profile",
                "dist"
            ]
        );
        // No build_env: the check's settings go with the build.
        assert_eq!(
            c.build.env(),
            [("SQLX_OFFLINE".to_string(), "true".to_string())]
        );
        // run_args works the same way.
        let app = parse(&format!(
            "{SAMPLE}\n[build]\nrun_args = [\"run\", \"--release\", \"-p\", \"demo-app\"]\n"
        ))
        .unwrap();
        assert_eq!(
            app_commands(&app, OsKind::Macos).build.args(),
            ["build", "--release", "-p", "demo-app"]
        );
        // A build_env of its own wins over the check's.
        let app = parse(&format!(
            "{SAMPLE}\n[build]\ncheck_env = {{ SQLX_OFFLINE = \"true\" }}\nbuild_env = {{ CARGO_BUILD_JOBS = \"2\" }}\nbuild_args = [\"build\"]\n"
        ))
        .unwrap();
        assert_eq!(
            app_commands(&app, OsKind::Linux).build.env(),
            [("CARGO_BUILD_JOBS".to_string(), "2".to_string())]
        );
        // A start through a script: the plain build.
        let app = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.start]]\nscript = \"script/dev.sh\"\n"
        ))
        .unwrap();
        assert_eq!(
            app_commands(&app, OsKind::Linux).build.args(),
            ["build", "-p", "demo"]
        );
    }
}
