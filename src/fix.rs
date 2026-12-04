//! Going through the items: offer each one, one at a time, in the order they
//! must be done.
//!
//! Nothing runs without a yes for that item. Only commands built by the
//! install-command builder are run. Things the person must do themselves (such
//! as signing in to GitHub) are shown, never done.

use crate::appbuild::{took, BuildOutcome};
use crate::install::Installer;
use crate::report::{items_in_order, now_utc, Report};
use crate::system::System;

/// Show the warning about an app file from outside the app's own repository and
/// ask once whether to go on. Anything but a clear yes counts as no.
pub fn confirm_untrusted(sys: &dyn System, warning: &str) -> bool {
    sys.say("");
    sys.say(&format!("Warning: {warning}"));
    sys.say("Installing things, downloading the app or building it from this app file means trusting whoever wrote the file.");
    sys.ask_yes_no("Do you trust where this app file came from, and want to go on?")
}

/// What happened while going through the items.
#[derive(Debug, Default)]
pub struct FixOutcome {
    /// Lines for the install record.
    pub log: Vec<String>,
    /// The build of the app, if the person said yes to it.
    pub build: Option<BuildOutcome>,
    /// True when building the app was offered (whatever the answer).
    pub build_offered: bool,
}

/// Go through the items that are not ready, in the order they must be done.
/// With `only`, go through just the item with that id.
pub fn offer_fixes(sys: &dyn System, report: &Report, only: Option<&str>) -> FixOutcome {
    let mut out = FixOutcome {
        log: vec![format!(
            "setupcheck: going through the items for {}, started {}",
            report.app.name,
            now_utc()
        )],
        ..Default::default()
    };
    // Only what is needed: optional items are never offered.
    let todo: Vec<_> = items_in_order(&report.groups)
        .into_iter()
        .filter(|i| only.is_none_or(|id| i.id == id))
        .collect();
    if todo.is_empty() {
        sys.say("Nothing to do here.");
        out.log.push("Nothing to do.".into());
        return out;
    }
    sys.say(&format!(
        "There are {} things to go through, in the order they must be done. Nothing is done without a yes for each one.",
        todo.len()
    ));
    let total = todo.len();
    let mut offered: Vec<String> = Vec::new();
    for (n, item) in todo.into_iter().enumerate() {
        let Some(fix) = &item.fix else { continue };
        sys.say("");
        sys.say(&format!(
            "Step {} of {total}: {} ({})",
            n + 1,
            item.name,
            item.status.words()
        ));
        sys.say(&format!("  What it is: {}", item.what));
        sys.say(&format!(
            "  What was found: {}",
            item.found.lines().next().unwrap_or("")
        ));
        sys.say(&format!("  Why it is needed: {}", item.why));
        if !fix.advice.is_empty() {
            sys.say(&format!("  {}", fix.advice));
        }
        if let Some(cmd) = &fix.install {
            if offered.contains(&cmd.text) {
                sys.say(
                    "  This is done by a command already offered above. Nothing more to do here.",
                );
                out.log.push(format!(
                    "{}: same command as above, not offered again",
                    item.name
                ));
                continue;
            }
            offered.push(cmd.text.clone());
            sys.say(&format!("  The command that will run: {}", cmd.text));
            if let Some(folder) = &cmd.run_in {
                sys.say(&format!(
                    "  It runs in the folder {folder}, which is made first if it does not exist."
                ));
            }
            sys.say(&format!("  What will happen: {}", cmd.what_happens));
            if cmd.asks_for_password {
                sys.say("  The password is asked for by your computer, not by this checker. The checker does not see it or keep it.");
            }
            if cmd.installer == Installer::GhFork {
                for line in download_lines(sys, report, cmd) {
                    sys.say(&format!("  {line}"));
                }
            }
            let question = match cmd.installer {
                Installer::GhFork => {
                    format!("  {}", crate::script::download_question(&report.app.name))
                }
                Installer::CargoBuild => format!("  Build {} now?", report.app.name),
                _ => format!("  Install {} now?", item.name),
            };
            if cmd.installer == Installer::CargoBuild {
                out.build_offered = true;
            }
            if sys.ask_yes_no(&question) {
                let args: Vec<&str> = cmd.args.iter().map(|s| s.as_str()).collect();
                let started = std::time::Instant::now();
                let ok = match &cmd.run_in {
                    Some(folder) => {
                        let dir = std::path::Path::new(folder);
                        sys.make_dir(dir) && sys.run_visible_in(dir, &cmd.program, &args, &cmd.env)
                    }
                    None => sys.run_visible(&cmd.program, &args),
                };
                let secs = started.elapsed().as_secs();
                let result = if cmd.installer == Installer::CargoBuild {
                    out.build = Some(BuildOutcome {
                        ok,
                        secs,
                        command: cmd.text.clone(),
                        last_lines: "See the lines printed above in the terminal window.".into(),
                    });
                    if ok {
                        format!("The build worked. It took {}.", took(secs))
                    } else {
                        format!("The build stopped with an error after {}. The last lines printed above say what went wrong.", took(secs))
                    }
                } else if ok {
                    "It finished.".to_string()
                } else {
                    "It did not finish. The lines printed above say what went wrong.".to_string()
                };
                sys.say(&format!("  {result}"));
                if !ok {
                    // The output went to the window, not to setupcheck: the free
                    // space now tells whether the disk is full.
                    let (figures, full) = crate::checks::room_now(
                        sys,
                        cmd.run_in.as_deref().or(report.source_folder.as_deref()),
                    );
                    if full {
                        for (k, line) in crate::script::out_of_space_lines().iter().enumerate() {
                            sys.say(&format!("  {line}"));
                            if k == 0 && !figures.is_empty() {
                                sys.say(&format!("  {}", crate::script::free_now_line(&figures)));
                            }
                        }
                    } else if !figures.is_empty() {
                        sys.say(&format!("  {}", crate::script::free_now_line(&figures)));
                    }
                }
                out.log.push(format!(
                    "{} {}: ran \"{}\": {result}",
                    now_utc(),
                    item.name,
                    cmd.text
                ));
            } else {
                sys.say("  Skipped. Nothing was done.");
                out.log.push(format!(
                    "{} {}: skipped (answered no) \"{}\"",
                    now_utc(),
                    item.name,
                    cmd.text
                ));
                if cmd.installer == Installer::GhFork {
                    // Everything after the download needs the code: stop here.
                    sys.say(&format!(
                        "  {}",
                        crate::script::download_no_words(&report.app.name)
                    ));
                    break;
                }
            }
        } else if let Some(cmd) = fix.command.as_ref().or(fix.do_it_yourself.as_ref()) {
            sys.say("  This is one for you to do yourself, in another terminal window:");
            for (k, step) in fix.steps.iter().enumerate() {
                sys.say(&format!("    {}. {step}", k + 1));
            }
            sys.say("  Command to copy:");
            for line in cmd.lines() {
                sys.say(&format!("    {line}"));
            }
            if !fix.what_happens.is_empty() {
                sys.say(&format!("  What will happen: {}", fix.what_happens));
            }
            if let Some(l) = &fix.link {
                sys.say(&format!("  More help: {l}"));
            }
            sys.wait_for_enter(
                "  Press Enter here when you have done it, or to leave it for now. ",
            );
            out.log.push(format!(
                "{} {}: shown to do yourself \"{cmd}\"",
                now_utc(),
                item.name
            ));
        } else {
            for (k, step) in fix.steps.iter().enumerate() {
                sys.say(&format!("    {}. {step}", k + 1));
            }
            if let Some(l) = &fix.link {
                sys.say(&format!("  More help: {l}"));
            }
            out.log.push(format!(
                "{} {}: no command; steps shown",
                now_utc(),
                item.name
            ));
        }
    }
    out
}

/// What is said before the download: where it goes, the free space now, how big
/// the code is on GitHub, the room the build needs, and a warning when short.
fn download_lines(
    sys: &dyn System,
    report: &Report,
    cmd: &crate::install::InstallCommand,
) -> Vec<String> {
    let app = &report.app.name;
    let folder = cmd.run_in.clone().unwrap_or_default();
    let target = report
        .build_command
        .as_ref()
        .and_then(|b| b.run_in.clone())
        .unwrap_or_else(|| folder.clone());
    let free = crate::platform::free_disk_bytes(sys, Some(&folder));
    let size = report.code_size_kb.map(|k| k * 1024);
    let gb = crate::platform::gb_text;
    let mut v = crate::script::download_words(
        app,
        &target,
        free.map(gb).as_deref(),
        size.map(gb).as_deref(),
        report.disk_gb,
    );
    let need = size
        .unwrap_or(0)
        .max(report.disk_gb.map(|g| (g * 1e9) as u64).unwrap_or(0));
    if let Some(f) = free {
        if need > 0 && f < need {
            v.push(crate::script::short_of_room_words(app, &gb(f), &gb(need)));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appfile::{parse, SAMPLE};
    use crate::checks::{run_checks, Options};
    use crate::fake::{fail, healthy, ok};
    use crate::report::Status;
    use crate::system::OsKind;

    fn sample() -> crate::appfile::AppFile {
        parse(SAMPLE).unwrap()
    }

    #[test]
    fn optional_items_are_never_offered() {
        let mut s = healthy(OsKind::Linux);
        s.commands.remove("trunk --version");
        s.commands.remove("node --version");
        let r = run_checks(&s, &sample(), &Options::default());
        s.answer(false);
        s.answer(false);
        offer_fixes(&s, &r, None);
        let q = s.questions.borrow();
        assert!(q.iter().any(|x| x.contains("Node.js")), "{q:?}");
        assert!(!q.iter().any(|x| x.contains("Trunk")), "{q:?}");
        assert!(!s.said.borrow().iter().any(|l| l.contains("Trunk")));
    }

    #[test]
    fn nothing_runs_without_a_yes() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy(os);
            s.commands.remove("git --version");
            s.commands.remove("node --version");
            let r = run_checks(&s, &sample(), &Options::default());
            // No answers queued: every question is answered no.
            let log = offer_fixes(&s, &r, None).log;
            assert!(s.ran_visible.borrow().is_empty(), "{os:?}");
            assert!(log.iter().any(|l| l.contains("skipped")));
            assert!(
                s.questions.borrow().len() >= 2,
                "{os:?} asked {:?}",
                s.questions.borrow()
            );
        }
    }

    #[test]
    fn yes_runs_only_that_item_and_shows_the_command_first() {
        let mut s = healthy(OsKind::Linux);
        s.cmd("apt-get --version", ok("apt 2.7\n"));
        s.commands.remove("git --version");
        s.commands.remove("node --version");
        let r = run_checks(&s, &sample(), &Options::default());
        s.answer(true); // Git
        s.answer(false); // Node.js
        let log = offer_fixes(&s, &r, None).log;
        assert_eq!(
            *s.ran_visible.borrow(),
            vec!["sudo apt-get install git".to_string()]
        );
        let said = s.said.borrow();
        let shown = said
            .iter()
            .position(|l| l.contains("The command that will run: sudo apt-get install git"))
            .unwrap();
        let pw = said
            .iter()
            .position(|l| l.contains("does not see it"))
            .unwrap();
        assert!(shown < pw);
        assert!(log
            .iter()
            .any(|l| l.contains("Git: ran \"sudo apt-get install git\": It finished.")));
        assert!(log.iter().any(|l| l.contains("Node.js: skipped")));
    }

    #[test]
    fn install_then_recheck_shows_it_ready() {
        let mut s = healthy(OsKind::Macos);
        s.commands.remove("node --version");
        s.after_install.insert(
            "brew install node".into(),
            vec![("node --version".into(), ok("v24.13.0\n"))],
        );
        let app = sample();
        let before = run_checks(&s, &app, &Options::default());
        assert!(before
            .items()
            .any(|i| i.id == "tool-node" && i.status != Status::Ready));
        s.answer(true);
        offer_fixes(&s, &before, None);
        let after = run_checks(&s, &app, &Options::default());
        assert!(after
            .items()
            .any(|i| i.id == "tool-node" && i.status == Status::Ready));
    }

    #[test]
    fn github_sign_in_is_shown_not_run() {
        let mut s = healthy(OsKind::Windows);
        s.cmd("gh auth status", fail("not logged in"));
        let r = run_checks(&s, &sample(), &Options::default());
        for _ in 0..10 {
            s.answer(true);
        }
        offer_fixes(&s, &r, None);
        assert!(!s
            .ran
            .borrow()
            .iter()
            .any(|c| c.starts_with("gh auth login") || c.starts_with("gh repo fork")));
        assert!(s.said.borrow().iter().any(|l| l.contains("gh auth login")));
    }

    #[test]
    fn same_command_is_offered_once() {
        let mut s = healthy(OsKind::Linux);
        s.cmd("apt-get --version", ok("apt 2.7\n"));
        s.commands.remove("rustc --version");
        s.commands.remove("cargo --version");
        let r = run_checks(&s, &sample(), &Options::default());
        s.answer(true);
        s.answer(true);
        offer_fixes(&s, &r, None);
        assert_eq!(
            *s.ran_visible.borrow(),
            vec!["rustup default stable".to_string()]
        );
    }

    #[test]
    fn failed_install_is_logged_as_not_finished() {
        let mut s = healthy(OsKind::Windows);
        s.commands.remove("node --version");
        s.visible_fails
            .insert("winget install --id OpenJS.NodeJS.LTS --exact --source winget".into());
        let r = run_checks(&s, &sample(), &Options::default());
        s.answer(true);
        let log = offer_fixes(&s, &r, None).log;
        assert!(log.iter().any(|l| l.contains("did not finish")));
    }

    fn projects(os: OsKind) -> String {
        match os {
            OsKind::Windows => "C:\\Users\\sam\\Projects".into(),
            OsKind::Macos => "/Users/sam/Projects".into(),
            _ => "/home/sam/Projects".into(),
        }
    }

    #[test]
    fn yes_to_download_runs_exactly_the_one_command_in_the_source_folder() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let s = healthy(os);
            let opts = Options {
                source_folder: Some(projects(os)),
                ..Options::default()
            };
            let r = run_checks(&s, &sample(), &opts);
            s.answer(true);
            let log = offer_fixes(&s, &r, None).log;
            assert_eq!(
                *s.ran_visible_in.borrow(),
                vec![(
                    projects(os),
                    "gh repo fork example/demo --clone -- --filter=blob:none --progress"
                        .to_string()
                )],
                "{os:?}"
            );
            assert_eq!(s.ran_visible.borrow().len(), 1, "{os:?}");
            assert_eq!(*s.made_dirs.borrow(), vec![projects(os)]);
            let said = s.said.borrow();
            let explained = said.iter().position(|l| l.contains("public copy")).unwrap();
            let asked_after = s
                .questions
                .borrow()
                .iter()
                .any(|q| q.contains("Download Demo's code now?"));
            assert!(asked_after && explained < said.len());
            assert!(log.iter().any(|l| l
                .contains("gh repo fork example/demo --clone -- --filter=blob:none --progress")));
        }
    }

    #[test]
    fn the_download_says_where_how_much_room_and_how_big_before_asking() {
        // Linux: 400 GB free (healthy), size known: 1.5 GB on GitHub; disk_gb 10.
        let mut s = healthy(OsKind::Linux);
        s.cmd("gh api repos/example/demo --jq .size", ok("1464844\n"));
        let r = run_checks(
            &s,
            &sample(),
            &Options {
                source_folder: Some("/home/sam/Projects".into()),
                ..Options::default()
            },
        );
        assert_eq!(r.code_size_kb, Some(1_464_844));
        s.answer(false);
        offer_fixes(&s, &r, None);
        let said = s.said.borrow().join("\n");
        for line in [
            "  Demo's code will go in /home/sam/Projects/demo.",
            "  The drive of that folder has 410 GB free now.",
            "  The download is up to about 1.5 GB: that is the size of Demo's code on GitHub. It is usually less, because only the current version of each file comes down.",
            "  Building Demo needs a good deal more room than the code itself: the app file says to allow about 10 GB in all.",
            "  The code was not downloaded. Demo cannot be built without it. When you are ready, start setupcheck again: it carries on from here.",
        ] {
            assert!(said.contains(line), "missing {line}\n{said}");
        }
        assert!(!said.contains("There may not be enough room"));
        assert!(s
            .questions
            .borrow()
            .iter()
            .any(|q| q == "  Download Demo's code now?"));
        assert!(s.ran_visible_in.borrow().is_empty());

        // Size not known, and too little room for the 10 GB the app file asks.
        let mut s = healthy(OsKind::Linux);
        s.cmd(
            "df -Pk /home/sam",
            ok("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 50000000 45000000 5000000 90% /\n"),
        );
        let r = run_checks(
            &s,
            &sample(),
            &Options {
                source_folder: Some("/home/sam/Projects".into()),
                ..Options::default()
            },
        );
        assert_eq!(r.code_size_kb, None);
        s.answer(false);
        offer_fixes(&s, &r, None);
        let said = s.said.borrow().join("\n");
        assert!(said.contains("  How big Demo's code is could not be found out from GitHub, so the size of the download is not known."), "{said}");
        assert!(said.contains("  There may not be enough room: the drive has 5.1 GB free, and Demo needs about 10 GB."), "{said}");
    }

    #[test]
    fn a_failed_step_says_when_the_disk_is_full() {
        // A build that fails on a full disk (the output went to the window).
        let full = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 50000000 49500000 500000 99% /\n";
        for (df, out_of_space) in [(full, true), ("", false)] {
            let mut s = healthy(OsKind::Linux);
            s.commands.remove("node --version");
            if out_of_space {
                s.cmd("df -Pk /home/sam", ok(df));
            }
            s.visible_fails.insert("sudo apt-get install nodejs".into());
            let r = run_checks(&s, &sample(), &Options::default());
            s.answer(true);
            offer_fixes(&s, &r, None);
            let said = s.said.borrow().join("\n");
            if out_of_space {
                assert!(said.contains("  This computer has run out of disk space: that is why this step failed.\n  Free disk space now: 0.5 GB free on the drive of your home folder (/home/sam).\n  What to do:"), "{said}");
            } else {
                assert!(!said.contains("run out of disk space"));
                assert!(said.contains("  Free disk space now: 410 GB free on the drive of your home folder (/home/sam)."), "{said}");
            }
        }
    }

    #[test]
    fn no_to_download_runs_nothing() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let s = healthy(os);
            let opts = Options {
                source_folder: Some(projects(os)),
                ..Options::default()
            };
            let r = run_checks(&s, &sample(), &opts);
            s.answer(false);
            offer_fixes(&s, &r, None);
            assert!(s.ran_visible.borrow().is_empty());
            assert!(s.made_dirs.borrow().is_empty());
        }
    }

    #[test]
    fn build_is_offered_in_the_folder_and_its_result_kept() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            for yes in [true, false] {
                let mut s = healthy(os);
                let folder = projects(os);
                let target = crate::platform::join(os, &folder, "demo");
                s.dir(&folder, true);
                s.dir(&target, true);
                let cfg = crate::platform::join(
                    os,
                    &crate::platform::join(os, &target, ".git"),
                    "config",
                );
                s.files.insert(
                    cfg,
                    "[remote \"upstream\"]\n\turl = https://github.com/example/demo\n".into(),
                );
                let opts = Options {
                    source_folder: Some(folder.clone()),
                    ..Options::default()
                };
                let r = run_checks(&s, &sample(), &opts);
                s.answer(yes);
                let out = offer_fixes(&s, &r, None);
                assert!(s
                    .questions
                    .borrow()
                    .iter()
                    .any(|q| q.contains("Build Demo now?")));
                assert!(out.build_offered);
                if yes {
                    assert_eq!(
                        *s.ran_visible_in.borrow(),
                        vec![(target.clone(), "cargo build -p demo".to_string())],
                        "{os:?}"
                    );
                    assert!(out.build.unwrap().ok);
                } else {
                    assert!(s.ran_visible.borrow().is_empty());
                    assert!(out.build.is_none());
                }
            }
        }
    }
}
