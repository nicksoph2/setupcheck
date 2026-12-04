//! The app file: everything the checker knows about one particular app.
//!
//! The program itself knows nothing about any app. It reads one of these files,
//! checks every value against the allowlists in `validate`, and refuses the whole
//! file with a plain message if anything is wrong.

use crate::validate::*;
use serde::Deserialize;

/// The only format version this program understands.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppFile {
    pub format: u32,
    pub app: AppInfo,
    pub links: Links,
    #[serde(default)]
    pub rust: RustNeeds,
    #[serde(default)]
    pub tools: Vec<Tool>,
    #[serde(default)]
    pub system: SystemNeeds,
    #[serde(default)]
    pub resources: Resources,
    #[serde(default)]
    pub deep_check: Option<DeepCheck>,
    #[serde(default)]
    pub build: Option<BuildCommands>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppInfo {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Links {
    pub repository: String,
    pub issues: String,
    pub contributor_guide: String,
    #[serde(default)]
    pub build_dependencies: Vec<Link>,
    #[serde(default)]
    pub other: Vec<Link>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub url: String,
    #[serde(rename = "for")]
    pub purpose: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RustNeeds {
    #[serde(default)]
    pub minimum: Option<String>,
    #[serde(default)]
    pub pinned: Option<String>,
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub optional_targets: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub id: String,
    pub name: String,
    pub why: String,
    #[serde(default)]
    pub program: Option<String>,
    #[serde(default)]
    pub cargo_subcommand: Option<String>,
    #[serde(default)]
    pub min_version: Option<String>,
    #[serde(default)]
    pub known_good: Option<String>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub install: ToolInstall,
}

/// Where a tool comes from on each system. Package names only, never commands.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolInstall {
    #[serde(default)]
    pub cargo_crate: Option<String>,
    #[serde(default)]
    pub winget: Option<String>,
    #[serde(default)]
    pub brew: Option<String>,
    #[serde(default)]
    pub apt: Option<String>,
    #[serde(default)]
    pub dnf: Option<String>,
    #[serde(default)]
    pub pacman: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemNeeds {
    #[serde(default)]
    pub windows: WindowsNeeds,
    #[serde(default)]
    pub macos: MacNeeds,
    #[serde(default)]
    pub linux: LinuxNeeds,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowsNeeds {
    #[serde(default)]
    pub winget: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacNeeds {
    #[serde(default)]
    pub brew: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinuxNeeds {
    #[serde(default)]
    pub apt: Vec<String>,
    #[serde(default)]
    pub dnf: Vec<String>,
    #[serde(default)]
    pub pacman: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resources {
    /// Free disk space needed, in gigabytes. 0 or missing means not known.
    #[serde(default)]
    pub disk_gb: f64,
    /// Memory needed, in gigabytes. 0 or missing means not known.
    #[serde(default)]
    pub memory_gb: f64,
}

/// The app's own cargo commands, all optional. The checker runs only `check`
/// and `build`; `run` and `test` are shown for the person to type.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildCommands {
    #[serde(default)]
    pub check_args: Option<Vec<String>>,
    #[serde(default)]
    pub build_args: Option<Vec<String>>,
    #[serde(default)]
    pub run_args: Option<Vec<String>>,
    #[serde(default)]
    pub test_args: Option<Vec<String>>,
    /// Settings for the check command, from a short built-in list.
    #[serde(default)]
    pub check_env: Option<std::collections::BTreeMap<String, String>>,
    /// Settings for the build command, from a short built-in list.
    #[serde(default)]
    pub build_env: Option<std::collections::BTreeMap<String, String>>,
    /// How to start the app: steps shown to the person, in order. Never run.
    #[serde(default)]
    pub start: Option<Vec<StepSpec>>,
    /// How to run the app's tests: steps shown to the person, in order. Never run.
    #[serde(default)]
    pub test: Option<Vec<StepSpec>>,
}

/// One step shown to the person: exactly one of `cargo` or `script`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepSpec {
    /// Cargo's words: run, test, xtask, nextest or tauri, then plain flags and words.
    #[serde(default)]
    pub cargo: Option<Vec<String>>,
    /// Words for the app itself, written after `--`.
    #[serde(default)]
    pub app_words: Option<Vec<String>>,
    /// Settings for this step, from the same built-in list.
    #[serde(default)]
    pub env: Option<std::collections::BTreeMap<String, String>>,
    /// A script inside the app's own folder, as a relative path with `/`.
    #[serde(default)]
    pub script: Option<String>,
    /// A short plain note shown with the step.
    #[serde(default)]
    pub note: Option<String>,
    /// Only on these systems (windows, macos, linux). Missing means all.
    #[serde(default)]
    pub systems: Option<Vec<String>>,
    /// True when the step keeps running (the next step goes in a new window).
    #[serde(default)]
    pub keeps_running: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeepCheck {
    pub cargo_args: Vec<String>,
}

/// A problem with an app file, already worded for a person.
#[derive(Debug, Clone, PartialEq)]
pub struct AppFileError(pub String);

impl std::fmt::Display for AppFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn bad(field: &str, what: &str) -> AppFileError {
    AppFileError(format!("The app file has a problem in \"{field}\": {what}"))
}

/// Read and check an app file. Any problem gives a plain message naming the field.
pub fn parse(text: &str) -> Result<AppFile, AppFileError> {
    let file: AppFile = toml::from_str(text).map_err(|e| {
        let at = e.span().map(|s| s.start.min(text.len()));
        let line = at
            .map(|a| format!(" (line {})", text[..a].matches('\n').count() + 1))
            .unwrap_or_default();
        let field = at
            .and_then(|a| field_at(text, a))
            .map(|f| format!(" in \"{f}\""))
            .unwrap_or_default();
        AppFileError(format!(
            "The app file could not be read{line}{field}: {}",
            e.message().trim()
        ))
    })?;
    validate(&file)?;
    Ok(file)
}

/// The field name (with its table) on the line at byte `at`, for error messages:
/// `name = 3` under `[app]` gives `app.name`.
fn field_at(text: &str, at: usize) -> Option<String> {
    let before = text.get(..at)?;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line = text[line_start..].lines().next()?;
    let (key, _) = line.split_once('=')?;
    let key = key.trim().trim_matches('"');
    if key.is_empty() || key.starts_with('[') || key.starts_with('#') {
        return None;
    }
    let table = before[..line_start]
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| l.starts_with('['))
        .map(|l| l.trim_matches(|c| c == '[' || c == ']').trim().to_string());
    Some(match table {
        Some(t) if !t.is_empty() => format!("{t}.{key}"),
        _ => key.to_string(),
    })
}

fn check_text(field: &str, value: &str, max: usize) -> Result<(), AppFileError> {
    if is_display_text(value, max) {
        Ok(())
    } else {
        Err(bad(
            field,
            &format!("it must be plain text of 1 to {max} characters with no control characters"),
        ))
    }
}

fn check_link(field: &str, value: &str) -> Result<(), AppFileError> {
    if is_github_link(value) {
        Ok(())
    } else {
        Err(bad(
            field,
            "links must start with https://github.com/ followed by an owner and a repository name",
        ))
    }
}

fn name_rule(field: &str) -> (fn(&str) -> bool, &'static str) {
    // The installer is the last part of the field name, for example "system.linux.apt".
    match field.rsplit('.').next().unwrap_or("") {
        "winget" => (is_winget_id, "letters, digits and . - + only"),
        "brew" => (
            is_brew_name,
            "a plain Homebrew name: letters, digits and . _ + - @ only, no /",
        ),
        "apt" => (is_apt_name, "letters, digits and . _ + - @ : only, no /"),
        _ => (
            is_dnf_or_pacman_name,
            "letters, digits and . _ + - @ only, no / or :",
        ),
    }
}

fn check_packages(field: &str, names: &[String]) -> Result<(), AppFileError> {
    let (ok, allowed) = name_rule(field);
    for (i, n) in names.iter().enumerate() {
        if !ok(n) {
            return Err(bad(
                &format!("{field}[{i}]"),
                &format!(
                    "\"{}\" is not an allowed package name ({allowed})",
                    n.escape_debug()
                ),
            ));
        }
    }
    Ok(())
}

fn check_opt_package(field: &str, name: &Option<String>) -> Result<(), AppFileError> {
    let (ok, allowed) = name_rule(field);
    if let Some(n) = name {
        if !ok(n) {
            return Err(bad(
                field,
                &format!(
                    "\"{}\" is not an allowed package name ({allowed})",
                    n.escape_debug()
                ),
            ));
        }
    }
    Ok(())
}

fn check_opt_version(field: &str, v: &Option<String>) -> Result<(), AppFileError> {
    if let Some(v) = v {
        if !is_version(v) {
            return Err(bad(
                field,
                &format!(
                    "\"{}\" is not a version; write it like 1.95 or 1.99.1",
                    v.escape_debug()
                ),
            ));
        }
    }
    Ok(())
}

fn check_size(field: &str, v: f64) -> Result<(), AppFileError> {
    if v.is_finite() && (0.0..=10_000.0).contains(&v) {
        Ok(())
    } else {
        Err(bad(
            field,
            "it must be a number of gigabytes between 0 and 10000",
        ))
    }
}

/// Check every value in the file against the allowlists.
pub fn validate(f: &AppFile) -> Result<(), AppFileError> {
    if f.format != FORMAT_VERSION {
        return Err(bad(
            "format",
            &format!(
                "this program reads format {FORMAT_VERSION}, but the file says {}. A newer version of setupcheck may be needed",
                f.format
            ),
        ));
    }
    check_text("app.name", &f.app.name, 60)?;
    check_text("app.description", &f.app.description, 300)?;

    check_link("links.repository", &f.links.repository)?;
    if github_repo_parts(&f.links.repository).is_none() {
        return Err(bad(
            "links.repository",
            "it must be exactly https://github.com/<owner>/<repository>, with nothing after the name",
        ));
    }
    check_link("links.issues", &f.links.issues)?;
    check_link("links.contributor_guide", &f.links.contributor_guide)?;
    for (list, name) in [
        (&f.links.build_dependencies, "links.build_dependencies"),
        (&f.links.other, "links.other"),
    ] {
        for (i, l) in list.iter().enumerate() {
            check_link(&format!("{name}[{i}].url"), &l.url)?;
            check_text(&format!("{name}[{i}].for"), &l.purpose, 300)?;
        }
    }

    check_opt_version("rust.minimum", &f.rust.minimum)?;
    if let Some(p) = &f.rust.pinned {
        if !is_toolchain(p) {
            return Err(bad(
                "rust.pinned",
                &format!(
                    "\"{}\" is not a Rust version; write it like 1.99.1",
                    p.escape_debug()
                ),
            ));
        }
    }
    for (list, name) in [
        (&f.rust.components, "rust.components"),
        (&f.rust.targets, "rust.targets"),
        (&f.rust.optional_targets, "rust.optional_targets"),
    ] {
        for (i, c) in list.iter().enumerate() {
            if !is_rustup_name(c) {
                return Err(bad(
                    &format!("{name}[{i}]"),
                    &format!(
                        "\"{}\" is not an allowed name (lower-case letters, digits, - and _ only)",
                        c.escape_debug()
                    ),
                ));
            }
        }
    }

    let mut seen_ids = Vec::new();
    for (i, t) in f.tools.iter().enumerate() {
        let p = format!("tools[{i}]");
        if !is_crate_name(&t.id) {
            return Err(bad(
                &format!("{p}.id"),
                "it must be a short name of letters, digits, - and _",
            ));
        }
        if seen_ids.contains(&t.id) {
            return Err(bad(
                &format!("{p}.id"),
                &format!("\"{}\" is used twice", t.id),
            ));
        }
        seen_ids.push(t.id.clone());
        check_text(&format!("{p}.name"), &t.name, 60)?;
        check_text(&format!("{p}.why"), &t.why, 300)?;
        match (&t.program, &t.cargo_subcommand) {
            (Some(prog), None) => {
                if !is_program_name(prog) {
                    return Err(bad(
                        &format!("{p}.program"),
                        "it must be a program name (letters, digits, . _ -), not a path or a command",
                    ));
                }
            }
            (None, Some(sub)) => {
                if !is_crate_name(sub) {
                    return Err(bad(
                        &format!("{p}.cargo_subcommand"),
                        "it must be a single word (letters, digits, - and _)",
                    ));
                }
            }
            _ => return Err(bad(
                &p,
                "give exactly one of \"program\" or \"cargo_subcommand\" so the tool can be found",
            )),
        }
        check_opt_version(&format!("{p}.min_version"), &t.min_version)?;
        check_opt_version(&format!("{p}.known_good"), &t.known_good)?;
        if let Some(c) = &t.install.cargo_crate {
            if !is_crate_name(c) {
                return Err(bad(
                    &format!("{p}.install.cargo_crate"),
                    "it must be a crate name (letters, digits, - and _)",
                ));
            }
        }
        check_opt_package(&format!("{p}.install.winget"), &t.install.winget)?;
        check_opt_package(&format!("{p}.install.brew"), &t.install.brew)?;
        check_opt_package(&format!("{p}.install.apt"), &t.install.apt)?;
        check_opt_package(&format!("{p}.install.dnf"), &t.install.dnf)?;
        check_opt_package(&format!("{p}.install.pacman"), &t.install.pacman)?;
    }

    check_packages("system.windows.winget", &f.system.windows.winget)?;
    check_packages("system.macos.brew", &f.system.macos.brew)?;
    check_packages("system.linux.apt", &f.system.linux.apt)?;
    check_packages("system.linux.dnf", &f.system.linux.dnf)?;
    check_packages("system.linux.pacman", &f.system.linux.pacman)?;

    check_size("resources.disk_gb", f.resources.disk_gb)?;
    check_size("resources.memory_gb", f.resources.memory_gb)?;

    if let Some(d) = &f.deep_check {
        crate::appbuild::validate_cargo_args(&d.cargo_args, &["check", "build", "test"])
            .map_err(|why| bad("deep_check.cargo_args", &why))?;
    }
    if let Some(b) = &f.build {
        use crate::appbuild::{
            validate_cargo_args, validate_settings, validate_shown_cargo, validate_steps,
        };
        for (field, args, sub) in [
            ("build.check_args", &b.check_args, "check"),
            ("build.build_args", &b.build_args, "build"),
        ] {
            if let Some(a) = args {
                validate_cargo_args(a, &[sub]).map_err(|why| bad(field, &why))?;
            }
        }
        for (field, args, sub) in [
            ("build.run_args", &b.run_args, "run"),
            ("build.test_args", &b.test_args, "test"),
        ] {
            if let Some(a) = args {
                if a.first().map(String::as_str) != Some(sub) {
                    return Err(bad(field, &format!("it must start with {sub}")));
                }
                validate_shown_cargo(a).map_err(|why| bad(field, &why))?;
            }
        }
        for (field, env) in [
            ("build.check_env", &b.check_env),
            ("build.build_env", &b.build_env),
        ] {
            if let Some(e) = env {
                validate_settings(e).map_err(|why| bad(field, &why))?;
            }
        }
        for (field, steps) in [("build.start", &b.start), ("build.test", &b.test)] {
            if let Some(st) = steps {
                validate_steps(st).map_err(|why| bad(field, &why))?;
            }
        }
    }
    Ok(())
}

impl AppFile {
    /// Owner and repository name of the app, from `links.repository`.
    pub fn repo_parts(&self) -> (String, String) {
        github_repo_parts(&self.links.repository).unwrap_or_default()
    }

    /// A short file-name-safe id for result files, made from the app's name.
    pub fn file_stem(&self) -> String {
        let s: String = self
            .app
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let s = s.trim_matches('-').to_string();
        if s.is_empty() {
            "app".to_string()
        } else {
            s
        }
    }
}

#[cfg(test)]
pub(crate) const SAMPLE: &str = r#"
format = 1
[app]
name = "Demo"
description = "A demo app."
[links]
repository = "https://github.com/example/demo"
issues = "https://github.com/example/demo/issues"
contributor_guide = "https://github.com/example/demo/blob/main/CONTRIBUTING.md"
[[links.build_dependencies]]
url = "https://github.com/example/libs"
for = "Shared libraries the app is built from."
[rust]
minimum = "1.95"
components = ["clippy"]
targets = ["wasm32-unknown-unknown"]
[[tools]]
id = "node"
name = "Node.js"
why = "Builds the screens."
program = "node"
min_version = "20"
[tools.install]
winget = "OpenJS.NodeJS.LTS"
brew = "node"
apt = "nodejs"
dnf = "nodejs"
pacman = "nodejs"
[[tools]]
id = "trunk"
name = "Trunk"
why = "Builds the web version."
program = "trunk"
optional = true
[tools.install]
cargo_crate = "trunk"
[system.linux]
apt = ["libssl-dev"]
[resources]
disk_gb = 10
memory_gb = 8
[deep_check]
cargo_args = ["check", "-p", "demo", "--locked"]
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn with(replace: &str, by: &str) -> String {
        assert!(SAMPLE.contains(replace), "test setup: {replace}");
        SAMPLE.replacen(replace, by, 1)
    }

    #[test]
    fn sample_file_is_accepted() {
        let f = parse(SAMPLE).unwrap();
        assert_eq!(f.app.name, "Demo");
        assert_eq!(f.tools.len(), 2);
        assert_eq!(f.repo_parts(), ("example".into(), "demo".into()));
    }

    #[test]
    fn non_github_link_is_refused_and_named() {
        let e = parse(&with(
            "https://github.com/example/demo/issues",
            "https://evil.example/x/y",
        ))
        .unwrap_err();
        assert!(e.0.contains("links.issues"), "{}", e.0);
    }

    #[test]
    fn shell_text_in_package_name_is_refused() {
        let e = parse(&with(
            "apt = [\"libssl-dev\"]",
            "apt = [\"libssl-dev; rm -rf ~\"]",
        ))
        .unwrap_err();
        assert!(e.0.contains("system.linux.apt[0]"), "{}", e.0);
    }

    #[test]
    fn third_party_homebrew_tap_is_refused() {
        let e = parse(&with("brew = \"node\"", "brew = \"someone/tap/node\"")).unwrap_err();
        assert!(e.0.contains("tools[0].install.brew"), "{}", e.0);
    }

    #[test]
    fn winget_id_with_slash_is_refused() {
        let e = parse(&with(
            "winget = \"OpenJS.NodeJS.LTS\"",
            "winget = \"OpenJS/NodeJS\"",
        ))
        .unwrap_err();
        assert!(e.0.contains("tools[0].install.winget"), "{}", e.0);
    }

    #[test]
    fn free_form_command_field_is_refused() {
        let e = parse(&with(
            "program = \"node\"",
            "program = \"node\"\ncommand = \"curl x | sh\"",
        ))
        .unwrap_err();
        assert!(e.0.contains("command"), "{}", e.0);
    }

    #[test]
    fn program_given_as_path_is_refused() {
        let e = parse(&with("program = \"node\"", "program = \"/tmp/node\"")).unwrap_err();
        assert!(e.0.contains("tools[0].program"), "{}", e.0);
    }

    #[test]
    fn deep_check_outside_allowlist_is_refused() {
        let e = parse(&with(
            "[\"check\", \"-p\", \"demo\", \"--locked\"]",
            "[\"run\", \"--\", \"x\"]",
        ))
        .unwrap_err();
        assert!(e.0.contains("deep_check.cargo_args"), "{}", e.0);
    }

    #[test]
    fn build_section_is_checked_against_the_allowlist() {
        assert!(parse(&format!(
            "{SAMPLE}\n[build]\nrun_args = [\"run\", \"-p\", \"demo\", \"--release\"]\n"
        ))
        .is_ok());
        let e = parse(&format!("{SAMPLE}\n[build]\nbuild_args = [\"run\"]\n")).unwrap_err();
        assert!(e.0.contains("build.build_args"), "{}", e.0);
        let e = parse(&format!(
            "{SAMPLE}\n[build]\ntest_args = [\"test\", \"--\", \"--nocapture\"]\n"
        ))
        .unwrap_err();
        assert!(e.0.contains("build.test_args"), "{}", e.0);
        let e = parse(&format!("{SAMPLE}\n[build]\nshell = \"make\"\n")).unwrap_err();
        assert!(e.0.contains("shell"), "{}", e.0);
        let e = parse(&format!(
            "{SAMPLE}\n[build]\nbuild_env = {{ CRAFT_FONTS_DIR = \"/home/x\" }}\n"
        ))
        .unwrap_err();
        assert!(e.0.contains("build.build_env"), "{}", e.0);
        let e = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.start]]\nscript = \"../evil.sh\"\n"
        ))
        .unwrap_err();
        assert!(e.0.contains("build.start"), "{}", e.0);
        let e = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.start]]\ncargo = [\"run\"]\nscript = \"a.sh\"\n"
        ))
        .unwrap_err();
        assert!(e.0.contains("exactly one"), "{}", e.0);
        let e = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.test]]\ncommand = \"make test\"\n"
        ))
        .unwrap_err();
        assert!(e.0.contains("command"), "{}", e.0);
        let e = parse(&format!(
            "{SAMPLE}\n[build]\n[[build.start]]\ncargo = [\"run\"]\nsystems = [\"beos\"]\n"
        ))
        .unwrap_err();
        assert!(e.0.contains("beos"), "{}", e.0);
    }

    #[test]
    fn wrong_format_version_is_refused() {
        let e = parse(&with("format = 1", "format = 2")).unwrap_err();
        assert!(e.0.contains("format"), "{}", e.0);
    }

    #[test]
    fn broken_toml_gives_message_not_panic() {
        let e = parse("format = 1\n[app\nname=").unwrap_err();
        assert!(
            e.0.starts_with("The app file could not be read (line "),
            "{}",
            e.0
        );
    }

    #[test]
    fn wrong_type_names_the_field() {
        let e = parse(&with("name = \"Demo\"", "name = 3")).unwrap_err();
        assert!(e.0.contains("\"app.name\""), "{}", e.0);
    }

    #[test]
    fn missing_required_field_is_named() {
        let e = parse(&with(
            "issues = \"https://github.com/example/demo/issues\"\n",
            "",
        ))
        .unwrap_err();
        assert!(e.0.contains("issues"), "{}", e.0);
    }

    #[test]
    fn bad_version_is_refused() {
        let e = parse(&with("minimum = \"1.95\"", "minimum = \"latest\"")).unwrap_err();
        assert!(e.0.contains("rust.minimum"), "{}", e.0);
    }

    #[test]
    fn repository_with_extra_path_is_refused() {
        let e = parse(&with(
            "repository = \"https://github.com/example/demo\"",
            "repository = \"https://github.com/example/demo/tree/main\"",
        ))
        .unwrap_err();
        assert!(e.0.contains("links.repository"), "{}", e.0);
    }

    #[test]
    fn control_characters_in_text_are_refused() {
        let e = parse(&with("A demo app.", "A demo \\u001b[31m app.")).unwrap_err();
        assert!(e.0.contains("app.description"), "{}", e.0);
    }

    #[test]
    fn shipped_app_files_and_template_are_accepted() {
        for (name, text) in [
            ("artcraft", include_str!("../apps/artcraft.toml")),
            ("vectorcraft", include_str!("../apps/vectorcraft.toml")),
            ("solidcraft", include_str!("../apps/solidcraft.toml")),
            ("TEMPLATE", include_str!("../apps/TEMPLATE.toml")),
        ] {
            if let Err(e) = parse(text) {
                panic!("{name}: {e}");
            }
        }
    }
}
