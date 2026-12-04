//! The message for the person's AI assistant: one plain-text message, filled in
//! for this person, this app and this computer from the one report, ready to paste
//! into any assistant. The page, the saved file and the JSON all use this builder.
//! Everything in it from an app file is display text or a checked link; nothing in
//! it is run.

use crate::report::{Report, Status};

/// The file name of the saved message, beside the results.
pub fn file_name(app: &str) -> String {
    format!("Message for your AI assistant - {app}.txt")
}

/// Is the app's code downloaded (and linked to the app)?
pub fn code_downloaded(report: &Report) -> bool {
    report
        .items()
        .any(|i| i.id == "source-code" && i.status == Status::Ready)
}

/// Does this text name something optional (an optional tool or target, or the
/// word "optional")? Such things are never put in front of the person.
fn names_optional(report: &Report, text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("optional")
        || report.items().filter(|i| i.optional).any(|i| {
            let id =
                i.id.trim_start_matches("tool-")
                    .trim_start_matches("rust-target-")
                    .to_lowercase();
            (!id.is_empty() && t.contains(&id)) || t.contains(&i.name.to_lowercase())
        })
}

/// The message, or `None` before the code is downloaded.
pub fn assistant_message(report: &Report) -> Option<String> {
    if !code_downloaded(report) {
        return None;
    }
    let app = &report.app.name;
    let code = crate::closing::code_folder(report)?;
    let mut m: Vec<String> = Vec::new();
    let add = |s: &mut Vec<String>, l: String| s.push(l);

    add(
        &mut m,
        format!("I want to help fix a problem in {app}, an open-source app."),
    );
    add(
        &mut m,
        "I am a beginner and I do not write code. Please do the technical".into(),
    );
    add(
        &mut m,
        "steps for me, and explain what you do in plain words.".into(),
    );
    add(&mut m, String::new());
    add(
        &mut m,
        format!("{app}'s code is on this computer, in this folder:"),
    );
    add(&mut m, format!("  {code}"));
    add(&mut m, "Please work in that folder.".into());
    add(&mut m, String::new());

    let repo = crate::validate::github_repo_parts(&report.app.repository);
    if let (Some(account), Some((_, name))) = (&report.identity.github_account, &repo) {
        add(&mut m, "My own copy of the project on GitHub:".into());
        add(&mut m, format!("  https://github.com/{account}/{name}"));
    }
    add(&mut m, "The original project on GitHub:".into());
    add(&mut m, format!("  {}", report.app.repository));
    add(&mut m, "Its list of problems (Issues):".into());
    add(&mut m, format!("  {}", report.app.issues));
    add(&mut m, "Its guide for contributors:".into());
    add(&mut m, format!("  {}", report.app.contributor_guide));
    add(
        &mut m,
        "Please read the guide first and follow the project's rules,".into(),
    );
    add(
        &mut m,
        "including its rules about saying which problem you are taking".into(),
    );
    add(&mut m, "before you start on it.".into());

    let others: Vec<_> = report
        .app
        .other_links
        .iter()
        .filter(|l| !names_optional(report, &l.purpose) && !names_optional(report, &l.url))
        .collect();
    if !others.is_empty() {
        add(&mut m, String::new());
        add(&mut m, "Other useful pages:".into());
        for l in others {
            add(&mut m, format!("  {}", l.purpose));
            add(&mut m, format!("    {}", l.url));
        }
    }

    // The commands exactly as setupcheck shows them, with the move into the folder.
    let build_item = report.items().find(|i| i.id == "build");
    let fix = build_item.and_then(|i| i.fix.as_ref());
    let section = |s: &mut Vec<String>, title: &str, cmds: Vec<String>| {
        if cmds.is_empty() {
            return;
        }
        s.push(String::new());
        s.push(title.to_string());
        for c in cmds {
            for line in c.lines() {
                s.push(format!("  {line}"));
            }
        }
    };
    if let Some(b) = &report.build_command {
        let text = match &b.run_in {
            Some(f) => format!(
                "{}\n{}",
                crate::platform::cd_line(report.computer.system, f),
                b.text
            ),
            None => b.text.clone(),
        };
        section(
            &mut m,
            &format!("To build {app} on this computer:"),
            vec![text],
        );
    }
    let pick = |prefix: &str| -> Vec<String> {
        fix.map(|f| {
            f.more_commands
                .iter()
                .filter(|c| c.label.starts_with(prefix))
                .map(|c| c.command.clone())
                .filter(|c| !names_optional(report, c))
                .collect()
        })
        .unwrap_or_default()
    };
    section(&mut m, &format!("To start {app}:"), pick("To start"));
    section(&mut m, &format!("To run {app}'s tests:"), pick("To run"));

    if let Some(json) = &report.results_json {
        add(&mut m, String::new());
        add(
            &mut m,
            "What is installed on this computer is in this file from setupcheck:".into(),
        );
        add(&mut m, format!("  {json}"));
    }

    let id = &report.identity;
    let who: Vec<String> = [
        id.git_name.as_ref().map(|n| format!("  Name: {n}")),
        id.git_email.as_ref().map(|e| format!("  Email: {e}")),
        id.github_account
            .as_ref()
            .map(|a| format!("  GitHub account: {a}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !who.is_empty() {
        add(&mut m, String::new());
        add(&mut m, "My changes will be sent as:".into());
        m.extend(who);
    }

    m.push(String::new());
    m.push("What I would like you to do:".into());
    for (k, s) in [
        "Read the project's guide for contributors.".to_string(),
        "Help me choose a problem that nobody is already working on,".to_string()
            + "\n   or use the one I name below.",
        "Make the change.".into(),
        format!("Build {app} and run its tests, to check that the change works."),
        "Show me what changed, in plain words.".into(),
        "Ask me before you post anything to GitHub (comments, saying".to_string()
            + "\n   you are taking a problem, or pull requests).",
    ]
    .iter()
    .enumerate()
    {
        m.push(format!("{}. {s}", k + 1));
    }
    m.push(String::new());
    m.push(
        "The problem I want to work on: (paste its link here, or write 'help me choose')".into(),
    );
    Some(m.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::OsKind;

    const REMOTES: &str = "[remote \"origin\"]\n\turl = https://github.com/sam/demo.git\n[remote \"upstream\"]\n\turl = https://github.com/example/demo.git\n";

    /// The demo app's report, with its code downloaded into `folder` (or not).
    fn report(os: OsKind, folder: &str, downloaded: bool) -> Report {
        let mut s = crate::fake::healthy(os);
        let target = crate::platform::join(os, folder, "demo");
        s.dir(folder, true);
        if downloaded {
            s.dir(&target, true);
            let cfg =
                crate::platform::join(os, &crate::platform::join(os, &target, ".git"), "config");
            s.files.insert(cfg, REMOTES.into());
        }
        let mut r = crate::checks::run_checks(
            &s,
            &crate::appfile::parse(crate::appfile::SAMPLE).unwrap(),
            &crate::checks::Options {
                source_folder: Some(folder.into()),
                ..Default::default()
            },
        );
        r.results_json = Some(match os {
            OsKind::Windows => "C:\\r\\demo-setup-check.json".into(),
            _ => "/r/demo-setup-check.json".into(),
        });
        r
    }

    #[test]
    fn the_message_is_filled_in_for_this_person_app_and_computer() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = match os {
                OsKind::Windows => "C:\\Users\\sam\\Projects",
                OsKind::Macos => "/Users/sam/Projects",
                _ => "/home/sam/Projects",
            };
            let r = report(os, folder, true);
            let m = assistant_message(&r).unwrap_or_else(|| panic!("{os:?}"));
            let code = crate::platform::join(os, folder, "demo");
            for want in [
                "I want to help fix a problem in Demo, an open-source app.".to_string(),
                "I am a beginner and I do not write code.".to_string(),
                format!("  {code}\nPlease work in that folder."),
                "My own copy of the project on GitHub:\n  https://github.com/sam/demo".to_string(),
                "The original project on GitHub:\n  https://github.com/example/demo".to_string(),
                "Its list of problems (Issues):\n  https://github.com/example/demo/issues"
                    .to_string(),
                "including its rules about saying which problem you are taking".to_string(),
                format!(
                    "To build Demo on this computer:\n  {}\n  cargo build -p demo",
                    crate::platform::cd_line(os, &code)
                ),
                format!(
                    "To start Demo:\n  {}\n  cargo run -p demo",
                    crate::platform::cd_line(os, &code)
                ),
                format!(
                    "To run Demo's tests:\n  {}\n  cargo test -p demo",
                    crate::platform::cd_line(os, &code)
                ),
                "What is installed on this computer is in this file from setupcheck:".to_string(),
                "  Name: Sam Example\n  Email: sam@example.com\n  GitHub account: sam".to_string(),
                "6. Ask me before you post anything to GitHub".to_string(),
                "The problem I want to work on: (paste its link here, or write 'help me choose')"
                    .to_string(),
            ] {
                assert!(m.contains(&want), "{os:?}: missing {want}\n{m}");
            }
            assert!(m.contains(r.results_json.as_ref().unwrap()));
            // Nothing optional: the web build tool is never named.
            assert!(!m.to_lowercase().contains("trunk"), "{m}");
            assert!(!m.to_lowercase().contains("optional"), "{m}");
            // Plain text: no formatting marks, short lines.
            assert!(!m.contains("**") && !m.contains('`') && !m.contains('#'));
            assert!(m.lines().all(|l| l.chars().count() <= 100), "{m}");
        }
    }

    #[test]
    fn a_folder_with_quote_marks_and_spaces_is_written_as_it_is() {
        let r = report(OsKind::Linux, "/home/sam/Sam's \"Projects\" & more", true);
        let m = assistant_message(&r).unwrap();
        assert!(m.contains("  /home/sam/Sam's \"Projects\" & more/demo\n"));
        assert!(m.contains("  cd '/home/sam/Sam'\\''s \"Projects\" & more/demo'\n"));
        let w = report(
            OsKind::Windows,
            "C:\\Users\\sam\\Sam's Projects & more",
            true,
        );
        let m = assistant_message(&w).unwrap();
        assert!(m.contains("  C:\\Users\\sam\\Sam's Projects & more\\demo\n"));
        assert!(m.contains("  cd \"C:\\Users\\sam\\Sam's Projects & more\\demo\"\n"));
    }

    #[test]
    fn there_is_no_message_before_the_code_is_downloaded() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let folder = if os == OsKind::Windows {
                "C:\\Users\\sam\\Projects"
            } else {
                "/home/sam/Projects"
            };
            let r = report(os, folder, false);
            assert!(assistant_message(&r).is_none(), "{os:?}");
            let page = crate::output::html::render(&r);
            assert!(page.contains("A message to give your AI assistant will appear here once the app's code is downloaded."));
        }
    }
}
