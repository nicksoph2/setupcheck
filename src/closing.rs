//! The closing block: the last thing a person sees in the window at the end of a
//! run. It says that setupcheck has finished and how the run ended, where things
//! are, and what to do next. One piece of code builds it from the one report, for
//! setupcheck's own window and for the "get ready" script alike.

use crate::report::Report;
use crate::system::OsKind;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Everything is ready, and the app was built in this run.
    BuiltNow,
    /// Everything needed is ready (nothing had to be done, or built earlier).
    Ready,
    /// The person chose not to download the code.
    NoDownload,
    /// The person typed no at the start: nothing was changed.
    SaidNo,
    /// A step did not work.
    StepFailed,
    /// Too little disk space to start.
    DiskTooLow,
    /// Things are still needed, and nothing was done in this run.
    ThingsToDo,
}

/// When a line is shown. Some facts are known only at the end of the run (the
/// code may have been downloaded or the app built just now), so they are looked
/// at then: by setupcheck, or by the script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    Always,
    /// Only when the app's code folder is there.
    CodeThere,
    /// Only when a build worked in this run or the built app's file is there.
    AppBuilt,
    /// Only when the message for the AI assistant has been saved.
    MessageThere,
    /// Only when the code is there but no message has been saved.
    CodeWithoutMessage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub when: When,
    /// A numbered step of "What to do next" (numbered when shown, so a hidden
    /// step leaves no gap).
    pub numbered: bool,
}

fn line(text: impl Into<String>, when: When) -> Line {
    Line {
        text: text.into(),
        when,
        numbered: false,
    }
}

fn step(text: impl Into<String>, when: When) -> Line {
    Line {
        text: text.into(),
        when,
        numbered: true,
    }
}

/// The plain line of dashes above the block.
pub const RULE: &str = "------------------------------------------------------------";

/// The marker the script replaces with its log file's path.
pub const LOG_MARKER: &str = "@@LOG@@";

/// The first line: setupcheck has finished, and how the run ended.
pub fn first_line(ending: Ending, app: &str) -> String {
    let how = match ending {
        Ending::BuiltNow => format!("This computer is ready, and {app} was built in this run."),
        Ending::Ready => format!("This computer has everything {app} needs."),
        Ending::NoDownload => {
            format!("The steps stopped because you chose not to download {app}'s code.")
        }
        Ending::SaidNo => "You typed no at the start, so nothing was changed.".into(),
        Ending::StepFailed => {
            "A step did not work, so the steps stopped there (the message above says which).".into()
        }
        Ending::DiskTooLow => {
            "There is not enough disk space to start, so nothing was changed.".into()
        }
        Ending::ThingsToDo => {
            format!("This computer still needs some things before {app} can be built.")
        }
    };
    format!("setupcheck has finished. {how}")
}

/// The app's code folder, once the folder for source code is known.
pub fn code_folder(report: &Report) -> Option<String> {
    report.build_command.as_ref().and_then(|c| c.run_in.clone())
}

/// Where the built app is: the code folder, then `target/release` for a build
/// with `--release`, `target/<profile>` for a named profile, otherwise
/// `target/debug`; and the program file when it is known (`--bin`, else the
/// package named by `-p`), with `.exe` on Windows.
pub fn built_app_path(report: &Report) -> Option<(String, bool)> {
    let cmd = report.build_command.as_ref()?;
    let folder = cmd.run_in.as_ref()?;
    let os = report.computer.system;
    let args = &cmd.args;
    let after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let profile = match after("--profile").as_deref() {
        Some("dev") | Some("test") => "debug".to_string(),
        Some("release") | Some("bench") => "release".to_string(),
        Some(p) => p.to_string(),
        None if args.iter().any(|a| a == "--release") => "release".to_string(),
        None => "debug".to_string(),
    };
    let join = |a: &str, b: &str| crate::platform::join(os, a, b);
    let dir = join(&join(folder, "target"), &profile);
    match after("--bin").or_else(|| after("-p")) {
        Some(name) => {
            let file = if os == OsKind::Windows {
                format!("{name}.exe")
            } else {
                name
            };
            Some((join(&dir, &file), true))
        }
        None => Some((dir, false)),
    }
}

/// The closing block for this ending. `log` is the record of the script's run,
/// when the script ran (in the script itself, `LOG_MARKER`).
pub fn block(report: &Report, ending: Ending, log: Option<&str>) -> Vec<Line> {
    let app = &report.app.name;
    let os = report.computer.system;
    let mut v = vec![
        line("", When::Always),
        line(RULE, When::Always),
        line(first_line(ending, app), When::Always),
        line("", When::Always),
        line("Where things are:", When::Always),
    ];
    let code = code_folder(report);
    if let Some(c) = &code {
        v.push(line(format!("  {app}'s code: {c}"), When::CodeThere));
    }
    if let Some((path, is_file)) = built_app_path(report) {
        let what = if is_file {
            format!("  The built app: {path}")
        } else {
            format!("  The built app is in the folder: {path}")
        };
        v.push(line(what, When::AppBuilt));
    }
    if let Some(page) = &report.results_page {
        v.push(line(format!("  The results page: {page}"), When::Always));
    }
    if let Some(m) = &report.assistant_message_file {
        v.push(line(
            format!("  The message for your AI assistant: {m}"),
            When::MessageThere,
        ));
    }
    if let Some(l) = log {
        v.push(line(format!("  The record of this run: {l}"), When::Always));
    }
    v.push(line("", When::Always));
    v.push(line("What to do next:", When::Always));
    let again = || {
        vec![
            step(
                "When you are ready, start setupcheck again. It carries on from what is still missing. Copy this command into a terminal window:",
                When::Always,
            ),
            line(format!("       {}", report.check_again_command), When::Always),
        ]
    };
    match ending {
        Ending::BuiltNow | Ending::Ready => {
            match (&report.app_start, &code) {
                (Some(start), _) => {
                    v.push(step(
                        format!("To start {app} again later, open a terminal window and run these lines:"),
                        When::AppBuilt,
                    ));
                    v.push(line(
                        format!("       {}", crate::platform::cd_line(os, &start.folder)),
                        When::AppBuilt,
                    ));
                    for c in &start.commands {
                        v.push(line(format!("       {}", c.text()), When::AppBuilt));
                    }
                }
                (None, Some(_)) => v.push(step(
                    format!("To start {app}, do the steps under \"To start {app} and try it\" on the results page."),
                    When::AppBuilt,
                )),
                _ => {}
            }
            if let Some(c) = &code {
                if let Some(m) = &report.assistant_message_file {
                    v.push(step(
                        format!("To start working on {app}: open your AI assistant (for example Claude Code or Codex), choose this folder to work in: {c}, and paste in the message from this file: {m}"),
                        When::MessageThere,
                    ));
                }
                v.push(step(
                    format!("To start working on {app}: open your AI assistant (for example Claude Code or Codex) and choose this folder to work in: {c}"),
                    When::CodeWithoutMessage,
                ));
                v.push(step(
                    format!(
                        "Pick something to work on from {app}'s list of problems: {}",
                        report.app.issues
                    ),
                    When::CodeThere,
                ));
                v.push(step(
                    format!(
                        "Read {app}'s guide for contributors first: {}",
                        report.app.contributor_guide
                    ),
                    When::CodeThere,
                ));
            }
            v.push(step(
                "The results page says all of this again.",
                When::Always,
            ));
        }
        Ending::DiskTooLow => {
            for s in crate::checks::room_steps() {
                v.push(step(s, When::Always));
            }
            v.extend(again());
        }
        Ending::NoDownload | Ending::SaidNo | Ending::StepFailed | Ending::ThingsToDo => {
            v.extend(again());
            v.push(step(
                "The results page lists what is still needed, and how to do each thing by hand.",
                When::Always,
            ));
        }
    }
    v.push(line(RULE, When::Always));
    v
}

/// What is there at the end of the run.
#[derive(Debug, Clone, Copy, Default)]
pub struct Now {
    pub code_there: bool,
    pub app_built: bool,
    pub message_there: bool,
}

/// The block's lines as shown, given what is there now.
pub fn shown(lines: &[Line], now: Now) -> Vec<String> {
    let mut n = 0;
    let mut out = Vec::new();
    for l in lines {
        let show = match l.when {
            When::Always => true,
            When::CodeThere => now.code_there,
            When::AppBuilt => now.app_built,
            When::MessageThere => now.message_there,
            When::CodeWithoutMessage => now.code_there && !now.message_there,
        };
        if !show {
            continue;
        }
        if l.numbered {
            n += 1;
            out.push(format!("  {n}. {}", l.text));
        } else {
            out.push(l.text.clone());
        }
    }
    out
}

/// Is the app's code there, and has the app been built (in this run, or its file
/// is there)? Looked at through the system, at the end of the run.
pub fn facts_now(sys: &dyn crate::system::System, report: &Report, built_now: bool) -> Now {
    let code_there = code_folder(report).is_some_and(|c| sys.is_dir(&c));
    let app_built = built_now
        || built_app_path(report).is_some_and(|(p, is_file)| is_file && sys.file_exists(&p));
    // The message is a results file setupcheck itself writes (the check the script
    // runs at its end may have written it just now).
    let message_there = report.assistant_message.is_some()
        || report
            .assistant_message_file
            .as_ref()
            .is_some_and(|f| std::path::Path::new(f).is_file());
    Now {
        code_there,
        app_built,
        message_there,
    }
}

/// "Where things are" and "What to do next" as plain items, for the page and the
/// JSON: (label, path) pairs and the steps.
pub fn for_page(lines: &[Line], now: Now) -> (Vec<(String, String)>, Vec<String>) {
    let shown = shown(lines, now);
    let mut places = Vec::new();
    let mut steps: Vec<String> = Vec::new();
    let mut section = 0;
    for l in shown {
        if l == "Where things are:" {
            section = 1;
            continue;
        }
        if l == "What to do next:" {
            section = 2;
            continue;
        }
        if l == RULE || l.is_empty() {
            continue;
        }
        match section {
            1 => {
                if let Some((label, path)) = l.trim().split_once(": ") {
                    places.push((label.to_string(), path.to_string()));
                }
            }
            2 => {
                let t = l.trim();
                // A numbered step starts a new item; a command line joins the last.
                match t.split_once(". ") {
                    Some((num, rest))
                        if num.chars().all(|c| c.is_ascii_digit()) && !num.is_empty() =>
                    {
                        steps.push(rest.to_string())
                    }
                    _ => {
                        if let Some(last) = steps.last_mut() {
                            last.push('\n');
                            last.push_str(t);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    (places, steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::OsKind;

    fn report(os: OsKind) -> Report {
        let s = crate::fake::healthy(os);
        let folder = match os {
            OsKind::Windows => "C:\\Users\\sam\\Projects",
            OsKind::Macos => "/Users/sam/Projects",
            _ => "/home/sam/Projects",
        };
        crate::checks::run_checks(
            &s,
            &crate::appfile::parse(crate::appfile::SAMPLE).unwrap(),
            &crate::checks::Options {
                source_folder: Some(folder.into()),
                ..Default::default()
            },
        )
    }

    #[test]
    fn the_built_app_is_where_the_build_puts_it() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut r = report(os);
            let code = code_folder(&r).unwrap();
            let j = |parts: &[&str]| {
                parts
                    .iter()
                    .fold(code.clone(), |acc, p| crate::platform::join(os, &acc, p))
            };
            let exe = if os == OsKind::Windows {
                "demo.exe"
            } else {
                "demo"
            };
            let mut with = |args: &[&str]| {
                r.build_command.as_mut().unwrap().args =
                    args.iter().map(|a| a.to_string()).collect();
                built_app_path(&r).unwrap()
            };
            assert_eq!(
                with(&["build", "-p", "demo"]),
                (j(&["target", "debug", exe]), true)
            );
            assert_eq!(
                with(&["build", "--release", "-p", "demo"]),
                (j(&["target", "release", exe]), true)
            );
            assert_eq!(
                with(&["build", "--profile", "dist", "-p", "demo"]),
                (j(&["target", "dist", exe]), true)
            );
            let bin = if os == OsKind::Windows {
                "tool.exe"
            } else {
                "tool"
            };
            assert_eq!(
                with(&["build", "-p", "demo", "--bin", "tool"]),
                (j(&["target", "debug", bin]), true)
            );
            // No program name known: the folder only.
            assert_eq!(with(&["build"]), (j(&["target", "debug"]), false));
        }
    }

    #[test]
    fn the_built_app_line_shows_only_after_a_build_or_when_the_file_is_there() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let r = report(os);
            let lines = block(&r, Ending::Ready, None);
            let mut s = crate::fake::healthy(os);
            let now = facts_now(&s, &r, false);
            assert!(!now.app_built);
            let text = shown(&lines, now).join("\n");
            assert!(!text.contains("The built app"), "{os:?}");
            assert!(!text.contains("To start Demo again later"));
            // Built in this run.
            let text = shown(
                &lines,
                Now {
                    app_built: true,
                    ..now
                },
            )
            .join("\n");
            assert!(text.contains(&format!(
                "  The built app: {}",
                built_app_path(&r).unwrap().0
            )));
            // Built earlier: the file is there.
            s.files.insert(built_app_path(&r).unwrap().0, String::new());
            assert!(facts_now(&s, &r, false).app_built);
        }
    }

    #[test]
    fn each_ending_has_its_own_first_line_and_the_block_ends_with_dashes() {
        let r = report(OsKind::Linux);
        for ending in [
            Ending::BuiltNow,
            Ending::Ready,
            Ending::NoDownload,
            Ending::SaidNo,
            Ending::StepFailed,
            Ending::DiskTooLow,
            Ending::ThingsToDo,
        ] {
            let text = shown(
                &block(&r, ending, Some("/r/x.log")),
                Now {
                    code_there: true,
                    app_built: true,
                    message_there: false,
                },
            );
            assert_eq!(text[1], RULE);
            assert_eq!(text[2], first_line(ending, "Demo"));
            assert!(text[2].starts_with("setupcheck has finished. "));
            assert_eq!(text.last().unwrap(), RULE);
            assert!(text.contains(&"  The record of this run: /r/x.log".to_string()));
            let joined = text.join("\n");
            match ending {
                Ending::BuiltNow | Ending::Ready => {
                    assert!(joined.contains("open your AI assistant (for example Claude Code or Codex) and choose this folder to work in: /home/sam/Projects/demo"));
                    assert!(
                        joined.contains("list of problems: https://github.com/example/demo/issues"),
                        "{joined}"
                    );
                    assert!(
                        joined.contains(
                            "       cd \"/home/sam/Projects/demo\"\n       cargo run -p demo"
                        ),
                        "{joined}"
                    );
                }
                Ending::DiskTooLow => {
                    assert!(joined.contains("3. On a virtual machine: give it a bigger disk"));
                    assert!(joined.contains("start setupcheck again"));
                }
                _ => assert!(joined
                    .contains("start setupcheck again. It carries on from what is still missing.")),
            }
        }
    }
}
