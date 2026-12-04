//! Reading the command line and running the program.

use crate::checks::{run_checks, Options};
use crate::output::{html, json, terminal};
use crate::report::{AppFileSource, Report, SourceKind, Status};
use crate::system::System;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Path(PathBuf),
    Name(String),
    Url(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Args {
    pub source: Option<Source>,
    pub fix: bool,
    pub check_only: bool,
    /// For an AI assistant: also check the app's code in its downloaded folder.
    pub deep: bool,
    pub no_open: bool,
    /// Results folder given with `--out`. Default: `setupcheck-results/<app file name>`.
    pub out: Option<PathBuf>,
    pub source_folder: Option<String>,
    pub help: bool,
    pub version: bool,
}

pub const USAGE: &str = "\
setupcheck checks whether this computer is ready to build and work on an
open-source Rust app. It reads a small \"app file\" that says what the app needs,
and it deals with one app at a time.

The simplest way to use it: start setupcheck with nothing after its name (for
example by double-clicking it). It shows the apps it knows, asks which one, asks
which folder the app's code should go in, and checks this computer. If something
is missing, it lists the steps that get this computer ready and asks once: press
Enter to do them now, in the same window, or type no to stop there.

Other ways to start it, by typing in a terminal window:
  setupcheck <app file>             check against an app file on this computer,
                                    for example: setupcheck apps/vectorcraft.toml
  setupcheck --app <name>           use <name>.toml from the apps folder,
                                    for example: setupcheck --app vectorcraft
  setupcheck --url <https link>     use an app file from github.com or
                                    raw.githubusercontent.com

Words you can add after those (for people who want them, and for AI assistants):
  --fix                       offer each item one at a time instead (asking each time)
  --check-only                only check and save the results and the page; never
                              offer to do anything (wins over --fix)
  --source-folder <folder>    the folder the app's code goes in, without asking
  --no-open                   do not open the results page in the web browser
  --out <folder>              where to save the results
                              (normally: setupcheck-results/<app file name>)
  --help                      show this message
  --version                   show which version of setupcheck this is

A check saves only its results (including the \"get ready\" script) and its own
small settings file (which remembers the folder you chose for the app's code).
Nothing else on this computer is changed unless you agree to the steps, or answer
yes for an item with --fix.";

pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let set_source = |a: &mut Args, s: Source| -> Result<(), String> {
        if a.source.is_some() {
            return Err("More than one app file was given. Give only one: a file, or --app with a name, or --url with a link.".into());
        }
        a.source = Some(s);
        Ok(())
    };
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let value = |i: usize| -> Result<String, String> {
            args.get(i + 1).cloned().ok_or_else(|| {
                format!("{arg} must be followed by a value, but nothing came after it.")
            })
        };
        match arg {
            "--fix" => a.fix = true,
            "--check-only" => a.check_only = true,
            "--deep" => a.deep = true,
            "--no-open" => a.no_open = true,
            "--help" | "-h" => a.help = true,
            "--version" | "-V" => a.version = true,
            "--app" => {
                set_source(&mut a, Source::Name(value(i)?))?;
                i += 1;
            }
            "--url" => {
                set_source(&mut a, Source::Url(value(i)?))?;
                i += 1;
            }
            "--out" => {
                a.out = Some(PathBuf::from(value(i)?));
                i += 1;
            }
            "--source-folder" => {
                a.source_folder = Some(value(i)?);
                i += 1;
            }
            s if s.starts_with('-') => {
                return Err(format!("\"{s}\" is not something setupcheck understands."))
            }
            s => set_source(&mut a, Source::Path(PathBuf::from(s)))?,
        }
        i += 1;
    }
    Ok(a)
}

/// The path of this program, for commands shown to the person.
fn this_program() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(p).ok())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "setupcheck".to_string())
}

/// The whole command that runs this program again with `words` after it.
fn whole_command(sys: &dyn System, words: &[String]) -> String {
    crate::platform::command_line(sys.os(), &this_program(), words)
}

fn list_message(sys: &dyn System) -> String {
    let dirs = crate::locate::search_dirs();
    let apps = crate::locate::list_apps(&dirs);
    let mut s = String::from(USAGE);
    s.push_str("\n\n");
    if apps.is_empty() {
        s.push_str("No app files were found. setupcheck looked in: ");
        s.push_str(
            &dirs
                .iter()
                .map(|d| d.display().to_string())
                .collect::<Vec<_>>()
                .join(", "),
        );
        s.push('\n');
    } else {
        s.push_str("App files found. To check one, copy its command and paste it into a terminal window:\n");
        for p in &apps {
            let stem = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            s.push_str(&format!(
                "  {stem:<14} {}\n",
                whole_command(sys, &[p.display().to_string()])
            ));
        }
    }
    s
}

/// Show the app files as a numbered list and ask which one to check. A wrong
/// answer is asked again, up to three times.
pub fn choose_app(sys: &dyn System, files: &[PathBuf]) -> Result<PathBuf, String> {
    let mut usable = Vec::new();
    for p in files {
        let Ok(text) = crate::locate::read_app_file(p) else {
            continue;
        };
        match crate::appfile::parse(&text) {
            Ok(app) => usable.push((p.clone(), app.app.name, app.app.description)),
            Err(_) => sys.say(&format!(
                "(The app file {} is left out because it has a mistake in it. Its maker needs to correct it.)",
                p.display()
            )),
        }
    }
    if usable.is_empty() {
        return Err("No app files were found next to setupcheck or in the folder it was started from. An app file describes one app; ask whoever gave you setupcheck for the apps folder that goes with it.".into());
    }
    sys.say("Which app do you want to set up? setupcheck deals with one app at a time.");
    for (n, (_, name, description)) in usable.iter().enumerate() {
        sys.say(&format!("  {}. {name} — {description}", n + 1));
    }
    let max = usable.len();
    for attempt in 1..=3 {
        let answer = sys.ask_text(
            &format!("Type the number of the app (1 to {max}) and press Enter"),
            "",
        );
        match answer.trim().parse::<usize>() {
            Ok(n) if (1..=max).contains(&n) => return Ok(usable[n - 1].0.clone()),
            _ if attempt < 3 => sys.say(&format!(
                "\"{}\" is not one of the numbers in the list. Type only the number in front of the app's name, from 1 to {max}, then press Enter.",
                answer.trim()
            )),
            _ => {}
        }
    }
    Err(format!("No app was chosen after three tries. Start setupcheck again and type a number from 1 to {max}."))
}

fn result_paths(out: &Path, stem: &str) -> (PathBuf, PathBuf, PathBuf) {
    (
        out.join(format!("{stem}-setup-check.html")),
        out.join(format!("{stem}-setup-check.json")),
        out.join(format!("{stem}-install-log.txt")),
    )
}

/// The name of the app file without its folder or ".toml", made safe for a folder name.
fn app_file_name(source: &AppFileSource) -> Option<String> {
    let last = source.location.rsplit(['/', '\\']).next()?;
    let stem = last.strip_suffix(".toml").unwrap_or(last);
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let clean = clean.trim_matches('-').to_string();
    (!clean.is_empty()).then_some(clean)
}

/// Work out the folder for the app's source code: `--source-folder`, or ask in a
/// terminal (remembering the answer), or the remembered folder. A refused answer
/// is asked again, up to three times.
fn choose_source_folder(
    sys: &dyn System,
    args: &Args,
    app_name: &str,
    repo: &str,
) -> Result<Option<String>, String> {
    let current = std::env::current_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    if let Some(f) = &args.source_folder {
        return crate::platform::expand_folder(sys, f, &current).map(Some);
    }
    let remembered = crate::settings::load(sys).source_folder;
    if !sys.is_terminal() {
        return Ok(remembered);
    }
    let default = remembered
        .or_else(|| crate::platform::default_source_folder(sys))
        .unwrap_or_default();
    let os = sys.os();
    let key = enter_key(os);
    for line in folder_question_lines(os, app_name, repo, &default) {
        sys.say(&line);
    }
    let question = format!("Which folder should {app_name}'s source code go in?");
    let mut failed = 0;
    // Closing the folder window does not count as a try, but the questions
    // still stop after twenty answers so this can never go on for ever.
    for _ in 0..20 {
        let typed = sys.ask_text(&question, &default);
        let candidate = if typed.trim().eq_ignore_ascii_case("b") {
            match crate::platform::choose_folder_window(sys) {
                crate::platform::FolderPick::Chosen(path) => path,
                crate::platform::FolderPick::Cancelled => {
                    sys.say(&format!(
                        "The folder window was closed without choosing a folder. You can type b and press {key} to open it again."
                    ));
                    continue;
                }
                crate::platform::FolderPick::NoWindow => {
                    sys.say(&format!(
                        "This computer has no folder window that setupcheck can open. Instead, drag a folder onto this window, or type the folder's full path, then press {key}."
                    ));
                    continue;
                }
            }
        } else if typed == default {
            // Enter was pressed: the suggested folder is used as it is.
            typed
        } else {
            crate::platform::clean_dropped(os, &typed)
        };
        match crate::platform::expand_folder(sys, &candidate, &current) {
            Ok(folder) => {
                let saved = crate::settings::save(
                    sys,
                    &crate::settings::Settings {
                        source_folder: Some(folder.clone()),
                    },
                );
                match saved {
                    Some(path) => sys.say(&format!(
                        "Your choice is saved for next time, in the file {path}"
                    )),
                    None => sys.say(
                        "(Your choice could not be saved for next time, so you will be asked again.)",
                    ),
                }
                return Ok(Some(folder));
            }
            Err(e) => {
                failed += 1;
                if failed >= 3 {
                    break;
                }
                sys.say(&format!("{e} {}", try_again_words(key, &default)));
            }
        }
    }
    Err(format!("No folder was chosen after three tries. Start setupcheck again, and when it asks for the folder, just press {key} to use {default}."))
}

/// The name of the key that ends a typed answer on this system.
fn enter_key(os: crate::system::OsKind) -> &'static str {
    match os {
        crate::system::OsKind::Macos => "Return",
        _ => "Enter",
    }
}

/// What the file window is called on this system.
fn file_window_name(os: crate::system::OsKind) -> &'static str {
    match os {
        crate::system::OsKind::Macos => "a Finder window",
        crate::system::OsKind::Windows => "a File Explorer window",
        _ => "your file window",
    }
}

/// The lines shown before the folder question.
fn folder_question_lines(
    os: crate::system::OsKind,
    app_name: &str,
    repo: &str,
    default: &str,
) -> Vec<String> {
    let key = enter_key(os);
    let mut lines = vec![
        String::new(),
        format!(
            "{app_name}'s code will be downloaded into a folder of its own, called {repo}, inside a folder you choose."
        ),
    ];
    if !default.is_empty() {
        lines.push(format!("The suggested folder is: {default}"));
    }
    lines.push(if default.is_empty() {
        "There are two ways to choose:".to_string()
    } else {
        "There are three ways to choose:".to_string()
    });
    if !default.is_empty() {
        lines.push(format!("  - Press {key} to use the suggested folder."));
    }
    lines.push(format!(
        "  - Type the letter b and press {key} to choose a folder in a window."
    ));
    lines.push(format!(
        "  - Or drag a folder from {} onto this window, then press {key}.",
        file_window_name(os)
    ));
    lines
}

fn try_again_words(key: &str, default: &str) -> String {
    if default.is_empty() {
        format!("Type b and press {key} to choose a folder in a window, or drag a folder onto this window and press {key}.")
    } else {
        format!("Press {key} to use {default}, type b and press {key} to choose a folder in a window, or drag a folder onto this window and press {key}.")
    }
}

/// Run the whole program. Returns the exit code: 0 ready, 1 things to fix,
/// 2 the program itself could not run.
pub fn run(sys: &dyn System, raw_args: &[String]) -> i32 {
    let mut args = match parse_args(raw_args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!(
                "setupcheck could not start: {e}\nTo see everything setupcheck understands, copy this command and run it:\n  {}",
                whole_command(sys, &["--help".to_string()])
            );
            return 2;
        }
    };
    if args.help {
        println!("{USAGE}");
        return 0;
    }
    if args.version {
        println!("setupcheck {}", crate::DISPLAY_VERSION);
        return 0;
    }
    // Started with no app named in a window of its own (for example by a
    // double-click): ask, and keep the window open at the end.
    let in_own_window = args.source.is_none() && sys.is_terminal();
    let code = run_inner(sys, &mut args);
    if in_own_window {
        sys.wait_for_enter("\nPress Enter to close this window.");
    }
    code
}

fn run_inner(sys: &dyn System, args: &mut Args) -> i32 {
    if args.source.is_none() {
        if !sys.is_terminal() {
            println!("{}", list_message(sys));
            return 0;
        }
        let files = crate::locate::list_apps(&crate::locate::search_dirs());
        match choose_app(sys, &files) {
            Ok(p) => args.source = Some(Source::Path(p)),
            Err(e) => {
                eprintln!("setupcheck stopped: {e}");
                return 2;
            }
        }
    }
    let Some(source) = &args.source else { return 2 };
    let local = |p: &Path| -> Result<(String, AppFileSource), String> {
        let text = crate::locate::read_app_file(p)?;
        let location = std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .display()
            .to_string();
        Ok((
            text,
            AppFileSource {
                kind: SourceKind::LocalFile,
                location,
                warning: None,
            },
        ))
    };
    let loaded = match source {
        Source::Path(p) => local(p),
        Source::Name(n) => {
            crate::locate::find_app(n, &crate::locate::search_dirs()).and_then(|p| local(&p))
        }
        Source::Url(u) => crate::locate::fetch(u).map(|(text, from)| {
            (
                text,
                AppFileSource {
                    kind: SourceKind::Link,
                    location: from,
                    warning: None,
                },
            )
        }),
    };
    match loaded {
        Ok((text, source)) => run_loaded(sys, args, &text, source),
        Err(e) => {
            eprintln!("setupcheck stopped: {e}");
            let apps = crate::locate::list_apps(&crate::locate::search_dirs());
            if matches!(source, Source::Name(_)) && !apps.is_empty() {
                eprintln!(
                    "These app files were found. To check one, copy its whole command and run it:"
                );
                for p in &apps {
                    eprintln!("  {}", whole_command(sys, &[p.display().to_string()]));
                }
            }
            2
        }
    }
}

/// The last line printed: what the person does next.
fn what_next(report: &Report, opened: bool, page: &str) -> String {
    if report.next_steps.is_empty() {
        format!(
            "This computer is ready for {}. Nothing more is needed.",
            report.app.name
        )
    } else if opened {
        "What to do next: the results page has opened in your web browser. Do what the top of that page says.".to_string()
    } else {
        format!("What to do next: open the results page in your web browser and do what the top of that page says. The page is the file {page}")
    }
}

/// The one fix flow, used by `--fix` and by a yes to the question after the summary.
/// Returns the report from checking again.
#[allow(clippy::too_many_arguments)]
fn fix_flow(
    sys: &dyn System,
    app: &crate::appfile::AppFile,
    opts: &mut Options,
    report: Report,
    warning: Option<&str>,
    trust: &mut dyn FnMut(&str) -> bool,
    log_path: &Path,
) -> Report {
    let go_on = warning.is_none_or(trust);
    let (text, report) = if go_on {
        let first = crate::fix::offer_fixes(sys, &report, None);
        let mut log = first.log;
        if first.build.is_some() {
            opts.build_outcome = first.build;
        }
        println!("\nChecking again...\n");
        let mut report = run_checks(sys, app, opts);
        // The code may have been downloaded just now: then offer the build too.
        let build_ready = report.items().any(|i| {
            i.id == "build"
                && i.fix.as_ref().is_some_and(|f| f.install.is_some())
                && i.status != Status::Ready
        });
        if !first.build_offered && build_ready {
            let second = crate::fix::offer_fixes(sys, &report, Some("build"));
            log.extend(second.log.into_iter().skip(1));
            if second.build.is_some() {
                opts.build_outcome = second.build;
                println!("\nChecking again...\n");
                report = run_checks(sys, app, opts);
            }
        }
        let mut text = log.join("\n");
        text.push_str(&format!(
            "\nAfter going through the items: {}\n\n",
            report.headline
        ));
        (text, report)
    } else {
        sys.say("Nothing was installed, downloaded or built.");
        (
            format!(
                "setupcheck for {} at {}: nothing installed, because the app file is not from the app's own repository and the answer was no.\n\n",
                app.app.name,
                crate::report::now_utc()
            ),
            report,
        )
    };
    use std::io::Write;
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .and_then(|mut f| f.write_all(text.as_bytes()));
    if written.is_err() {
        eprintln!(
            "The record of what was installed could not be saved in {}.",
            log_path.display()
        );
    }
    report
}

fn shown(p: &Path) -> String {
    std::fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .display()
        .to_string()
}

/// Save the results and print the summary. False if the results could not be saved.
/// Write (or remove) the "get ready" script in the results folder and describe it
/// in the report. Only a script for this system is written.
fn attach_script(report: &mut Report, out: &Path) {
    use crate::report::ScriptInfo;
    let os = report.computer.system;
    let plan = crate::script::plan(report);
    let name = crate::script::file_name(&report.app.name, os);
    let path = out.join(&name);
    let folder = shown(out);
    let full = format!("{}{}{}", folder, std::path::MAIN_SEPARATOR, name);
    let mut info = ScriptInfo {
        not_done_by_script: plan.not_done.clone(),
        steps: plan.steps.iter().map(|s| s.info.clone()).collect(),
        ..Default::default()
    };
    if plan.steps.is_empty() {
        let _ = std::fs::remove_file(&path);
        info.status = if report.next_steps.is_empty() {
            "ready".into()
        } else {
            "nothing-to-script".into()
        };
        report.script = Some(info);
        return;
    }
    match crate::script::render(report, &plan, os) {
        Ok(text) => {
            if std::fs::write(&path, text.as_bytes()).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
                }
                let (how, cmd) = crate::script::how_to_start(os, &full, &folder, &name);
                info.status = "script".into();
                info.file_name = Some(name);
                info.file_path = Some(full);
                info.how_to_start = how;
                info.start_command = Some(cmd);
            } else {
                info.status = "refused".into();
                info.refused_reason = Some(format!(
                    "The script could not be saved in the folder {folder}."
                ));
            }
        }
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            info.status = "refused".into();
            info.refused_reason = Some(format!(
                "No script was made, because a value could not be written safely into it ({e}). Do the steps under \"What is missing from this computer\" one by one instead."
            ));
        }
    }
    report.script = Some(info);
}

/// Save the results (and the script) without printing them.
fn save_quietly(
    sys: &dyn System,
    report: &mut Report,
    out: &Path,
    html_path: &Path,
    json_path: &Path,
    built_now: bool,
) -> bool {
    let name = html_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let folder = shown(out);
    let sep = std::path::MAIN_SEPARATOR;
    report.results_page = Some(format!("{folder}{sep}{name}"));
    let json_name = json_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    report.results_json = Some(format!("{folder}{sep}{json_name}"));
    // The message for the person's AI assistant, once the code is downloaded.
    let message_file = format!(
        "{folder}{sep}{}",
        crate::prompt::file_name(&report.app.name)
    );
    report.assistant_message = crate::prompt::assistant_message(report);
    report.assistant_message_file = Some(message_file.clone());
    match &report.assistant_message {
        Some(text) => {
            if std::fs::write(out.join(crate::prompt::file_name(&report.app.name)), text).is_err() {
                report.assistant_message_file = None;
            }
        }
        None => {
            let _ = std::fs::remove_file(out.join(crate::prompt::file_name(&report.app.name)));
        }
    }
    // When the computer is ready, the page says what the window says at the end.
    report.where_things_are.clear();
    report.what_to_do_next.clear();
    if report.next_steps.is_empty() {
        let ending = if built_now {
            crate::closing::Ending::BuiltNow
        } else {
            crate::closing::Ending::Ready
        };
        let lines = crate::closing::block(report, ending, None);
        let now = crate::closing::facts_now(sys, report, built_now);
        let (places, steps) = crate::closing::for_page(&lines, now);
        report.where_things_are = places
            .into_iter()
            .map(|(what, path)| crate::report::Place { what, path })
            .collect();
        report.what_to_do_next = steps;
    }
    attach_script(report, out);
    let report = &*report;
    let html_ok = std::fs::write(html_path, html::render(report)).is_ok();
    let json_ok = std::fs::write(json_path, json::render(report)).is_ok();
    if !html_ok || !json_ok {
        eprintln!(
            "setupcheck stopped: the results could not be saved in the folder {}. Check that the folder can be written to, or start setupcheck from another folder.",
            out.display()
        );
        return false;
    }
    true
}

fn save_and_show(
    sys: &dyn System,
    report: &mut Report,
    out: &Path,
    html_path: &Path,
    json_path: &Path,
    built_now: bool,
) -> bool {
    if !save_quietly(sys, report, out, html_path, json_path, built_now) {
        return false;
    }
    let report = &*report;
    print!("{}", terminal::render(report));
    println!();
    println!(
        "The same results as a page for your web browser: {}",
        shown(html_path)
    );
    println!("The same results for an AI assistant: {}", shown(json_path));
    true
}

/// The words that make this program check the same app again.
fn check_again_words(args: &Args, source: &AppFileSource) -> Vec<String> {
    let mut words = match source.kind {
        SourceKind::Link => vec!["--url".to_string(), source.location.clone()],
        SourceKind::LocalFile => vec![source.location.clone()],
    };
    if let Some(f) = &args.source_folder {
        words.push("--source-folder".into());
        words.push(f.clone());
    }
    words
}

/// Run the checks for an app file that has been read, from `source`.
pub fn run_loaded(sys: &dyn System, args: &Args, text: &str, mut source: AppFileSource) -> i32 {
    let app = match crate::appfile::parse(text) {
        Ok(a) => a,
        Err(e) => {
            eprintln!(
                "setupcheck stopped: {e}\nThe app file needs correcting by whoever wrote it."
            );
            return 2;
        }
    };
    let out = args.out.clone().unwrap_or_else(|| {
        PathBuf::from("setupcheck-results")
            .join(app_file_name(&source).unwrap_or_else(|| app.file_stem()))
    });
    if std::fs::create_dir_all(&out).is_err() {
        eprintln!(
            "setupcheck stopped: the folder for the results, {}, could not be made. Start setupcheck from a folder you can save files in, such as your home folder.",
            out.display()
        );
        return 2;
    }
    let (html_path, json_path, log_path) = result_paths(&out, &app.file_stem());

    if source.kind == SourceKind::Link {
        source.warning = crate::locate::link_warning(&source.location, &app);
    }
    let source_folder = match choose_source_folder(sys, args, &app.app.name, &app.repo_parts().1) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("setupcheck stopped: {e}");
            return 2;
        }
    };
    if let Some(f) = &source_folder {
        sys.say(&crate::platform::free_space_words(sys, f));
    }
    let check_again = whole_command(sys, &check_again_words(args, &source));
    let mut rerun_words = vec![this_program()];
    rerun_words.extend(match source.kind {
        SourceKind::Link => vec!["--url".to_string(), source.location.clone()],
        SourceKind::LocalFile => vec![source.location.clone()],
    });
    // For an app file from outside the app's own repository, ask once before
    // anything is installed, downloaded or built.
    let mut trusted: Option<bool> = None;
    let mut trust = |w: &str| *trusted.get_or_insert_with(|| crate::fix::confirm_untrusted(sys, w));
    let warning = source.warning.clone();

    let mut deep = args.deep;
    if deep {
        if let Some(w) = &warning {
            if !trust(w) {
                sys.say("The app's code was not checked.");
                deep = false;
            }
        }
    }
    let mut opts = Options {
        deep,
        source,
        source_folder,
        check_again,
        build_outcome: None,
        rerun_words,
    };
    let mut report = run_checks(sys, &app, &opts);
    let mut fixed = false;

    if args.fix && !args.check_only {
        print!("{}", terminal::render(&report));
        println!();
        report = fix_flow(
            sys,
            &app,
            &mut opts,
            report,
            warning.as_deref(),
            &mut trust,
            &log_path,
        );
        fixed = true;
    }
    let built_in_fix = opts.build_outcome.as_ref().is_some_and(|o| o.ok);
    if !save_and_show(sys, &mut report, &out, &html_path, &json_path, built_in_fix) {
        return 2;
    }
    if fixed {
        println!("A record of what was installed: {}", shown(&log_path));
    }
    // The check the "get ready" script runs at its end: it offers nothing and
    // leaves the window's last lines to the script (or to setupcheck).
    let started_by_script = sys.env(crate::script::STARTED_BY_CHECKER).as_deref() == Some("1")
        || sys.env(crate::script::FROM_SCRIPT).as_deref() == Some("1");
    let page = shown(&html_path);
    let last_line: String;
    let mut ready = report.ready;
    use crate::closing::Ending;
    let mut ending = if built_in_fix && report.next_steps.is_empty() {
        Ending::BuiltNow
    } else if report.next_steps.is_empty() {
        Ending::Ready
    } else {
        Ending::ThingsToDo
    };
    let mut built_now = built_in_fix;
    let mut script_log: Option<String> = None;
    let mut final_report: Option<Report> = None;
    let offer = !args.check_only && !args.fix && !started_by_script && sys.is_terminal();
    match offer.then(|| script_to_offer(sys, &report)).flatten() {
        Some(_) if report.disk_too_low => {
            // Too little room to go on: say why and what to do, and offer nothing.
            sys.say("");
            for line in crate::script::too_little_room_lines(
                report.disk_low.as_deref().unwrap_or_default(),
                "Then start setupcheck again.",
            ) {
                sys.say(&line);
            }
            ending = Ending::DiskTooLow;
            let opened = open_page(sys, args, &html_path);
            last_line = what_next(&report, opened, &page);
        }
        Some((path, name, folder, start_command)) => {
            let ran = get_ready_now(
                sys,
                &report,
                &path,
                &out,
                args.no_open,
                warning.as_deref(),
                &mut trust,
            );
            match ran {
                None => {
                    sys.say("Nothing was changed.");
                    sys.say(&start_later_words(sys.os(), &name, &folder, &start_command));
                    ending = Ending::SaidNo;
                    let opened = open_page(sys, args, &html_path);
                    last_line = what_next(&report, opened, &page);
                }
                Some(code) => {
                    script_log = Some(log_of_script(&path));
                    // 20 is added to the script's exit code when it built the app.
                    let code = match code {
                        Some(c) if c >= 20 => {
                            built_now = true;
                            Some(c - 20)
                        }
                        c => c,
                    };
                    let mut rechecked = None;
                    sys.say("");
                    match code {
                        Some(0) => {
                            sys.say(&format!("All the steps worked, and the last check found nothing missing for {}.", report.app.name));
                            ready = true;
                            ending = if built_now {
                                Ending::BuiltNow
                            } else {
                                Ending::Ready
                            };
                        }
                        Some(4) => {
                            sys.say(&format!("You chose not to download {}'s code now. Everything before that is done and kept. When you are ready, start setupcheck again: it carries on from here.", report.app.name));
                            ready = false;
                            ending = Ending::NoDownload;
                        }
                        Some(1) => {
                            sys.say("The steps are done, but the last check found things that are still needed. The results page lists them.");
                            ready = false;
                            ending = Ending::ThingsToDo;
                        }
                        other => {
                            sys.say(match other {
                                Some(3) => "A step did not work, so the steps stopped there. Everything before it is done and kept. The message just above says which step, and where its log file is.",
                                None => "The get-ready steps could not be started.",
                                _ => "The steps stopped before the end.",
                            });
                            sys.say("setupcheck is checking this computer again, to see what is still missing...");
                            let mut again = run_checks(sys, &app, &opts);
                            if !save_quietly(sys, &mut again, &out, &html_path, &json_path, false) {
                                return 2;
                            }
                            sys.say(&again.headline);
                            ready = again.ready;
                            ending = Ending::StepFailed;
                            rechecked = Some(again);
                        }
                    }
                    // After the script's own last check, that check has opened its
                    // page already (one page in a run); otherwise open it now.
                    last_line = match &rechecked {
                        Some(r) => {
                            let opened = open_page(sys, args, &html_path);
                            what_next(r, opened, &page)
                        }
                        None => after_steps_line(!args.no_open, &page),
                    };
                    final_report = rechecked;
                }
            }
        }
        None => {
            let opened = open_page(sys, args, &html_path);
            last_line = what_next(&report, opened, &page);
        }
    }
    if !started_by_script {
        if sys.is_terminal() {
            // A person is looking: end with the closing block.
            let r = final_report.as_ref().unwrap_or(&report);
            let lines = crate::closing::block(r, ending, script_log.as_deref());
            let now = crate::closing::facts_now(sys, r, built_now);
            for l in crate::closing::shown(&lines, now) {
                sys.say(&l);
            }
        } else {
            sys.say("");
            sys.say(&last_line);
        }
    }
    if ready {
        0
    } else {
        1
    }
}

/// The script's log file: beside it, with `.log` in place of its own ending.
fn log_of_script(path: &str) -> String {
    match path.rfind('.') {
        Some(i) => format!("{}.log", &path[..i]),
        None => format!("{path}.log"),
    }
}

/// The fixed setting that passes `--no-open` on to the check the "get ready" script
/// runs at its end, when setupcheck itself started the script.
const NO_OPEN: &str = "SETUPCHECK_NO_OPEN";

/// Open the results page in the web browser, unless `--no-open`. True if it opened.
fn open_page(sys: &dyn System, args: &Args, html_path: &Path) -> bool {
    // The setupcheck that started the "get ready" script was told not to open pages.
    if args.no_open || sys.env(NO_OPEN).as_deref() == Some("1") {
        return false;
    }
    let Some((program, browser_args)) =
        crate::platform::browser_command(sys.os(), &shown(html_path))
    else {
        return false;
    };
    let a: Vec<&str> = browser_args.iter().map(|s| s.as_str()).collect();
    // Explorer on Windows reports failure even when it opened the page.
    sys.run(program, &a)
        .is_some_and(|o| o.success || sys.os() == crate::system::OsKind::Windows)
}

/// The script that can be offered: (path, file name, folder, command to start it).
fn script_to_offer(sys: &dyn System, report: &Report) -> Option<(String, String, String, String)> {
    let sc = report.script.as_ref()?;
    if sc.status != "script" || sc.steps.is_empty() {
        return None;
    }
    let path = sc.file_path.clone()?;
    // cmd.exe would read %...% in the path as a setting even inside quotes.
    if sys.os() == crate::system::OsKind::Windows && path.contains('%') {
        return None;
    }
    let name = sc.file_name.clone().unwrap_or_default();
    let folder = crate::platform::parent_of(sys.os(), &path).unwrap_or_default();
    Some((
        path,
        name,
        folder,
        sc.start_command.clone().unwrap_or_default(),
    ))
}

/// The words shown before the one start question, from the same plan as the script.
fn offer_lines(report: &Report) -> Vec<String> {
    let os = report.computer.system;
    let plan = crate::script::plan(report);
    let mut v = vec![
        String::new(),
        format!(
            "This computer is not ready for {} yet. setupcheck can get it ready now, in this window.",
            report.app.name
        ),
    ];
    v.extend(crate::script::step_list_lines(&plan, os));
    if let Some(figures) = &report.disk_low {
        v.push(crate::script::low_room_warning(figures));
    }
    v
}

/// Offer the get-ready steps and, on Enter, run the script in this window.
/// `None` when the person said no; otherwise the script's exit code (`None` inside
/// when it could not be started).
fn get_ready_now(
    sys: &dyn System,
    report: &Report,
    path: &str,
    out: &Path,
    no_open: bool,
    warning: Option<&str>,
    trust: &mut dyn FnMut(&str) -> bool,
) -> Option<Option<i32>> {
    // The trust question for an app file from elsewhere comes first.
    if let Some(w) = warning {
        if !trust(w) {
            return None;
        }
    }
    for line in offer_lines(report) {
        sys.say(&line);
    }
    let key = enter_key(sys.os());
    if !sys.ask_start(&format!(
        "Press {key} to start, or type no and press {key} to stop here"
    )) {
        return None;
    }
    sys.say("");
    sys.say("Starting. Each step is shown as it goes.");
    let (program, args) = crate::script::checker_start(sys.os(), path);
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let dir = std::fs::canonicalize(out).unwrap_or_else(|_| out.to_path_buf());
    let mut env = vec![(
        crate::script::STARTED_BY_CHECKER.to_string(),
        "1".to_string(),
    )];
    if no_open {
        env.push((NO_OPEN.to_string(), "1".to_string()));
    }
    Some(sys.run_attached(&dir, program, &a, &env))
}

fn start_later_words(os: crate::system::OsKind, name: &str, folder: &str, cmd: &str) -> String {
    match os {
        crate::system::OsKind::Windows => format!("You can start the same steps later: open the folder {folder} in File Explorer and double-click the file \"{name}\"."),
        crate::system::OsKind::Macos => format!("You can start the same steps later: open the folder {folder} in Finder and double-click the file \"{name}\"."),
        _ => format!("You can start the same steps later: open a terminal window, paste this command and press Enter: {cmd}"),
    }
}

/// The last line after the get-ready steps have run.
fn after_steps_line(opened: bool, page: &str) -> String {
    if opened {
        "What to do next: the results page from the last check has opened in your web browser. If it lists anything still to do, the top of the page says what.".into()
    } else {
        format!("What to do next: open the results page from the last check in your web browser. If it lists anything still to do, the top of the page says what. The page is the file {page}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(v: &[&str]) -> Result<Args, String> {
        parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn parses_the_three_ways_to_give_an_app_file() {
        assert_eq!(
            p(&["apps/x.toml"]).unwrap().source,
            Some(Source::Path("apps/x.toml".into()))
        );
        assert_eq!(
            p(&["--app", "x"]).unwrap().source,
            Some(Source::Name("x".into()))
        );
        assert_eq!(
            p(&["--url", "https://github.com/a"]).unwrap().source,
            Some(Source::Url("https://github.com/a".into()))
        );
        assert_eq!(p(&[]).unwrap().source, None);
    }

    #[test]
    fn flags_and_errors() {
        let a = p(&["--app", "x", "--fix", "--deep", "--no-open", "--out", "r"]).unwrap();
        assert!(a.fix && a.deep && a.no_open);
        assert_eq!(a.out, Some(PathBuf::from("r")));
        assert!(p(&["--app"]).is_err());
        assert!(p(&["--app", "x", "y.toml"]).is_err());
        assert!(p(&["--yes"]).is_err());
    }

    #[test]
    fn bad_app_file_exits_with_2() {
        let dir = std::env::temp_dir().join(format!("setupcheck-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("bad.toml");
        std::fs::write(&f, "format = 1\n[app]\nname = 3\n").unwrap();
        let s = crate::fake::FakeSystem::new(crate::system::OsKind::Linux);
        let code = run(
            &s,
            &[
                f.display().to_string(),
                "--no-open".into(),
                "--out".into(),
                dir.display().to_string(),
            ],
        );
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(code, 2);
    }

    #[test]
    fn exit_code_follows_readiness_and_results_are_written() {
        let dir = std::env::temp_dir().join(format!("setupcheck-test-ok-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("demo.toml");
        std::fs::write(&f, crate::appfile::SAMPLE).unwrap();
        let args = vec![
            f.display().to_string(),
            "--no-open".into(),
            "--out".into(),
            dir.display().to_string(),
        ];
        let mut healthy = crate::fake::healthy(crate::system::OsKind::Linux);
        healthy.cmd("apt-get --version", crate::fake::ok("apt 2.7\n"));
        assert_eq!(run(&healthy, &args), 0);
        let empty = crate::fake::FakeSystem::new(crate::system::OsKind::Macos);
        assert_eq!(run(&empty, &args), 1);
        assert!(dir.join("demo-setup-check.html").is_file());
        assert!(dir.join("demo-setup-check.json").is_file());
        assert!(!dir.join("demo-install-log.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn fix_asks_then_rechecks_and_writes_a_record() {
        let dir = std::env::temp_dir().join(format!("setupcheck-test-fix-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("demo.toml");
        std::fs::write(&f, crate::appfile::SAMPLE).unwrap();
        let mut s = crate::fake::healthy(crate::system::OsKind::Macos);
        s.commands.remove("node --version");
        s.after_install.insert(
            "brew install node".into(),
            vec![("node --version".into(), crate::fake::ok("v24.13.0\n"))],
        );
        s.answer(true);
        let args = vec![
            f.display().to_string(),
            "--fix".into(),
            "--no-open".into(),
            "--out".into(),
            dir.display().to_string(),
        ];
        assert_eq!(run(&s, &args), 0);
        assert_eq!(
            *s.ran_visible.borrow(),
            vec!["brew install node".to_string()]
        );
        let log = std::fs::read_to_string(dir.join("demo-install-log.txt")).unwrap();
        assert!(
            log.contains("ran \"brew install node\": It finished."),
            "{log}"
        );
        assert!(
            log.contains("After going through the items: Ready to build Demo"),
            "{log}"
        );
        let json = std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap();
        assert!(json.contains("\"headline\": \"Ready to build Demo\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deep_flag_adds_the_trial_build() {
        let dir = std::env::temp_dir().join(format!("setupcheck-test-deep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("demo.toml");
        std::fs::write(&f, crate::appfile::SAMPLE).unwrap();
        let mut s = crate::fake::healthy(crate::system::OsKind::Windows);
        add_checkout(&mut s, "C:\\Users\\sam\\Projects");
        s.cmd("cargo check -p demo --locked", crate::fake::ok(""));
        let args = vec![
            f.display().to_string(),
            "--deep".into(),
            "--source-folder".into(),
            "C:\\Users\\sam\\Projects".into(),
            "--no-open".into(),
            "--out".into(),
            dir.display().to_string(),
        ];
        assert_eq!(run(&s, &args), 0);
        let json = std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap();
        assert!(json.contains("\"deep_check_ran\": true"));
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let build = v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == "build")
            .unwrap();
        assert_eq!(build["items"][0]["status"], "ready");
        // The code in the person's folder is checked; nothing is downloaded again.
        assert!(s
            .ran
            .borrow()
            .iter()
            .any(|c| c == "cargo check -p demo --locked"));
        assert!(!s.ran.borrow().iter().any(|c| c.starts_with("git clone")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A download of the demo app in `folder`, linked to the app's repository.
    fn add_checkout(s: &mut crate::fake::FakeSystem, folder: &str) {
        let os = s.os;
        let target = crate::platform::join(os, folder, "demo");
        s.dir(folder, true);
        s.dir(&target, true);
        let cfg = crate::platform::join(os, &crate::platform::join(os, &target, ".git"), "config");
        s.files.insert(
            cfg,
            "[remote \"upstream\"]\n\turl = https://github.com/example/demo.git\n".into(),
        );
        let df = crate::fake::ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s1 500000000 100000000 400000000 20% /\n");
        s.cmd(&format!("df -Pk {folder}"), df);
    }

    #[test]
    fn the_assistant_message_is_on_the_page_in_a_file_in_the_json_and_in_the_closing_block() {
        use crate::system::OsKind;
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let dir = temp("assistant");
            let mut s = crate::fake::healthy(os);
            s.terminal = true;
            let folder = match os {
                OsKind::Windows => "C:\\Users\\sam\\Projects",
                OsKind::Macos => "/Users/sam/Projects",
                _ => "/home/sam/Projects",
            };
            add_checkout(&mut s, folder);
            s.cmd("apt-get --version", crate::fake::ok("apt 2.7.14 (amd64)\n"));
            // The code was built before: the computer is ready.
            let exe = match os {
                OsKind::Windows => "C:\\Users\\sam\\Projects\\demo\\target\\debug\\demo.exe",
                OsKind::Macos => "/Users/sam/Projects/demo/target/debug/demo",
                _ => "/home/sam/Projects/demo/target/debug/demo",
            };
            s.files.insert(exe.into(), String::new());
            s.cmd("cargo check -p demo --locked", crate::fake::ok(""));
            run_loaded(
                &s,
                &demo_args(&dir, &["--check-only", "--deep", "--source-folder", folder]),
                crate::appfile::SAMPLE,
                local_source(),
            );
            let file = dir.join("Message for your AI assistant - Demo.txt");
            let text = std::fs::read_to_string(&file).unwrap_or_else(|_| panic!("{os:?}"));
            assert!(text.starts_with("I want to help fix a problem in Demo"));
            let v = json_of(&dir);
            assert_eq!(v["assistant_message"].as_str().unwrap(), text);
            let page = std::fs::read_to_string(dir.join("demo-setup-check.html")).unwrap();
            assert!(page.contains("A message to give your AI assistant</p>"));
            assert!(page.contains(&crate::output::html::escape(
                "I want to help fix a problem in Demo"
            )));
            let said = s.said.borrow().join("\n");
            let path = shown(&file);
            assert!(
                said.contains(&format!("  The message for your AI assistant: {path}")),
                "{os:?}: {said}"
            );
            assert!(
                said.contains(&format!("and paste in the message from this file: {path}")),
                "{os:?}: {said}"
            );
            assert!(
                !said.contains("and choose this folder to work in: "),
                "{os:?}"
            );
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// Runs --fix and --deep for an app file fetched from `link`, answering the
    /// questions in `answers`. Returns the fake system and the results folder.
    fn fetched_run(link: &str, answers: &[bool], tag: &str) -> (crate::fake::FakeSystem, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("setupcheck-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = crate::fake::healthy(crate::system::OsKind::Macos);
        s.commands.remove("node --version");
        add_checkout(&mut s, "/Users/sam/Projects");
        s.cmd("cargo check -p demo --locked", crate::fake::ok(""));
        for a in answers {
            s.answer(*a);
        }
        let args = parse_args(&[
            "--fix".into(),
            "--deep".into(),
            "--source-folder".into(),
            "/Users/sam/Projects".into(),
            "--no-open".into(),
            "--out".into(),
            dir.display().to_string(),
        ])
        .unwrap();
        let source = AppFileSource {
            kind: SourceKind::Link,
            location: link.into(),
            warning: None,
        };
        run_loaded(&s, &args, crate::appfile::SAMPLE, source);
        (s, dir)
    }

    #[test]
    fn link_from_the_app_repository_gets_no_warning() {
        let (s, dir) = fetched_run(
            "https://raw.githubusercontent.com/example/demo/main/demo.toml",
            &[true],
            "same",
        );
        assert!(!s.questions.borrow().iter().any(|q| q.contains("trust")));
        assert_eq!(
            *s.ran_visible.borrow(),
            vec!["brew install node".to_string()]
        );
        assert!(s
            .ran
            .borrow()
            .iter()
            .any(|c| c == "cargo check -p demo --locked"));
        let json = std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap();
        assert!(json.contains("\"warning\": null"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn link_from_elsewhere_asks_once_and_goes_on_after_yes() {
        let (s, dir) = fetched_run(
            "https://raw.githubusercontent.com/someone/else/main/demo.toml",
            &[true, true],
            "yes",
        );
        let q = s.questions.borrow();
        assert!(q[0].contains("trust"), "{q:?}");
        assert_eq!(q.iter().filter(|x| x.contains("trust")).count(), 1);
        assert_eq!(
            *s.ran_visible.borrow(),
            vec!["brew install node".to_string()]
        );
        assert!(s
            .ran
            .borrow()
            .iter()
            .any(|c| c == "cargo check -p demo --locked"));
        let json = std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap();
        assert!(json.contains("does not come from Demo's own project on GitHub"));
        let page = std::fs::read_to_string(dir.join("demo-setup-check.html")).unwrap();
        assert!(page.contains("class=\"warning\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn link_from_elsewhere_with_no_runs_nothing() {
        let (s, dir) = fetched_run(
            "https://raw.githubusercontent.com/someone/else/main/demo.toml",
            &[false],
            "no",
        );
        assert_eq!(s.questions.borrow().len(), 1);
        assert!(s.ran_visible.borrow().is_empty());
        assert!(!s
            .ran
            .borrow()
            .iter()
            .any(|c| c.starts_with("git clone") || c.starts_with("cargo check")));
        let log = std::fs::read_to_string(dir.join("demo-install-log.txt")).unwrap();
        assert!(log.contains("nothing installed"), "{log}");
        let json = std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap();
        assert!(json.contains("\"deep_check_ran\": false"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn local_file_records_its_path_and_gets_no_warning() {
        let dir =
            std::env::temp_dir().join(format!("setupcheck-test-local-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("demo.toml");
        std::fs::write(&f, crate::appfile::SAMPLE).unwrap();
        let s = crate::fake::healthy(crate::system::OsKind::Linux);
        run(
            &s,
            &[
                f.display().to_string(),
                "--no-open".into(),
                "--out".into(),
                dir.display().to_string(),
            ],
        );
        let json = std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap();
        assert!(json.contains("\"kind\": \"local-file\""));
        assert!(json.contains("demo.toml"));
        assert!(json.contains("\"warning\": null"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn demo_args(dir: &Path, extra: &[&str]) -> Args {
        let mut v: Vec<String> = vec![
            "--no-open".into(),
            "--out".into(),
            dir.display().to_string(),
        ];
        v.extend(extra.iter().map(|s| s.to_string()));
        parse_args(&v).unwrap()
    }

    fn temp(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("setupcheck-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn local_source() -> AppFileSource {
        AppFileSource {
            kind: SourceKind::LocalFile,
            location: "/apps/demo.toml".into(),
            warning: None,
        }
    }

    fn json_of(dir: &Path) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap())
            .unwrap()
    }

    #[test]
    fn terminal_asks_for_the_folder_offers_the_default_and_saves_the_answer() {
        let want = [
            (
                crate::system::OsKind::Linux,
                "/home/sam/Projects",
                "/home/sam/.config/setupcheck/settings.toml",
            ),
            (
                crate::system::OsKind::Macos,
                "/Users/sam/Projects",
                "/Users/sam/Library/Application Support/setupcheck/settings.toml",
            ),
            (
                crate::system::OsKind::Windows,
                "C:\\Users\\sam\\Projects",
                "C:\\Users\\sam\\AppData\\Roaming\\setupcheck\\settings.toml",
            ),
        ];
        for (os, default, settings) in want {
            let dir = temp("ask");
            let mut s = crate::fake::healthy(os);
            s.terminal = true;
            s.text_answers.borrow_mut().push_back(String::new()); // Enter: take the default
            run_loaded(
                &s,
                &demo_args(&dir, &[]),
                crate::appfile::SAMPLE,
                local_source(),
            );
            assert!(
                s.questions.borrow()[0].contains("Which folder should Demo's source code go in?")
            );
            assert_eq!(json_of(&dir)["source_folder"], default, "{os:?}");
            let written = s.written.borrow();
            let saved: crate::settings::Settings =
                toml::from_str(written.get(settings).unwrap()).unwrap();
            assert_eq!(saved.source_folder.as_deref(), Some(default), "{os:?}");
            assert!(s
                .said
                .borrow()
                .iter()
                .any(|l| l.contains("saved for next time") && l.contains(settings)));
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn the_folder_question_names_the_three_ways_with_this_systems_key() {
        use crate::system::OsKind;
        let lines = |os, d: &str| folder_question_lines(os, "Demo", "demo", d);
        let intro = "Demo's code will be downloaded into a folder of its own, called demo, inside a folder you choose.";
        assert_eq!(
            lines(OsKind::Macos, "/Users/sam/Projects"),
            [
                "",
                intro,
                "The suggested folder is: /Users/sam/Projects",
                "There are three ways to choose:",
                "  - Press Return to use the suggested folder.",
                "  - Type the letter b and press Return to choose a folder in a window.",
                "  - Or drag a folder from a Finder window onto this window, then press Return.",
            ]
        );
        assert_eq!(
            lines(OsKind::Windows, "C:\\Users\\sam\\Projects"),
            [
                "",
                intro,
                "The suggested folder is: C:\\Users\\sam\\Projects",
                "There are three ways to choose:",
                "  - Press Enter to use the suggested folder.",
                "  - Type the letter b and press Enter to choose a folder in a window.",
                "  - Or drag a folder from a File Explorer window onto this window, then press Enter.",
            ]
        );
        assert_eq!(
            lines(OsKind::Linux, "/home/sam/Projects"),
            [
                "",
                intro,
                "The suggested folder is: /home/sam/Projects",
                "There are three ways to choose:",
                "  - Press Enter to use the suggested folder.",
                "  - Type the letter b and press Enter to choose a folder in a window.",
                "  - Or drag a folder from your file window onto this window, then press Enter.",
            ]
        );
        // With nothing to suggest, there is no Enter-for-the-default line.
        let none = lines(OsKind::Linux, "").join("\n");
        assert!(none.contains("There are two ways to choose:"));
        assert!(!none.contains("suggested"));
    }

    fn linux_with_window(zenity: Option<crate::system::CmdOutput>) -> crate::fake::FakeSystem {
        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.terminal = true;
        s.env.insert("DISPLAY".into(), ":0".into());
        s.env.insert("PATH".into(), "/usr/bin".into());
        if let Some(out) = zenity {
            s.files.insert("/usr/bin/zenity".into(), String::new());
            s.cmd(
                "zenity --file-selection --directory --title Choose the folder for the source code",
                out,
            );
        }
        s
    }

    #[test]
    fn b_opens_the_folder_window_and_its_choice_is_checked_like_a_typed_one() {
        let dir = temp("browse");
        let sams = "/home/sam/Sam's \"Projects\" & more";
        let s = linux_with_window(Some(crate::fake::ok(&format!("{sams}\n"))));
        s.text_answers.borrow_mut().push_back("b".into());
        run_loaded(
            &s,
            &demo_args(&dir, &["--check-only"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(json_of(&dir)["source_folder"], sams);
        let saved = s.written.borrow();
        let saved: crate::settings::Settings = toml::from_str(
            saved
                .get("/home/sam/.config/setupcheck/settings.toml")
                .unwrap(),
        )
        .unwrap();
        assert_eq!(saved.source_folder.as_deref(), Some(sams));

        // A folder chosen in the window goes through the same checks as a typed one.
        let s = linux_with_window(Some(crate::fake::ok("/home/sam/a\u{7}b\n")));
        for a in ["B", "/home/sam/Code"] {
            s.text_answers.borrow_mut().push_back(a.into());
        }
        run_loaded(
            &s,
            &demo_args(&dir, &["--check-only"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(json_of(&dir)["source_folder"], "/home/sam/Code");
        assert_eq!(s.questions.borrow().len(), 2);
        assert!(s
            .said
            .borrow()
            .iter()
            .any(|l| l.contains("control character")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn closing_the_folder_window_is_not_one_of_the_three_tries() {
        let dir = temp("cancel");
        let s = linux_with_window(Some(crate::fake::fail("")));
        // Four closed windows, then a refused answer, then a good one.
        for a in ["b", "b", "b", "b", "a\u{7}b", "/home/sam/Code"] {
            s.text_answers.borrow_mut().push_back(a.into());
        }
        let code = run_loaded(
            &s,
            &demo_args(&dir, &["--check-only"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_ne!(code, 2);
        assert_eq!(json_of(&dir)["source_folder"], "/home/sam/Code");
        let said = s.said.borrow();
        assert_eq!(
            said.iter()
                .filter(|l| *l
                    == "The folder window was closed without choosing a folder. You can type b and press Enter to open it again.")
                .count(),
            4
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_folder_window_says_so_and_a_dragged_folder_is_taken() {
        let dir = temp("nowindow");
        let sams = "/home/sam/Sam's \"Projects\" & more";
        let s = linux_with_window(None); // no zenity, no kdialog
        for a in ["b", r#"'/home/sam/Sam'\''s "Projects" & more' "#] {
            s.text_answers.borrow_mut().push_back(a.into());
        }
        run_loaded(
            &s,
            &demo_args(&dir, &["--check-only"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert!(s.said.borrow().iter().any(|l| l
            == "This computer has no folder window that setupcheck can open. Instead, drag a folder onto this window, or type the folder's full path, then press Enter."));
        assert_eq!(json_of(&dir)["source_folder"], sams);
        // macOS Terminal's form of a dragged folder.
        let mut s = crate::fake::healthy(crate::system::OsKind::Macos);
        s.terminal = true;
        s.text_answers
            .borrow_mut()
            .push_back(r#"/Users/sam/Sam\'s\ \"Projects\"\ \&\ more "#.into());
        run_loaded(
            &s,
            &demo_args(&dir, &["--check-only"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(
            json_of(&dir)["source_folder"],
            "/Users/sam/Sam's \"Projects\" & more"
        );
        // Windows: a dragged folder in double quotes; backslashes stay.
        let mut s = crate::fake::healthy(crate::system::OsKind::Windows);
        s.terminal = true;
        s.text_answers
            .borrow_mut()
            .push_back(r#""C:\Users\sam\Sam's Projects & more""#.into());
        run_loaded(
            &s,
            &demo_args(&dir, &["--check-only"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(
            json_of(&dir)["source_folder"],
            r"C:\Users\sam\Sam's Projects & more"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn folder_with_quote_marks_is_safe_in_terminal_page_json_and_check_again() {
        use crate::system::OsKind;
        for (os, folder, cd) in [
            (
                OsKind::Linux,
                "/home/sam/Sam's \"Projects\" & more",
                r#"cd '/home/sam/Sam'\''s "Projects" & more'"#,
            ),
            (
                OsKind::Macos,
                "/Users/sam/Sam's \"Projects\" & more",
                r#"cd '/Users/sam/Sam'\''s "Projects" & more'"#,
            ),
            (
                OsKind::Windows,
                r"C:\Users\sam\Sam's Projects & more",
                r#"cd "C:\Users\sam\Sam's Projects & more""#,
            ),
        ] {
            let dir = temp("sams");
            let s = crate::fake::healthy(os);
            run_loaded(
                &s,
                &demo_args(&dir, &["--check-only", "--source-folder", folder]),
                crate::appfile::SAMPLE,
                local_source(),
            );
            let quoted = &cd[3..];
            // Terminal.
            let report = crate::checks::run_checks(
                &s,
                &crate::appfile::parse(crate::appfile::SAMPLE).unwrap(),
                &crate::checks::Options {
                    source_folder: Some(folder.into()),
                    check_again: whole_command(
                        &s,
                        &[
                            "/apps/demo.toml".into(),
                            "--source-folder".into(),
                            folder.into(),
                        ],
                    ),
                    ..crate::checks::Options::default()
                },
            );
            let shown = crate::output::terminal::render(&report);
            assert!(shown.contains(&format!("      {cd}\n")), "{os:?}: {shown}");
            assert!(
                shown.contains(&format!("--source-folder {}", &cd[3..])),
                "{os:?}: {shown}"
            );
            // JSON: the same text, read back exactly.
            let json = std::fs::read_to_string(dir.join("demo-setup-check.json")).unwrap();
            let v: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert_eq!(v["source_folder"], folder);
            let inside = |t: &str| {
                let e = serde_json::to_string(t).unwrap();
                e[1..e.len() - 1].to_string()
            };
            assert!(json.contains(&inside(cd)), "{os:?}");
            let again = format!("--source-folder {quoted}");
            assert!(json.contains(&inside(&again)), "{os:?}");
            // Page: the command is escaped for HTML, so the browser shows it unchanged.
            let html = std::fs::read_to_string(dir.join("demo-setup-check.html")).unwrap();
            assert!(html.contains(&crate::output::html::escape(cd)), "{os:?}");
            assert!(
                html.contains(&crate::output::html::escape(&again)),
                "{os:?}"
            );
            assert!(!html.contains(folder));
            // The check-again command built for the terminal quotes it the same way.
            assert!(
                whole_command(&s, &["--source-folder".into(), folder.into()]).ends_with(&again)
            );
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn the_free_space_of_the_chosen_folder_is_said_at_once() {
        let dir = temp("space");
        let s = crate::fake::healthy(crate::system::OsKind::Linux);
        run_loaded(
            &s,
            &demo_args(
                &dir,
                &["--check-only", "--source-folder", "/home/sam/Projects"],
            ),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert!(s
            .said
            .borrow()
            .contains(&"The drive of /home/sam/Projects has 410 GB free.".to_string()));
        let html = std::fs::read_to_string(dir.join("demo-setup-check.html")).unwrap();
        assert!(html.contains("Its drive has 410 GB free."));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn remembered_folder_is_the_default_and_is_used_without_a_terminal() {
        let dir = temp("remember");
        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.files.insert(
            "/home/sam/.config/setupcheck/settings.toml".into(),
            "source_folder = \"/data/code\"\n".into(),
        );
        // No terminal: the remembered folder is used, nothing is asked.
        run_loaded(
            &s,
            &demo_args(&dir, &[]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert!(s.questions.borrow().is_empty());
        assert_eq!(json_of(&dir)["source_folder"], "/data/code");
        // Terminal: it is offered as the default.
        s.terminal = true;
        run_loaded(
            &s,
            &demo_args(&dir, &["--check-only"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(json_of(&dir)["source_folder"], "/data/code");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn source_folder_option_asks_nothing_and_saves_nothing() {
        for os in [
            crate::system::OsKind::Linux,
            crate::system::OsKind::Macos,
            crate::system::OsKind::Windows,
        ] {
            let dir = temp("option");
            let mut s = crate::fake::healthy(os);
            s.terminal = true;
            let folder = if os == crate::system::OsKind::Windows {
                "D:\\Src"
            } else {
                "/srv/src"
            };
            run_loaded(
                &s,
                &demo_args(&dir, &["--check-only", "--source-folder", folder]),
                crate::appfile::SAMPLE,
                local_source(),
            );
            assert!(s.questions.borrow().is_empty(), "{os:?}");
            assert!(s.written.borrow().is_empty());
            assert_eq!(json_of(&dir)["source_folder"], folder);
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn no_terminal_and_nothing_remembered_skips_the_source_steps() {
        let dir = temp("noterm");
        let s = crate::fake::healthy(crate::system::OsKind::Macos);
        run_loaded(
            &s,
            &demo_args(&dir, &[]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        let v = json_of(&dir);
        assert!(v["source_folder"].is_null());
        let source_group = v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == "source")
            .unwrap();
        assert_eq!(source_group["items"][0]["status"], "needs-attention");
        assert!(s.questions.borrow().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn check_only_or_no_terminal_never_offers_or_runs_anything() {
        for (os, terminal, extra) in [
            (crate::system::OsKind::Linux, true, vec!["--check-only"]),
            (
                crate::system::OsKind::Linux,
                true,
                vec!["--fix", "--check-only"],
            ),
            (crate::system::OsKind::Windows, true, vec!["--check-only"]),
            (crate::system::OsKind::Macos, true, vec!["--check-only"]),
            (crate::system::OsKind::Macos, false, vec![]),
            (crate::system::OsKind::Windows, false, vec![]),
        ] {
            let dir = temp("never-offer");
            let mut s = crate::fake::healthy(os);
            s.terminal = terminal;
            s.commands.remove("trunk --version");
            for _ in 0..5 {
                s.answer(true); // would say yes to anything asked
            }
            let folder = if os == crate::system::OsKind::Windows {
                "C:\\Src"
            } else {
                "/home/sam/Projects"
            };
            let mut e = extra.clone();
            e.extend(["--source-folder", folder]);
            run_loaded(
                &s,
                &demo_args(&dir, &e),
                crate::appfile::SAMPLE,
                local_source(),
            );
            assert!(
                s.questions.borrow().is_empty(),
                "{os:?} asked {:?}",
                s.questions.borrow()
            );
            assert!(s.ran_visible.borrow().is_empty());
            assert!(s.attached.borrow().is_empty());
            assert!(!dir.join("demo-install-log.txt").exists());
            std::fs::remove_dir_all(&dir).unwrap();
        }
        // --check-only wins over --fix: nothing is offered (checked above).
        assert!(p(&["--fix", "--check-only"]).unwrap().check_only);
    }

    /// A computer missing one tool, started by a person in a terminal, with the
    /// browser able to open the page. Returns the system and the results folder.
    fn offer_setup(
        os: crate::system::OsKind,
        tag: &str,
    ) -> (crate::fake::FakeSystem, PathBuf, Args) {
        let dir = temp(tag);
        let mut s = crate::fake::healthy(os);
        s.terminal = true;
        s.commands.remove("trunk --version");
        for b in ["xdg-open ", "open ", "explorer "] {
            s.prefix_commands.push((b.into(), crate::fake::ok("")));
        }
        let folder = if os == crate::system::OsKind::Windows {
            "C:\\Users\\sam\\Projects"
        } else {
            "/home/sam/Projects"
        };
        let args = parse_args(&[
            "--out".into(),
            dir.display().to_string(),
            "--source-folder".into(),
            folder.into(),
        ])
        .unwrap();
        (s, dir, args)
    }

    /// The closing block: from its opening line of dashes to the end of what was
    /// said, which must be its closing line of dashes.
    fn closing_of(said: &[String]) -> Vec<String> {
        assert_eq!(
            said.last().map(String::as_str),
            Some(crate::closing::RULE),
            "{said:?}"
        );
        let rules: Vec<usize> = said
            .iter()
            .enumerate()
            .filter(|(_, l)| *l == crate::closing::RULE)
            .map(|(i, _)| i)
            .collect();
        said[rules[rules.len() - 2]..].to_vec()
    }

    fn pages_opened(s: &crate::fake::FakeSystem) -> usize {
        s.ran
            .borrow()
            .iter()
            .filter(|c| c.contains("demo-setup-check.html"))
            .count()
    }

    #[test]
    fn enter_runs_the_one_script_with_the_signal_and_opens_the_final_page_once() {
        use crate::system::OsKind;
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let (mut s, dir, args) = offer_setup(os, "offer-yes");
            s.attached_code = Some(0);
            s.text_answers.borrow_mut().push_back(String::new()); // Enter
            let code = run_loaded(&s, &args, crate::appfile::SAMPLE, local_source());
            assert_eq!(code, 0, "{os:?}");
            let v = json_of(&dir);
            let script = v["script"]["file_path"].as_str().unwrap().to_string();
            let folder = shown(&dir);
            let want = match os {
                OsKind::Windows => {
                    format!("SETUPCHECK_STARTED_BY_CHECKER=1 cmd /D /C call {script}")
                }
                _ => format!("SETUPCHECK_STARTED_BY_CHECKER=1 bash {script}"),
            };
            assert_eq!(s.attached.borrow().as_slice(), [(folder, want)], "{os:?}");
            assert!(s.ran_visible.borrow().is_empty());
            assert!(s.ran_visible_in.borrow().is_empty());
            // One question, asked once; the offer lists the steps as the script does.
            let key = if os == OsKind::Macos {
                "Return"
            } else {
                "Enter"
            };
            assert_eq!(
                s.questions.borrow().as_slice(),
                [format!(
                    "Press {key} to start, or type no and press {key} to stop here"
                )]
            );
            let said = s.said.borrow().clone();
            assert!(said.contains(&"This computer is not ready for Demo yet. setupcheck can get it ready now, in this window.".to_string()));
            let script_text = std::fs::read_to_string(&script).unwrap();
            let first = said
                .iter()
                .position(|l| l.starts_with("It will do these"))
                .unwrap();
            for line in said[first..].iter().take_while(|l| !l.is_empty()) {
                let q = if os == OsKind::Windows {
                    crate::script::ps_quote(line).unwrap()
                } else {
                    crate::script::bash_quote(line).unwrap()
                };
                assert!(script_text.contains(&q), "{os:?}: {line}");
            }
            // The script's own last check opens the page; setupcheck opens none.
            assert_eq!(pages_opened(&s), 0, "{os:?}");
            let block = closing_of(&said);
            assert_eq!(
                block[1],
                crate::closing::first_line(crate::closing::Ending::Ready, "Demo"),
                "{os:?}"
            );
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn choosing_not_to_download_is_not_a_failure() {
        let (mut s, dir, args) = offer_setup(crate::system::OsKind::Linux, "offer-nodl");
        s.attached_code = Some(4);
        s.text_answers.borrow_mut().push_back(String::new());
        run_loaded(&s, &args, crate::appfile::SAMPLE, local_source());
        let said = s.said.borrow();
        assert!(said.iter().any(|l| l == "You chose not to download Demo's code now. Everything before that is done and kept. When you are ready, start setupcheck again: it carries on from here."));
        assert!(!said.iter().any(|l| l.contains("did not work")));
        // The script's own last check has opened the page.
        assert_eq!(pages_opened(&s), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_open_is_passed_on_to_the_scripts_last_check() {
        let (mut s, dir, mut args) = offer_setup(crate::system::OsKind::Linux, "offer-noopen");
        args.no_open = true;
        s.attached_code = Some(1);
        s.text_answers.borrow_mut().push_back(String::new());
        run_loaded(&s, &args, crate::appfile::SAMPLE, local_source());
        assert!(s.attached.borrow()[0]
            .1
            .starts_with("SETUPCHECK_STARTED_BY_CHECKER=1 SETUPCHECK_NO_OPEN=1 bash "));
        assert_eq!(pages_opened(&s), 0);
        // And the check started by the script honours it.
        let (mut inner, dir2, mut a2) = offer_setup(crate::system::OsKind::Linux, "inner-noopen");
        inner.env.insert(NO_OPEN.into(), "1".into());
        a2.check_only = true;
        run_loaded(&inner, &a2, crate::appfile::SAMPLE, local_source());
        assert_eq!(pages_opened(&inner), 0);
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&dir2).unwrap();
    }

    fn set_home_free(s: &mut crate::fake::FakeSystem, os: crate::system::OsKind, gb: f64) {
        use crate::system::OsKind;
        let kb = (gb * 1e9 / 1024.0) as u64;
        let df = |home: &str| {
            (
                format!("df -Pk {home}"),
                crate::fake::ok(&format!("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 900000000 1000 {kb} 20% /\n")),
            )
        };
        let (k, v) = match os {
            OsKind::Linux => df("/home/sam"),
            OsKind::Macos => df("/Users/sam"),
            _ => (
                "powershell -NoProfile -NonInteractive -Command (Get-PSDrive -Name C).Free"
                    .to_string(),
                crate::fake::ok(&format!("{}\r\n", (gb * 1e9) as u64)),
            ),
        };
        s.cmd(&k, v);
    }

    #[test]
    fn low_disk_space_is_warned_above_the_question_and_too_little_stops_the_offer() {
        use crate::system::OsKind;
        let text = crate::appfile::SAMPLE.replace("disk_gb = 10\n", "");
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            // 6 GB: the offer comes, with the warning just above the question.
            let (mut s, dir, args) = offer_setup(os, "low-room");
            set_home_free(&mut s, os, 6.0);
            run_loaded(&s, &args, &text, local_source());
            let said = s.said.borrow().clone();
            // The folder used by `offer_setup`. (On the fake Mac it is not on any
            // drive, so the warning names the home folder's drive there.)
            let home = if os == OsKind::Windows {
                "C:\\Users\\sam\\Projects"
            } else {
                "/home/sam/Projects"
            };
            let warn = said
                .iter()
                .position(|l| {
                    l.starts_with(
                        "Warning: there may not be enough disk space: 6.0 GB free on the drive of ",
                    )
                })
                .unwrap_or_else(|| panic!("{os:?}: {said:?}"));
            assert!(said[warn].ends_with(". The app's code, Rust and the build together commonly need several GB, and a build that runs out of room stops part-way."));
            assert!(
                said[warn].contains(home) || os == OsKind::Macos,
                "{}",
                said[warn]
            );
            let normal = said
                .iter()
                .position(|l| l.starts_with("Some steps take a long time"))
                .unwrap();
            assert!(normal < warn);
            assert_eq!(s.questions.borrow().len(), 1, "{os:?}");
            std::fs::remove_dir_all(&dir).unwrap();

            // 2 GB: no offer; it says why and what to do.
            let (mut s, dir, args) = offer_setup(os, "no-room");
            set_home_free(&mut s, os, 2.0);
            s.text_answers.borrow_mut().push_back(String::new()); // would be Enter
            run_loaded(&s, &args, &text, local_source());
            assert!(s.questions.borrow().is_empty(), "{os:?}");
            assert!(s.attached.borrow().is_empty());
            let said = s.said.borrow();
            assert!(said.iter().any(|l| l.starts_with("setupcheck will not start the steps: there is not enough disk space (2.0 GB free on the drive of ")), "{os:?}: {said:?}");
            assert!(said
                .iter()
                .any(|l| l.starts_with("  3. On a virtual machine: give it a bigger disk")));
            assert!(said.iter().any(|l| l == "Then start setupcheck again."));
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn every_run_by_a_person_ends_with_the_closing_block() {
        use crate::closing::{first_line, Ending};
        use crate::system::OsKind;
        let no_figure = crate::appfile::SAMPLE.replace("disk_gb = 10\n", "");
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            // (what happens, the ending it must report)
            let cases: Vec<(&str, Ending)> = vec![
                ("built", Ending::BuiltNow),
                ("ready", Ending::Ready),
                ("no-download", Ending::NoDownload),
                ("said-no", Ending::SaidNo),
                ("failed", Ending::StepFailed),
                ("disk", Ending::DiskTooLow),
                ("check-only", Ending::ThingsToDo),
            ];
            for (case, want) in cases {
                let (mut s, dir, mut args) = offer_setup(os, &format!("end-{case}"));
                let mut text = crate::appfile::SAMPLE.to_string();
                match case {
                    "built" => s.attached_code = Some(20),
                    "ready" => s.attached_code = Some(0),
                    "no-download" => s.attached_code = Some(4),
                    "failed" => s.attached_code = Some(3),
                    "disk" => {
                        set_home_free(&mut s, os, 2.0);
                        text = no_figure.clone();
                    }
                    "check-only" => args.check_only = true,
                    _ => {}
                }
                s.text_answers.borrow_mut().push_back(if case == "said-no" {
                    "no".into()
                } else {
                    String::new()
                });
                run_loaded(&s, &args, &text, local_source());
                let said = s.said.borrow().clone();
                let block = closing_of(&said);
                assert_eq!(block[1], first_line(want, "Demo"), "{os:?} {case}");
                let joined = block.join("\n");
                let page = shown(&dir.join("demo-setup-check.html"));
                assert!(
                    joined.contains(&format!("  The results page: {page}")),
                    "{os:?} {case}"
                );
                // The built app is named only after a build that worked.
                assert_eq!(
                    joined.contains("  The built app: "),
                    case == "built",
                    "{os:?} {case}: {joined}"
                );
                if case == "built" {
                    let exe = if os == OsKind::Windows {
                        "C:\\Users\\sam\\Projects\\demo\\target\\debug\\demo.exe"
                    } else {
                        "/home/sam/Projects/demo/target/debug/demo"
                    };
                    assert!(
                        joined.contains(&format!("  The built app: {exe}")),
                        "{joined}"
                    );
                }
                // The record of the script's run, when the script ran.
                assert_eq!(
                    joined.contains("  The record of this run: "),
                    matches!(case, "built" | "ready" | "no-download" | "failed"),
                    "{os:?} {case}"
                );
                std::fs::remove_dir_all(&dir).unwrap();
            }
        }
    }

    #[test]
    fn no_runs_nothing_and_says_how_to_start_later() {
        use crate::system::OsKind;
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let (s, dir, args) = offer_setup(os, "offer-no");
            s.text_answers.borrow_mut().push_back("no".into());
            run_loaded(&s, &args, crate::appfile::SAMPLE, local_source());
            assert!(s.attached.borrow().is_empty(), "{os:?}");
            assert!(s.ran_visible.borrow().is_empty());
            let said = s.said.borrow();
            assert!(said.contains(&"Nothing was changed.".to_string()));
            let v = json_of(&dir);
            let name = v["script"]["file_name"].as_str().unwrap();
            let later = said
                .iter()
                .find(|l| l.starts_with("You can start the same steps later"))
                .unwrap();
            match os {
                OsKind::Linux => assert!(later.contains("bash "), "{later}"),
                OsKind::Macos => assert!(
                    later.contains("in Finder and double-click the file") && later.contains(name)
                ),
                _ => assert!(
                    later.contains("in File Explorer and double-click the file")
                        && later.contains(name)
                ),
            }
            assert_eq!(pages_opened(&s), 1);
            // The end of input is a no too.
            let (s2, dir2, args2) = offer_setup(os, "offer-eof");
            run_loaded(&s2, &args2, crate::appfile::SAMPLE, local_source());
            assert!(s2.attached.borrow().is_empty());
            std::fs::remove_dir_all(&dir).unwrap();
            std::fs::remove_dir_all(&dir2).unwrap();
        }
    }

    #[test]
    fn a_failed_step_is_checked_again_and_one_page_opens() {
        let (mut s, dir, args) = offer_setup(crate::system::OsKind::Linux, "offer-fail");
        s.attached_code = Some(3);
        s.text_answers.borrow_mut().push_back("yes".into());
        run_loaded(&s, &args, crate::appfile::SAMPLE, local_source());
        assert_eq!(s.attached.borrow().len(), 1);
        let said = s.said.borrow();
        assert!(said.iter().any(|l| l == "A step did not work, so the steps stopped there. Everything before it is done and kept. The message just above says which step, and where its log file is."));
        assert!(said
            .iter()
            .any(|l| l.starts_with("setupcheck is checking this computer again")));
        assert_eq!(pages_opened(&s), 1);
        let block = closing_of(&said);
        assert_eq!(
            block[1],
            crate::closing::first_line(crate::closing::Ending::StepFailed, "Demo")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_check_started_by_the_script_asks_nothing_and_leaves_the_last_line() {
        let (mut s, dir, mut args) = offer_setup(crate::system::OsKind::Linux, "offer-inner");
        s.env
            .insert(crate::script::STARTED_BY_CHECKER.into(), "1".into());
        args.check_only = true;
        args.no_open = true;
        let said_before = s.said.borrow().len();
        run_loaded(&s, &args, crate::appfile::SAMPLE, local_source());
        assert!(s.questions.borrow().is_empty());
        assert!(s.attached.borrow().is_empty());
        assert_eq!(pages_opened(&s), 0);
        assert!(!s.said.borrow()[said_before..]
            .iter()
            .any(|l| l.starts_with("What to do next")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_app_file_from_elsewhere_is_trusted_first() {
        let (s, dir, args) = offer_setup(crate::system::OsKind::Linux, "offer-trust");
        s.answer(false); // does not trust the app file
        let source = AppFileSource {
            kind: SourceKind::Link,
            location: "https://raw.githubusercontent.com/someone/else/main/demo.toml".into(),
            warning: None,
        };
        run_loaded(&s, &args, crate::appfile::SAMPLE, source);
        assert!(s.attached.borrow().is_empty());
        assert!(s.questions.borrow().iter().all(|q| !q.contains("to start")));
        assert!(s
            .said
            .borrow()
            .contains(&"Nothing was changed.".to_string()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_last_line_says_what_to_do_next() {
        let dir = temp("what-next");
        let page = shown(&dir.join("demo-setup-check.html"));
        // Things to do, page not opened (--no-open): where the page is.
        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.commands.remove("trunk --version");
        run_loaded(
            &s,
            &demo_args(&dir, &["--source-folder", "/home/sam/Projects"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(
            s.said.borrow().last().unwrap(),
            &format!("What to do next: open the results page in your web browser and do what the top of that page says. The page is the file {page}")
        );
        // Things to do, page opened in the browser.
        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.commands.remove("trunk --version");
        s.prefix_commands
            .push(("xdg-open ".into(), crate::fake::ok("")));
        let args = parse_args(&[
            "--out".into(),
            dir.display().to_string(),
            "--source-folder".into(),
            "/home/sam/Projects".into(),
        ])
        .unwrap();
        run_loaded(&s, &args, crate::appfile::SAMPLE, local_source());
        assert_eq!(
            s.said.borrow().last().unwrap(),
            "What to do next: the results page has opened in your web browser. Do what the top of that page says."
        );
        std::fs::remove_dir_all(&dir).unwrap();
        // Nothing to do.
        let mut r = crate::checks::run_checks(
            &s,
            &crate::appfile::parse(crate::appfile::SAMPLE).unwrap(),
            &crate::checks::Options::default(),
        );
        r.next_steps.clear();
        assert_eq!(
            what_next(&r, true, "x"),
            "This computer is ready for Demo. Nothing more is needed."
        );
    }

    #[test]
    fn fetched_file_from_elsewhere_guards_the_download_too() {
        let dir = temp("trust-dl");
        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.answer(false); // do not trust
        let args = demo_args(&dir, &["--fix", "--source-folder", "/home/sam/Projects"]);
        let source = AppFileSource {
            kind: SourceKind::Link,
            location: "https://raw.githubusercontent.com/someone/else/main/demo.toml".into(),
            warning: None,
        };
        s.terminal = false;
        run_loaded(&s, &args, crate::appfile::SAMPLE, source);
        assert!(s.ran_visible.borrow().is_empty());
        assert!(s.ran_visible_in.borrow().is_empty());
        assert!(s.made_dirs.borrow().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn chooser_lists_apps_by_name_and_returns_the_choice() {
        let dir = temp("choose");
        let a = dir.join("a.toml");
        let b = dir.join("b.toml");
        let bad = dir.join("bad.toml");
        std::fs::write(&a, crate::appfile::SAMPLE).unwrap();
        std::fs::write(
            &b,
            crate::appfile::SAMPLE.replace("name = \"Demo\"", "name = \"Other\""),
        )
        .unwrap();
        std::fs::write(&bad, "format = 1").unwrap();
        let files = vec![a.clone(), bad.clone(), b.clone()];
        let s = crate::fake::FakeSystem::new(crate::system::OsKind::Linux);
        s.text_answers.borrow_mut().push_back("2".into());
        assert_eq!(choose_app(&s, &files).unwrap(), b);
        let said = s.said.borrow();
        assert!(said.iter().any(|l| l == "  1. Demo — A demo app."));
        assert!(said.iter().any(|l| l.starts_with("  2. Other")));
        assert!(said.iter().any(|l| l.contains("bad.toml")));
        drop(said);
        s.text_answers.borrow_mut().push_back("9".into());
        assert!(choose_app(&s, &files).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn default_results_folder_is_per_app_file() {
        let src = AppFileSource {
            kind: SourceKind::LocalFile,
            location: "/x/apps/artcraft.toml".into(),
            warning: None,
        };
        assert_eq!(app_file_name(&src).as_deref(), Some("artcraft"));
        let url = AppFileSource {
            kind: SourceKind::Link,
            location: "https://raw.githubusercontent.com/o/r/main/apps/vector craft.toml".into(),
            warning: None,
        };
        assert_eq!(app_file_name(&url).as_deref(), Some("vector-craft"));
    }

    #[test]
    fn chooser_asks_again_after_a_wrong_answer_and_stops_after_three() {
        let dir = temp("choose-again");
        let a = dir.join("a.toml");
        std::fs::write(&a, crate::appfile::SAMPLE).unwrap();
        let files = vec![a.clone()];
        let s = crate::fake::FakeSystem::new(crate::system::OsKind::Macos);
        for answer in ["two", "", "1"] {
            s.text_answers.borrow_mut().push_back(answer.into());
        }
        assert_eq!(choose_app(&s, &files).unwrap(), a);
        assert_eq!(s.questions.borrow().len(), 3);
        assert!(s
            .said
            .borrow()
            .iter()
            .any(|l| l.contains("Type only the number")));
        for answer in ["x", "9", "0"] {
            s.text_answers.borrow_mut().push_back(answer.into());
        }
        let e = choose_app(&s, &files).unwrap_err();
        assert!(e.contains("three tries"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refused_folder_is_asked_again_then_stops_plainly() {
        let dir = temp("folder-again");
        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.terminal = true;
        for answer in ["a\u{7}b", "/home/sam/Code"] {
            s.text_answers.borrow_mut().push_back(answer.into());
        }
        s.answer(false);
        run_loaded(
            &s,
            &demo_args(&dir, &[]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(json_of(&dir)["source_folder"], "/home/sam/Code");
        assert!(s
            .said
            .borrow()
            .iter()
            .any(|l| l.contains("control character") && l.contains("type b and press Enter")));

        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.terminal = true;
        for answer in ["a\u{7}b", "c\u{7}d", "e\u{7}f"] {
            s.text_answers.borrow_mut().push_back(answer.into());
        }
        let code = run_loaded(
            &s,
            &demo_args(&dir, &[]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(code, 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn started_with_no_app_in_its_own_window_waits_before_closing() {
        let mut s = crate::fake::FakeSystem::new(crate::system::OsKind::Windows);
        s.terminal = true;
        // Whatever app files exist, three empty answers choose none.
        run(&s, &[]);
        assert_eq!(
            s.said.borrow().last().map(String::as_str),
            Some("\nPress Enter to close this window.")
        );
        // Started with an app named: no extra wait.
        let s2 = crate::fake::FakeSystem::new(crate::system::OsKind::Windows);
        run(&s2, &["--version".to_string()]);
        assert!(s2.said.borrow().is_empty());
    }

    #[test]
    fn build_is_offered_after_the_code_is_downloaded_in_the_same_session() {
        let dir = temp("download-then-build");
        let mut s = crate::fake::healthy(crate::system::OsKind::Linux);
        s.dir("/home/sam/Projects", true);
        s.cmd("df -Pk /home/sam/Projects", crate::fake::ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 500000000 100000000 400000000 20% /\n"));
        s.after_install_paths.insert(
            "gh repo fork example/demo --clone -- --filter=blob:none --progress".into(),
            vec![
                ("/home/sam/Projects/demo".into(), None),
                (
                    "/home/sam/Projects/demo/.git/config".into(),
                    Some(
                        "[remote \"upstream\"]\n\turl = https://github.com/example/demo.git\n"
                            .into(),
                    ),
                ),
            ],
        );
        s.answer(true); // download
        s.answer(true); // build
        run_loaded(
            &s,
            &demo_args(&dir, &["--fix", "--source-folder", "/home/sam/Projects"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        assert_eq!(
            *s.ran_visible_in.borrow(),
            vec![
                (
                    "/home/sam/Projects".to_string(),
                    "gh repo fork example/demo --clone -- --filter=blob:none --progress"
                        .to_string()
                ),
                (
                    "/home/sam/Projects/demo".to_string(),
                    "cargo build -p demo".to_string()
                ),
            ]
        );
        let v = json_of(&dir);
        let build = v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == "build")
            .unwrap();
        assert_eq!(build["items"][0]["status"], "ready");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_script_is_written_beside_the_results_and_removed_when_not_needed() {
        let dir = temp("script-file");
        let s = crate::fake::healthy(crate::system::OsKind::Linux);
        run_loaded(
            &s,
            &demo_args(&dir, &["--source-folder", "/home/sam/Projects"]),
            crate::appfile::SAMPLE,
            local_source(),
        );
        let f = dir.join("Get ready for Demo.sh");
        assert!(f.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&f).unwrap().permissions().mode() & 0o111,
                0o111
            );
        }
        let v = json_of(&dir);
        assert_eq!(v["script"]["status"], "script");
        assert!(v["script"]["start_command"]
            .as_str()
            .unwrap()
            .starts_with("bash '"));
        // A computer with nothing to do: no script, and an old one is removed.
        let mut r = crate::checks::run_checks(
            &s,
            &crate::appfile::parse(crate::appfile::SAMPLE).unwrap(),
            &crate::checks::Options::default(),
        );
        for g in r.groups.iter_mut() {
            for i in g.items.iter_mut() {
                i.status = Status::Ready;
            }
        }
        r.next_steps.clear();
        attach_script(&mut r, &dir);
        assert!(!f.exists());
        assert_eq!(r.script.unwrap().status, "ready");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
