//! The one report model. The terminal summary, the HTML page and the JSON file
//! are all drawn from this.

use crate::install::InstallCommand;
use serde::Serialize;

/// Version of the JSON results shape (documented in the README).
pub const RESULTS_FORMAT: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Ready,
    NeedsAttention,
    Missing,
}

impl Status {
    pub fn words(self) -> &'static str {
        match self {
            Status::Ready => "Ready",
            Status::NeedsAttention => "Needs attention",
            Status::Missing => "Missing",
        }
    }
}

/// A label followed by a colon, without a colon after a full stop or other ending mark.
pub fn heading(label: &str) -> String {
    let l = label.trim_end();
    if l.ends_with(['.', '!', '?', ':']) {
        l.to_string()
    } else {
        format!("{l}:")
    }
}

/// A command shown for the person to copy, with a plain label saying what it is for.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct LabelledCommand {
    pub label: String,
    pub command: String,
}

/// What to do about an item that is not ready.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Fix {
    /// What is wrong and what to do, in plain words.
    pub advice: String,
    /// What to do, as numbered steps, one action each, in order.
    pub steps: Vec<String>,
    /// What will happen when the command runs: how long, what it asks, and what
    /// looks wrong but is normal.
    pub what_happens: String,
    /// How to tell it worked, and what to do next.
    pub how_to_tell: String,
    /// The command to copy for this item, exactly as it should be pasted (it may be
    /// several lines, for example moving into a folder first).
    pub command: Option<String>,
    /// Further commands to copy (for example to start the app, or to check again).
    pub more_commands: Vec<LabelledCommand>,
    /// When another item's step takes care of this one, that item's id. Such items
    /// are not listed separately in "What is missing from this computer" or offered on their own.
    pub covered_by: Option<String>,
    /// The install command for this system, if there is one. `--fix` offers to run it.
    pub install: Option<InstallCommand>,
    /// A command the person types themselves (for example signing in to GitHub).
    /// `--fix` never runs these.
    pub do_it_yourself: Option<String>,
    /// A web page with more help.
    pub link: Option<String>,
    /// A command that works only once Rust's installer (rustup) is there. The "get
    /// ready" script uses it after its step that installs rustup.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then_install: Option<InstallCommand>,
}

impl Fix {
    /// The command a person copies: their own lines if given, otherwise the install
    /// command, with the move into its folder first when it runs in one.
    pub fn command_to_copy(&self, os: crate::system::OsKind) -> Option<String> {
        self.do_it_yourself.clone().or_else(|| {
            self.install.as_ref().map(|c| match &c.run_in {
                Some(f) => format!("{}\n{}", crate::platform::cd_line(os, f), c.text),
                None => c.text.clone(),
            })
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// What it is, in one plain sentence.
    pub what: String,
    pub why: String,
    pub status: Status,
    /// What the checker found, in plain words.
    pub found: String,
    pub optional: bool,
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    pub id: String,
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LinkOut {
    pub url: String,
    #[serde(rename = "for")]
    pub purpose: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppOut {
    pub name: String,
    pub description: String,
    pub repository: String,
    pub issues: String,
    pub contributor_guide: String,
    pub build_dependencies: Vec<LinkOut>,
    pub other_links: Vec<LinkOut>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComputerOut {
    pub system: crate::system::OsKind,
    pub system_name: String,
    pub chip: String,
    pub linux_type: Option<crate::platform::LinuxFamily>,
}

/// Where the app file came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    #[default]
    LocalFile,
    Link,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AppFileSource {
    pub kind: SourceKind,
    /// The local path, or the https link the file was fetched from.
    pub location: String,
    /// Set when the file was fetched from a link outside the app's own repository.
    pub warning: Option<String>,
}

/// Who the person's fixes will be sent as.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Identity {
    pub git_name: Option<String>,
    pub git_email: Option<String>,
    pub github_account: Option<String>,
}

impl Identity {
    /// The three parts as label and value, with "not set" for a missing part.
    pub fn lines(&self) -> [(&'static str, String); 3] {
        let or =
            |v: &Option<String>, missing: &str| v.clone().unwrap_or_else(|| missing.to_string());
        [
            ("Git name", or(&self.git_name, "not set")),
            ("Git email", or(&self.git_email, "not set")),
            ("GitHub account", or(&self.github_account, "not signed in")),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Counts {
    pub ready: usize,
    pub needs_attention: usize,
    pub missing: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub results_format: u32,
    pub checker_version: String,
    pub checked_at: String,
    /// True when nothing is missing. Items that need attention do not stop a build.
    pub ready: bool,
    /// The first line of the terminal summary.
    pub headline: String,
    pub counts: Counts,
    pub app: AppOut,
    pub app_file: AppFileSource,
    /// The Git name and email and the GitHub account the fixes will be sent as.
    pub identity: Identity,
    /// The folder the app's source code goes in (its own subfolder is inside).
    pub source_folder: Option<String>,
    pub computer: ComputerOut,
    pub deep_check_ran: bool,
    /// The whole command that checks this computer again, ready to paste.
    pub check_again_command: String,
    /// How to open a terminal window and paste a command, for this system.
    pub how_to_paste: Vec<String>,
    /// Everything there is to do, numbered in the order it must be done.
    pub next_steps: Vec<NextStep>,
    /// Optional items that are not ready, each with its own command. Not needed to
    /// build the app; not in the script; not counted in the headline.
    pub optional_extras: Vec<NextStep>,
    /// The words that run this checker again for the same app: the full path of
    /// the checker, then the app file (or --url and its link).
    pub rerun_words: Vec<String>,
    /// The app's build command, in its folder, once the folder is known (used by
    /// the "get ready" script after it downloads the code).
    pub build_command: Option<InstallCommand>,
    /// How the "get ready" script starts the app after a build that worked: the
    /// app's folder and its start commands. `None` when the start steps are only
    /// shown (for example when one keeps running and needs a window of its own).
    pub app_start: Option<AppStart>,
    /// The size of the app's repository on GitHub, in kilobytes, when it could be
    /// had (signed in, code not downloaded yet). The download is at most this.
    pub code_size_kb: Option<u64>,
    /// The free space the app file says the app needs in all, in GB, when it says.
    pub disk_gb: Option<f64>,
    /// When a drive that matters is below the floor: the free space in words
    /// ("2.1 GB free on the drive of /x"). `None` when there is room (or it is not known).
    pub disk_low: Option<String>,
    /// True when it is below the lower floor: then nothing is offered to start.
    pub disk_too_low: bool,
    /// The full path of the results page, once it is saved.
    pub results_page: Option<String>,
    /// The full path of the JSON results, once they are saved.
    pub results_json: Option<String>,
    /// The ready-made message for the person's AI assistant, once the app's code
    /// is downloaded (see `prompt.rs`).
    pub assistant_message: Option<String>,
    /// Where that message is saved as a text file, beside the results.
    pub assistant_message_file: Option<String>,
    /// When the computer is ready: where the app's code, the built app and the
    /// results page are (each with its full path).
    pub where_things_are: Vec<Place>,
    /// When the computer is ready: what to do next, as numbered steps (a command
    /// to type is on the lines after its step).
    pub what_to_do_next: Vec<String>,
    /// The "get ready" script for this computer, when the results were saved.
    pub script: Option<ScriptInfo>,
    pub groups: Vec<Group>,
}

/// One place on this computer, for "Where things are".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub what: String,
    pub path: String,
}

/// Starting the app after a build that worked.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppStart {
    /// The app's own folder; the commands run there.
    pub folder: String,
    pub commands: Vec<crate::appbuild::StartCommand>,
}

/// The "get ready" script, as shown on the page and in the terminal.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ScriptInfo {
    /// "ready" (nothing to do), "script" (a script was written), "nothing-to-script"
    /// (things are left, but none a script can do) or "refused" (a value could not be
    /// made safe for the script).
    pub status: String,
    /// The script's file name, for example "Get ready for VectorCraft.sh".
    pub file_name: Option<String>,
    /// Where it was saved.
    pub file_path: Option<String>,
    /// How to start it, as numbered steps for this system.
    pub how_to_start: Vec<String>,
    /// The whole command that starts it, ready to paste.
    pub start_command: Option<String>,
    /// Its steps, in the order it does them.
    pub steps: Vec<ScriptStepInfo>,
    /// Items the script cannot do; they are done by hand.
    pub not_done_by_script: Vec<String>,
    /// Why no script was written, when refused.
    pub refused_reason: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ScriptStepInfo {
    pub number: usize,
    pub item_id: String,
    pub title: String,
    pub what: String,
    pub why: String,
    pub how_long: String,
    pub asks: String,
    pub command: String,
}

/// One entry of "What is missing from this computer".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NextStep {
    pub number: usize,
    pub item_id: String,
    /// The item's name.
    pub name: String,
    /// What to do, in plain words.
    pub what_to_do: String,
    /// The main command to copy for this step, if it has one.
    pub command: Option<String>,
    pub optional: bool,
}

/// The order in which things must be done: some only work after others
/// (the installer before what it installs, Git and sign-in before your own copy,
/// Rust before tools that Rust builds, the download before the build).
pub fn order_key(id: &str) -> u32 {
    match id {
        "operating-system" | "chip" | "disk-space" | "memory" | "reach-github" | "reach-crates" => {
            0
        }
        "package-installer" => 1,
        "system-compiler" => 2,
        "git" => 3,
        "git-name" | "git-email" => 4,
        "gh" => 5,
        "gh-signed-in" => 6,
        "curl" | "rustup" => 7,
        "rustc" | "cargo" => 8,
        "rust-pinned" => 9,
        _ if id.starts_with("rust-") => 10,
        "pkg-config" | "system-packages" => 11,
        _ if id.starts_with("tool-") => 12,
        "fork" => 13,
        "source-folder" => 14,
        "source-code" => 15,
        "build" => 16,
        _ => 17,
    }
}

fn not_ready(groups: &[Group], optional: bool) -> Vec<&Item> {
    let mut v: Vec<&Item> = groups
        .iter()
        .flat_map(|g| g.items.iter())
        .filter(|i| {
            i.optional == optional
                && i.status != Status::Ready
                && i.fix.as_ref().is_some_and(|f| f.covered_by.is_none())
        })
        .collect();
    v.sort_by_key(|i| order_key(&i.id));
    v
}

/// Items that are needed and not ready, in the order to do them. Optional items
/// are never among them: they are not steps of the script, not offered in the
/// checker's window, and do not stop the computer from being ready.
pub fn items_in_order(groups: &[Group]) -> Vec<&Item> {
    not_ready(groups, false)
}

/// Optional items that are not ready ("Optional extras"), in order.
pub fn optional_items(groups: &[Group]) -> Vec<&Item> {
    not_ready(groups, true)
}

pub fn next_steps(groups: &[Group], os: crate::system::OsKind) -> Vec<NextStep> {
    steps_from(items_in_order(groups), os)
}

/// The optional extras, numbered on their own.
pub fn optional_extras(groups: &[Group], os: crate::system::OsKind) -> Vec<NextStep> {
    steps_from(optional_items(groups), os)
}

fn steps_from(items: Vec<&Item>, os: crate::system::OsKind) -> Vec<NextStep> {
    items
        .into_iter()
        .enumerate()
        .map(|(n, i)| {
            let fix = i.fix.as_ref();
            NextStep {
                number: n + 1,
                item_id: i.id.clone(),
                name: i.name.clone(),
                what_to_do: fix.map(|f| f.advice.clone()).unwrap_or_default(),
                command: fix.and_then(|f| f.command_to_copy(os)),
                optional: i.optional,
            }
        })
        .collect()
}

/// How to open a terminal window and paste a command, for this system only.
pub fn how_to_paste(os: crate::system::OsKind) -> Vec<String> {
    use crate::system::OsKind;
    let (open, paste, enter) = match os {
        OsKind::Macos => (
            "Press the Command key and the Space bar together, type Terminal, and press Return. A window with a line you can type on opens. This is a terminal window.",
            "On the results page, click the Copy button next to the command. (Anywhere else, select the command with the mouse and press Command and C together.) Then click in the terminal window and press Command and V together to paste it.",
            "Return",
        ),
        OsKind::Windows => (
            "Click the Start button, type Terminal (or PowerShell), and press Enter. A window with a line you can type on opens. This is a terminal window.",
            "On the results page, click the Copy button next to the command. (Anywhere else, select the command with the mouse and press Ctrl and C together.) Then click in the terminal window and press Ctrl and V together to paste it, or click the right mouse button.",
            "Enter",
        ),
        _ => (
            "Press the Ctrl, Alt and T keys together (on Ubuntu and similar systems), or open the Terminal app from your list of applications. A window with a line you can type on opens. This is a terminal window.",
            "On the results page, click the Copy button next to the command. (Anywhere else, select the command with the mouse and press Ctrl and C together; in a terminal window, press Ctrl, Shift and C together.) Then click in the terminal window and press Ctrl, Shift and V together to paste it.",
            "Enter",
        ),
    };
    vec![
        format!("1. Open a terminal window. {open}"),
        format!("2. Paste the command. {paste}"),
        format!("3. Press {enter} to run it."),
        "4. Wait until it has finished. It has finished when the line you can type on comes back at the bottom of the window, ready for the next command.".to_string(),
        format!("5. If it asks for your password, type the password you use to log in to this computer and press {enter}. Nothing shows on the screen while you type the password. That is normal."),
        "6. When a command has finished, it is safe to close the window.".to_string(),
    ]
}

impl Report {
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.groups.iter().flat_map(|g| g.items.iter())
    }
}

pub fn count(groups: &[Group]) -> Counts {
    let mut c = Counts {
        ready: 0,
        needs_attention: 0,
        missing: 0,
    };
    // Optional items are not counted: they are not shown to the person.
    for i in groups
        .iter()
        .flat_map(|g| g.items.iter())
        .filter(|i| !i.optional)
    {
        match i.status {
            Status::Ready => c.ready += 1,
            Status::NeedsAttention => c.needs_attention += 1,
            Status::Missing => c.missing += 1,
        }
    }
    c
}

pub fn headline(app_name: &str, counts: Counts) -> String {
    match counts.missing {
        0 => format!("Ready to build {app_name}"),
        1 => "1 thing to fix".to_string(),
        n => format!("{n} things to fix"),
    }
}

/// The current time as an ISO 8601 UTC timestamp, without a date library.
pub fn now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    timestamp(secs)
}

pub fn timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_correct_dates() {
        assert_eq!(timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(timestamp(1_796_400_000), "2026-12-04T16:00:00Z");
        assert_eq!(timestamp(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn headline_counts_only_missing_items() {
        let c = Counts {
            ready: 5,
            needs_attention: 2,
            missing: 0,
        };
        assert_eq!(headline("ArtCraft", c), "Ready to build ArtCraft");
        assert_eq!(
            headline("ArtCraft", Counts { missing: 3, ..c }),
            "3 things to fix"
        );
        assert_eq!(
            headline("ArtCraft", Counts { missing: 1, ..c }),
            "1 thing to fix"
        );
    }
}
