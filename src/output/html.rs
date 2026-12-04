//! The HTML results page: one self-contained file with nothing loaded from the
//! internet. Its only script adds Copy buttons; the page reads the same without it.

use crate::report::{Item, LinkOut, Report, Status};

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Only https links are made clickable; anything else is shown as text.
fn link(url: &str, text: &str) -> String {
    if url.starts_with("https://") {
        format!("<a href=\"{}\">{}</a>", escape(url), escape(text))
    } else {
        escape(text)
    }
}

/// `2026-12-04T12:09:51Z` as `4 December 2026, 12:09 (UTC)`.
fn plain_time(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let parse = || -> Option<String> {
        let (date, time) = iso.split_once('T')?;
        let mut d = date.split('-');
        let (y, m, day) = (
            d.next()?,
            d.next()?.parse::<usize>().ok()?,
            d.next()?.parse::<u32>().ok()?,
        );
        let month = MONTHS.get(m.checked_sub(1)?)?;
        Some(format!("{day} {month} {y}, {} (UTC)", time.get(..5)?))
    };
    parse().unwrap_or_else(|| iso.to_string())
}

const STYLE: &str = r#"
body { font-family: -apple-system, "Segoe UI", Roboto, Helvetica, Arial, sans-serif; margin: 0; background: #f6f5f2; color: #222; line-height: 1.55; font-size: 17px; }
main { max-width: 880px; margin: 0 auto; padding: 24px 20px 60px; }
header.summary { border-radius: 10px; padding: 18px 22px; margin-bottom: 22px; }
header.ready { background: #e4f2e7; border: 1px solid #9cc9a6; }
header.notready { background: #fbefe3; border: 1px solid #e3b98d; }
h1 { font-size: 1.7em; margin: 0 0 6px; }
h2 { font-size: 1.3em; margin: 34px 0 10px; border-bottom: 1px solid #ddd; padding-bottom: 4px; }
h3 { font-size: 1.08em; }
.muted { color: #555; }
.box { background: #fff; border: 1px solid #ddd; border-radius: 8px; padding: 12px 18px; margin: 12px 0; }
.card { background: #fff; border: 1px solid #ddd; border-radius: 8px; padding: 12px 18px; margin: 12px 0; }
.card h3 { margin: 0 0 6px; display: flex; justify-content: space-between; gap: 12px; }
.badge { font-size: 0.85em; font-weight: 600; padding: 2px 10px; border-radius: 12px; white-space: nowrap; }
.badge.ready { background: #e4f2e7; color: #1d5b2c; }
.badge.needs-attention { background: #fff4d6; color: #6b4e00; }
.badge.missing { background: #fbe3e1; color: #8a1f17; }
.card.missing { border-left: 5px solid #c0473d; }
.card.needs-attention { border-left: 5px solid #d9a521; }
.card.ready { border-left: 5px solid #5a9e6a; }
.card p { margin: 4px 0; }
.found { white-space: pre-wrap; }
.todo { background: #faf9f6; border-radius: 6px; padding: 8px 14px; margin-top: 10px; }
.label { font-weight: 600; margin: 10px 0 2px; }
pre.cmd { background: #2b2b2b; color: #f4f4f4; padding: 10px 12px; border-radius: 6px; overflow-x: auto; white-space: pre-wrap; word-break: break-all; margin: 4px 0 10px; font-size: 0.95em; }
button.copy { display: block; margin-top: 6px; font: inherit; font-size: 0.9em; padding: 3px 14px; border-radius: 6px; border: 1px solid #888; background: #fff; cursor: pointer; }
ol.next > li { margin-bottom: 14px; }
.warning { background: #fbe3e1; border: 1px solid #c0473d; border-radius: 6px; padding: 8px 12px; }
code { background: rgba(0,0,0,0.05); padding: 0 4px; border-radius: 3px; word-break: break-all; }
ul.links { padding-left: 20px; }
ul.links li { margin: 4px 0; }
details summary { cursor: pointer; font-weight: 600; }
footer { margin-top: 40px; font-size: 0.9em; color: #666; }
"#;

/// Adds a Copy button above every command. Without it the commands can still be
/// selected and copied by hand.
const SCRIPT: &str = r#"
document.querySelectorAll('pre.cmd').forEach(function (pre) {
  var b = document.createElement('button');
  b.type = 'button'; b.className = 'copy'; b.textContent = 'Copy';
  function done(word) { b.textContent = word; setTimeout(function () { b.textContent = 'Copy'; }, 2500); }
  function byHand() {
    var r = document.createRange(); r.selectNodeContents(pre);
    var sel = window.getSelection(); sel.removeAllRanges(); sel.addRange(r);
    try { document.execCommand('copy'); done('Copied'); } catch (e) { done('Now press the copy keys'); }
  }
  b.onclick = function () {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(pre.textContent).then(function () { done('Copied'); }, byHand);
    } else { byHand(); }
  };
  pre.parentNode.insertBefore(b, pre);
});
"#;

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn cmd_block(cmd: &str) -> String {
    format!("<pre class=\"cmd\">{}</pre>\n", escape(cmd))
}

fn item_html(i: &Item) -> String {
    let status_class = match i.status {
        Status::Ready => "ready",
        Status::NeedsAttention => "needs-attention",
        Status::Missing => "missing",
    };
    let mut h = format!(
        "<div class=\"card {status_class}\" id=\"item-{}\"><h3><span>{}{}</span><span class=\"badge {status_class}\">{}</span></h3>\n",
        escape(&i.id),
        escape(&i.name),
        if i.optional { " <span class=\"muted\">(optional)</span>" } else { "" },
        i.status.words()
    );
    h.push_str(&format!(
        "<p><strong>What it is:</strong> {}</p>\n",
        escape(&i.what)
    ));
    h.push_str(&format!(
        "<p><strong>Why it is needed:</strong> {}</p>\n",
        escape(&i.why)
    ));
    h.push_str(&format!(
        "<p class=\"found\"><strong>What was found:</strong> {}</p>\n",
        escape(&i.found)
    ));
    if let Some(f) = &i.fix {
        h.push_str("<div class=\"todo\">");
        if !f.advice.is_empty() {
            h.push_str(&format!(
                "<p class=\"label\">What to do</p><p>{}</p>\n",
                escape(&f.advice)
            ));
        }
        if !f.steps.is_empty() {
            h.push_str("<ol>\n");
            for s in &f.steps {
                h.push_str(&format!("<li>{}</li>\n", escape(s)));
            }
            h.push_str("</ol>\n");
        }
        if let Some(cmd) = &f.command {
            h.push_str("<p class=\"label\">Command to copy</p>\n");
            h.push_str(&cmd_block(cmd));
        }
        if !f.what_happens.is_empty() {
            h.push_str(&format!(
                "<p class=\"label\">What will happen</p><p>{}</p>\n",
                escape(&f.what_happens)
            ));
        }
        if !f.how_to_tell.is_empty() {
            h.push_str(&format!(
                "<p class=\"label\">How to tell it worked</p><p>{}</p>\n",
                escape(&f.how_to_tell)
            ));
        }
        for m in &f.more_commands {
            h.push_str(&format!("<p class=\"label\">{}</p>\n", escape(&m.label)));
            h.push_str(&cmd_block(&m.command));
        }
        if let Some(l) = &f.link {
            h.push_str(&format!("<p>More help: {}</p>\n", link(l, l)));
        }
        h.push_str("</div>");
    }
    h.push_str("</div>\n");
    h
}

fn links_list(list: &[LinkOut]) -> String {
    let mut h = String::from("<ul class=\"links\">\n");
    for l in list {
        h.push_str(&format!(
            "<li>{} — {}</li>\n",
            link(&l.url, &l.url),
            escape(&l.purpose)
        ));
    }
    h.push_str("</ul>\n");
    h
}

pub fn render(report: &Report) -> String {
    let mut h = String::new();
    h.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    h.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    h.push_str(&format!(
        "<title>{} — setup check for {}</title>\n",
        escape(&report.headline),
        escape(&report.app.name)
    ));
    h.push_str(&format!(
        "<style>{STYLE}</style>\n</head>\n<body>\n<main>\n"
    ));

    let c = report.counts;
    h.push_str(&format!(
        "<header class=\"summary {}\"><h1>{}</h1>\n<p>This page shows whether this computer is set up to build <strong>{}</strong>, and what to do for anything that is not. \
         {} ready, {} need attention, {} missing.</p>\n",
        if report.ready { "ready" } else { "notready" },
        escape(&report.headline),
        escape(&report.app.name),
        c.ready,
        c.needs_attention,
        c.missing
    ));
    h.push_str("<p class=\"muted\">\"Missing\" means it is needed before the app can be built. \"Needs attention\" is worth doing, but does not stop a build.</p>\n");
    h.push_str(&format!(
        "<p>This check used the app file from <code>{}</code>.</p>\n",
        escape(&report.app_file.location)
    ));
    if let Some(w) = &report.app_file.warning {
        h.push_str(&format!(
            "<p class=\"warning\"><strong>Warning:</strong> {}</p>\n",
            escape(w)
        ));
    }
    h.push_str("<p><strong>Your fixes will be sent as:</strong></p><ul>\n");
    for (label, value) in report.identity.lines() {
        h.push_str(&format!("<li>{}: {}</li>\n", escape(label), escape(&value)));
    }
    h.push_str("</ul>\n<p class=\"muted\">This page shows your name and email; think before sharing it.</p>\n");
    if let Some(f) = &report.source_folder {
        h.push_str(&format!(
            "<p>The folder for the app's code: <code>{}</code></p>\n",
            escape(f)
        ));
    }
    h.push_str("</header>\n");

    // The ready-made message for the person's AI assistant.
    match &report.assistant_message {
        Some(m) => {
            h.push_str("<div class=\"box\" id=\"assistant\">\n<p class=\"label\">A message to give your AI assistant</p>\n");
            h.push_str("<p>Copy this whole message with the Copy button, open your AI assistant (for example Claude Code or Codex) in the folder with the app's code, paste it in, and fill in the last line. It tells the assistant everything it needs to start.</p>\n");
            h.push_str(&cmd_block(m.trim_end()));
            if let Some(f) = &report.assistant_message_file {
                h.push_str(&format!(
                    "<p>The same message is saved in the file <code>{}</code></p>\n",
                    escape(f)
                ));
            }
            h.push_str("</div>\n");
        }
        None => h.push_str("<p class=\"muted\">A message to give your AI assistant will appear here once the app's code is downloaded.</p>\n"),
    }

    // When the computer is ready: the same "Where things are" and "What to do
    // next" as the end of the window.
    if !report.where_things_are.is_empty() || !report.what_to_do_next.is_empty() {
        h.push_str("<div class=\"box\" id=\"done\">\n");
        if !report.where_things_are.is_empty() {
            h.push_str("<p class=\"label\">Where things are</p><ul>\n");
            for p in &report.where_things_are {
                h.push_str(&format!(
                    "<li>{}: <code>{}</code></li>\n",
                    escape(&p.what),
                    escape(&p.path)
                ));
            }
            h.push_str("</ul>\n");
        }
        if !report.what_to_do_next.is_empty() {
            h.push_str("<p class=\"label\">What to do next</p><ol>\n");
            for step in &report.what_to_do_next {
                let mut lines = step.lines();
                h.push_str(&format!("<li>{}", escape(lines.next().unwrap_or(""))));
                let rest: Vec<&str> = lines.collect();
                if !rest.is_empty() {
                    h.push_str(&cmd_block(&rest.join("\n")));
                }
                h.push_str("</li>\n");
            }
            h.push_str("</ol>\n");
        }
        h.push_str("</div>\n");
    }

    // 1. Get this computer ready.
    h.push_str("<h2 id=\"ready\">1. Get this computer ready</h2>\n");
    let paste_guide = || {
        let mut g = String::from(
            "<div class=\"box\" id=\"paste\"><p class=\"label\">How to paste a command</p>\n",
        );
        for line in &report.how_to_paste {
            g.push_str(&format!("<p>{}</p>\n", escape(line)));
        }
        g.push_str("</div>\n");
        g
    };
    let script = report.script.as_ref();
    let mut guide_shown = false;
    match script.map(|s| s.status.as_str()) {
        Some("script") => {
            let sc = script.unwrap_or_else(|| unreachable!());
            h.push_str("<p>If you typed no when setupcheck offered to get this computer ready in its own window, or you want to do it later, this is how to start the same steps. setupcheck has made a script that does every step in section 2 for you, in order. It lists them, asks you once before it starts, then runs straight through. It asks you only for what you can give: your password, your name and email, the GitHub sign-in in your web browser, whether to download the app's code (after saying how big it is), and at the very end whether to start the app.</p>\n");
            h.push_str(&format!(
                "<p><strong>The script:</strong> {}<br><strong>Where it is:</strong> <code>{}</code></p>\n",
                escape(&sc.file_name.clone().unwrap_or_default()),
                escape(&sc.file_path.clone().unwrap_or_default())
            ));
            h.push_str("<p class=\"label\">How to start the script</p><ol>\n");
            for line in &sc.how_to_start {
                h.push_str(&format!("<li>{}</li>\n", escape(line)));
            }
            h.push_str("</ol>\n");
            if let Some(cmd) = &sc.start_command {
                h.push_str("<p class=\"label\">Command to paste</p>\n");
                h.push_str(&cmd_block(cmd));
            }
            h.push_str(&paste_guide());
            guide_shown = true;
        }
        Some("refused") => {
            h.push_str(&format!(
                "<p>{}</p>\n",
                escape(
                    &script
                        .and_then(|s| s.refused_reason.clone())
                        .unwrap_or_default()
                )
            ));
        }
        Some("nothing-to-script") => {
            h.push_str("<p>What is left cannot be done by a script. Section 3 says what to do, step by step.</p>\n");
        }
        _ if report.next_steps.is_empty() => {
            h.push_str(&format!(
                "<p>This computer is ready for {}. No script is needed.</p>\n",
                escape(&report.app.name)
            ));
        }
        _ => {
            h.push_str(
                "<p>No script was made in this run. Section 3 says what to do, step by step.</p>\n",
            );
        }
    }

    // 2. What the script does.
    if let Some(sc) = script.filter(|s| s.status == "script") {
        h.push_str("<h2 id=\"script-steps\">2. What the script does</h2>\n<ol class=\"next\">\n");
        for st in &sc.steps {
            h.push_str(&format!(
                "<li><strong>{}</strong><p><strong>What it is:</strong> {}</p><p><strong>Why it is needed:</strong> {}</p><p><strong>How long:</strong> {}.</p><p><strong>What it asks you for:</strong> {}</p><p class=\"label\">The command it runs</p>{}</li>\n",
                escape(&capital(&st.title)),
                escape(&st.what),
                escape(&st.why),
                escape(&st.how_long),
                escape(&st.asks),
                cmd_block(&st.command)
            ));
        }
        h.push_str("</ol>\n");
        if !sc.not_done_by_script.is_empty() {
            h.push_str("<p class=\"label\">The script cannot do these; do them by hand (section 3 says how)</p><ul>\n");
            for n in &sc.not_done_by_script {
                h.push_str(&format!("<li>{}</li>\n", escape(n)));
            }
            h.push_str("</ul>\n");
        }
    }

    // 3. What is missing from this computer, in order, each with its command.
    h.push_str("<h2 id=\"next\">3. What is missing from this computer</h2>\n");
    if report.next_steps.is_empty() {
        h.push_str("<p>Nothing to do here. Everything needed is ready.</p>\n");
    } else {
        if !guide_shown {
            h.push_str(&paste_guide());
        }
        h.push_str("<p>These are the items that are not ready, in the order they must be done (some only work after others). If you use the script above, it does these for you. To do them by hand instead, do them one at a time. The full details for each are in section 4.</p>\n<ol class=\"next\">\n");
        for s in &report.next_steps {
            h.push_str(&format!(
                "<li><strong>{}</strong>{} — {} <a href=\"#item-{}\">(all the details)</a>",
                escape(&s.name),
                if s.optional {
                    " <span class=\"muted\">(optional)</span>"
                } else {
                    ""
                },
                escape(&s.what_to_do),
                escape(&s.item_id)
            ));
            if let Some(cmd) = &s.command {
                h.push_str(&cmd_block(cmd));
            }
            h.push_str("</li>\n");
        }
        h.push_str("</ol>\n");
        h.push_str("<p class=\"label\">Check again</p><p>When you have done these, check again with this command:</p>\n");
        h.push_str(&cmd_block(&report.check_again_command));
    }

    // 4. The full report.
    h.push_str("<h2 id=\"full\">4. The full report</h2>\n");
    h.push_str(&format!(
        "<h3>About {}</h3>\n<p>{}</p>\n<ul class=\"links\">\n",
        escape(&report.app.name),
        escape(&report.app.description)
    ));
    for (label, url) in [
        (
            "The app's project on GitHub (its \"repository\")",
            &report.app.repository,
        ),
        (
            "Its list of problems and requests (its \"issues\")",
            &report.app.issues,
        ),
        ("Its guide for contributors", &report.app.contributor_guide),
    ] {
        h.push_str(&format!("<li>{}: {}</li>\n", escape(label), link(url, url)));
    }
    h.push_str("</ul>\n");
    for (title, list) in [
        (
            "Other projects it is built from",
            &report.app.build_dependencies,
        ),
        ("Also useful", &report.app.other_links),
    ] {
        if list.is_empty() {
            continue;
        }
        if list.len() > 5 {
            h.push_str(&format!(
                "<details><summary>{} ({} links; click to show them)</summary>\n{}</details>\n",
                escape(title),
                list.len(),
                links_list(list)
            ));
        } else {
            h.push_str(&format!(
                "<p class=\"label\">{}</p>\n{}",
                escape(title),
                links_list(list)
            ));
        }
    }

    h.push_str(&format!(
        "<h3>This computer</h3>\n<ul><li>System: {}</li><li>Chip: {}</li><li>Checked at: {}</li></ul>\n",
        escape(&report.computer.system_name),
        escape(&report.computer.chip),
        escape(&plain_time(&report.checked_at))
    ));

    for g in &report.groups {
        h.push_str(&format!("<h3>{}</h3>\n", escape(&g.title)));
        // Items that are not ready first, so the work to do is at the top.
        // Optional items are for an AI assistant or a maintainer (in the JSON only).
        let mut items: Vec<&Item> = g.items.iter().filter(|i| !i.optional).collect();
        items.sort_by_key(|i| match i.status {
            Status::Missing => 0,
            Status::NeedsAttention => 1,
            Status::Ready => 2,
        });
        for i in items {
            h.push_str(&item_html(i));
        }
    }
    h.push_str(&format!(
        "<footer>Made by setupcheck {}. A check saves only its results (including the \"get ready\" script, which does nothing until you agree to its steps or start it yourself) and its own small settings file; nothing else on this computer is changed unless you agree.</footer>\n</main>\n<script>{SCRIPT}</script>\n</body>\n</html>\n",
        escape(crate::DISPLAY_VERSION)
    ));
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appfile::{parse, SAMPLE};
    use crate::checks::{run_checks, Options};
    use crate::fake::FakeSystem;
    use crate::system::OsKind;

    #[test]
    fn page_is_self_contained_and_escaped() {
        let mut s = FakeSystem::new(OsKind::Macos);
        s.cmd(
            "git --version",
            crate::fake::ok("git version 2.43.0 <script>alert(1)</script>\n"),
        );
        let r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
        let page = render(&r);
        assert!(page.starts_with("<!DOCTYPE html>"));
        // One small script only (the Copy buttons), nothing loaded from elsewhere.
        assert_eq!(page.matches("<script").count(), 1);
        assert!(!page.contains("<script src"));
        assert!(!page.contains("src="));
        assert!(!page.contains("<link"));
        assert!(page.contains("brew install git") || page.contains("Homebrew"));
        assert!(page.contains(&escape(&r.headline)));
    }

    #[test]
    fn time_is_shown_in_plain_words() {
        assert_eq!(
            plain_time("2026-12-04T12:09:51Z"),
            "4 December 2026, 12:09 (UTC)"
        );
        assert_eq!(plain_time("garbage"), "garbage");
    }

    #[test]
    fn non_https_links_are_not_clickable() {
        assert_eq!(link("javascript:alert(1)", "x"), "x");
        assert!(link("https://github.com/a/b", "x").starts_with("<a href"));
    }

    #[test]
    fn page_shows_app_file_source_and_warning() {
        let mut opts = Options::default();
        opts.source.location = "/home/sam/apps/demo.toml".into();
        let s = FakeSystem::new(OsKind::Linux);
        let page = render(&run_checks(&s, &parse(SAMPLE).unwrap(), &opts));
        assert!(page
            .contains("This check used the app file from <code>/home/sam/apps/demo.toml</code>"));
        assert!(!page.contains("class=\"warning\""));
        opts.source.warning = Some("Not from <the> app's repository.".into());
        let page = render(&run_checks(&s, &parse(SAMPLE).unwrap(), &opts));
        assert!(page.contains("class=\"warning\""));
        assert!(page.contains("Not from &lt;the&gt;"));
    }

    #[test]
    fn page_shows_who_fixes_are_sent_as_with_a_privacy_note() {
        let s = crate::fake::healthy(OsKind::Linux);
        let page = render(&run_checks(
            &s,
            &parse(SAMPLE).unwrap(),
            &Options::default(),
        ));
        assert!(page.contains("Your fixes will be sent as:"));
        assert!(page.contains("<li>Git email: sam@example.com</li>"));
        assert!(page.contains("<li>GitHub account: sam</li>"));
        assert!(page.contains("This page shows your name and email; think before sharing it."));
    }

    #[test]
    fn page_has_next_steps_paste_guide_and_copy_buttons() {
        let s = FakeSystem::new(OsKind::Macos);
        let r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
        let mut r = r;
        let plan = crate::script::plan(&r);
        r.script = Some(crate::report::ScriptInfo {
            status: "script".into(),
            file_name: Some("Get ready for Demo.command".into()),
            file_path: Some("/Users/sam/setupcheck-results/demo/Get ready for Demo.command".into()),
            start_command: Some(
                "bash '/Users/sam/setupcheck-results/demo/Get ready for Demo.command'".into(),
            ),
            steps: plan.steps.iter().map(|s| s.info.clone()).collect(),
            ..Default::default()
        });
        let page = render(&r);
        let one = page.find("1. Get this computer ready").unwrap();
        let paste = page.find("How to paste a command").unwrap();
        let two = page.find("2. What the script does").unwrap();
        let three = page.find("3. What is missing from this computer").unwrap();
        let four = page.find("4. The full report").unwrap();
        let first_card = page.find("class=\"card").unwrap();
        assert!(one < paste && paste < two && two < three && three < four && four < first_card);
        // Identity and the app file stay above section 1.
        assert!(page.find("Your fixes will be sent as").unwrap() < one);
        assert!(page.contains("Get ready for Demo.command"));
        assert!(page.contains("Press the Command key and the Space bar together"));
        assert!(!page.contains("Ctrl, Alt and T"));
        assert!(page.contains("<pre class=\"cmd\">"));
        assert!(page.contains("navigator.clipboard"));
    }

    #[test]
    fn a_long_list_of_links_is_folded_away_tidily() {
        let mut text = SAMPLE.to_string();
        for n in 0..12 {
            text.push_str(&format!("\n[[links.build_dependencies]]\nurl = \"https://github.com/example/lib{n}\"\nfor = \"Library {n}.\"\n"));
        }
        let app = parse(&text).unwrap();
        let page = render(&run_checks(
            &FakeSystem::new(OsKind::Linux),
            &app,
            &Options::default(),
        ));
        assert!(page.contains("<details><summary>Other projects it is built from (13 links"));
        // The sample's own library link plus the twelve added ones, each shown once.
        assert_eq!(
            page.matches("href=\"https://github.com/example/lib")
                .count(),
            13
        );
    }

    #[test]
    fn a_ready_computer_needs_no_script() {
        let mut s = crate::fake::healthy(OsKind::Linux);
        s.cmd("apt-get --version", crate::fake::ok("apt 2.7\n"));
        let mut r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
        for g in r.groups.iter_mut() {
            for i in g.items.iter_mut() {
                i.status = Status::Ready;
            }
        }
        r.next_steps.clear();
        r.script = Some(crate::report::ScriptInfo {
            status: "ready".into(),
            ..Default::default()
        });
        let page = render(&r);
        assert!(page.contains("This computer is ready for Demo. No script is needed."));
        assert!(!page.contains("2. What the script does"));
    }
}
