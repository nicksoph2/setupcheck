use crate::report::{items_in_order, Report};

fn paste_guide(report: &Report) -> String {
    let mut out = String::from("\n  HOW TO PASTE A COMMAND INTO A TERMINAL WINDOW\n");
    for line in &report.how_to_paste {
        out.push_str(&format!("    {line}\n"));
    }
    out.push('\n');
    out
}

/// The terminal summary. The first line is the headline. Everything to do is
/// listed once, in the order it must be done, with full instructions.
pub fn render(report: &Report) -> String {
    let mut out = String::new();
    out.push_str(&report.headline);
    out.push('\n');
    let c = report.counts;
    out.push_str(&format!(
        "Checked {} on {}: {} ready, {} need attention, {} missing.\n",
        report.app.name, report.computer.system_name, c.ready, c.needs_attention, c.missing
    ));
    out.push_str("(\"Missing\" means it is needed before the app can be built. \"Needs attention\" is worth doing, but does not stop a build.)\n");
    out.push_str(&format!(
        "The app file used: {}\n",
        report.app_file.location
    ));
    if let Some(w) = &report.app_file.warning {
        out.push_str(&format!("Warning: {w}\n"));
    }
    out.push_str("Your fixes will be sent as:\n");
    for (label, value) in report.identity.lines() {
        out.push_str(&format!("  {label}: {value}\n"));
    }
    if let Some(f) = &report.source_folder {
        out.push_str(&format!("The folder for the app's code: {f}\n"));
    }
    let todo = items_in_order(&report.groups);

    // 1. Get this computer ready.
    out.push_str("\n1. GET THIS COMPUTER READY\n");
    let script = report.script.as_ref();
    let mut guide_shown = false;
    match script.map(|s| s.status.as_str()) {
        Some("script") => {
            let sc = script.unwrap_or_else(|| unreachable!());
            out.push_str("  setupcheck has made a script that does the steps below for you, in order. It is the way to start the same steps later, by yourself. It lists them, asks you once before it starts, then runs straight through.\n");
            out.push_str(&format!(
                "  The script: {}\n",
                sc.file_name.clone().unwrap_or_default()
            ));
            out.push_str(&format!(
                "  Where it is: {}\n",
                sc.file_path.clone().unwrap_or_default()
            ));
            out.push_str(&paste_guide(report));
            guide_shown = true;
            out.push_str("  How to start the script:\n");
            for (k, line) in sc.how_to_start.iter().enumerate() {
                out.push_str(&format!("    {}. {line}\n", k + 1));
            }
            if let Some(cmd) = &sc.start_command {
                out.push_str("  Command to paste:\n");
                out.push_str(&format!("      {cmd}\n"));
            }
        }
        Some("refused") => {
            out.push_str(&format!(
                "  {}\n",
                script
                    .and_then(|s| s.refused_reason.clone())
                    .unwrap_or_default()
            ));
        }
        Some("nothing-to-script") => {
            out.push_str("  What is left cannot be done by a script. The steps under \"What is missing from this computer\" below say what to do.\n");
        }
        _ if todo.is_empty() => {
            out.push_str(&format!(
                "  This computer is ready for {}. No script is needed.\n",
                report.app.name
            ));
            out.push_str("\nNothing to do here. Everything needed is ready.\n");
            return out;
        }
        _ => {
            out.push_str("  (No script was made in this run. The steps below say what to do.)\n");
        }
    }
    if todo.is_empty() {
        return out;
    }

    // 2. What the script does.
    if let Some(sc) = script.filter(|s| s.status == "script") {
        out.push_str("\n2. WHAT THE SCRIPT DOES\n");
        for st in &sc.steps {
            out.push_str(&format!(
                "  Step {} of {}: {}\n",
                st.number,
                sc.steps.len(),
                st.title
            ));
            out.push_str(&format!("    What it is: {}\n", st.what));
            out.push_str(&format!("    Why it is needed: {}\n", st.why));
            out.push_str(&format!("    How long: {}.\n", st.how_long));
            out.push_str(&format!("    What it asks you for: {}\n", st.asks));
            out.push_str("    The command it runs:\n");
            for line in st.command.lines() {
                out.push_str(&format!("        {line}\n"));
            }
        }
        if !sc.not_done_by_script.is_empty() {
            out.push_str("  The script cannot do these; do them by hand (see below):\n");
            for n in &sc.not_done_by_script {
                out.push_str(&format!("    - {n}\n"));
            }
        }
    }
    if !guide_shown
        && todo
            .iter()
            .any(|i| i.fix.as_ref().is_some_and(|f| f.command.is_some()))
    {
        out.push_str(&paste_guide(report));
    }
    out.push_str(&format!(
        "\n3. WHAT IS MISSING FROM THIS COMPUTER: {} things, numbered in the order to do them (some only work after others). The script above does these for you; this is the same work, one step at a time, if you prefer to do it by hand.\n",
        todo.len()
    ));
    let total = todo.len();
    for (n, i) in todo.into_iter().enumerate() {
        let Some(f) = &i.fix else { continue };
        out.push_str(&format!(
            "\nStep {} of {total}: {} ({}{})\n",
            n + 1,
            i.name,
            i.status.words(),
            if i.optional { ", optional" } else { "" }
        ));
        out.push_str(&format!("  What it is: {}\n", i.what));
        out.push_str(&format!("  Why it is needed: {}\n", i.why));
        let mut found = i.found.lines();
        out.push_str(&format!(
            "  What was found: {}\n",
            found.next().unwrap_or("")
        ));
        for line in found {
            out.push_str(&format!("      {line}\n"));
        }
        if !f.advice.is_empty() {
            out.push_str(&format!("  What to do: {}\n", f.advice));
        }
        for (k, step) in f.steps.iter().enumerate() {
            out.push_str(&format!("    {}. {step}\n", k + 1));
        }
        if let Some(cmd) = &f.command {
            out.push_str("  Command to copy:\n");
            for line in cmd.lines() {
                out.push_str(&format!("      {line}\n"));
            }
        }
        if !f.what_happens.is_empty() {
            out.push_str(&format!("  What will happen: {}\n", f.what_happens));
        }
        if !f.how_to_tell.is_empty() {
            out.push_str(&format!("  How to tell it worked: {}\n", f.how_to_tell));
        }
        for more in f.more_commands.iter().filter(|m| m.label != "Check again") {
            out.push_str(&format!("  {}\n", crate::report::heading(&more.label)));
            for line in more.command.lines() {
                out.push_str(&format!("      {line}\n"));
            }
        }
        if let Some(link) = &f.link {
            out.push_str(&format!("  More help: {link}\n"));
        }
    }
    out.push_str("\n4. THE FULL REPORT\n");
    for g in &report.groups {
        out.push_str(&format!("  {}\n", g.title));
        // Optional items are for an AI assistant or a maintainer (in the JSON only).
        for i in g.items.iter().filter(|i| !i.optional) {
            out.push_str(&format!(
                "    [{}] {}: {}\n",
                i.status.words(),
                i.name,
                i.found.lines().next().unwrap_or("")
            ));
        }
    }
    out.push_str("\nCHECK AGAIN\n");
    let enter = if report.computer.system == crate::system::OsKind::Macos {
        "Return"
    } else {
        "Enter"
    };
    out.push_str(&format!("  When you have done the steps above, check again. Copy this command, paste it into a terminal window and press {enter}:\n"));
    out.push_str(&format!("      {}\n", report.check_again_command));
    out
}

#[cfg(test)]
mod tests {
    use crate::appfile::{parse, SAMPLE};
    use crate::checks::{run_checks, Options};
    use crate::fake::FakeSystem;
    use crate::system::OsKind;

    #[test]
    fn first_line_is_the_headline() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = FakeSystem::new(os);
            s.files
                .insert("/etc/os-release".into(), "ID=fedora\n".into());
            let r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
            let text = super::render(&r);
            let first = text.lines().next().unwrap();
            assert!(first.ends_with("things to fix"), "{first}");
            assert!(text.contains("Command to copy:"), "{os:?}");
        }
    }

    #[test]
    fn shows_where_the_app_file_came_from_and_any_warning() {
        let mut opts = Options::default();
        opts.source.location = "https://raw.githubusercontent.com/someone/x/main/a.toml".into();
        opts.source.warning = Some("Not from the app's own repository.".into());
        let r = run_checks(
            &FakeSystem::new(OsKind::Linux),
            &parse(SAMPLE).unwrap(),
            &opts,
        );
        let text = super::render(&r);
        assert!(text.contains(
            "The app file used: https://raw.githubusercontent.com/someone/x/main/a.toml"
        ));
        assert!(text.contains("Warning: Not from the app's own repository."));
    }

    #[test]
    fn shows_who_fixes_are_sent_as() {
        let mut s = crate::fake::healthy(OsKind::Macos);
        s.commands.remove("git config --global --get user.email");
        let r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
        let text = super::render(&r);
        assert!(text.contains("Your fixes will be sent as:"));
        assert!(text.contains("  Git name: Sam Example"));
        assert!(text.contains("  Git email: not set"));
        assert!(text.contains("  GitHub account: sam"));
        assert!(text.lines().next().unwrap().ends_with("to fix"));
    }

    #[test]
    fn paste_guide_comes_before_the_first_command_and_check_again_at_the_end() {
        let s = FakeSystem::new(OsKind::Windows);
        let opts = Options {
            check_again: "& \"C:\\Program Files\\setupcheck.exe\" C:\\apps\\demo.toml".into(),
            ..Options::default()
        };
        let r = run_checks(&s, &parse(SAMPLE).unwrap(), &opts);
        let text = super::render(&r);
        let guide = text.find("HOW TO PASTE A COMMAND").unwrap();
        let first_cmd = text.find("Command to copy:").unwrap();
        assert!(guide < first_cmd);
        assert!(text.contains("Click the Start button, type Terminal"));
        assert!(text.contains("Step 1 of "));
        assert!(text.trim_end().ends_with(&opts.check_again));
    }

    #[test]
    fn nothing_to_do_is_said_plainly() {
        let mut s = crate::fake::healthy(OsKind::Linux);
        s.cmd("apt-get --version", crate::fake::ok("apt 2.7\n"));
        let mut r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
        for g in r.groups.iter_mut() {
            for i in g.items.iter_mut() {
                i.status = crate::report::Status::Ready;
            }
        }
        assert!(super::render(&r).contains("Nothing to do here."));
    }

    #[test]
    fn terminal_follows_the_page_order() {
        let s = FakeSystem::new(OsKind::Linux);
        let mut r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
        let plan = crate::script::plan(&r);
        r.script = Some(crate::report::ScriptInfo {
            status: "script".into(),
            file_name: Some("Get ready for Demo.sh".into()),
            file_path: Some("/home/sam/r/Get ready for Demo.sh".into()),
            start_command: Some("bash '/home/sam/r/Get ready for Demo.sh'".into()),
            steps: plan.steps.iter().map(|s| s.info.clone()).collect(),
            ..Default::default()
        });
        let text = super::render(&r);
        let pos = |t: &str| text.find(t).unwrap_or_else(|| panic!("{t} missing"));
        assert!(pos("Your fixes will be sent as") < pos("1. GET THIS COMPUTER READY"));
        assert!(pos("1. GET THIS COMPUTER READY") < pos("HOW TO PASTE"));
        assert!(pos("HOW TO PASTE") < pos("bash '/home/sam/r/Get ready for Demo.sh'"));
        assert!(pos("bash '/home/sam/r/Get ready for Demo.sh'") < pos("2. WHAT THE SCRIPT DOES"));
        assert!(pos("2. WHAT THE SCRIPT DOES") < pos("3. WHAT IS MISSING"));
        assert!(pos("3. WHAT IS MISSING") < pos("4. THE FULL REPORT"));
    }
}
