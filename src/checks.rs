//! The one check runner. It reads the computer through the `System` trait and
//! the app file, and produces the report. Every item that is not ready gets
//! instructions written for someone who has never used a terminal window.

use crate::appbuild::{self, BuildOutcome};
use crate::appfile::{AppFile, Tool};
use crate::install::{self, Need, PackageNames};
use crate::platform::{self, LinuxFamily};
use crate::report::*;
use crate::system::{OsKind, System};
use crate::validate::is_display_text;
use crate::version::Version;

/// Git older than this lacks things contributors rely on (such as `git switch`).
pub const GIT_MINIMUM: Version = Version(2, 30, 0);

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// For an AI assistant: also check the app's code with its check command,
    /// in the downloaded source folder.
    pub deep: bool,
    /// Where the app file came from; copied into the report.
    pub source: AppFileSource,
    /// The folder the app's source code goes in (the app gets its own subfolder).
    /// `None` when it was not given and could not be asked for.
    pub source_folder: Option<String>,
    /// The whole command that checks again, ready to paste.
    pub check_again: String,
    /// A build the checker ran earlier in this session (from going through the items).
    pub build_outcome: Option<BuildOutcome>,
    /// The words that run this checker again (full path of the checker, then the app file).
    pub rerun_words: Vec<String>,
}

/// Facts about Git and GitHub, read once and used by several checks and the report.
struct Facts {
    git_ok: bool,
    git_name: Option<String>,
    git_email: Option<String>,
    gh_line: Option<String>,
    signed_in: bool,
    login: Option<String>,
}

fn read_facts(sys: &dyn System) -> Facts {
    let git_line = first_line(sys, "git", &["--version"]);
    let git_ok = git_line.is_some();
    let get = |key: &str| {
        if git_ok {
            first_line(sys, "git", &["config", "--global", "--get", key])
        } else {
            None
        }
    };
    let gh_line = first_line(sys, "gh", &["--version"]);
    let signed_in = gh_line.is_some()
        && sys
            .run("gh", &["auth", "status"])
            .is_some_and(|o| o.success);
    let login = if signed_in {
        first_line(sys, "gh", &["api", "user", "--jq", ".login"]).filter(|l| {
            !l.is_empty() && l.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
        })
    } else {
        None
    };
    Facts {
        git_ok,
        git_name: get("user.name"),
        git_email: get("user.email"),
        gh_line,
        signed_in,
        login,
    }
}

/// Where the app's code is, worked out once and used by the source and build checks.
struct SourceState {
    folder: Option<String>,
    /// `<folder>/<repo>`.
    target: Option<String>,
    /// The code of this app is downloaded at `target`.
    downloaded: bool,
}

/// Everything the checks need to know about this computer, worked out once.
struct Ctx<'a> {
    sys: &'a dyn System,
    app: &'a AppFile,
    os: OsKind,
    family: Option<LinuxFamily>,
    facts: Facts,
    source_folder: Option<String>,
}

impl Ctx<'_> {
    fn install(&self, need: &Need) -> (Option<crate::install::InstallCommand>, Option<String>) {
        match install::build(need, self.os, self.family) {
            Ok(c) => (Some(c), None),
            Err(e) => (None, Some(e.0)),
        }
    }

    /// A fix that installs something. When no command exists here, it says why and
    /// how to install it by hand instead.
    fn install_fix(&self, advice: &str, need: &Need) -> Fix {
        let (cmd, no_cmd) = self.install(need);
        match no_cmd {
            Some(reason) => manual(
                &format!("{advice} {reason}"),
                &[
                    "Search the web for the name of this item together with the name of your system, and follow the official instructions you find.",
                    "When it is installed, close the terminal window, open a new one, and check again.",
                ],
            ),
            None => Fix {
                advice: advice.to_string(),
                install: cmd,
                ..Default::default()
            },
        }
    }

    /// The key that runs a command in a terminal window on this system.
    fn enter_key(&self) -> &'static str {
        if self.os == OsKind::Macos {
            "Return"
        } else {
            "Enter"
        }
    }
}

fn item(id: &str, name: &str, why: &str, status: Status, found: impl Into<String>) -> Item {
    Item {
        id: id.into(),
        name: name.into(),
        what: String::new(),
        why: why.into(),
        status,
        found: found.into(),
        optional: false,
        fix: None,
    }
}

fn with_fix(mut i: Item, fix: Fix) -> Item {
    if i.status != Status::Ready {
        i.fix = Some(fix);
    }
    i
}

/// A fix with no command: plain advice and numbered steps.
fn manual(advice: &str, steps: &[&str]) -> Fix {
    Fix {
        advice: advice.to_string(),
        steps: steps.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

/// A fix the person types themselves (never run by the checker).
fn type_it(advice: &str, command: &str, what_happens: &str, how_to_tell: &str) -> Fix {
    Fix {
        advice: advice.to_string(),
        do_it_yourself: Some(command.to_string()),
        what_happens: what_happens.to_string(),
        how_to_tell: how_to_tell.to_string(),
        ..Default::default()
    }
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1_000_000_000.0
}

/// First line of a command's output, if it ran and succeeded.
fn first_line(sys: &dyn System, program: &str, args: &[&str]) -> Option<String> {
    let o = sys.run(program, args)?;
    if !o.success {
        return None;
    }
    let line = o
        .stdout
        .lines()
        .find(|l| !l.trim().is_empty())?
        .trim()
        .to_string();
    // Output from other programs is shown to a person: keep it plain and short.
    let line: String = line.chars().filter(|c| !c.is_control()).take(120).collect();
    Some(line)
}

/// Run all the checks and build the report.
pub fn run_checks(sys: &dyn System, app: &AppFile, opts: &Options) -> Report {
    let os = sys.os();
    let family = platform::linux_family(sys);
    let ctx = Ctx {
        sys,
        app,
        os,
        family,
        facts: read_facts(sys),
        source_folder: opts.source_folder.clone(),
    };
    let state = source_state(&ctx);
    let room = disk_room(sys, app, opts.source_folder.as_deref());
    // For an AI assistant (--deep): check the code in its folder, if it is there.
    let mut outcome = opts.build_outcome.clone();
    let mut deep_ran = false;
    if opts.deep && outcome.is_none() && state.downloaded {
        if let Some(target) = &state.target {
            outcome = run_check_command(&ctx, target);
            deep_ran = outcome.is_some();
        }
    }

    let mut groups = vec![
        Group {
            id: "computer".into(),
            title: "Your computer".into(),
            items: computer_checks(&ctx),
        },
        Group {
            id: "git".into(),
            title: "Git and GitHub".into(),
            items: git_checks(&ctx),
        },
        Group {
            id: "build-tools".into(),
            title: "Build tools".into(),
            items: build_checks(&ctx),
        },
        Group {
            id: "source".into(),
            title: format!("{}'s source code", app.app.name),
            items: source_checks(&ctx, &state),
        },
        Group {
            id: "build".into(),
            title: format!("Build and try {}", app.app.name),
            items: vec![build_item(&ctx, &state, outcome.as_ref())],
        },
    ];
    let check_again = if opts.check_again.is_empty() {
        "setupcheck".to_string()
    } else {
        opts.check_again.clone()
    };
    finish(&ctx, &mut groups, &check_again);
    let counts = count(&groups);
    Report {
        results_format: RESULTS_FORMAT,
        checker_version: env!("CARGO_PKG_VERSION").into(),
        checked_at: now_utc(),
        ready: counts.missing == 0,
        headline: headline(&app.app.name, counts),
        counts,
        app: AppOut {
            name: app.app.name.clone(),
            description: app.app.description.clone(),
            repository: app.links.repository.clone(),
            issues: app.links.issues.clone(),
            contributor_guide: app.links.contributor_guide.clone(),
            build_dependencies: app
                .links
                .build_dependencies
                .iter()
                .map(|l| LinkOut {
                    url: l.url.clone(),
                    purpose: l.purpose.clone(),
                })
                .collect(),
            other_links: app
                .links
                .other
                .iter()
                .map(|l| LinkOut {
                    url: l.url.clone(),
                    purpose: l.purpose.clone(),
                })
                .collect(),
        },
        app_file: opts.source.clone(),
        identity: Identity {
            git_name: ctx.facts.git_name.clone(),
            git_email: ctx.facts.git_email.clone(),
            github_account: ctx.facts.login.clone(),
        },
        source_folder: opts.source_folder.clone(),
        computer: ComputerOut {
            system: os,
            system_name: platform::os_version(sys).unwrap_or_else(|| os.plain_name().to_string()),
            chip: platform::chip_name(&sys.arch()),
            linux_type: family,
        },
        deep_check_ran: deep_ran,
        check_again_command: check_again,
        rerun_words: opts.rerun_words.clone(),
        build_command: state.target.as_ref().and_then(|t| {
            let cmds = appbuild::app_commands(app, os);
            install::build(
                &Need::CargoInFolder {
                    cargo: cmds.build,
                    folder: t.clone(),
                },
                os,
                family,
            )
            .ok()
        }),
        app_start: state.target.as_ref().and_then(|t| {
            let cmds = appbuild::app_commands(app, os);
            appbuild::start_commands(&cmds.start, os).map(|commands| AppStart {
                folder: t.clone(),
                commands,
            })
        }),
        code_size_kb: if ctx.facts.signed_in && !state.downloaded {
            install::repo_size_args(&app.links.repository).and_then(|a| {
                let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
                first_line(sys, "gh", &a).and_then(|l| l.trim().parse().ok())
            })
        } else {
            None
        },
        disk_gb: Some(app.resources.disk_gb).filter(|g| *g > 0.0),
        disk_low: Some(&room)
            .filter(|r| !r.unknown && r.status != Status::Ready)
            .map(|r| r.figures()),
        disk_too_low: !room.unknown && room.status == Status::Missing,
        results_page: None,
        results_json: None,
        assistant_message: None,
        assistant_message_file: None,
        where_things_are: Vec::new(),
        what_to_do_next: Vec::new(),
        script: None,
        how_to_paste: how_to_paste(os),
        next_steps: next_steps(&groups, os),
        optional_extras: optional_extras(&groups, os),
        groups,
    }
}

// ---------------------------------------------------------------- plain words

/// What an item is, in one plain sentence.
fn describe(c: &Ctx, i: &Item) -> String {
    let app = &c.app.app.name;
    let id = i.id.as_str();
    match id {
        "operating-system" => "The operating system is the main program that runs this computer (Windows, macOS or Linux).".into(),
        "chip" => "The chip (the processor) is the part of the computer that runs programs.".into(),
        "disk-space" => "Free disk space is how much room is left on the drive where the app's code will be kept.".into(),
        "memory" => "Memory (RAM) is the computer's working space while programs run.".into(),
        "reach-github" => "GitHub (github.com) is the website where the app's code is kept and where fixes are sent.".into(),
        "reach-crates" => "crates.io is the website that Rust downloads shared pieces of code from.".into(),
        "package-installer" => match c.os {
            OsKind::Windows => "winget is the program installer that comes with Windows. It can install programs when you type one command.".into(),
            OsKind::Macos => "Homebrew is the usual program installer for programmers' tools on a Mac.".into(),
            _ => "Your Linux system's own program installer (apt, dnf or pacman) installs programs and the shared code they use.".into(),
        },
        "system-compiler" => "The system compiler and linker are the programs that turn code into a working program on this kind of computer.".into(),
        "pkg-config" => "pkg-config is a small helper program that tells a build where the system's shared code is.".into(),
        "git" => "Git is the program that keeps track of every change to the app's code and copies it to and from GitHub.".into(),
        "git-name" => "Your name in Git is the name written on every change you make.".into(),
        "git-email" => "Your email in Git is the email address written on every change you make.".into(),
        "gh" => "The GitHub command tool (called gh) lets you and your assistant work with GitHub from a terminal window.".into(),
        "gh-signed-in" => "Signing in links the GitHub command tool on this computer to your account on GitHub.".into(),
        "fork" => format!("Your own copy of {app} on GitHub (a \"fork\") is a copy of the app's project under your own GitHub account."),
        "rustup" => "Rustup is Rust's own installer and version keeper.".into(),
        "rustc" => "The Rust compiler (rustc) is the program that turns Rust code into a working program.".into(),
        "cargo" => "Cargo is Rust's build tool. It downloads the pieces of shared code an app uses and builds the app.".into(),
        "rust-pinned" => format!("This is the one exact version of Rust that {app} asks for (a \"pinned\" version)."),
        _ if id.starts_with("rust-component-") => format!("An extra part of Rust (a \"component\") called {}.", &id["rust-component-".len()..]),
        _ if id.starts_with("rust-target-") => format!("Support in Rust for building programs for another kind of system (a \"target\"), here {}.", &id["rust-target-".len()..]),
        _ if id.starts_with("tool-") => format!("{} is a tool that {app} uses.", i.name),
        "system-packages" => format!("System libraries are pieces of shared code that come with the system. {app} is built on top of them."),
        "source-folder" => format!("The folder on this computer where {app}'s code will be kept, in a folder of its own."),
        "source-code" => format!("{app}'s code, downloaded to this computer (a \"clone\") from your own copy on GitHub."),
        "build" => format!("Building turns {app}'s code into a program on this computer."),
        _ => i.name.clone(),
    }
}

/// Fill in what each item is, and complete every fix so that it has numbered
/// steps, what will happen, how to tell it worked, and the command to check again.
fn finish(c: &Ctx, groups: &mut [Group], check_again: &str) {
    let enter = c.enter_key();
    for g in groups.iter_mut() {
        for i in g.items.iter_mut() {
            i.what = describe(c, i);
            if i.status == Status::Ready {
                continue;
            }
            let Some(fix) = i.fix.as_mut() else { continue };
            let copy = fix.command_to_copy(c.os);
            fix.command = copy.clone();
            if fix.steps.is_empty() {
                if let Some(cmd) = &copy {
                    let lines = cmd.lines().count();
                    fix.steps.push("Open a terminal window (how to do this is explained under \"How to paste a command\").".into());
                    fix.steps.push(if lines > 1 {
                        format!("Copy the {lines} lines under \"Command to copy\" and paste them into the terminal window.")
                    } else {
                        "Copy the command under \"Command to copy\" and paste it into the terminal window.".into()
                    });
                    fix.steps.push(format!("Press {enter} to run it."));
                    if fix.install.as_ref().is_some_and(|c| c.asks_for_password) {
                        fix.steps.push(format!("When it asks for your password, type the password you use to log in to this computer and press {enter}. Nothing shows on the screen while you type it; that is normal."));
                    }
                    fix.steps.push("Wait until it has finished: the line you can type on comes back at the bottom of the window.".into());
                } else if !fix.advice.is_empty() {
                    fix.steps.push(fix.advice.clone());
                }
            }
            if fix.what_happens.is_empty() {
                if let Some(cmd) = &fix.install {
                    fix.what_happens = cmd.what_happens.clone();
                }
            }
            if fix.how_to_tell.is_empty() {
                if let Some(cmd) = &fix.install {
                    fix.how_to_tell = cmd.how_to_tell.clone();
                }
            }
            if fix.how_to_tell.is_empty() {
                fix.how_to_tell.push_str("When you have done the steps above, check again: copy the command under \"Check again\" and run it in a terminal window. This item then shows \"Ready\".");
            } else {
                fix.how_to_tell.push_str(
                    " Then check again: copy the command under \"Check again\" and run it in a terminal window. This item then shows \"Ready\".",
                );
            }
            fix.more_commands.push(LabelledCommand {
                label: "Check again".into(),
                command: check_again.to_string(),
            });
        }
    }
}

// ---------------------------------------------------------------- computer

fn computer_checks(c: &Ctx) -> Vec<Item> {
    let mut out = Vec::new();
    let sys = c.sys;

    let name = platform::os_version(sys).unwrap_or_else(|| c.os.plain_name().to_string());
    let mut os_item = item(
        "operating-system",
        "Operating system",
        "Without knowing it, the checker cannot give the right install commands for this computer.",
        if c.os == OsKind::Other {
            Status::NeedsAttention
        } else {
            Status::Ready
        },
        name,
    );
    if c.os == OsKind::Other {
        os_item.fix = Some(manual(
            "This checker knows Windows, macOS and Linux. On this system it can check only some things, and it cannot give commands to install anything.",
            &["Install anything shown as missing below by hand, using your system's own instructions.", "Then check again."],
        ));
    }
    if c.os == OsKind::Linux && c.family.is_none() {
        os_item.status = Status::NeedsAttention;
        os_item
            .found
            .push_str(" (a kind of Linux the checker does not know)");
        os_item.fix = Some(manual(
            "The checker knows the kinds of Linux that install programs with apt, dnf or pacman. On this one it can check, but it cannot give commands to install anything.",
            &[
                "For each item shown as missing below, install it with your system's own software installer.",
                "Then check again.",
            ],
        ));
    } else if let Some(f) = c.family {
        os_item.found.push_str(&format!(" — {}", f.plain_name()));
    }
    out.push(os_item);

    out.push(item(
        "chip",
        "Chip type",
        "Without knowing it, the checker could suggest a version of a tool that does not run on this computer.",
        Status::Ready,
        platform::chip_name(&sys.arch()),
    ));

    out.push(disk_item(c));

    let need_mem = c.app.resources.memory_gb;
    let mem_why = "With too little memory, building the app is very slow or stops part way.";
    let mem = match platform::total_memory_bytes(sys) {
        None => with_fix(
            item("memory", "Memory", mem_why, Status::NeedsAttention, "The checker could not find out how much memory this computer has."),
            manual(
                "This does not stop anything. A computer with 8 gigabytes of memory or more is comfortable for building most apps.",
                &["Nothing to do now. If a build later stops part way, close other programs and build again."],
            ),
        ),
        Some(b) if need_mem > 0.0 && gb(b) < need_mem => with_fix(
            item(
                "memory",
                "Memory",
                mem_why,
                Status::NeedsAttention,
                format!("{:.0} GB; {} suggests {need_mem:.0} GB.", gb(b), c.app.app.name),
            ),
            manual(
                "This computer has less memory than the app suggests. Building may be slow, or may stop part way.",
                &[
                    "Before you build the app, close other programs, especially web browsers with many tabs.",
                    "If a build stops part way, build it again; it carries on from where it stopped.",
                ],
            ),
        ),
        Some(b) => {
            let note = if need_mem > 0.0 {
                format!("{:.0} GB; {} suggests {need_mem:.0} GB.", gb(b), c.app.app.name)
            } else {
                format!("{:.0} GB. The app file does not say how much is needed.", gb(b))
            };
            item("memory", "Memory", mem_why, Status::Ready, note)
        }
    };
    out.push(mem);

    for (id, host, name, why) in [
        (
            "reach-github",
            "github.com",
            "Can reach GitHub",
            "Without it, the app's code cannot be downloaded and your fixes cannot be sent.",
        ),
        (
            "reach-crates",
            "index.crates.io",
            "Can reach the Rust package site",
            "Without it, building the app fails, because the build cannot download the shared pieces of code it needs.",
        ),
    ] {
        let i = if c.sys.can_connect(host, 443) {
            item(id, name, why, Status::Ready, format!("{host} answered."))
        } else if platform::proxy_in_use(c.sys) {
            with_fix(
                item(id, name, why, Status::NeedsAttention, format!("{host} did not answer a direct connection.")),
                manual(
                    "This computer sends its internet traffic through a go-between server (a \"proxy\"), so this simple test cannot tell for sure.",
                    &[
                        &format!("Open https://{host} in your web browser."),
                        "If the page opens, this is fine and there is nothing more to do.",
                        "If it does not open, ask whoever looks after this computer's network.",
                    ],
                ),
            )
        } else {
            with_fix(
                item(
                    id,
                    name,
                    why,
                    Status::Missing,
                    format!("{host} did not answer."),
                ),
                manual(
                    "The checker could not reach this website.",
                    &[
                        "Make sure this computer is connected to the internet.",
                        &format!(
                            "Open https://{host} in your web browser to see whether it opens."
                        ),
                        "Check again.",
                    ],
                ),
            )
        };
        out.push(i);
    }
    out
}

// ---------------------------------------------------------------- git

fn git_checks(c: &Ctx) -> Vec<Item> {
    let sys = c.sys;
    let mut out = Vec::new();
    let why_git = "Without Git, the app's code cannot be downloaded, and your changes cannot be saved or sent.";
    let git_line = first_line(sys, "git", &["--version"]);
    let git_ok = c.facts.git_ok;
    let git_item = match &git_line {
        None => with_fix(
            item(
                "git",
                "Git",
                why_git,
                Status::Missing,
                "Not found on this computer.",
            ),
            c.install_fix("Install Git.", &Need::Package(install::git_package())),
        ),
        Some(line) => match Version::find_in(line) {
            Some(v) if v < GIT_MINIMUM => with_fix(
                item(
                    "git",
                    "Git",
                    why_git,
                    Status::Missing,
                    format!("Version {v} is installed; version {GIT_MINIMUM} or newer is needed."),
                ),
                c.install_fix(
                    "Update Git to a newer version.",
                    &Need::Package(install::git_package()),
                ),
            ),
            Some(v) => item(
                "git",
                "Git",
                why_git,
                Status::Ready,
                format!("Version {v}."),
            ),
            None => item("git", "Git", why_git, Status::Ready, line.clone()),
        },
    };
    out.push(git_item);

    for (value, id, name, example, kind) in [
        (
            &c.facts.git_name,
            "git-name",
            "Your name in Git",
            "git config --global user.name \"Your Name\"",
            "name",
        ),
        (
            &c.facts.git_email,
            "git-email",
            "Your email in Git",
            "git config --global user.email \"you@example.com\"",
            "email address",
        ),
    ] {
        let why = "Without it, Git refuses to save your changes. It is shown publicly on GitHub with each change.";
        let i = if !git_ok {
            with_fix(
                item(
                    id,
                    name,
                    why,
                    Status::Missing,
                    "This cannot be checked until Git is installed.",
                ),
                manual(
                    "Git must be installed first.",
                    &[
                        "Do the step for Git first (it comes earlier in \"What is missing from this computer\").",
                        "Then check again; this item will then say what to do.",
                    ],
                ),
            )
        } else {
            match value {
                Some(v) => item(id, name, why, Status::Ready, format!("Set to {v}.")),
                None => {
                    let mut f = type_it(
                        &format!("Tell Git your {kind}. Type the command yourself, with your own {kind} in place of the example between the quote marks."),
                        example,
                        "It finishes at once and prints nothing. That is normal.",
                        "Nothing is printed when it works.",
                    );
                    f.steps = vec![
                        "Open a terminal window (how to do this is explained under \"How to paste a command\").".into(),
                        "Copy the command under \"Command to copy\" and paste it into the terminal window.".into(),
                        format!("Before you press {}, change the example between the quote marks to your own {kind}. Use the arrow keys to move along the line. Keep the quote marks.", c.enter_key()),
                        format!("Press {}.", c.enter_key()),
                    ];
                    if kind == "email address" {
                        f.advice.push_str(" Your email is shown publicly with your changes. GitHub can give you a private address to use instead: on github.com, open Settings, then Emails.");
                    }
                    with_fix(item(id, name, why, Status::Missing, "Not set."), f)
                }
            }
        };
        out.push(i);
    }

    let why_gh = "Without it, you and your assistant cannot make your copy of the app or send your fixes from a terminal window.";
    let gh_ok = c.facts.gh_line.is_some();
    out.push(if gh_ok {
        item(
            "gh",
            "GitHub command tool (gh)",
            why_gh,
            Status::Ready,
            c.facts.gh_line.clone().unwrap_or_default(),
        )
    } else {
        with_fix(
            item(
                "gh",
                "GitHub command tool (gh)",
                why_gh,
                Status::Missing,
                "Not found on this computer.",
            ),
            c.install_fix(
                "Install the GitHub command tool.",
                &Need::Package(install::gh_package()),
            ),
        )
    });

    let why_login = "Without it, GitHub will not make your copy of the app or accept your fixes.";
    let signed_in = c.facts.signed_in;
    out.push(if !gh_ok {
        with_fix(
            item("gh-signed-in", "Signed in to GitHub", why_login, Status::Missing, "This cannot be checked until the GitHub command tool is installed."),
            manual(
                "The GitHub command tool must be installed first.",
                &["Do the step for the GitHub command tool first (it comes earlier in \"What is missing from this computer\").", "Then check again; this item will then say how to sign in."],
            ),
        )
    } else if signed_in {
        let as_who = c.facts.login.as_deref().map(|l| format!("Signed in as {l}.")).unwrap_or_else(|| "Signed in.".into());
        item("gh-signed-in", "Signed in to GitHub", why_login, Status::Ready, as_who)
    } else {
        let mut f = type_it(
            "Sign in to GitHub yourself. If you have no GitHub account yet, make one first at https://github.com/signup. The checker never signs in for you and never sees your password.",
            "gh auth login --web --git-protocol https",
            "It shows a one-time code of eight letters and numbers, and asks you to press Enter to open github.com in your web browser. In the browser, sign in to GitHub if asked, type or paste the code, and click Authorize. It may first ask \"Authenticate Git with your GitHub credentials?\": type Y and press Enter.",
            "It has worked when the terminal window says \"Logged in as\" followed by your GitHub name.",
        );
        f.link = Some("https://github.com/signup".into());
        with_fix(item("gh-signed-in", "Signed in to GitHub", why_login, Status::Missing, "Not signed in."), f)
    });

    out.push(fork_check(c, signed_in));
    out
}

fn fork_check(c: &Ctx, signed_in: bool) -> Item {
    let (owner, repo) = c.app.repo_parts();
    let name = "Your own copy of the app on GitHub (a \"fork\")";
    let why = "Without it, your fixes have nowhere to go: you cannot change the app's own project on GitHub directly.";
    let source_title = format!("{}'s source code", c.app.app.name);
    let make_fork = |found: String| {
        with_fix(
            item("fork", name, why, Status::NeedsAttention, found),
            Fix {
                covered_by: Some("source-code".into()),
                ..manual(
                &format!("This is not a problem. Your copy is made in the same step that downloads the code: \"{source_title}\"."),
                &[&format!("Nothing to do here. Do the step \"{source_title}\" instead.")],
            )
            },
        )
    };
    if !signed_in {
        return with_fix(
            item(
                "fork",
                name,
                why,
                Status::NeedsAttention,
                "This cannot be checked until you are signed in to GitHub.",
            ),
            Fix {
                covered_by: Some("gh-signed-in".into()),
                ..manual(
                    "Sign in to GitHub first. Nothing else to do here.",
                    &[
                        "Do the step \"Signed in to GitHub\" instead.",
                        "Then check again.",
                    ],
                )
            },
        );
    }
    let Some(login) = c.facts.login.clone() else {
        return make_fork("The checker could not find your GitHub account name.".into());
    };
    if login.eq_ignore_ascii_case(&owner) {
        return item(
            "fork",
            name,
            why,
            Status::Ready,
            format!("You are signed in as {login}, which owns {owner}/{repo}."),
        );
    }
    let path = format!("repos/{login}/{repo}");
    match first_line(c.sys, "gh", &["api", &path, "--jq", ".fork"]).as_deref() {
        Some("true") => item("fork", name, why, Status::Ready, format!("Your account {login} has a copy: {login}/{repo}.")),
        Some(_) => make_fork(format!("Your account {login} has a project called {repo}, but it is not a copy of {owner}/{repo}.")),
        None => make_fork(format!("Your account {login} has no copy of {owner}/{repo} yet.")),
    }
}

// ---------------------------------------------------------------- source code

fn source_state(c: &Ctx) -> SourceState {
    let (owner, repo) = c.app.repo_parts();
    let Some(folder) = c.source_folder.clone() else {
        return SourceState {
            folder: None,
            target: None,
            downloaded: false,
        };
    };
    let target = platform::join(c.os, &folder, &repo);
    let mut downloaded = false;
    if c.sys.is_dir(&target) {
        let config = c.sys.read_file(&platform::join(
            c.os,
            &platform::join(c.os, &target, ".git"),
            "config",
        ));
        let app_repo = (owner.to_ascii_lowercase(), repo.to_ascii_lowercase());
        let mine = c
            .facts
            .login
            .as_ref()
            .map(|l| (l.to_ascii_lowercase(), repo.to_ascii_lowercase()));
        downloaded = config
            .as_deref()
            .map(platform::git_remotes)
            .unwrap_or_default()
            .iter()
            .any(|(_, url)| {
                platform::github_repo_of_remote(url)
                    .is_some_and(|r| r == app_repo || Some(&r) == mine.as_ref())
            });
    }
    SourceState {
        folder: Some(folder),
        target: Some(target),
        downloaded,
    }
}

/// The lines a person types to make their copy and download the code.
fn download_lines(c: &Ctx, folder: &str) -> String {
    let (owner, repo) = c.app.repo_parts();
    let make = if c.os == OsKind::Windows {
        format!("mkdir {}", platform::quoted(c.os, folder))
    } else {
        format!("mkdir -p {}", platform::quoted(c.os, folder))
    };
    // The fork-and-download line comes from the one builder.
    let fork = install::build(
        &Need::ForkAndClone {
            owner: owner.clone(),
            repo: repo.clone(),
            folder: folder.to_string(),
        },
        c.os,
        c.family,
    )
    .map(|cmd| cmd.text)
    .unwrap_or_else(|_| {
        format!("gh repo fork {owner}/{repo} --clone -- --filter=blob:none --progress")
    });
    format!("{make}\n{}\n{fork}", platform::cd_line(c.os, folder))
}

fn source_checks(c: &Ctx, state: &SourceState) -> Vec<Item> {
    let app = c.app;
    let (owner, repo) = app.repo_parts();
    let folder_name = "Folder for the source code";
    let folder_why = format!(
        "Without it, the checker does not know where to put {}'s code.",
        app.app.name
    );
    let Some(folder) = state.folder.clone() else {
        return vec![with_fix(
            item("source-folder", folder_name, &folder_why, Status::NeedsAttention, "No folder was chosen, so the app's code was not checked."),
            manual(
                "Choose the folder where the app's code should go. The simplest way is to start the checker in a terminal window: it then asks for the folder and remembers your answer.",
                &[
                    "Open a terminal window (how to do this is explained under \"How to paste a command\").",
                    &format!("Copy the command under \"Check again\" and paste it into the terminal window, then press {}.", c.enter_key()),
                    "When it asks which folder the code should go in, press Enter to take the folder it suggests, or type another folder and press Enter.",
                    "An AI assistant can give the folder instead by adding --source-folder and the folder's full path, in quote marks, to the end of that command.",
                ],
            ),
        )];
    };
    let os = c.os;
    let target = state.target.clone().unwrap_or_default();
    let mut out = Vec::new();

    let exists = c.sys.is_dir(&folder);
    let base = if exists {
        Some(folder.clone())
    } else {
        platform::nearest_existing(c.sys, &folder)
    };
    let writable = base
        .as_deref()
        .is_some_and(|b| platform::folder_writable(c.sys, b));
    let space = platform::free_disk_bytes(c.sys, Some(&folder))
        .map(|b| format!(" Its drive has {} free.", platform::gb_text(b)))
        .unwrap_or_default();
    out.push(match (exists, writable) {
        (true, true) => item("source-folder", folder_name, &folder_why, Status::Ready, format!("{folder} (it exists, and files can be saved in it).{space}")),
        (false, true) => item(
            "source-folder",
            folder_name,
            &folder_why,
            Status::Ready,
            format!("{folder} (it does not exist yet; it will be made when the code is downloaded).{space}"),
        ),
        _ => with_fix(
            item("source-folder", folder_name, &folder_why, Status::Missing, format!("Files cannot be saved in {folder}.")),
            manual(
                "Choose a folder you can save files in, for example a folder called Projects in your home folder.",
                &[
                    "Open a terminal window (how to do this is explained under \"How to paste a command\").",
                    &format!("Copy the command under \"Check again\" and paste it into the terminal window, then press {}.", c.enter_key()),
                    "When it asks which folder the code should go in, type a folder you can save files in (for example a folder called Projects in your home folder) and press Enter.",
                ],
            ),
        ),
    });

    let name = format!("{}'s source code", app.app.name);
    let why = "Without it, there is nothing for you or your assistant to change, build or try."
        .to_string();
    if c.sys.is_dir(&target) {
        out.push(if state.downloaded {
            item("source-code", &name, &why, Status::Ready, format!("Already downloaded in {target}. It is linked to the app's project on GitHub."))
        } else {
            with_fix(
                item(
                    "source-code",
                    &name,
                    &why,
                    Status::NeedsAttention,
                    format!("A folder called {repo} exists in {folder}, but it is not this app's code."),
                ),
                manual(
                    "The checker will not touch that folder. Move it out of the way, or choose another folder for the code.",
                    &[
                        &format!("Open the folder {folder} in your file manager (Finder on a Mac, File Explorer on Windows)."),
                        &format!("Rename the folder called {repo}, for example to {repo}-old, or move it somewhere else."),
                        "Check again.",
                    ],
                ),
            )
        });
        return out;
    }
    let lines = download_lines(c, &folder);
    let what = format!(
        "Make your own public copy of {} on GitHub (a \"fork\") and download the code to this computer (a \"clone\"), into {target}. The copy on GitHub is public, like the app itself.",
        app.app.name
    );
    let found = format!("Not downloaded yet. It will go in {target}.");
    let fork = install::build(
        &Need::ForkAndClone {
            owner: owner.clone(),
            repo: repo.clone(),
            folder: folder.clone(),
        },
        os,
        c.family,
    );
    let mut fix = Fix {
        do_it_yourself: Some(lines),
        ..Default::default()
    };
    if let Ok(cmd) = &fork {
        fix.what_happens = "The first line makes the folder (if it already exists, nothing happens). The second line moves the terminal window into it. The third line makes your own copy of the app on GitHub (a \"fork\") if you do not have one yet, then downloads the code to this computer (a \"clone\"), into a new folder named after the app. It asks no questions. It takes from under a minute to several minutes, depending on the size of the app and your internet connection. Lines such as \"Cloning into\" and \"Receiving objects\" show the progress; that is normal.".into();
        fix.how_to_tell = cmd.how_to_tell.clone();
    }
    if c.facts.signed_in {
        fix.install = fork.ok();
        fix.advice = format!("{what} You can type the lines below yourself, or let the \"get ready\" script at the top of the results page do it for you.");
    } else {
        fix.advice = format!(
            "{what} Sign in to GitHub first: you must be signed in before your copy can be made."
        );
        fix.steps = vec![
            "Do the step \"Signed in to GitHub\" first (it comes earlier in \"What is missing from this computer\").".into(),
            "Open a terminal window (how to do this is explained under \"How to paste a command\").".into(),
            "Copy the 3 lines under \"Command to copy\" and paste them into the terminal window.".into(),
            format!("Press {} to run them.", c.enter_key()),
            "Wait until it has finished: the line you can type on comes back at the bottom of the window.".into(),
        ];
    }
    out.push(with_fix(
        item("source-code", &name, &why, Status::NeedsAttention, found),
        fix,
    ));
    out
}

// ---------------------------------------------------------------- build and try

/// For an AI assistant: run the app's check command in its folder and time it.
fn run_check_command(c: &Ctx, target: &str) -> Option<BuildOutcome> {
    let cmds = appbuild::app_commands(c.app, c.os);
    let cmd = install::build(
        &Need::CargoInFolder {
            cargo: cmds.check,
            folder: target.to_string(),
        },
        c.os,
        c.family,
    )
    .ok()?;
    let started = std::time::Instant::now();
    let args: Vec<&str> = cmd.args.iter().map(|s| s.as_str()).collect();
    let out = c
        .sys
        .run_in(std::path::Path::new(target), &cmd.program, &args, &cmd.env);
    Some(BuildOutcome {
        ok: out.as_ref().is_some_and(|o| o.success),
        secs: started.elapsed().as_secs(),
        command: cmd.text.clone(),
        last_lines: out
            .map(|o| appbuild::tail(&o.stderr, 15))
            .unwrap_or_else(|| "Cargo did not start.".into()),
    })
}

/// Join a sentence to a label, with one full stop between them and no doubled stops.
fn add_sentence(label: &str, sentence: &str) -> String {
    let label = label.trim_end();
    if label.ends_with(['.', '!', '?']) {
        format!("{label} {sentence}")
    } else {
        format!("{label}. {sentence}")
    }
}

/// Shown steps as labelled commands, each starting with the move into the app's folder.
fn shown_commands(
    c: &Ctx,
    steps: &[appbuild::Shown],
    cd: &str,
    what: &str,
) -> Vec<LabelledCommand> {
    let n = steps.len();
    steps
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let mut label = if n == 1 { what.to_string() } else { format!("{what}, part {} of {n}", k + 1) };
            if let Some(note) = &s.note {
                label = add_sentence(&label, &format!("Note: {}", note.trim()));
            }
            if s.keeps_running {
                label = add_sentence(&label, "This keeps running: leave its window open, and open a new terminal window for the next part.");
            }
            LabelledCommand { label, command: format!("{cd}\n{}", s.line(c.os)) }
        })
        .collect()
}

fn build_item(c: &Ctx, state: &SourceState, outcome: Option<&BuildOutcome>) -> Item {
    let app = &c.app.app.name;
    let name = format!("Build and try {app}");
    let why = format!(
        "Without a build that works, you cannot try {app} or check that your changes work."
    );
    let source_title = format!("{app}'s source code");
    let cmds = appbuild::app_commands(c.app, c.os);
    let (Some(target), true) = (state.target.clone(), state.downloaded) else {
        let f = manual(
            &format!("The code must be downloaded before {app} can be built. Nothing to type here."),
            &[
                &format!("First download the code: do the step \"{source_title}\" (it comes just before this one)."),
                "Then check again. This step will then show how to build the app and start it.",
            ],
        );
        return with_fix(
            item(
                "build",
                &name,
                &why,
                Status::NeedsAttention,
                "The code is not downloaded yet, so it cannot be built.",
            ),
            f,
        );
    };
    let cd = platform::cd_line(c.os, &target);
    let mut more = shown_commands(
        c,
        &cmds.start_shown(),
        &cd,
        &format!("To start {app} and try it (this builds it first if needed)"),
    );
    let start_count = more.len();
    let start_words = if appbuild::start_commands(&cmds.start, c.os).is_some() {
        format!(" After a build that works, the \"get ready\" script asks \"Start {app} now?\" and starts it for you on yes. You can also start it yourself with the commands below.")
    } else {
        format!(" setupcheck does not start {app} for you, because its start steps must be done by hand (for example in windows of their own): use the commands below.")
    };
    more.extend(shown_commands(
        c,
        &cmds.test,
        &cd,
        &format!("To run {app}'s own tests (optional; this can take a long time)"),
    ));
    let build_text = cmds.build.text(c.os);
    let build_cmd = install::build(
        &Need::CargoInFolder {
            cargo: cmds.build.clone(),
            folder: target.clone(),
        },
        c.os,
        c.family,
    )
    .ok();
    let mut fix = Fix {
        advice: format!("Build {app} in its folder. You can type the 2 lines below yourself, or let the \"get ready\" script at the top of the results page do it for you.{start_words}"),
        install: build_cmd,
        do_it_yourself: Some(format!("{cd}\n{build_text}")),
        more_commands: more.clone(),
        ..Default::default()
    };
    match outcome {
        Some(o) if o.ok => {
            let mut i = item(
                "build",
                &name,
                &why,
                Status::Ready,
                format!(
                    "The checker ran \"{}\" in {target}. It worked, and took {}.",
                    o.command,
                    appbuild::took(o.secs)
                ),
            );
            let mut steps = vec!["Open a terminal window (how to do this is explained under \"How to paste a command\").".to_string()];
            if start_count == 1 {
                steps.push(format!(
                    "Copy the 2 lines under \"{}\" and paste them into the terminal window.",
                    more[0].label
                ));
                steps.push(format!(
                    "Press {}. {app} opens after a short wait.",
                    c.enter_key()
                ));
            } else {
                steps.push(format!(
                    "Do the {start_count} parts under \"To start {app} and try it\" in order: copy each part's lines, paste them into a terminal window and press {}.",
                    c.enter_key()
                ));
                steps.push(format!(
                    "{app} opens after the last part, after a short wait."
                ));
            }
            i.fix = Some(Fix {
                advice: format!("{app} builds on this computer. To start it and try it, use the commands below. (When the \"get ready\" script builds {app}, it offers to start it for you at the end.)"),
                steps,
                more_commands: more,
                ..Default::default()
            });
            i
        }
        Some(o) => {
            fix.advice = format!(
                "The build stopped with an error. Fix the other items on this page first, then build again. If it still stops, show the last lines to your assistant, or report them on the app's list of problems: {}",
                c.app.links.issues
            );
            fix.link = Some(c.app.links.issues.clone());
            with_fix(
                item(
                    "build",
                    &name,
                    &why,
                    Status::Missing,
                    format!("The checker ran \"{}\" in {target}. It stopped with an error after {}. The last lines it printed:\n{}", o.command, appbuild::took(o.secs), o.last_lines),
                ),
                fix,
            )
        }
        None => with_fix(
            item(
                "build",
                &name,
                &why,
                Status::NeedsAttention,
                format!(
                    "The code is downloaded in {target}. It has not been built by the checker yet."
                ),
            ),
            fix,
        ),
    }
}

// ---------------------------------------------------------------- build tools

fn build_checks(c: &Ctx) -> Vec<Item> {
    let sys = c.sys;
    let app = c.app;
    let mut out = Vec::new();

    out.push(installer_check(c));

    let why_rustup = "Without it, Rust cannot be installed or kept at the version the app needs.";
    let rustup_ok = first_line(sys, "rustup", &["--version"]).is_some();
    let rustup_first = |then: Option<Need>| {
        let mut f = manual(
            "This comes with Rust's installer, rustup, which must be installed first.",
            &["Do the step for the Rust installer (rustup) first (it comes earlier in \"What is missing from this computer\").", "Then check again."],
        );
        f.then_install = then.and_then(|n| install::build(&n, c.os, c.family).ok());
        f
    };
    let rustup_item = if rustup_ok {
        item(
            "rustup",
            "Rust installer (rustup)",
            why_rustup,
            Status::Ready,
            first_line(sys, "rustup", &["--version"]).unwrap_or_default(),
        )
    } else {
        let fetch = if sys.find_program("curl") || !sys.find_program("wget") {
            install::Fetch::Curl
        } else {
            install::Fetch::Wget
        };
        // Rust's installer is downloaded with curl or wget. With neither, curl is
        // installed first with the system's own installer.
        if c.os == OsKind::Linux && !sys.find_program("curl") && !sys.find_program("wget") {
            let mut f = c.install_fix(
                "Install curl, the download tool Rust's installer is fetched with.",
                &Need::Package(PackageNames {
                    apt: Some("curl".into()),
                    dnf: Some("curl".into()),
                    pacman: Some("curl".into()),
                    ..Default::default()
                }),
            );
            if f.install.is_some() {
                f.how_to_tell = "It has worked when, in a terminal window, typing curl --version and pressing Enter prints a version number.".into();
            }
            out.push(with_fix(
                item(
                    "curl",
                    "Download tool (curl)",
                    "Without it, Rust's own installer cannot be downloaded.",
                    Status::Missing,
                    "Neither curl nor wget was found on this computer.",
                ),
                f,
            ));
        }
        let mut f = c.install_fix("Install Rust's installer, rustup.", &Need::Rustup { fetch });
        if f.install.is_some() {
            f.how_to_tell = "When it has finished, close the terminal window and open a new one, so that the new programs are found. Then type rustup --version and press Enter: it should print a version number.".into();
        }
        with_fix(
            item(
                "rustup",
                "Rust installer (rustup)",
                why_rustup,
                Status::Missing,
                "Not found on this computer.",
            ),
            f,
        )
    };
    out.push(rustup_item);

    // rustc at the minimum version
    let min = app.rust.minimum.as_deref().and_then(Version::parse);
    let why_rustc = "Without it, the app's code cannot be turned into a program.";
    let rustc_name = "Rust compiler (rustc)";
    let rustc = match first_line(sys, "rustc", &["--version"]) {
        None => with_fix(
            item("rustc", rustc_name, why_rustc, Status::Missing, "Not found on this computer."),
            if rustup_ok { c.install_fix("Install Rust.", &Need::DefaultStableRust) } else { rustup_first(Some(Need::DefaultStableRust)) },
        ),
        Some(line) => match (Version::find_in(&line), min) {
            (Some(v), Some(m)) if v < m => with_fix(
                item("rustc", rustc_name, why_rustc, Status::Missing, format!("Version {v} is installed; {} needs version {m} or newer.", app.app.name)),
                if rustup_ok {
                    c.install_fix("Update Rust to the newest version.", &Need::UpdateStableRust)
                } else {
                    manual(
                        "This Rust was not installed with Rust's installer (rustup), so the checker cannot update it.",
                        &["Install Rust's installer, rustup, from https://rustup.rs, following the steps on that page.", "Close the terminal window, open a new one, and check again."],
                    )
                },
            ),
            (Some(v), Some(m)) => item("rustc", rustc_name, why_rustc, Status::Ready, format!("Version {v} ({} needs {m} or newer).", app.app.name)),
            (Some(v), None) => item("rustc", rustc_name, why_rustc, Status::Ready, format!("Version {v}.")),
            (None, _) => with_fix(
                item("rustc", rustc_name, why_rustc, Status::NeedsAttention, format!("Found, but the checker could not read its version: {line}")),
                manual("This may be fine.", &["Type rustc --version in a terminal window and press Enter. It should print a version number such as 1.95.0."]),
            ),
        },
    };
    out.push(rustc);

    let why_cargo = "Without it, the app cannot be built.";
    out.push(match first_line(sys, "cargo", &["--version"]) {
        Some(line) => item(
            "cargo",
            "Rust build tool (cargo)",
            why_cargo,
            Status::Ready,
            line,
        ),
        None => with_fix(
            item(
                "cargo",
                "Rust build tool (cargo)",
                why_cargo,
                Status::Missing,
                "Not found on this computer.",
            ),
            if rustup_ok {
                c.install_fix("Install Rust.", &Need::DefaultStableRust)
            } else {
                rustup_first(Some(Need::DefaultStableRust))
            },
        ),
    });

    // A pinned Rust version (from the app's rust-toolchain file).
    let pinned = app.rust.pinned.clone();
    let mut pinned_installed = true;
    if let Some(p) = &pinned {
        let why = "Without it, the first build of the app stops to download it first, which adds several minutes. Nothing else goes wrong.".to_string();
        let name = format!("Rust {p} (the exact version {} asks for)", app.app.name);
        pinned_installed = rustup_ok
            && sys.run("rustup", &["toolchain", "list"]).is_some_and(|o| {
                o.stdout.lines().any(|l| {
                    l.starts_with(&format!("{p}-"))
                        || l.split_whitespace().next() == Some(p.as_str())
                })
            });
        out.push(if pinned_installed {
            item("rust-pinned", &name, &why, Status::Ready, "Installed.")
        } else if !rustup_ok {
            with_fix(item("rust-pinned", &name, &why, Status::Missing, "This cannot be checked until Rust's installer (rustup) is installed."), rustup_first(Some(Need::Toolchain { name: p.clone(), components: app.rust.components.clone(), targets: app.rust.targets.clone() })))
        } else {
            with_fix(
                item("rust-pinned", &name, &why, Status::NeedsAttention, "Not installed yet."),
                c.install_fix(
                    "Rust's installer normally fetches this by itself the first time the app is built. Installing it now saves that wait.",
                    &Need::Toolchain { name: p.clone(), components: app.rust.components.clone(), targets: app.rust.targets.clone() },
                ),
            )
        });
    }

    // Components and targets
    let tc_args: Vec<&str> = match &pinned {
        Some(p) => vec!["--toolchain", p.as_str()],
        None => vec![],
    };
    let installed_list = |what: &str| -> Option<Vec<String>> {
        let mut args = vec![what, "list", "--installed"];
        args.extend(tc_args.iter().copied());
        let o = sys.run("rustup", &args)?;
        o.success
            .then(|| o.stdout.lines().map(|l| l.trim().to_string()).collect())
    };
    let components = if rustup_ok && pinned_installed {
        installed_list("component")
    } else {
        None
    };
    let targets = if rustup_ok && pinned_installed {
        installed_list("target")
    } else {
        None
    };

    let mut parts: Vec<(&str, &String, bool)> = Vec::new();
    for comp in &app.rust.components {
        parts.push(("component", comp, false));
    }
    for t in &app.rust.targets {
        parts.push(("target", t, false));
    }
    for t in &app.rust.optional_targets {
        parts.push(("target", t, true));
    }
    for (kind, name, optional) in parts {
        let (label, why) = if kind == "component" {
            (format!("Rust part: {name}"), component_why(name))
        } else {
            (
                format!("Rust support for {}", target_words(name)),
                if optional {
                    format!("Without it, only the optional version of {} for {} cannot be built; the normal app is not affected.", app.app.name, target_words(name))
                } else {
                    format!("Without it, building {} stops with an error, because it is also built for {}.", app.app.name, target_words(name))
                },
            )
        };
        let id = format!("rust-{kind}-{name}");
        let list = if kind == "component" {
            &components
        } else {
            &targets
        };
        let missing_status = if optional || pinned.is_some() {
            Status::NeedsAttention
        } else {
            Status::Missing
        };
        let mut i = if !rustup_ok {
            with_fix(
                item(
                    &id,
                    &label,
                    &why,
                    if optional {
                        Status::NeedsAttention
                    } else {
                        Status::Missing
                    },
                    "This cannot be checked until Rust's installer (rustup) is installed.",
                ),
                rustup_first(Some(if kind == "component" {
                    Need::Component {
                        name: name.clone(),
                        toolchain: pinned.clone(),
                    }
                } else {
                    Need::Target {
                        name: name.clone(),
                        toolchain: pinned.clone(),
                    }
                })),
            )
        } else if !pinned_installed {
            with_fix(
                item(
                    &id,
                    &label,
                    &why,
                    Status::NeedsAttention,
                    format!(
                        "This comes with Rust {} (see that item).",
                        pinned.clone().unwrap_or_default()
                    ),
                ),
                Fix {
                    covered_by: Some("rust-pinned".into()),
                    ..manual(
                        &format!(
                            "Nothing to do here. This is installed together with Rust {}.",
                            pinned.clone().unwrap_or_default()
                        ),
                        &[&format!(
                            "Nothing to do here. Do the step for Rust {} instead.",
                            pinned.clone().unwrap_or_default()
                        )],
                    )
                },
            )
        } else {
            let have = list.as_ref().is_some_and(|l| {
                l.iter()
                    .any(|x| x == name || x.starts_with(&format!("{name}-")))
            });
            if have {
                item(&id, &label, &why, Status::Ready, "Installed.")
            } else {
                let need = if kind == "component" {
                    Need::Component {
                        name: name.clone(),
                        toolchain: pinned.clone(),
                    }
                } else {
                    Need::Target {
                        name: name.clone(),
                        toolchain: pinned.clone(),
                    }
                };
                let advice = if pinned.is_some() {
                    "Rust's installer normally adds this by itself the first time the app is built. Adding it now saves that wait."
                } else {
                    "Add this to Rust."
                };
                with_fix(
                    item(&id, &label, &why, missing_status, "Not installed."),
                    c.install_fix(advice, &need),
                )
            }
        };
        i.optional = optional;
        out.push(i);
    }

    out.extend(compiler_checks(c));

    for t in &app.tools {
        out.push(tool_check(c, t));
    }

    if let Some(i) = system_packages_check(c) {
        out.push(i);
    }
    out
}

fn component_why(name: &str) -> String {
    match name {
        "clippy" => "Without it, the checks for common mistakes that the app's makers use cannot be run.".into(),
        "rustfmt" => "Without it, the code cannot be laid out in the app's agreed style before you send a fix.".into(),
        _ => format!("Without it, building or checking the app may stop with an error ({}).", component_words(name)),
    }
}

fn component_words(name: &str) -> &'static str {
    match name {
        "clippy" => "it checks code for common mistakes",
        "rustfmt" => "it lays out code in the agreed style",
        "rust-src" => "the code of Rust's own libraries",
        "rust-analyzer" => "it helps code editors understand Rust",
        _ => "named in the app file",
    }
}

fn target_words(name: &str) -> String {
    if name.starts_with("wasm32") {
        format!("web browsers ({name})")
    } else {
        format!("other systems ({name})")
    }
}

fn installer_check(c: &Ctx) -> Item {
    let present = platform::package_installer_present(c.sys, c.family);
    let why = "Without it, the checker cannot install missing tools for you; each would have to be installed by hand.";
    match c.os {
        OsKind::Windows => {
            let name = "Windows program installer (winget)";
            if present {
                item("package-installer", name, why, Status::Ready, "Found.")
            } else {
                let mut f = manual(
                    "winget comes with Windows 10 and 11 as part of \"App Installer\" from the Microsoft Store. Install or update App Installer.",
                    &[
                        "Click the Start button, type Microsoft Store, and press Enter.",
                        "In the Store, search for App Installer.",
                        "Click Get or Update, and wait until it has finished.",
                        "Close any terminal windows, open a new one, and check again. The first time winget is used, it may ask whether you agree to the terms of its source (the Microsoft Store): read them and answer yourself; setupcheck never agrees for you.",
                    ],
                );
                f.link = Some("https://apps.microsoft.com/detail/9nblggh4nns1".into());
                f.how_to_tell = "In a new terminal window, type winget --version and press Enter: it should print a version number.".into();
                with_fix(
                    item(
                        "package-installer",
                        name,
                        why,
                        Status::NeedsAttention,
                        "Not found on this computer.",
                    ),
                    f,
                )
            }
        }
        OsKind::Macos => {
            let name = "Homebrew (program installer for the Mac)";
            if present {
                item("package-installer", name, why, Status::Ready, "Found.")
            } else {
                let mut f = c.install_fix(
                    "Install Homebrew, with the command shown on Homebrew's own website, https://brew.sh.",
                    &Need::Homebrew,
                );
                f.what_happens = String::from(
                    "It asks for your password: type the password you use to log in to this Mac and press Return. Nothing shows on the screen while you type it; that is normal. It then says what it will install and asks you to press Return to continue. It takes 5 to 15 minutes. If Apple's command line tools are missing, it installs them too. At the end it shows \"Next steps\" with two or three commands to run: copy each of them from the terminal window, paste it, and press Return. (The \"get ready\" script does those for you.)",
                );
                f.how_to_tell = "It has worked when, in a new terminal window, typing brew --version and pressing Return prints a version number.".into();
                f.link = Some("https://brew.sh".into());
                with_fix(
                    item(
                        "package-installer",
                        name,
                        why,
                        Status::Missing,
                        "Not found on this computer.",
                    ),
                    f,
                )
            }
        }
        OsKind::Linux => match c.family {
            Some(f) if present => item(
                "package-installer",
                "Linux program installer",
                why,
                Status::Ready,
                f.plain_name(),
            ),
            Some(f) => with_fix(
                item(
                    "package-installer",
                    "Linux program installer",
                    why,
                    Status::NeedsAttention,
                    format!("Expected {}, but it did not answer.", f.plain_name()),
                ),
                manual(
                    "The install commands on this page may not work on this computer.",
                    &[
                        "Install anything missing with your system's own software app instead.",
                        "Then check again.",
                    ],
                ),
            ),
            None => with_fix(
                item(
                    "package-installer",
                    "Linux program installer",
                    why,
                    Status::NeedsAttention,
                    "This is not a kind of Linux the checker knows.",
                ),
                manual(
                    "The checker cannot give install commands for this kind of Linux.",
                    &[
                        "Install anything missing with your system's own software app.",
                        "Then check again.",
                    ],
                ),
            ),
        },
        OsKind::Other => with_fix(
            item(
                "package-installer",
                "System program installer",
                why,
                Status::NeedsAttention,
                "This system is not one the checker knows.",
            ),
            manual(
                "The checker cannot give install commands on this system.",
                &["Install anything missing by hand.", "Then check again."],
            ),
        ),
    }
}

/// The free space on the drives that matter, measured once: the drive of the
/// folder for the code, and the drive of the home folder (where Rust and its
/// downloaded packages go) when it is a different drive.
pub struct DiskRoom {
    /// (where, in words; free bytes; below this GB "needs attention"; below this GB "missing")
    pub drives: Vec<(String, u64, f64, f64)>,
    pub status: Status,
    /// Nothing could be measured.
    pub unknown: bool,
}

pub fn disk_room(sys: &dyn System, app: &AppFile, folder: Option<&str>) -> DiskRoom {
    let need = app.resources.disk_gb;
    let (attention, missing) = if need > 0.0 {
        // The app file's figure wins for the drive of the code.
        (need, need)
    } else {
        (platform::DISK_ATTENTION_GB, platform::DISK_MISSING_GB)
    };
    let drives: Vec<(String, u64, f64, f64)> = measured_drives(sys, folder)
        .into_iter()
        .map(|(words, b, is_source)| {
            if is_source {
                (words, b, attention, missing)
            } else {
                (
                    words,
                    b,
                    platform::DISK_ATTENTION_GB,
                    platform::DISK_MISSING_GB,
                )
            }
        })
        .collect();
    let status = drives
        .iter()
        .map(|(_, b, a, m)| {
            if gb(*b) < *m {
                Status::Missing
            } else if gb(*b) < *a {
                Status::NeedsAttention
            } else {
                Status::Ready
            }
        })
        .max_by_key(|s| match s {
            Status::Ready => 0,
            Status::NeedsAttention => 1,
            Status::Missing => 2,
        })
        .unwrap_or(Status::NeedsAttention);
    DiskRoom {
        unknown: drives.is_empty(),
        drives,
        status,
    }
}

/// The drives that matter, with their free space now: (where, in words; free
/// bytes; is it the drive of the code's folder). The home folder's drive is
/// included when it is a different drive.
pub fn measured_drives(sys: &dyn System, folder: Option<&str>) -> Vec<(String, u64, bool)> {
    let mut drives = Vec::new();
    let source = folder.and_then(|f| platform::drive_space(sys, Some(f)));
    let home = platform::drive_space(sys, None);
    if let (Some(f), Some((_, b))) = (folder, &source) {
        drives.push((format!("the drive of {f}"), *b, true));
    }
    if let Some((name, b)) = &home {
        if !source.as_ref().is_some_and(|(n, _)| n == name) {
            let words = match platform::home_dir(sys) {
                Some(h) => format!("the drive of your home folder ({h})"),
                None => "the drive of your home folder".into(),
            };
            // With no folder chosen yet, the home drive is where the code would go.
            drives.push((words, *b, folder.is_none()));
        }
    }
    drives
}

/// The free space now in words, and whether a drive is full (under 1 GB).
pub fn room_now(sys: &dyn System, folder: Option<&str>) -> (String, bool) {
    let d = measured_drives(sys, folder);
    let words = d
        .iter()
        .map(|(w, b, _)| format!("{} free on {w}", platform::gb_text(*b)))
        .collect::<Vec<_>>()
        .join("; ");
    let full = d.iter().any(|(_, b, _)| gb(*b) < platform::DISK_FULL_GB);
    (words, full)
}

impl DiskRoom {
    /// "6.2 GB free on the drive of /x; 40 GB free on the drive of your home folder (/home/sam)"
    pub fn figures(&self) -> String {
        self.drives
            .iter()
            .map(|(w, b, _, _)| format!("{} free on {w}", platform::gb_text(*b)))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Why room matters, in plain words, for "may not be enough" and "not enough".
pub const ROOM_WHY: &str = "The app's code, Rust and the build together commonly need several GB, and a build that runs out of room stops part-way.";

/// What to do about too little room, for a beginner.
pub fn room_steps() -> Vec<String> {
    vec![
        "Free up space: empty the bin (the Trash on a Mac, the Recycle Bin on Windows) and remove large files you no longer need, such as old downloads or videos.".into(),
        "Or choose a folder on a drive with more room: start setupcheck again and choose that folder when it asks.".into(),
        "On a virtual machine: give it a bigger disk in the virtual machine program's settings (that program's help says how to make the system use the new space).".into(),
    ]
}

fn disk_item(c: &Ctx) -> Item {
    let room = disk_room(c.sys, c.app, c.source_folder.as_deref());
    let need = c.app.resources.disk_gb;
    let app = &c.app.app.name;
    let why =
        "Without enough free space, downloading or building the app stops part way with an error.";
    if room.unknown {
        return with_fix(
            item("disk-space", "Free disk space", why, Status::NeedsAttention, "The checker could not find out how much space is free."),
            manual(
                "Check by hand that you have plenty of free space. Tens of gigabytes is safest for a large Rust app.",
                &[
                    "Look at the free space of your drive in your system's settings (macOS: Apple menu, About This Mac, Storage; Windows: Settings, System, Storage; Linux: the Disks or Files app).",
                    "If less than about 20 gigabytes is free, make room before you build the app.",
                ],
            ),
        );
    }
    let needs = if need > 0.0 {
        format!(" {app} needs about {need:.0} GB.")
    } else {
        String::new()
    };
    let found = format!("{}.{needs}", room.figures());
    match room.status {
        Status::Ready => item(
            "disk-space",
            "Free disk space",
            why,
            Status::Ready,
            if need > 0.0 {
                found
            } else {
                format!("{found} The app file does not say how much is needed.")
            },
        ),
        status => {
            let lead = if status == Status::Missing {
                "This is not enough to go on."
            } else {
                "This may not be enough."
            };
            let mut steps = room_steps();
            steps.push("Check again to see the new free space.".into());
            let steps: Vec<&str> = steps.iter().map(|s| s.as_str()).collect();
            with_fix(
                item("disk-space", "Free disk space", why, status, found),
                manual(&format!("{lead} {ROOM_WHY}"), &steps),
            )
        }
    }
}

fn compiler_checks(c: &Ctx) -> Vec<Item> {
    let why = "Without it, every Rust build stops at the end with an error about a missing linker.";
    match c.os {
        OsKind::Macos => {
            let name = "Apple's command line tools (Xcode Command Line Tools)";
            vec![if platform::has_xcode_tools(c.sys) {
                item("system-compiler", name, why, Status::Ready, "Installed.")
            } else {
                with_fix(
                    item(
                        "system-compiler",
                        name,
                        why,
                        Status::Missing,
                        "Not installed.",
                    ),
                    c.install_fix(
                        "Install Apple's free command line tools.",
                        &Need::XcodeTools,
                    ),
                )
            }]
        }
        OsKind::Windows => {
            let name = "Microsoft C++ Build Tools";
            vec![if platform::has_msvc(c.sys) {
                item("system-compiler", name, why, Status::Ready, "Installed.")
            } else {
                with_fix(
                    item(
                        "system-compiler",
                        name,
                        why,
                        Status::Missing,
                        "Not installed.",
                    ),
                    Fix {
                        link: Some(
                            "https://visualstudio.microsoft.com/visual-cpp-build-tools/".into(),
                        ),
                        ..c.install_fix(
                            "Install Microsoft's free C++ Build Tools.",
                            &Need::MsvcBuildTools,
                        )
                    },
                )
            }]
        }
        OsKind::Linux => {
            let cc = if platform::has_c_compiler(c.sys) {
                item(
                    "system-compiler",
                    "C compiler",
                    why,
                    Status::Ready,
                    "Installed.",
                )
            } else {
                with_fix(
                    item(
                        "system-compiler",
                        "C compiler",
                        why,
                        Status::Missing,
                        "Not found on this computer.",
                    ),
                    c.install_fix(
                        "Install a C compiler.",
                        &Need::Package(install::c_compiler_package()),
                    ),
                )
            };
            let pc_why =
                "Without it, a build cannot find the system's shared code and stops with an error.";
            let pc = if platform::has_pkg_config(c.sys) {
                item(
                    "pkg-config",
                    "pkg-config",
                    pc_why,
                    Status::Ready,
                    "Installed.",
                )
            } else {
                with_fix(
                    item(
                        "pkg-config",
                        "pkg-config",
                        pc_why,
                        Status::Missing,
                        "Not found on this computer.",
                    ),
                    c.install_fix(
                        "Install pkg-config.",
                        &Need::Package(install::pkg_config_package()),
                    ),
                )
            };
            vec![cc, pc]
        }
        OsKind::Other => vec![with_fix(
            item(
                "system-compiler",
                "System compiler and linker",
                why,
                Status::NeedsAttention,
                "This cannot be checked on this system.",
            ),
            manual(
                "Make sure a C compiler and linker are installed.",
                &[
                    "Install a C compiler with your system's own instructions.",
                    "Then check again.",
                ],
            ),
        )],
    }
}

/// Tools the checker knows and may start with `--version` to read their version.
/// Any other program named in an app file is only looked for, never started.
pub const KNOWN_PROGRAMS: [&str; 27] = [
    "node",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "bun",
    "deno",
    "python",
    "python3",
    "pip",
    "pip3",
    "cmake",
    "make",
    "ninja",
    "clang",
    "gcc",
    "cc",
    "protoc",
    "just",
    "trunk",
    "wasm-pack",
    "wasm-bindgen",
    "wasm-opt",
    "nasm",
    "perl",
    "git-lfs",
    "docker",
];

/// Cargo add-ons the checker knows and may start as `cargo <name> --version`.
pub const KNOWN_CARGO_SUBCOMMANDS: [&str; 9] = [
    "tauri", "nextest", "deny", "xwin", "binstall", "watch", "audit", "sqlx", "make",
];

/// What was learned about a tool.
enum Probe {
    /// A known tool was started with `--version`; its first line, if it answered.
    Version(Option<String>),
    /// An unknown tool was looked for on the PATH, without starting it.
    LookedUp(bool),
}

fn probe_tool(sys: &dyn System, t: &Tool) -> Probe {
    match (&t.program, &t.cargo_subcommand) {
        (Some(p), _) if KNOWN_PROGRAMS.contains(&p.as_str()) => {
            Probe::Version(first_line(sys, p, &["--version"]))
        }
        (Some(p), _) => Probe::LookedUp(sys.find_program(p)),
        (None, Some(sub)) if KNOWN_CARGO_SUBCOMMANDS.contains(&sub.as_str()) => {
            Probe::Version(first_line(sys, "cargo", &[sub.as_str(), "--version"]))
        }
        (None, Some(sub)) => Probe::LookedUp(sys.find_cargo_subcommand(sub)),
        (None, None) => Probe::LookedUp(false),
    }
}

fn tool_check(c: &Ctx, t: &Tool) -> Item {
    let probe = probe_tool(c.sys, t);
    let bad_status = if t.optional {
        Status::NeedsAttention
    } else {
        Status::Missing
    };
    let why = t.why.clone();
    let min = t.min_version.as_deref().and_then(Version::parse);
    let known = t
        .known_good
        .as_deref()
        .map(|k| format!(" The app's guide says version {k} works."));
    let need = match &t.install.cargo_crate {
        Some(krate) => Need::CargoCrate {
            name: krate.clone(),
            version: t.known_good.clone(),
        },
        None => Need::Package(PackageNames {
            winget: t.install.winget.clone(),
            brew: t.install.brew.clone(),
            apt: t.install.apt.clone(),
            dnf: t.install.dnf.clone(),
            pacman: t.install.pacman.clone(),
        }),
    };
    let id = format!("tool-{}", t.id);
    let mut i = match probe {
        Probe::LookedUp(true) => match t.min_version.as_deref() {
            Some(m) => with_fix(
                item(
                    &id,
                    &t.name,
                    &why,
                    Status::NeedsAttention,
                    format!("Found. The checker does not know this tool, so it could not confirm that it is version {m} or newer."),
                ),
                manual(
                    &format!("Check by hand that {} is version {m} or newer.", t.name),
                    &["Look in the tool's own instructions for how to see its version, and compare it with the version above.", "If it is older, update it by the same way you installed it."],
                ),
            ),
            None => item(&id, &t.name, &why, Status::Ready, "Found."),
        },
        Probe::Version(None) | Probe::LookedUp(false) => {
            let mut found = "Not found on this computer.".to_string();
            if let Some(k) = &known {
                found.push_str(k);
            }
            let advice = match t.min_version.as_deref() {
                Some(m) => format!("Install {} (version {m} or newer).", t.name),
                None => format!("Install {}.", t.name),
            };
            with_fix(item(&id, &t.name, &why, bad_status, found), c.install_fix(&advice, &need))
        }
        Probe::Version(Some(line)) => {
            let v = Version::find_in(&line);
            match (v, min) {
                (Some(v), Some(m)) if v < m => with_fix(
                    item(&id, &t.name, &why, bad_status, format!("Version {v} is installed; version {m} or newer is needed.{}", known.clone().unwrap_or_default())),
                    c.install_fix(&format!("Update {} to a newer version.", t.name), &need),
                ),
                (Some(v), _) => item(&id, &t.name, &why, Status::Ready, format!("Version {v}.{}", known.clone().unwrap_or_default())),
                (None, Some(_)) => with_fix(
                    item(&id, &t.name, &why, Status::NeedsAttention, format!("Found, but the checker could not read its version: {line}")),
                    manual("Check the version by hand against the app's guide.", &["Compare the version shown above with the version the app's guide asks for."]),
                ),
                (None, None) => item(&id, &t.name, &why, Status::Ready, "Found."),
            }
        }
    };
    i.optional = t.optional;
    i
}

fn system_packages_check(c: &Ctx) -> Option<Item> {
    let s = &c.app.system;
    let name = "System libraries";
    let others = |me: LinuxFamily| -> Vec<(LinuxFamily, &Vec<String>)> {
        [
            (LinuxFamily::Apt, &s.linux.apt),
            (LinuxFamily::Dnf, &s.linux.dnf),
            (LinuxFamily::Pacman, &s.linux.pacman),
        ]
        .into_iter()
        .filter(|(f, l)| *f != me && !l.is_empty())
        .collect()
    };
    let guide = |me: LinuxFamily| -> String {
        others(me)
            .iter()
            .map(|(f, l)| format!("For {} it lists: {}.", f.plain_name(), l.join(", ")))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (list, where_) = match c.os {
        OsKind::Windows => (s.windows.winget.clone(), "Windows"),
        OsKind::Macos => (s.macos.brew.clone(), "macOS"),
        OsKind::Linux => match c.family {
            Some(f) => (
                match f {
                    LinuxFamily::Apt => s.linux.apt.clone(),
                    LinuxFamily::Dnf => s.linux.dnf.clone(),
                    LinuxFamily::Pacman => s.linux.pacman.clone(),
                },
                "Linux",
            ),
            None => {
                let any = !(s.linux.apt.is_empty()
                    && s.linux.dnf.is_empty()
                    && s.linux.pacman.is_empty());
                return any.then(|| {
                    with_fix(
                        item("system-packages", name, "Without them, building the app stops with an error naming a missing library.", Status::NeedsAttention, "This cannot be checked on this kind of Linux."),
                        manual(
                            "The app file lists libraries for the kinds of Linux that use apt, dnf or pacman only. Install the matching libraries with your system's own software app.",
                            &["Find the matching libraries for your system, using the names in the app file as a guide.", "Install them, then check again."],
                        ),
                    )
                });
            }
        },
        OsKind::Other => return None,
    };
    // Linux: the app file may know the names for another kind of Linux only.
    if let (OsKind::Linux, Some(me)) = (c.os, c.family) {
        let longest_other = others(me).iter().map(|(_, l)| l.len()).max().unwrap_or(0);
        if list.is_empty() && longest_other > 0 {
            return Some(with_fix(
                item(
                    "system-packages",
                    name,
                    &format!("Without them, building {} stops with an error naming a missing library.", c.app.app.name),
                    Status::NeedsAttention,
                    format!("The app file does not yet know the names of these libraries for this kind of Linux ({}). {}", me.plain_name(), guide(me)),
                ),
                manual(
                    "The names of libraries differ between kinds of Linux, and the app file does not have them for yours yet. The names it has for another kind of Linux are a guide.",
                    &[
                        "Use the names above as a guide to find the matching libraries for your kind of Linux (a search on the web for the name together with the name of your system usually finds them).",
                        "Install them with your system's program installer.",
                        &format!("Tell the app's owners which names worked, on their list of problems: {}", c.app.links.issues),
                    ],
                ),
            ));
        }
        if !list.is_empty() && list.len() < longest_other {
            let missing: Vec<&String> = list
                .iter()
                .filter(|p| !platform::package_installed(c.sys, c.family, p))
                .collect();
            if missing.is_empty() {
                return Some(with_fix(
                    item(
                        "system-packages",
                        name,
                        &format!("Without them, building {} stops with an error naming a missing library. The libraries are: {}.", c.app.app.name, list.join(", ")),
                        Status::NeedsAttention,
                        format!(
                            "All {} listed for this kind of Linux are installed, but the app file lists fewer for this kind of Linux than for another, so it may be incomplete. {}",
                            list.len(),
                            guide(me)
                        ),
                    ),
                    manual(
                        "Some libraries may still be missing. If the build later stops with an error that names a missing library, the list above is a guide.",
                        &["Nothing to do now. If building the app stops with an error about a missing library, install the matching library for your kind of Linux, then build again."],
                    ),
                ));
            }
        }
    }
    if list.is_empty() {
        return None;
    }
    let missing: Vec<String> = list
        .iter()
        .filter(|p| !platform::package_installed(c.sys, c.family, p))
        .cloned()
        .collect();
    let why = format!("Without them, building {} stops with an error naming a missing library. The {where_} libraries and tools it needs are: {}.", c.app.app.name, list.join(", "));
    if missing.is_empty() {
        return Some(item(
            "system-packages",
            name,
            &why,
            Status::Ready,
            format!("All {} installed.", list.len()),
        ));
    }
    let found = format!(
        "{} of {} not installed: {}.",
        missing.len(),
        list.len(),
        missing.join(", ")
    );
    let found = if is_display_text(&found, 2000) {
        found
    } else {
        "Some are not installed.".into()
    };
    let need = if c.os == OsKind::Windows && missing.len() > 1 {
        // winget installs one package per command; offer the first, the rest follow on the next check.
        Need::SystemPackages(vec![missing[0].clone()])
    } else {
        Need::SystemPackages(missing)
    };
    Some(with_fix(
        item("system-packages", name, &why, Status::Missing, found),
        c.install_fix("Install the missing ones.", &need),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appfile::{parse, SAMPLE};
    use crate::fake::{fail, healthy, ok, FakeSystem};

    fn app() -> AppFile {
        parse(SAMPLE).unwrap()
    }

    fn find<'a>(r: &'a Report, id: &str) -> &'a Item {
        r.items()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("no item {id}"))
    }

    fn healthy_for_sample(os: OsKind) -> FakeSystem {
        let mut s = healthy(os);
        s.cmd("gh api repos/sam/demo --jq .fork", ok("true\n"));
        if os == OsKind::Linux {
            s.cmd("apt-get --version", ok("apt 2.7.14 (amd64)\n"));
        }
        s
    }

    /// The source folder for each system, inside the fake home folder.
    fn projects(os: OsKind) -> String {
        match os {
            OsKind::Windows => "C:\\Users\\sam\\Projects".into(),
            OsKind::Macos => "/Users/sam/Projects".into(),
            _ => "/home/sam/Projects".into(),
        }
    }

    fn with_folder(os: OsKind) -> Options {
        Options {
            source_folder: Some(projects(os)),
            ..Options::default()
        }
    }

    fn built_ok() -> Option<crate::appbuild::BuildOutcome> {
        Some(crate::appbuild::BuildOutcome {
            ok: true,
            secs: 300,
            command: "cargo build -p demo".into(),
            last_lines: String::new(),
        })
    }

    /// Put an existing download of the demo app, with these remotes, in the source folder.
    fn add_checkout(s: &mut FakeSystem, remotes: &str) {
        let os = s.os;
        let folder = projects(os);
        let target = platform::join(os, &folder, "demo");
        s.dir(&folder, true);
        s.dir(&target, true);
        // The disk is measured where the source goes: answer for that folder too.
        let home = if os == OsKind::Macos {
            "/Users/sam"
        } else {
            "/home/sam"
        };
        if let Some(out) = s.commands.get(&format!("df -Pk {home}")).cloned() {
            s.cmd(&format!("df -Pk {folder}"), out);
        }
        let cfg = platform::join(os, &platform::join(os, &target, ".git"), "config");
        s.files.insert(cfg, remotes.into());
    }

    const MY_CHECKOUT: &str = "[remote \"origin\"]\n\turl = https://github.com/sam/demo.git\n[remote \"upstream\"]\n\turl = https://github.com/example/demo.git\n";

    #[test]
    fn healthy_computer_is_ready_on_all_three_systems() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy_for_sample(os);
            add_checkout(&mut s, MY_CHECKOUT);
            let opts = Options {
                build_outcome: built_ok(),
                ..with_folder(os)
            };
            let r = run_checks(&s, &app(), &opts);
            let not_ready: Vec<_> = r
                .items()
                .filter(|i| i.status != Status::Ready)
                .map(|i| (&i.id, &i.found))
                .collect();
            assert!(not_ready.is_empty(), "{os:?}: {not_ready:?}");
            assert_eq!(r.headline, "Ready to build Demo");
            assert!(r.ready);
        }
    }

    #[test]
    fn only_optional_items_missing_is_ready_and_never_shown_to_the_person() {
        let text = crate::appfile::SAMPLE.replace(
                "targets = [\"wasm32-unknown-unknown\"]",
            "targets = [\"wasm32-unknown-unknown\"]\noptional_targets = [\"aarch64-linux-android\"]",
        );
        let a = parse(&text).unwrap();
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy_for_sample(os);
            add_checkout(&mut s, MY_CHECKOUT);
            s.commands.remove("trunk --version"); // optional tool missing
            let opts = Options {
                build_outcome: built_ok(),
                ..with_folder(os)
            };
            let r = run_checks(&s, &a, &opts);
            assert_eq!(r.headline, "Ready to build Demo", "{os:?}");
            assert!(r.ready);
            assert!(r.next_steps.is_empty(), "{os:?}: {:?}", r.next_steps);
            let extras: Vec<&str> = r
                .optional_extras
                .iter()
                .map(|n| n.item_id.as_str())
                .collect();
            assert_eq!(
                extras,
                ["rust-target-aarch64-linux-android", "tool-trunk"],
                "{os:?}"
            );
            for id in extras {
                assert_eq!(find(&r, id).status, Status::NeedsAttention);
            }
            // No step: so no script is written and nothing is offered.
            assert!(crate::script::plan(&r).steps.is_empty());
            // Nothing a person sees names them: they are in the JSON only.
            let t = crate::output::terminal::render(&r);
            let h = crate::output::html::render(&r);
            for text in [&t, &h] {
                assert!(!text.contains("Trunk"), "{os:?}");
                assert!(!text.contains("aarch64-linux-android"), "{os:?}");
                assert!(!text.to_lowercase().contains("optional extras"), "{os:?}");
            }
            let j = crate::output::json::render(&r);
            assert!(j.contains("\"optional_extras\""));
            assert!(j.contains("tool-trunk"));
        }
        // With needed items too, the optional ones are still no steps.
        let mut s = healthy_for_sample(OsKind::Linux);
        s.commands.remove("trunk --version");
        s.commands.remove("git --version");
        let r = run_checks(&s, &a, &with_folder(OsKind::Linux));
        assert!(r.next_steps.iter().all(|n| n.item_id != "tool-trunk"));
        assert!(crate::script::plan(&r)
            .steps
            .iter()
            .all(|st| st.info.item_id != "tool-trunk"));
        assert!(!r.ready);
    }

    #[test]
    fn groups_come_in_the_brief_order() {
        let r = run_checks(
            &healthy_for_sample(OsKind::Linux),
            &app(),
            &Options::default(),
        );
        let ids: Vec<&str> = r.groups.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["computer", "git", "build-tools", "source", "build"]);
    }

    #[test]
    fn checks_never_change_the_machine() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let s = FakeSystem::new(os); // nothing installed at all
            let r = run_checks(&s, &app(), &Options::default());
            assert!(r.counts.missing > 0);
            assert!(s.ran_visible.borrow().is_empty(), "{os:?} ran an install");
            for cmd in s.ran.borrow().iter() {
                for word in [" install", " add ", " default", " update", " fork"] {
                    assert!(!cmd.contains(word), "{os:?} ran {cmd}");
                }
            }
        }
    }

    #[test]
    fn missing_git_gives_the_right_command_per_system() {
        let want = [
            (OsKind::Linux, "sudo apt-get install git"),
            (OsKind::Macos, "brew install git"),
            (
                OsKind::Windows,
                "winget install --id Git.Git --exact --source winget",
            ),
        ];
        for (os, cmd) in want {
            let mut s = healthy_for_sample(os);
            s.commands.remove("git --version");
            let r = run_checks(&s, &app(), &Options::default());
            let g = find(&r, "git");
            assert_eq!(g.status, Status::Missing);
            assert_eq!(g.fix.as_ref().unwrap().install.as_ref().unwrap().text, cmd);
            assert_eq!(find(&r, "git-name").status, Status::Missing);
        }
    }

    #[test]
    fn compiler_check_differs_per_system() {
        let mut m = healthy_for_sample(OsKind::Macos);
        m.commands.remove("xcode-select -p");
        let r = run_checks(&m, &app(), &Options::default());
        assert_eq!(
            find(&r, "system-compiler")
                .fix
                .as_ref()
                .unwrap()
                .install
                .as_ref()
                .unwrap()
                .text,
            "xcode-select --install"
        );

        let mut w = healthy_for_sample(OsKind::Windows);
        w.files.clear();
        let r = run_checks(&w, &app(), &Options::default());
        let fix = find(&r, "system-compiler").fix.clone().unwrap();
        assert!(fix
            .install
            .unwrap()
            .text
            .contains("Microsoft.VisualStudio.2022.BuildTools"));

        let mut l = healthy_for_sample(OsKind::Linux);
        l.commands.remove("cc --version");
        l.commands.remove("pkg-config --version");
        let r = run_checks(&l, &app(), &Options::default());
        assert_eq!(
            find(&r, "system-compiler")
                .fix
                .as_ref()
                .unwrap()
                .install
                .as_ref()
                .unwrap()
                .text,
            "sudo apt-get install build-essential"
        );
        assert_eq!(
            find(&r, "pkg-config")
                .fix
                .as_ref()
                .unwrap()
                .install
                .as_ref()
                .unwrap()
                .text,
            "sudo apt-get install pkg-config"
        );
    }

    #[test]
    fn old_rust_is_missing_and_offers_update() {
        let mut s = healthy_for_sample(OsKind::Macos);
        s.cmd("rustc --version", ok("rustc 1.80.0 (abc 2024-07-21)\n"));
        let r = run_checks(&s, &app(), &Options::default());
        let i = find(&r, "rustc");
        assert_eq!(i.status, Status::Missing);
        assert_eq!(
            i.fix.as_ref().unwrap().install.as_ref().unwrap().text,
            "rustup update stable"
        );
        assert_eq!(r.headline, "1 thing to fix");
    }

    #[test]
    fn missing_rustup_installs_with_rusts_own_installer_except_on_windows() {
        let want = [
            (OsKind::Linux, crate::install::RUSTUP_INSTALL_CURL),
            (OsKind::Macos, crate::install::RUSTUP_INSTALL_CURL),
            (
                OsKind::Windows,
                "winget install --id Rustlang.Rustup --exact --source winget",
            ),
        ];
        for (os, cmd) in want {
            let mut s = healthy_for_sample(os);
            s.commands.remove("rustup --version");
            let r = run_checks(&s, &app(), &Options::default());
            assert_eq!(
                find(&r, "rustup")
                    .fix
                    .as_ref()
                    .unwrap()
                    .install
                    .as_ref()
                    .unwrap()
                    .text,
                cmd
            );
            assert_eq!(find(&r, "rust-component-clippy").status, Status::Missing);
            assert!(find(&r, "rust-component-clippy")
                .fix
                .as_ref()
                .unwrap()
                .install
                .is_none());
        }
    }

    #[test]
    fn optional_tool_needs_attention_at_most() {
        let mut s = healthy_for_sample(OsKind::Linux);
        s.commands.remove("trunk --version");
        let r = run_checks(&s, &app(), &Options::default());
        let i = find(&r, "tool-trunk");
        assert_eq!(i.status, Status::NeedsAttention);
        assert!(i.optional);
        assert_eq!(
            i.fix.as_ref().unwrap().install.as_ref().unwrap().text,
            "cargo install trunk --locked"
        );
        assert!(r.ready);
    }

    #[test]
    fn unknown_tool_is_looked_for_but_never_started() {
        for (os, dir, file) in [
            (OsKind::Linux, "/usr/local/bin", "/usr/local/bin/oddtool"),
            (
                OsKind::Macos,
                "/opt/homebrew/bin",
                "/opt/homebrew/bin/oddtool",
            ),
            (OsKind::Windows, "C:\\Tools", "C:\\Tools\\oddtool.exe"),
        ] {
            let mut a = app();
            a.tools[0].program = Some("oddtool".into());
            let mut s = healthy_for_sample(os);
            s.env.insert("PATH".into(), dir.into());
            s.cmd("oddtool --version", ok("oddtool 99.0.0\n"));
            // Not on the PATH yet: missing.
            let r = run_checks(&s, &a, &Options::default());
            assert_eq!(find(&r, "tool-node").status, Status::Missing);
            // On the PATH, with a minimum asked for: needs attention, version unknown.
            s.files.insert(file.into(), String::new());
            let r = run_checks(&s, &a, &Options::default());
            let i = find(&r, "tool-node");
            assert_eq!(i.status, Status::NeedsAttention, "{os:?}");
            assert!(i.found.contains("could not confirm"));
            // No minimum: ready.
            a.tools[0].min_version = None;
            let r = run_checks(&s, &a, &Options::default());
            assert_eq!(find(&r, "tool-node").status, Status::Ready);
            assert!(
                !s.ran.borrow().iter().any(|c| c.starts_with("oddtool")),
                "{os:?} started oddtool"
            );
        }
    }

    #[test]
    fn unknown_cargo_subcommand_is_looked_for_not_started() {
        let mut a = app();
        a.tools[0].program = None;
        a.tools[0].cargo_subcommand = Some("oddsub".into());
        a.tools[0].min_version = None;
        let mut s = healthy_for_sample(OsKind::Linux);
        s.files
            .insert("/home/sam/.cargo/bin/cargo-oddsub".into(), String::new());
        let r = run_checks(&s, &a, &Options::default());
        assert_eq!(find(&r, "tool-node").status, Status::Ready);
        assert!(!s.ran.borrow().iter().any(|c| c.contains("oddsub")));
    }

    #[test]
    fn known_tool_is_still_started_for_its_version() {
        let s = healthy_for_sample(OsKind::Macos);
        let r = run_checks(&s, &app(), &Options::default());
        assert_eq!(find(&r, "tool-node").found, "Version 24.13.0.");
        assert!(s.ran.borrow().iter().any(|c| c == "node --version"));
    }

    #[test]
    fn tool_below_minimum_is_missing() {
        let mut s = healthy_for_sample(OsKind::Windows);
        s.cmd("node --version", ok("v18.19.0\n"));
        let r = run_checks(&s, &app(), &Options::default());
        let i = find(&r, "tool-node");
        assert_eq!(i.status, Status::Missing);
        assert_eq!(
            i.fix.as_ref().unwrap().install.as_ref().unwrap().text,
            "winget install --id OpenJS.NodeJS.LTS --exact --source winget"
        );
    }

    #[test]
    fn linux_libraries_checked_and_installed_together() {
        let mut s = healthy_for_sample(OsKind::Linux);
        s.cmd("dpkg-query -W -f=${Status} libssl-dev", fail("not found"));
        let r = run_checks(&s, &app(), &Options::default());
        let i = find(&r, "system-packages");
        assert_eq!(i.status, Status::Missing);
        assert_eq!(
            i.fix.as_ref().unwrap().install.as_ref().unwrap().text,
            "sudo apt-get install libssl-dev"
        );
        // No library list for macOS in the sample: no item there.
        let r = run_checks(
            &healthy_for_sample(OsKind::Macos),
            &app(),
            &Options::default(),
        );
        assert!(r.items().all(|i| i.id != "system-packages"));
    }

    #[test]
    fn not_signed_in_is_never_done_for_the_person() {
        let mut s = healthy_for_sample(OsKind::Linux);
        s.cmd(
            "gh auth status",
            fail("You are not logged into any GitHub hosts."),
        );
        let r = run_checks(&s, &app(), &Options::default());
        let i = find(&r, "gh-signed-in");
        assert_eq!(i.status, Status::Missing);
        let fix = i.fix.as_ref().unwrap();
        assert!(fix.install.is_none());
        assert!(fix
            .do_it_yourself
            .as_ref()
            .unwrap()
            .starts_with("gh auth login"));
        assert_eq!(find(&r, "fork").status, Status::NeedsAttention);
    }

    #[test]
    fn missing_fork_needs_attention_not_failure() {
        let mut s = healthy_for_sample(OsKind::Macos);
        s.commands.remove("gh api repos/sam/demo --jq .fork");
        let r = run_checks(&s, &app(), &Options::default());
        let i = find(&r, "fork");
        assert_eq!(i.status, Status::NeedsAttention);
        // The copy is made with the download, in the source code step.
        assert!(i
            .fix
            .as_ref()
            .unwrap()
            .advice
            .contains("Demo's source code"));
        assert!(i.fix.as_ref().unwrap().do_it_yourself.is_none());
        assert!(r.ready);
    }

    #[test]
    fn source_already_downloaded_is_ready_on_each_system() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            for remotes in [
                MY_CHECKOUT,
                "[remote \"origin\"]\n\turl = git@github.com:Example/Demo.git\n",
            ] {
                let mut s = healthy_for_sample(os);
                add_checkout(&mut s, remotes);
                let r = run_checks(&s, &app(), &with_folder(os));
                let i = find(&r, "source-code");
                assert_eq!(i.status, Status::Ready, "{os:?}");
                assert!(i.found.starts_with("Already downloaded"));
            }
        }
    }

    #[test]
    fn a_different_folder_with_the_same_name_is_reported_and_left_alone() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            for remotes in [
                "[remote \"origin\"]\n\turl = https://github.com/someone/demo-other.git\n",
                "",
            ] {
                let mut s = healthy_for_sample(os);
                add_checkout(&mut s, remotes);
                if remotes.is_empty() {
                    s.files.clear(); // no .git/config at all
                    if os == OsKind::Windows {
                        s.files
                            .insert(crate::platform::VSWHERE.into(), String::new());
                    }
                }
                let r = run_checks(&s, &app(), &with_folder(os));
                let i = find(&r, "source-code");
                assert_eq!(i.status, Status::NeedsAttention, "{os:?}");
                assert!(i.found.contains("it is not this app's code"));
                assert!(i.fix.as_ref().unwrap().install.is_none());
            }
        }
    }

    #[test]
    fn not_downloaded_gives_steps_and_offers_the_one_command_when_signed_in() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let s = healthy_for_sample(os);
            let r = run_checks(&s, &app(), &with_folder(os));
            let i = find(&r, "source-code");
            assert_eq!(i.status, Status::NeedsAttention);
            let fix = i.fix.as_ref().unwrap();
            let steps = fix.do_it_yourself.as_ref().unwrap();
            assert!(
                steps.ends_with(
                    "gh repo fork example/demo --clone -- --filter=blob:none --progress"
                ),
                "{steps}"
            );
            assert!(steps.contains(&format!("cd \"{}\"", projects(os))));
            let cmd = fix.install.as_ref().unwrap();
            assert_eq!(
                cmd.text,
                "gh repo fork example/demo --clone -- --filter=blob:none --progress"
            );
            assert_eq!(cmd.run_in.as_deref(), Some(projects(os).as_str()));
            assert!(fix.advice.contains("public copy"));
            assert!(r.ready);
        }
    }

    #[test]
    fn not_signed_in_means_no_download_offer_but_steps_still_shown() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy_for_sample(os);
            s.cmd("gh auth status", fail("not logged in"));
            let r = run_checks(&s, &app(), &with_folder(os));
            let fix = find(&r, "source-code").fix.clone().unwrap();
            assert!(fix.install.is_none());
            assert!(fix.do_it_yourself.is_some());
            assert!(fix.advice.contains("Sign in to GitHub first"));
        }
    }

    #[test]
    fn source_folder_that_cannot_be_written_is_missing() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy_for_sample(os);
            s.dir(&projects(os), false);
            let r = run_checks(&s, &app(), &with_folder(os));
            assert_eq!(find(&r, "source-folder").status, Status::Missing, "{os:?}");
        }
    }

    #[test]
    fn no_source_folder_says_how_to_give_one() {
        let r = run_checks(
            &healthy_for_sample(OsKind::Linux),
            &app(),
            &Options::default(),
        );
        let i = find(&r, "source-folder");
        assert_eq!(i.status, Status::NeedsAttention);
        let fix = i.fix.as_ref().unwrap();
        assert!(fix.steps.iter().any(|s| s.contains("--source-folder")));
        assert!(fix.more_commands.iter().any(|m| m.label == "Check again"));
        assert!(r.items().all(|i| i.id != "source-code"));
    }

    #[test]
    fn disk_space_is_measured_where_the_source_goes() {
        let mut s = healthy_for_sample(OsKind::Linux);
        s.dir("/data", true);
        s.cmd("df -Pk /data", ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sdb1 50000000 45000000 5000000 90% /data\n"));
        let opts = Options {
            source_folder: Some("/data/code".into()),
            ..Options::default()
        };
        let r = run_checks(&s, &app(), &opts);
        assert_eq!(find(&r, "disk-space").status, Status::Missing);
        assert!(s.ran.borrow().iter().any(|c| c == "df -Pk /data"));
        // Windows: the drive of the folder.
        let mut w = healthy_for_sample(OsKind::Windows);
        w.dir("D:\\", true);
        w.cmd(
            "powershell -NoProfile -NonInteractive -Command (Get-PSDrive -Name D).Free",
            ok("1000\r\n"),
        );
        let opts = Options {
            source_folder: Some("D:\\Code".into()),
            ..Options::default()
        };
        assert_eq!(
            find(&run_checks(&w, &app(), &opts), "disk-space").status,
            Status::Missing
        );
    }

    #[test]
    fn identity_is_reported_with_not_set_parts() {
        let mut s = healthy_for_sample(OsKind::Windows);
        s.commands.remove("git config --global --get user.name");
        let r = run_checks(&s, &app(), &Options::default());
        assert_eq!(r.identity.git_name, None);
        assert_eq!(r.identity.git_email.as_deref(), Some("sam@example.com"));
        assert_eq!(r.identity.github_account.as_deref(), Some("sam"));
        assert_eq!(find(&r, "git-name").status, Status::Missing);
        assert_eq!(r.identity.lines()[0].1, "not set");
    }

    fn df(kb: u64, mount: &str) -> crate::system::CmdOutput {
        ok(&format!("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 900000000 1000 {kb} 20% {mount}\n"))
    }

    fn ps_free(letter: char) -> String {
        format!("powershell -NoProfile -NonInteractive -Command (Get-PSDrive -Name {letter}).Free")
    }

    /// Set the free space (in GB) of the home drive, on each system.
    fn home_free(s: &mut FakeSystem, os: OsKind, gb: f64) {
        let kb = (gb * 1e9 / 1024.0) as u64;
        match os {
            OsKind::Linux => {
                s.cmd("df -Pk /home/sam", df(kb, "/"));
            }
            OsKind::Macos => {
                s.cmd("df -Pk /Users/sam", df(kb, "/System/Volumes/Data"));
            }
            _ => {
                s.cmd(&ps_free('C'), ok(&format!("{}\r\n", (gb * 1e9) as u64)));
            }
        }
    }

    fn no_disk_figure() -> AppFile {
        parse(&crate::appfile::SAMPLE.replace("disk_gb = 10\n", "")).unwrap()
    }

    #[test]
    fn free_space_floors_when_the_app_file_gives_no_figure() {
        let a = no_disk_figure();
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            for (gb, want) in [
                (50.0, Status::Ready),
                (9.5, Status::NeedsAttention),
                (3.5, Status::NeedsAttention),
                (2.5, Status::Missing),
            ] {
                let mut s = healthy_for_sample(os);
                home_free(&mut s, os, gb);
                let r = run_checks(&s, &a, &with_folder(os));
                let i = find(&r, "disk-space");
                assert_eq!(i.status, want, "{os:?} {gb}");
                assert_eq!(r.disk_too_low, want == Status::Missing);
                assert_eq!(r.disk_low.is_some(), want != Status::Ready);
                if want != Status::Ready {
                    let advice = &i.fix.as_ref().unwrap().advice;
                    assert!(advice.ends_with(ROOM_WHY), "{advice}");
                    let steps = &i.fix.as_ref().unwrap().steps;
                    assert!(steps
                        .iter()
                        .any(|x| x.starts_with("On a virtual machine: give it a bigger disk")));
                }
            }
        }
    }

    #[test]
    fn the_app_files_figure_wins_for_the_drive_of_the_code() {
        // SAMPLE asks for 10 GB: 9.5 GB free is not enough, 12 GB is.
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy_for_sample(os);
            home_free(&mut s, os, 9.5);
            let r = run_checks(&s, &app(), &with_folder(os));
            assert_eq!(find(&r, "disk-space").status, Status::Missing, "{os:?}");
            let mut s = healthy_for_sample(os);
            home_free(&mut s, os, 12.0);
            let r = run_checks(&s, &app(), &with_folder(os));
            assert_eq!(find(&r, "disk-space").status, Status::Ready, "{os:?}");
        }
    }

    #[test]
    fn the_home_drive_is_checked_too_when_it_is_another_drive() {
        let a = no_disk_figure();
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy_for_sample(os);
            home_free(&mut s, os, 2.0); // home drive nearly full
            let folder = match os {
                OsKind::Linux => {
                    s.dir("/data", true);
                    s.cmd("df -Pk /data", df(100_000_000, "/data"));
                    "/data/code"
                }
                OsKind::Macos => {
                    s.dir("/Volumes/Big", true);
                    s.cmd("df -Pk /Volumes/Big", df(100_000_000, "/Volumes/Big"));
                    "/Volumes/Big/code"
                }
                _ => {
                    s.dir("D:\\", true);
                    s.cmd(&ps_free('D'), ok("100000000000\r\n"));
                    "D:\\code"
                }
            };
            let r = run_checks(
                &s,
                &a,
                &Options {
                    source_folder: Some(folder.into()),
                    ..Options::default()
                },
            );
            let i = find(&r, "disk-space");
            assert_eq!(i.status, Status::Missing, "{os:?}: {}", i.found);
            assert!(
                i.found
                    .contains(&format!("102 GB free on the drive of {folder}"))
                    || i.found
                        .contains(&format!("100 GB free on the drive of {folder}")),
                "{}",
                i.found
            );
            assert!(
                i.found
                    .contains("2.0 GB free on the drive of your home folder"),
                "{}",
                i.found
            );
            // On the same drive, it is named once.
            let mut s = healthy_for_sample(os);
            home_free(&mut s, os, 50.0);
            let r = run_checks(&s, &a, &with_folder(os));
            assert!(
                !find(&r, "disk-space").found.contains("home folder"),
                "{os:?}"
            );
        }
    }

    #[test]
    fn out_of_space_messages_are_found_in_a_log() {
        use crate::platform::out_of_space_in;
        assert!(out_of_space_in("error: failed to write /home/sam/.cargo/registry: No space left on device (os error 28)"));
        assert!(out_of_space_in(
            "cp: error writing 'x': Disk quota exceeded"
        ));
        assert!(out_of_space_in("There is not enough space on the disk."));
        assert!(out_of_space_in(
            "E: You don't have enough free space in /var/cache/apt/archives/.\nnot enough space"
        ));
        assert!(!out_of_space_in(
            "error[E0433]: failed to resolve: use of undeclared crate"
        ));
        assert!(!out_of_space_in(
            "Compiling serde v1.0.200\nFinished release"
        ));
    }

    #[test]
    fn not_enough_disk_is_missing() {
        let mut s = healthy_for_sample(OsKind::Linux);
        s.cmd("df -Pk /home/sam", ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 50000000 45000000 5000000 90% /\n"));
        let r = run_checks(&s, &app(), &Options::default());
        assert_eq!(find(&r, "disk-space").status, Status::Missing);
    }

    #[test]
    fn unreachable_sites_depend_on_proxy() {
        let mut s = healthy_for_sample(OsKind::Linux);
        s.reachable.clear();
        let r = run_checks(&s, &app(), &Options::default());
        assert_eq!(find(&r, "reach-github").status, Status::Missing);
        s.env
            .insert("HTTPS_PROXY".into(), "http://proxy:3128".into());
        let r = run_checks(&s, &app(), &Options::default());
        assert_eq!(find(&r, "reach-github").status, Status::NeedsAttention);
    }

    #[test]
    fn pinned_toolchain_needs_attention_and_offers_full_install() {
        let mut a = app();
        a.rust.pinned = Some("1.99.1".into());
        let s = healthy_for_sample(OsKind::Windows);
        let r = run_checks(&s, &a, &Options::default());
        let i = find(&r, "rust-pinned");
        assert_eq!(i.status, Status::NeedsAttention);
        assert_eq!(
            i.fix.as_ref().unwrap().install.as_ref().unwrap().text,
            "rustup toolchain install 1.99.1 --profile minimal --component clippy --target wasm32-unknown-unknown"
        );
        assert_eq!(
            find(&r, "rust-component-clippy").status,
            Status::NeedsAttention
        );
        assert!(r.ready);
    }

    #[test]
    fn unknown_linux_gets_no_install_commands_but_still_checks() {
        let mut s = healthy_for_sample(OsKind::Linux);
        s.files.insert(
            "/etc/os-release".into(),
            "PRETTY_NAME=\"Gentoo\"\nID=gentoo\n".into(),
        );
        s.commands.remove("git --version");
        let r = run_checks(&s, &app(), &Options::default());
        assert_eq!(find(&r, "operating-system").status, Status::NeedsAttention);
        let g = find(&r, "git");
        assert!(g.fix.as_ref().unwrap().install.is_none());
        assert!(g
            .fix
            .as_ref()
            .unwrap()
            .advice
            .contains("apt, dnf and pacman"));
    }

    #[test]
    fn linux_kind_missing_from_app_file_needs_attention_with_a_guide() {
        // The sample lists apt names only. A Fedora (dnf) computer must not show "ready".
        let mut s = healthy_for_sample(OsKind::Linux);
        s.files.insert(
            "/etc/os-release".into(),
            "PRETTY_NAME=\"Fedora 41\"\nID=fedora\n".into(),
        );
        s.cmd("dnf --version", ok("4.21\n"));
        let r = run_checks(&s, &app(), &Options::default());
        let i = find(&r, "system-packages");
        assert_eq!(i.status, Status::NeedsAttention);
        assert!(i.found.contains("does not yet know"), "{}", i.found);
        assert!(i.found.contains("libssl-dev"), "{}", i.found);
        // An app file that lists fewer names for this kind of Linux than for another.
        let mut a = app();
        a.system.linux.dnf = vec!["openssl-devel".into()];
        a.system.linux.apt = vec!["libssl-dev".into(), "libgtk-3-dev".into()];
        s.cmd("rpm -q openssl-devel", ok(""));
        let r = run_checks(&s, &a, &Options::default());
        let i = find(&r, "system-packages");
        assert_eq!(i.status, Status::NeedsAttention);
        assert!(i.found.contains("may be incomplete"));
    }

    #[test]
    fn empty_windows_and_macos_lists_are_not_treated_as_unknown() {
        for os in [OsKind::Macos, OsKind::Windows] {
            let r = run_checks(&healthy_for_sample(os), &app(), &Options::default());
            assert!(r.items().all(|i| i.id != "system-packages"), "{os:?}");
        }
    }

    #[test]
    fn every_item_not_ready_has_full_instructions_on_each_system() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = FakeSystem::new(os); // nothing installed at all
            s.files.insert(
                "/etc/os-release".into(),
                "ID=ubuntu\nID_LIKE=debian\n".into(),
            );
            let opts = Options {
                source_folder: Some(projects(os)),
                check_again: "CHECK-AGAIN".into(),
                ..Options::default()
            };
            let r = run_checks(&s, &app(), &opts);
            for i in r.items() {
                assert!(!i.what.is_empty(), "{os:?} {}", i.id);
                if i.status == Status::Ready {
                    continue;
                }
                let f = i
                    .fix
                    .as_ref()
                    .unwrap_or_else(|| panic!("{os:?} {} has no instructions", i.id));
                assert!(!f.steps.is_empty(), "{os:?} {} has no steps", i.id);
                assert!(f.how_to_tell.contains("check again"), "{os:?} {}", i.id);
                assert!(
                    f.more_commands.iter().any(|m| m.command == "CHECK-AGAIN"),
                    "{os:?} {}",
                    i.id
                );
                if f.install.is_some() {
                    assert!(!f.what_happens.is_empty(), "{os:?} {}", i.id);
                    assert!(f.command.is_some(), "{os:?} {}", i.id);
                }
            }
            let listed = |optional: bool| {
                r.items()
                    .filter(|i| {
                        i.optional == optional
                            && i.status != Status::Ready
                            && i.fix.as_ref().is_some_and(|f| f.covered_by.is_none())
                    })
                    .count()
            };
            // Needed items are the steps; optional ones are the extras, apart.
            assert_eq!(r.next_steps.len(), listed(false));
            assert_eq!(r.optional_extras.len(), listed(true));
            assert!(r.next_steps.iter().all(|n| !n.optional));
        }
    }

    #[test]
    fn no_text_for_a_person_names_an_option_alone() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = FakeSystem::new(os);
            s.files
                .insert("/etc/os-release".into(), "ID=ubuntu\n".into());
            let r = run_checks(&s, &app(), &with_folder(os));
            let text = crate::output::terminal::render(&r) + &crate::output::html::render(&r);
            for bad in [
                "--deep",
                "run the checker with",
                "Run the checker with",
                "PATH",
                "toolchain",
                "stdout",
                "exit code",
            ] {
                assert!(!text.contains(bad), "{os:?}: \"{bad}\" appears");
            }
        }
    }

    #[test]
    fn next_steps_follow_the_order_things_must_be_done() {
        let s = FakeSystem::new(OsKind::Macos);
        let r = run_checks(&s, &app(), &with_folder(OsKind::Macos));
        let ids: Vec<&str> = r.next_steps.iter().map(|n| n.item_id.as_str()).collect();
        let pos = |id: &str| {
            ids.iter()
                .position(|x| *x == id)
                .unwrap_or_else(|| panic!("{id} not in {ids:?}"))
        };
        assert!(pos("package-installer") < pos("git"));
        assert!(pos("gh") < pos("gh-signed-in"));
        assert!(pos("gh-signed-in") < pos("source-code"));
        assert!(pos("source-code") < pos("build"));
        // Trunk is optional in this app file: an extra, never a step.
        assert!(!ids.contains(&"tool-trunk"));
        assert!(r.optional_extras.iter().any(|n| n.item_id == "tool-trunk"));
        assert_eq!(r.next_steps[0].number, 1);
    }

    #[test]
    fn build_needs_the_download_first() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let r = run_checks(&healthy_for_sample(os), &app(), &with_folder(os));
            let i = find(&r, "build");
            assert_eq!(i.status, Status::NeedsAttention);
            let f = i.fix.as_ref().unwrap();
            assert!(f.install.is_none());
            assert!(f.steps[0].contains("download the code"));
            // Only the pointer to the download step; no command repeated here.
            assert!(f.command.is_none());
        }
    }

    #[test]
    fn downloaded_code_gets_build_start_and_test_commands_in_its_folder() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy_for_sample(os);
            add_checkout(&mut s, MY_CHECKOUT);
            let r = run_checks(&s, &app(), &with_folder(os));
            let i = find(&r, "build");
            assert_eq!(i.status, Status::NeedsAttention);
            let f = i.fix.as_ref().unwrap();
            let target = platform::join(os, &projects(os), "demo");
            let cmd = f.install.as_ref().unwrap();
            assert_eq!(cmd.text, "cargo build -p demo");
            assert_eq!(cmd.run_in.as_deref(), Some(target.as_str()));
            assert_eq!(
                f.command.as_deref(),
                Some(format!("cd \"{target}\"\ncargo build -p demo").as_str())
            );
            assert!(f.what_happens.contains("long time"));
            let labels: Vec<&str> = f.more_commands.iter().map(|m| m.label.as_str()).collect();
            assert!(
                labels.iter().any(|l| l.starts_with("To start Demo")),
                "{labels:?}"
            );
            assert!(f
                .more_commands
                .iter()
                .any(|m| m.command.ends_with("cargo run -p demo")));
            assert!(f
                .more_commands
                .iter()
                .any(|m| m.command.ends_with("cargo test -p demo")));
        }
    }

    #[test]
    fn build_result_is_reported_in_plain_words() {
        let mut s = healthy_for_sample(OsKind::Linux);
        add_checkout(&mut s, MY_CHECKOUT);
        let ok_opts = Options {
            build_outcome: built_ok(),
            ..with_folder(OsKind::Linux)
        };
        let r = run_checks(&s, &app(), &ok_opts);
        let i = find(&r, "build");
        assert_eq!(i.status, Status::Ready);
        assert!(i.found.contains("It worked, and took 5 minutes 0 seconds"));
        assert!(i
            .fix
            .as_ref()
            .unwrap()
            .more_commands
            .iter()
            .any(|m| m.command.ends_with("cargo run -p demo")));
        let failed = Options {
            build_outcome: Some(crate::appbuild::BuildOutcome {
                ok: false,
                secs: 61,
                command: "cargo build -p demo".into(),
                last_lines: "error[E0425]: x".into(),
            }),
            ..with_folder(OsKind::Linux)
        };
        let r = run_checks(&s, &app(), &failed);
        let i = find(&r, "build");
        assert_eq!(i.status, Status::Missing);
        assert!(i.found.contains("error[E0425]"));
        assert!(i
            .fix
            .as_ref()
            .unwrap()
            .link
            .as_ref()
            .unwrap()
            .ends_with("/issues"));
    }

    #[test]
    fn parts_that_come_with_another_step_are_not_listed_twice() {
        let mut a = app();
        a.rust.pinned = Some("1.99.1".into());
        let r = run_checks(
            &healthy_for_sample(OsKind::Linux),
            &a,
            &with_folder(OsKind::Linux),
        );
        let clippy = find(&r, "rust-component-clippy");
        assert_eq!(
            clippy.fix.as_ref().unwrap().covered_by.as_deref(),
            Some("rust-pinned")
        );
        assert!(r
            .next_steps
            .iter()
            .all(|n| n.item_id != "rust-component-clippy"));
        assert!(r.next_steps.iter().any(|n| n.item_id == "rust-pinned"));
    }

    fn app_with_build(extra: &str) -> AppFile {
        parse(&format!("{SAMPLE}\n[build]\n{extra}")).unwrap()
    }

    fn downloaded(os: OsKind) -> FakeSystem {
        let mut s = healthy_for_sample(os);
        add_checkout(&mut s, MY_CHECKOUT);
        s
    }

    #[test]
    fn settings_and_several_packages_reach_the_build_command_on_each_system() {
        let a = app_with_build(
            "build_args = [\"build\", \"--release\", \"-p\", \"demo\", \"-p\", \"demo-cli\"]\nbuild_env = { CARGO_BUILD_JOBS = \"1\" }\n",
        );
        for (os, text) in [
            (
                OsKind::Linux,
                "CARGO_BUILD_JOBS=1 cargo build --release -p demo -p demo-cli",
            ),
            (
                OsKind::Macos,
                "CARGO_BUILD_JOBS=1 cargo build --release -p demo -p demo-cli",
            ),
            (
                OsKind::Windows,
                "$env:CARGO_BUILD_JOBS=\"1\"; cargo build --release -p demo -p demo-cli",
            ),
        ] {
            let r = run_checks(&downloaded(os), &a, &with_folder(os));
            let f = find(&r, "build").fix.clone().unwrap();
            let cmd = f.install.unwrap();
            assert_eq!(cmd.text, text);
            assert_eq!(
                cmd.env,
                vec![("CARGO_BUILD_JOBS".to_string(), "1".to_string())]
            );
            assert!(f.command.unwrap().ends_with(text));
        }
    }

    #[test]
    fn deep_check_runs_with_its_setting() {
        let a = app_with_build(
            "check_args = [\"check\", \"-p\", \"demo\"]\ncheck_env = { SQLX_OFFLINE = \"true\" }\n",
        );
        let mut s = downloaded(OsKind::Linux);
        s.cmd("SQLX_OFFLINE=true cargo check -p demo", ok(""));
        let opts = Options {
            deep: true,
            ..with_folder(OsKind::Linux)
        };
        let r = run_checks(&s, &a, &opts);
        assert!(r.deep_check_ran);
        assert_eq!(find(&r, "build").status, Status::Ready);
        assert!(s
            .ran
            .borrow()
            .iter()
            .any(|c| c == "SQLX_OFFLINE=true cargo check -p demo"));
    }

    #[test]
    fn start_and_test_steps_are_shown_and_only_start_steps_reach_the_start_offer() {
        let a = app_with_build(
            "[[build.start]]\ncargo = [\"xtask\", \"models\"]\n\
             [[build.start]]\ncargo = [\"run\", \"--release\", \"-p\", \"demo\"]\napp_words = [\"--sample\", \"--control\", \"7990\"]\nnote = \"Add the name of a file after --sample to open it.\"\n\
             [[build.test]]\ncargo = [\"xtask\", \"ci\", \"--quick\"]\n",
        );
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let s = downloaded(os);
            let r = run_checks(&s, &a, &with_folder(os));
            let f = find(&r, "build").fix.clone().unwrap();
            let cmds: Vec<&str> = f.more_commands.iter().map(|m| m.command.as_str()).collect();
            assert!(
                cmds.iter().any(|c| c.ends_with("cargo xtask models")),
                "{cmds:?}"
            );
            assert!(cmds
                .iter()
                .any(|c| c.ends_with("cargo run --release -p demo -- --sample --control 7990")));
            assert!(cmds.iter().any(|c| c.ends_with("cargo xtask ci --quick")));
            assert!(f
                .more_commands
                .iter()
                .any(|m| m.label.contains("part 1 of 2")));
            assert!(f
                .more_commands
                .iter()
                .any(|m| m.label.contains("Note: Add the name of a file")));
            // The only thing the checker may run here is the build.
            assert_eq!(f.install.as_ref().unwrap().args[0], "build");
            // The start steps (and never the test steps) become the start commands
            // the "get ready" script offers after a build that worked.
            let start = r.app_start.as_ref().unwrap();
            let words: Vec<String> = start
                .commands
                .iter()
                .map(|c| c.text().to_string())
                .collect();
            assert_eq!(
                words,
                [
                    "cargo xtask models",
                    "cargo run --release -p demo -- --sample --control 7990"
                ]
            );
            // Going through the items one at a time never starts the app or its tests:
            // the one place a start step may run is the script's offer at the end.
            for _ in 0..10 {
                s.answer(true);
            }
            crate::fix::offer_fixes(&s, &r, None);
            for ran in s.ran.borrow().iter().chain(s.ran_visible.borrow().iter()) {
                assert!(
                    !ran.contains("xtask")
                        && !ran.contains("cargo run")
                        && !ran.contains("cargo test"),
                    "{os:?} ran {ran}"
                );
            }
        }
    }

    #[test]
    fn project_scripts_are_shown_with_the_right_prefix_per_system() {
        let a = app_with_build(
            "[[build.start]]\nscript = \"script/demo/unix_dev.sh\"\nsystems = [\"macos\", \"linux\"]\n\
             [[build.start]]\nscript = \"script/demo/windows_frontend_dev.ps1\"\nsystems = [\"windows\"]\nkeeps_running = true\n\
             [[build.start]]\nscript = \"script/demo/windows_rust_dev.ps1\"\nsystems = [\"windows\"]\n",
        );
        let r = run_checks(&downloaded(OsKind::Macos), &a, &with_folder(OsKind::Macos));
        let f = find(&r, "build").fix.clone().unwrap();
        assert_eq!(
            f.more_commands[0].command,
            "cd \"/Users/sam/Projects/demo\"\n./script/demo/unix_dev.sh"
        );
        let r = run_checks(
            &downloaded(OsKind::Windows),
            &a,
            &with_folder(OsKind::Windows),
        );
        let f = find(&r, "build").fix.clone().unwrap();
        assert!(f.more_commands[0]
            .command
            .ends_with(".\\script\\demo\\windows_frontend_dev.ps1"));
        assert!(f.more_commands[0]
            .label
            .contains("open a new terminal window"));
        assert!(f.more_commands[1]
            .command
            .ends_with(".\\script\\demo\\windows_rust_dev.ps1"));
    }

    #[test]
    fn what_it_is_and_why_differ_for_every_item() {
        let s = FakeSystem::new(OsKind::Macos);
        let mut a = app();
        a.rust.pinned = Some("1.99.1".into());
        let r = run_checks(&s, &a, &with_folder(OsKind::Macos));
        for i in r.items() {
            assert_ne!(i.what, i.why, "{}", i.id);
            if !i.id.starts_with("tool-") {
                assert!(
                    i.why.starts_with("Without") || i.why.starts_with("With too little"),
                    "{}: {}",
                    i.id,
                    i.why
                );
            }
        }
    }

    #[test]
    fn a_note_joins_its_heading_without_doubled_marks() {
        let a = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.start]]\ncargo = [\"run\", \"-p\", \"demo\"]\nnote = \"Add a file name if you like.\"\nkeeps_running = true\n[[build.start]]\ncargo = [\"run\", \"-p\", \"demo-cli\"]\n"
        ))
        .unwrap();
        let mut s = healthy_for_sample(OsKind::Linux);
        add_checkout(&mut s, MY_CHECKOUT);
        let r = run_checks(&s, &a, &with_folder(OsKind::Linux));
        let text = crate::output::terminal::render(&r) + &crate::output::html::render(&r);
        for bad in [".:", "like..", "like. .", "?:", "!:"] {
            assert!(!text.contains(bad), "{bad}");
        }
        assert!(text.contains("Note: Add a file name if you like. This keeps running"));
    }

    #[test]
    fn people_see_the_alpha_version_and_machines_the_package_version() {
        assert_eq!(crate::DISPLAY_VERSION, "0.01 alpha");
        assert_eq!(env!("CARGO_PKG_VERSION"), "0.0.1-alpha");
        let r = run_checks(&FakeSystem::new(OsKind::Linux), &app(), &Options::default());
        assert_eq!(r.checker_version, "0.0.1-alpha");
        assert!(crate::output::html::render(&r).contains("Made by setupcheck 0.01 alpha."));
        let p = crate::script::plan(&r);
        let script = crate::script::render(&r, &p, OsKind::Linux).unwrap();
        assert!(script.contains("made by setupcheck 0.01 alpha for this computer"));
    }
}
