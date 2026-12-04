//! Decisions that differ between Windows, macOS and Linux.
//!
//! These are plain functions over the `System` trait, so the Windows and macOS
//! answers are tested on any computer with a fake system.

use crate::system::{OsKind, System};

/// Microsoft's own tool for finding Visual Studio and its C++ Build Tools.
pub const VSWHERE: &str =
    "C:\\Program Files (x86)\\Microsoft Visual Studio\\Installer\\vswhere.exe";
pub const VSWHERE_ARGS: [&str; 6] = [
    "-products",
    "*",
    "-requires",
    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
    "-property",
    "installationPath",
];

/// The kind of Linux, by which package installer it uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinuxFamily {
    Apt,
    Dnf,
    Pacman,
}

impl LinuxFamily {
    pub fn plain_name(self) -> &'static str {
        match self {
            LinuxFamily::Apt => "Debian or Ubuntu type (apt)",
            LinuxFamily::Dnf => "Fedora or Red Hat type (dnf)",
            LinuxFamily::Pacman => "Arch type (pacman)",
        }
    }
}

fn os_release_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    })
}

/// Which package installer this Linux uses, from /etc/os-release.
pub fn linux_family(sys: &dyn System) -> Option<LinuxFamily> {
    if sys.os() != OsKind::Linux {
        return None;
    }
    let text = sys.read_file("/etc/os-release")?;
    let mut ids = os_release_value(&text, "ID").unwrap_or_default();
    ids.push(' ');
    ids.push_str(&os_release_value(&text, "ID_LIKE").unwrap_or_default());
    for id in ids.split_whitespace() {
        match id {
            "debian" | "ubuntu" | "linuxmint" | "pop" | "elementary" | "raspbian" => {
                return Some(LinuxFamily::Apt)
            }
            "fedora" | "rhel" | "centos" | "rocky" | "almalinux" | "nobara" => {
                return Some(LinuxFamily::Dnf)
            }
            "arch" | "manjaro" | "endeavouros" | "cachyos" => return Some(LinuxFamily::Pacman),
            _ => {}
        }
    }
    None
}

/// The name and version of the operating system, for showing to a person.
pub fn os_version(sys: &dyn System) -> Option<String> {
    match sys.os() {
        OsKind::Linux => {
            let text = sys.read_file("/etc/os-release")?;
            os_release_value(&text, "PRETTY_NAME").or_else(|| os_release_value(&text, "NAME"))
        }
        OsKind::Macos => {
            let out = sys.run("sw_vers", &["-productVersion"])?;
            let v = out.stdout.trim();
            (out.success && !v.is_empty()).then(|| format!("macOS {v}"))
        }
        OsKind::Windows => {
            let out = sys.run("cmd", &["/C", "ver"])?;
            let v = crate::version::Version::find_in(&out.stdout.replace(['[', ']'], " "))?;
            // Windows 11 still reports itself as version 10; build 22000 and later is 11.
            let name = if v.0 == 10 && v.2 >= 22000 {
                "Windows 11"
            } else if v.0 == 10 {
                "Windows 10"
            } else {
                "Windows"
            };
            Some(format!("{name} (version {v})"))
        }
        OsKind::Other => None,
    }
}

/// The chip type in plain words.
pub fn chip_name(arch: &str) -> String {
    match arch {
        "x86_64" => "Intel or AMD, 64-bit (x86_64)".to_string(),
        "aarch64" => "ARM, 64-bit (aarch64), for example Apple M-series or Snapdragon".to_string(),
        "x86" => "Intel or AMD, 32-bit (x86)".to_string(),
        other => other.to_string(),
    }
}

/// The person's home folder, where they will most likely keep the app's code.
pub fn home_dir(sys: &dyn System) -> Option<String> {
    match sys.os() {
        OsKind::Windows => sys.env("USERPROFILE"),
        _ => sys.env("HOME"),
    }
}

/// Free disk space on the drive of `folder` (or of the home folder), in bytes.
/// A folder that does not exist yet is measured at its nearest existing parent.
pub fn free_disk_bytes(sys: &dyn System, folder: Option<&str>) -> Option<u64> {
    drive_space(sys, folder).map(|(_, b)| b)
}

/// The drive of `folder` (or of the home folder) and its free space in bytes. The
/// drive is named by its letter on Windows and by where it is mounted elsewhere,
/// so two folders on the same drive give the same name.
pub fn drive_space(sys: &dyn System, folder: Option<&str>) -> Option<(String, u64)> {
    let home = match folder {
        Some(f) => nearest_existing(sys, f)?,
        None => home_dir(sys)?,
    };
    match sys.os() {
        OsKind::Windows => {
            let letter = home.chars().next().filter(|c| c.is_ascii_alphabetic())?;
            let script = format!("(Get-PSDrive -Name {letter}).Free");
            let out = sys.run(
                "powershell",
                &["-NoProfile", "-NonInteractive", "-Command", &script],
            )?;
            Some((
                letter.to_ascii_uppercase().to_string(),
                out.stdout.trim().parse().ok()?,
            ))
        }
        OsKind::Macos | OsKind::Linux => {
            let out = sys.run("df", &["-Pk", &home])?;
            let line = out.stdout.lines().nth(1)?;
            let words: Vec<&str> = line.split_whitespace().collect();
            let kb: u64 = words.get(3)?.parse().ok()?;
            let mount = words.get(5..).map(|w| w.join(" ")).unwrap_or_default();
            Some((mount, kb * 1024))
        }
        OsKind::Other => None,
    }
}

/// Below this much free space (in GB) a drive "needs attention", when the app file
/// does not say how much the app needs. General guidance for building a Rust
/// desktop app, not a measured figure for any app.
pub const DISK_ATTENTION_GB: f64 = 10.0;
/// Below this much free space (in GB) a drive is "missing": not enough to go on.
pub const DISK_MISSING_GB: f64 = 3.0;
/// Below this much free space (in GB), after a failed step, the disk is full.
pub const DISK_FULL_GB: f64 = 1.0;

/// The messages systems print when a disk is full. Searched for, case ignored,
/// in the last part of a failed step's output.
pub const OUT_OF_SPACE_MESSAGES: [&str; 4] = [
    "No space left on device",
    "Disk quota exceeded",
    "There is not enough space on the disk",
    "not enough space",
];

/// Does this text (the end of a log) show that a disk ran out of space?
pub fn out_of_space_in(text: &str) -> bool {
    let t = text.to_lowercase();
    OUT_OF_SPACE_MESSAGES
        .iter()
        .any(|m| t.contains(&m.to_lowercase()))
}

/// A number of bytes in gigabytes, for a person: "410 GB", or with one decimal
/// below 10 GB ("1.5 GB", "0.4 GB"). The scripts write it the same way.
pub fn gb_text(bytes: u64) -> String {
    let gb = bytes as f64 / 1_000_000_000.0;
    if gb < 10.0 {
        format!("{gb:.1} GB")
    } else {
        format!("{gb:.0} GB")
    }
}

/// One plain line about the free space on the drive of the chosen folder.
pub fn free_space_words(sys: &dyn System, folder: &str) -> String {
    match free_disk_bytes(sys, Some(folder)) {
        Some(b) => format!("The drive of {folder} has {} free.", gb_text(b)),
        None => format!("How much space is free on the drive of {folder} could not be found out."),
    }
}

/// Total memory, in bytes.
pub fn total_memory_bytes(sys: &dyn System) -> Option<u64> {
    match sys.os() {
        OsKind::Linux => {
            let text = sys.read_file("/proc/meminfo")?;
            let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
            let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
            Some(kb * 1024)
        }
        OsKind::Macos => sys
            .run("sysctl", &["-n", "hw.memsize"])?
            .stdout
            .trim()
            .parse()
            .ok(),
        OsKind::Windows => sys
            .run(
                "powershell",
                &[
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory",
                ],
            )?
            .stdout
            .trim()
            .parse()
            .ok(),
        OsKind::Other => None,
    }
}

fn succeeds(sys: &dyn System, program: &str, args: &[&str]) -> bool {
    sys.run(program, args).is_some_and(|o| o.success)
}

/// Is the system's own package installer present (winget, Homebrew, apt, dnf, pacman)?
pub fn package_installer_present(sys: &dyn System, family: Option<LinuxFamily>) -> bool {
    match sys.os() {
        OsKind::Windows => succeeds(sys, "winget", &["--version"]),
        OsKind::Macos => succeeds(sys, "brew", &["--version"]),
        OsKind::Linux => match family {
            Some(LinuxFamily::Apt) => succeeds(sys, "apt-get", &["--version"]),
            Some(LinuxFamily::Dnf) => succeeds(sys, "dnf", &["--version"]),
            Some(LinuxFamily::Pacman) => succeeds(sys, "pacman", &["--version"]),
            None => false,
        },
        OsKind::Other => false,
    }
}

/// Is a system package installed? Uses the query tool of the system's installer.
pub fn package_installed(sys: &dyn System, family: Option<LinuxFamily>, name: &str) -> bool {
    match sys.os() {
        OsKind::Windows => succeeds(sys, "winget", &["list", "--id", name, "--exact"]),
        OsKind::Macos => sys
            .run("brew", &["list", "--versions", name])
            .is_some_and(|o| o.success && !o.stdout.trim().is_empty()),
        OsKind::Linux => match family {
            Some(LinuxFamily::Apt) => sys
                .run("dpkg-query", &["-W", "-f=${Status}", name])
                .is_some_and(|o| o.success && o.stdout.contains("install ok installed")),
            Some(LinuxFamily::Dnf) => succeeds(sys, "rpm", &["-q", name]),
            Some(LinuxFamily::Pacman) => succeeds(sys, "pacman", &["-Q", name]),
            None => false,
        },
        OsKind::Other => false,
    }
}

/// Is the Xcode Command Line Tools (macOS compiler and linker) installed?
pub fn has_xcode_tools(sys: &dyn System) -> bool {
    sys.run("xcode-select", &["-p"])
        .is_some_and(|o| o.success && !o.stdout.trim().is_empty())
}

/// Are Microsoft's C++ Build Tools installed (Windows compiler and linker)?
pub fn has_msvc(sys: &dyn System) -> bool {
    sys.file_exists(VSWHERE)
        && sys
            .run(VSWHERE, &VSWHERE_ARGS)
            .is_some_and(|o| o.success && !o.stdout.trim().is_empty())
}

/// Is there a C compiler on Linux (cc, gcc or clang)?
pub fn has_c_compiler(sys: &dyn System) -> bool {
    ["cc", "gcc", "clang"]
        .iter()
        .any(|p| succeeds(sys, p, &["--version"]))
}

pub fn has_pkg_config(sys: &dyn System) -> bool {
    succeeds(sys, "pkg-config", &["--version"]) || succeeds(sys, "pkgconf", &["--version"])
}

/// Join a folder and a file name with this system's separator.
pub fn join(os: OsKind, dir: &str, file: &str) -> String {
    let sep = if os == OsKind::Windows { '\\' } else { '/' };
    if dir.ends_with(sep) || dir.ends_with('/') {
        format!("{dir}{file}")
    } else {
        format!("{dir}{sep}{file}")
    }
}

/// A path in quotes, ready to paste into a terminal window on this system.
///
/// Double quotes are used when they are safe, because they are easiest to read.
/// When the path has a character that double quotes do not protect (`"`, `$`, a
/// backtick, `\` or `!` on macOS and Linux; `$` or a backtick on Windows),
/// single quotes are used instead, with any `'` written the way that terminal
/// expects (`'\''` in bash and zsh, `''` in PowerShell).
pub fn quoted(os: OsKind, path: &str) -> String {
    if os == OsKind::Windows {
        if path.contains(['$', '`', '"']) {
            format!("'{}'", path.replace('\'', "''"))
        } else {
            format!("\"{path}\"")
        }
    } else if path.contains(['"', '$', '`', '\\', '!']) {
        format!("'{}'", path.replace('\'', "'\\''"))
    } else {
        format!("\"{path}\"")
    }
}

/// Does a word need quoting to be pasted as one word into a terminal?
fn needs_quoting(word: &str) -> bool {
    word.is_empty()
        || !word.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    '/' | '.' | '_' | '-' | ':' | '\\' | ',' | '+' | '=' | '@' | '%'
                )
        })
}

/// A whole command line to paste: the program and its words, each quoted when
/// needed. On Windows a quoted program needs `&` in front so that PowerShell runs it.
pub fn command_line(os: OsKind, program: &str, args: &[String]) -> String {
    let q = |a: &str| {
        if needs_quoting(a) {
            quoted(os, a)
        } else {
            a.to_string()
        }
    };
    let mut out = if os == OsKind::Windows && needs_quoting(program) {
        format!("& {}", quoted(os, program))
    } else {
        q(program)
    };
    for a in args {
        out.push(' ');
        out.push_str(&q(a));
    }
    out
}

/// The line that moves a terminal window into a folder.
pub fn cd_line(os: OsKind, folder: &str) -> String {
    format!("cd {}", quoted(os, folder))
}

/// Turn what a terminal pastes when a folder is dragged onto it into the plain path.
/// Handles one path: a pair of quotes around it (with bash's `'\''` inside single
/// quotes), macOS Terminal's backslash escapes, spaces after it, and a `file://` link
/// with %-encoding. On Windows a backslash is part of the path, never an escape.
pub fn clean_dropped(os: OsKind, input: &str) -> String {
    let mut t = input.trim().to_string();
    // A file:// link (some Linux terminals paste these).
    if let Some(rest) = t.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let mut path = percent_decode(rest);
        if os == OsKind::Windows {
            // file:///C:/Users/sam -> C:\Users\sam
            path = path.trim_start_matches('/').replace('/', "\\");
        }
        return path;
    }
    let bytes = t.as_bytes();
    if t.len() >= 2 {
        let (first, last) = (bytes[0], bytes[t.len() - 1]);
        if first == b'"' && last == b'"' {
            return t[1..t.len() - 1].to_string();
        }
        if first == b'\'' && last == b'\'' {
            let inner = &t[1..t.len() - 1];
            return if os == OsKind::Windows {
                inner.replace("''", "'")
            } else {
                inner.replace("'\\''", "'")
            };
        }
    }
    if os != OsKind::Windows && t.contains('\\') {
        let mut out = String::new();
        let mut chars = t.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else {
                out.push(c);
            }
        }
        t = out;
    }
    t
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What happened when the system's "choose a folder" window was shown.
#[derive(Debug, Clone, PartialEq)]
pub enum FolderPick {
    Chosen(String),
    Cancelled,
    /// This computer has no folder window the checker can open.
    NoWindow,
}

/// The fixed title of the folder window. Nothing from an app file goes into it.
pub const FOLDER_WINDOW_TITLE: &str = "Choose the folder for the source code";

/// The fixed AppleScript for the macOS folder window.
pub const MAC_FOLDER_SCRIPT: &str =
    "POSIX path of (choose folder with prompt \"Choose the folder for the source code\")";

/// The fixed PowerShell script for the Windows folder window. Its owner window is
/// kept on top, so the folder window comes to the front, not behind the terminal.
/// It prints the chosen folder, or nothing when the window is closed; it fails
/// only when the window could not be shown.
pub const WINDOWS_FOLDER_SCRIPT: &str = "$ErrorActionPreference = 'Stop'; \
Add-Type -AssemblyName System.Windows.Forms; \
$owner = New-Object System.Windows.Forms.Form -Property @{ TopMost = $true; ShowInTaskbar = $false }; \
$dialog = New-Object System.Windows.Forms.FolderBrowserDialog; \
$dialog.Description = 'Choose the folder for the source code'; \
$dialog.ShowNewFolderButton = $true; \
$answer = $dialog.ShowDialog($owner); \
$owner.Dispose(); \
if ($answer -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; [Console]::Out.WriteLine($dialog.SelectedPath) }; exit 0";

/// The fixed command that opens this system's "choose a folder" window, if any.
pub fn folder_window_command(sys: &dyn System) -> Option<(&'static str, Vec<&'static str>)> {
    match sys.os() {
        OsKind::Macos => Some(("osascript", vec!["-e", MAC_FOLDER_SCRIPT])),
        OsKind::Windows => Some((
            "powershell",
            vec!["-NoProfile", "-STA", "-Command", WINDOWS_FOLDER_SCRIPT],
        )),
        OsKind::Linux => {
            if sys.env("DISPLAY").is_none() && sys.env("WAYLAND_DISPLAY").is_none() {
                None
            } else if sys.find_program("zenity") {
                Some((
                    "zenity",
                    vec![
                        "--file-selection",
                        "--directory",
                        "--title",
                        FOLDER_WINDOW_TITLE,
                    ],
                ))
            } else if sys.find_program("kdialog") {
                Some((
                    "kdialog",
                    vec!["--title", FOLDER_WINDOW_TITLE, "--getexistingdirectory"],
                ))
            } else {
                None
            }
        }
        OsKind::Other => None,
    }
}

/// Open the system's own "choose a folder" window and return what was chosen.
pub fn choose_folder_window(sys: &dyn System) -> FolderPick {
    let Some((program, args)) = folder_window_command(sys) else {
        return FolderPick::NoWindow;
    };
    match sys.run(program, &args) {
        None => FolderPick::NoWindow,
        Some(o) if o.success => {
            let path = o
                .stdout
                .lines()
                .next()
                .unwrap_or("")
                .trim_end_matches(['\r', '\n'])
                .to_string();
            if path.is_empty() {
                return FolderPick::Cancelled;
            }
            // macOS adds a / at the end of a folder's path.
            let path = if path.len() > 1 && sys.os() != OsKind::Windows {
                path.trim_end_matches('/').to_string()
            } else {
                path
            };
            FolderPick::Chosen(path)
        }
        // Closing the window is a failure on macOS (error -128, "User canceled")
        // and on Linux (zenity and kdialog end with 1). On Windows the fixed script
        // ends well when the window is closed, so a failure there means no window.
        Some(o) => match sys.os() {
            OsKind::Macos if o.stderr.contains("-128") => FolderPick::Cancelled,
            OsKind::Linux => FolderPick::Cancelled,
            _ => FolderPick::NoWindow,
        },
    }
}

/// The folder a path is in, or `None` at the top of the drive.
pub fn parent_of(os: OsKind, path: &str) -> Option<String> {
    let seps: &[char] = if os == OsKind::Windows {
        &['\\', '/']
    } else {
        &['/']
    };
    let trimmed = path.trim_end_matches(seps);
    let i = trimmed.rfind(seps)?;
    let parent = &trimmed[..i];
    if parent.is_empty() {
        return Some(path[..1].to_string()); // "/" on Linux and macOS
    }
    if os == OsKind::Windows && parent.len() == 2 && parent.ends_with(':') {
        return Some(format!("{parent}\\")); // "C:\"
    }
    Some(parent.to_string())
}

/// The path itself if it exists, otherwise its nearest existing parent folder.
pub fn nearest_existing(sys: &dyn System, path: &str) -> Option<String> {
    let os = sys.os();
    let mut p = path.to_string();
    for _ in 0..64 {
        if sys.is_dir(&p) {
            return Some(p);
        }
        let parent = parent_of(os, &p)?;
        if parent == p {
            return None;
        }
        p = parent;
    }
    None
}

/// Can files be written in this folder? Only asks; writes nothing.
pub fn folder_writable(sys: &dyn System, folder: &str) -> bool {
    match sys.os() {
        OsKind::Windows => !sys.is_readonly(folder),
        _ => sys.run("test", &["-w", folder]).is_some_and(|o| o.success),
    }
}

/// Is this a full path (not relative to the current folder)?
pub fn is_absolute(os: OsKind, path: &str) -> bool {
    if os == OsKind::Windows {
        let b = path.as_bytes();
        (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && (b[2] == b'\\' || b[2] == b'/'))
            || path.starts_with("\\\\")
    } else {
        path.starts_with('/')
    }
}

/// Turn what a person typed into a full folder path: `~` means the home folder,
/// and a relative path is taken from `current`. Refuses quotes and control characters.
pub fn expand_folder(sys: &dyn System, typed: &str, current: &str) -> Result<String, String> {
    let os = sys.os();
    let t = typed.trim();
    if t.is_empty() {
        return Err("No folder was given.".into());
    }
    if t.chars().any(|c| c.is_control()) {
        return Err(
            "The folder name has a character in it that cannot be typed (a control character)."
                .into(),
        );
    }
    if os == OsKind::Windows && t.contains('"') {
        return Err("A folder name on Windows cannot contain a double quote mark (\").".into());
    }
    let home = home_dir(sys).unwrap_or_default();
    let full = if t == "~" {
        home
    } else if let Some(rest) = t.strip_prefix("~/").or_else(|| t.strip_prefix("~\\")) {
        join(os, &home, rest)
    } else if is_absolute(os, t) {
        t.to_string()
    } else {
        join(os, current, t)
    };
    if !is_absolute(os, &full) {
        return Err(format!(
            "\"{t}\" is not a folder the checker can find. Give the full path."
        ));
    }
    Ok(full)
}

/// The default folder for source code: `Projects` in the home folder.
pub fn default_source_folder(sys: &dyn System) -> Option<String> {
    home_dir(sys).map(|h| join(sys.os(), &h, "Projects"))
}

/// The checker's own settings file, in the usual per-user settings place.
pub fn settings_path(sys: &dyn System) -> Option<String> {
    let os = sys.os();
    let base = match os {
        OsKind::Windows => sys.env("APPDATA")?,
        OsKind::Macos => join(os, &sys.env("HOME")?, "Library/Application Support"),
        _ => sys
            .env("XDG_CONFIG_HOME")
            .filter(|x| x.starts_with('/'))
            .or_else(|| sys.env("HOME").map(|h| join(os, &h, ".config")))?,
    };
    Some(join(os, &join(os, &base, "setupcheck"), "settings.toml"))
}

/// The remotes (name and link) listed in a git checkout's `.git/config` text.
pub fn git_remotes(config: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    for line in config.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            current = l
                .strip_prefix("[remote \"")
                .and_then(|r| r.strip_suffix("\"]"))
                .map(|n| n.to_string());
        } else if let (Some(name), Some((k, v))) = (&current, l.split_once('=')) {
            if k.trim() == "url" {
                out.push((name.clone(), v.trim().to_string()));
            }
        }
    }
    out
}

/// The GitHub owner and repository of a remote link (https or ssh form), lower-cased.
pub fn github_repo_of_remote(url: &str) -> Option<(String, String)> {
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("git@github.com:"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let (o, r) = rest.split_once('/')?;
    (!o.is_empty() && !r.is_empty() && !r.contains('/'))
        .then(|| (o.to_ascii_lowercase(), r.to_ascii_lowercase()))
}

/// The file names a program can have on this system (Windows adds .exe, .cmd, .bat).
fn program_files(os: OsKind, name: &str) -> Vec<String> {
    if os == OsKind::Windows {
        vec![
            format!("{name}.exe"),
            format!("{name}.cmd"),
            format!("{name}.bat"),
            name.to_string(),
        ]
    } else {
        vec![name.to_string()]
    }
}

fn found_in(sys: &(impl System + ?Sized), dir: &str, name: &str) -> bool {
    let os = sys.os();
    !dir.is_empty()
        && program_files(os, name)
            .iter()
            .any(|f| sys.file_exists(&join(os, dir, f)))
}

/// Is a program on the PATH? Looks for the file only; never starts it.
pub fn find_on_path(sys: &(impl System + ?Sized), name: &str) -> bool {
    if !crate::validate::is_program_name(name) {
        return false;
    }
    let sep = if sys.os() == OsKind::Windows {
        ';'
    } else {
        ':'
    };
    let path = sys
        .env("PATH")
        .or_else(|| sys.env("Path"))
        .unwrap_or_default();
    path.split(sep)
        .any(|dir| found_in(sys, dir.trim().trim_matches('"'), name))
}

/// Is `cargo-<name>` on the PATH or in Cargo's bin folder? Looks only.
pub fn find_cargo_subcommand(sys: &(impl System + ?Sized), name: &str) -> bool {
    let file = format!("cargo-{name}");
    if find_on_path(sys, &file) {
        return true;
    }
    let os = sys.os();
    let cargo_home = sys.env("CARGO_HOME").or_else(|| {
        let home = if os == OsKind::Windows {
            sys.env("USERPROFILE")
        } else {
            sys.env("HOME")
        };
        home.map(|h| join(os, &h, ".cargo"))
    });
    cargo_home.is_some_and(|c| found_in(sys, &join(os, &c, "bin"), &file))
}

/// The command that opens a file in the web browser on this system.
pub fn browser_command(os: OsKind, file: &str) -> Option<(&'static str, Vec<String>)> {
    match os {
        OsKind::Linux => Some(("xdg-open", vec![file.to_string()])),
        OsKind::Macos => Some(("open", vec![file.to_string()])),
        // Explorer opens a file with the program set for it, which for .html is the browser.
        OsKind::Windows => Some(("explorer", vec![file.to_string()])),
        OsKind::Other => None,
    }
}

/// Is a proxy set for web traffic? A plain TCP test can fail behind one.
pub fn proxy_in_use(sys: &dyn System) -> bool {
    ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
        .iter()
        .any(|v| sys.env(v).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{healthy, ok, FakeSystem};

    #[test]
    fn linux_family_from_os_release() {
        let mut s = FakeSystem::new(OsKind::Linux);
        for (text, want) in [
            ("ID=ubuntu\nID_LIKE=debian\n", Some(LinuxFamily::Apt)),
            ("ID=fedora\n", Some(LinuxFamily::Dnf)),
            (
                "ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\n",
                Some(LinuxFamily::Dnf),
            ),
            ("ID=manjaro\nID_LIKE=arch\n", Some(LinuxFamily::Pacman)),
            ("ID=gentoo\n", None),
        ] {
            s.files.insert("/etc/os-release".into(), text.into());
            assert_eq!(linux_family(&s), want, "{text}");
        }
        assert_eq!(linux_family(&healthy(OsKind::Macos)), None);
    }

    #[test]
    fn os_version_on_each_system() {
        assert_eq!(
            os_version(&healthy(OsKind::Linux)).unwrap(),
            "Ubuntu 24.04.5 LTS"
        );
        assert_eq!(os_version(&healthy(OsKind::Macos)).unwrap(), "macOS 15.2");
        assert_eq!(
            os_version(&healthy(OsKind::Windows)).unwrap(),
            "Windows 11 (version 10.0.22631)"
        );
    }

    #[test]
    fn disk_and_memory_on_each_system() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let s = healthy(os);
            let disk = free_disk_bytes(&s, None).unwrap_or(0);
            let mem = total_memory_bytes(&s).unwrap_or(0);
            assert!(disk > 100_000_000_000, "{os:?} disk {disk}");
            assert!(mem > 8_000_000_000, "{os:?} memory {mem}");
        }
    }

    #[test]
    fn compiler_detection_on_each_system() {
        assert!(has_c_compiler(&healthy(OsKind::Linux)));
        assert!(has_pkg_config(&healthy(OsKind::Linux)));
        assert!(has_xcode_tools(&healthy(OsKind::Macos)));
        assert!(has_msvc(&healthy(OsKind::Windows)));
        assert!(!has_xcode_tools(&FakeSystem::new(OsKind::Macos)));
        assert!(!has_msvc(&FakeSystem::new(OsKind::Windows)));
    }

    #[test]
    fn package_queries_use_the_right_tool() {
        let mut s = FakeSystem::new(OsKind::Linux);
        s.cmd("rpm -q gtk3-devel", ok(""));
        assert!(package_installed(&s, Some(LinuxFamily::Dnf), "gtk3-devel"));
        assert!(!package_installed(
            &s,
            Some(LinuxFamily::Pacman),
            "gtk3-devel"
        ));
        let mut m = FakeSystem::new(OsKind::Macos);
        m.cmd("brew list --versions pkgconf", ok("pkgconf 2.3.0\n"));
        assert!(package_installed(&m, None, "pkgconf"));
        let mut w = FakeSystem::new(OsKind::Windows);
        w.cmd(
            "winget list --id Git.Git --exact",
            ok("Git Git.Git 2.47.0\n"),
        );
        assert!(package_installed(&w, None, "Git.Git"));
    }

    #[test]
    fn program_lookup_on_each_system_never_runs_anything() {
        let mut l = FakeSystem::new(OsKind::Linux);
        l.env
            .insert("PATH".into(), "/usr/bin:/home/sam/.local/bin".into());
        l.files
            .insert("/home/sam/.local/bin/mytool".into(), String::new());
        assert!(find_on_path(&l, "mytool"));
        assert!(!find_on_path(&l, "other"));

        let mut w = FakeSystem::new(OsKind::Windows);
        w.env
            .insert("PATH".into(), "C:\\Windows\\System32;C:\\Tools\\".into());
        w.files
            .insert("C:\\Tools\\mytool.cmd".into(), String::new());
        assert!(find_on_path(&w, "mytool"));
        w.env.insert("USERPROFILE".into(), "C:\\Users\\sam".into());
        w.files.insert(
            "C:\\Users\\sam\\.cargo\\bin\\cargo-foo.exe".into(),
            String::new(),
        );
        assert!(find_cargo_subcommand(&w, "foo"));

        let mut m = FakeSystem::new(OsKind::Macos);
        m.env.insert("PATH".into(), "/opt/homebrew/bin".into());
        m.env.insert("HOME".into(), "/Users/sam".into());
        m.files
            .insert("/Users/sam/.cargo/bin/cargo-foo".into(), String::new());
        assert!(find_cargo_subcommand(&m, "foo"));
        assert!(!find_cargo_subcommand(&m, "bar"));
        assert!(!find_on_path(&m, "../x"));

        for s in [&l, &w, &m] {
            assert!(s.ran.borrow().is_empty());
        }
    }

    #[test]
    fn folders_and_settings_on_each_system() {
        let l = healthy(OsKind::Linux);
        assert_eq!(default_source_folder(&l).unwrap(), "/home/sam/Projects");
        assert_eq!(
            settings_path(&l).unwrap(),
            "/home/sam/.config/setupcheck/settings.toml"
        );
        assert_eq!(
            nearest_existing(&l, "/home/sam/Projects/deep").unwrap(),
            "/home/sam"
        );
        assert!(folder_writable(&l, "/home/sam"));
        assert_eq!(expand_folder(&l, "~/Code", "/x").unwrap(), "/home/sam/Code");
        assert_eq!(expand_folder(&l, "code", "/x").unwrap(), "/x/code");
        assert_eq!(
            expand_folder(&l, "/x/Sam's \"Projects\" & more", "/").unwrap(),
            "/x/Sam's \"Projects\" & more"
        );
        assert!(expand_folder(&l, "a\u{7}b", "/x").is_err());

        let m = healthy(OsKind::Macos);
        assert_eq!(
            settings_path(&m).unwrap(),
            "/Users/sam/Library/Application Support/setupcheck/settings.toml"
        );
        assert_eq!(default_source_folder(&m).unwrap(), "/Users/sam/Projects");

        let mut w = healthy(OsKind::Windows);
        assert_eq!(
            default_source_folder(&w).unwrap(),
            "C:\\Users\\sam\\Projects"
        );
        assert_eq!(
            settings_path(&w).unwrap(),
            "C:\\Users\\sam\\AppData\\Roaming\\setupcheck\\settings.toml"
        );
        assert_eq!(
            nearest_existing(&w, "C:\\Users\\sam\\Projects\\a").unwrap(),
            "C:\\Users\\sam"
        );
        assert_eq!(parent_of(OsKind::Windows, "C:\\Users"), Some("C:\\".into()));
        assert!(is_absolute(OsKind::Windows, "D:\\Code"));
        assert_eq!(
            expand_folder(&w, "~\\Code", "C:\\x").unwrap(),
            "C:\\Users\\sam\\Code"
        );
        assert!(folder_writable(&w, "C:\\Users\\sam"));
        w.dir("C:\\Locked", false);
        assert!(!folder_writable(&w, "C:\\Locked"));
    }

    #[test]
    fn command_lines_are_ready_to_paste() {
        let a = vec!["/home/sam/my apps/artcraft.toml".to_string()];
        assert_eq!(
            command_line(OsKind::Linux, "/opt/setupcheck", &a),
            "/opt/setupcheck \"/home/sam/my apps/artcraft.toml\""
        );
        let w = vec!["C:\\Apps\\artcraft.toml".to_string()];
        assert_eq!(
            command_line(OsKind::Windows, "C:\\Program Files\\setupcheck.exe", &w),
            "& \"C:\\Program Files\\setupcheck.exe\" C:\\Apps\\artcraft.toml"
        );
        assert_eq!(
            cd_line(OsKind::Linux, "/home/sam/Projects"),
            "cd \"/home/sam/Projects\""
        );
    }

    #[test]
    fn git_remotes_are_read_from_config_text() {
        let cfg = "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://github.com/sam/demo.git\n[remote \"upstream\"]\n\turl = git@github.com:Example/Demo.git\n";
        let r = git_remotes(cfg);
        assert_eq!(r.len(), 2);
        assert_eq!(
            github_repo_of_remote(&r[0].1),
            Some(("sam".into(), "demo".into()))
        );
        assert_eq!(
            github_repo_of_remote(&r[1].1),
            Some(("example".into(), "demo".into()))
        );
        assert_eq!(github_repo_of_remote("https://gitlab.com/a/b"), None);
    }

    #[test]
    fn browser_command_per_system() {
        assert_eq!(
            browser_command(OsKind::Linux, "/r.html").unwrap().0,
            "xdg-open"
        );
        assert_eq!(browser_command(OsKind::Macos, "/r.html").unwrap().0, "open");
        let (p, args) = browser_command(OsKind::Windows, "C:\\r.html").unwrap();
        assert_eq!(p, "explorer");
        assert_eq!(args.last().unwrap(), "C:\\r.html");
    }

    #[test]
    fn dropped_folder_on_linux() {
        let l = OsKind::Linux;
        let want = "/home/sam/Sam's \"Projects\" & more";
        // GNOME Terminal and Konsole: single quotes, with '\'' for a quote inside.
        assert_eq!(
            clean_dropped(l, r#"'/home/sam/Sam'\''s "Projects" & more' "#),
            want
        );
        assert_eq!(
            clean_dropped(l, "\"/home/sam/My Code\""),
            "/home/sam/My Code"
        );
        assert_eq!(clean_dropped(l, "'/home/sam/My Code'"), "/home/sam/My Code");
        // Backslash escapes, as some terminals paste.
        assert_eq!(
            clean_dropped(l, r#"/home/sam/Sam\'s\ \"Projects\"\ \&\ more"#),
            want
        );
        // Spaces after the path.
        assert_eq!(clean_dropped(l, "/home/sam/Code   "), "/home/sam/Code");
        // A file:// link with %-encoding.
        assert_eq!(
            clean_dropped(l, "file:///home/sam/Sam's%20%22Projects%22%20%26%20more"),
            want
        );
        assert_eq!(
            clean_dropped(l, "file://localhost/home/sam/My%20Code"),
            "/home/sam/My Code"
        );
        // A typed path is left as it is.
        assert_eq!(clean_dropped(l, "~/Code"), "~/Code");
    }

    #[test]
    fn dropped_folder_on_macos() {
        let m = OsKind::Macos;
        // Terminal escapes with backslashes and adds a space after the path.
        assert_eq!(
            clean_dropped(m, r#"/Users/sam/Sam\'s\ \"Projects\"\ \&\ more "#),
            "/Users/sam/Sam's \"Projects\" & more"
        );
        assert_eq!(
            clean_dropped(m, r"/Users/sam/My\ Code "),
            "/Users/sam/My Code"
        );
        // iTerm2 and others can paste quoted paths.
        assert_eq!(
            clean_dropped(m, "'/Users/sam/My Code'"),
            "/Users/sam/My Code"
        );
        assert_eq!(
            clean_dropped(m, "\"/Users/sam/My Code\""),
            "/Users/sam/My Code"
        );
        assert_eq!(
            clean_dropped(m, "file:///Users/sam/My%20Code"),
            "/Users/sam/My Code"
        );
        assert_eq!(clean_dropped(m, "/Users/sam/Code\t "), "/Users/sam/Code");
    }

    #[test]
    fn dropped_folder_on_windows() {
        let w = OsKind::Windows;
        // Backslashes are part of the path, never escapes.
        assert_eq!(clean_dropped(w, r"C:\Users\sam\Code"), r"C:\Users\sam\Code");
        assert_eq!(
            clean_dropped(w, r#""C:\Users\sam\Sam's Projects & more""#),
            r"C:\Users\sam\Sam's Projects & more"
        );
        // PowerShell's own quoting doubles a ' inside single quotes.
        assert_eq!(
            clean_dropped(w, r"'C:\Users\sam\Sam''s Projects & more'"),
            r"C:\Users\sam\Sam's Projects & more"
        );
        assert_eq!(
            clean_dropped(w, "C:\\Users\\sam\\Code  "),
            r"C:\Users\sam\Code"
        );
        assert_eq!(
            clean_dropped(w, "file:///C:/Users/sam/My%20Code"),
            r"C:\Users\sam\My Code"
        );
        // A lone quote mark is not a pair, so it is left alone (and refused later).
        assert_eq!(clean_dropped(w, "\"C:\\x"), "\"C:\\x");
    }

    fn with_display(os: OsKind, programs: &[&str]) -> crate::fake::FakeSystem {
        let mut s = crate::fake::FakeSystem::new(os);
        s.env.insert("PATH".into(), "/usr/bin".into());
        s.env.insert("DISPLAY".into(), ":0".into());
        for p in programs {
            s.files.insert(format!("/usr/bin/{p}"), String::new());
        }
        s
    }

    #[test]
    fn folder_window_on_macos_is_one_fixed_command() {
        let mut s = crate::fake::FakeSystem::new(OsKind::Macos);
        let line = format!("osascript -e {MAC_FOLDER_SCRIPT}");
        assert_eq!(
            line,
            "osascript -e POSIX path of (choose folder with prompt \"Choose the folder for the source code\")"
        );
        s.cmd(
            &line,
            crate::fake::ok("/Users/sam/Sam's \"Projects\" & more/\n"),
        );
        assert_eq!(
            choose_folder_window(&s),
            FolderPick::Chosen("/Users/sam/Sam's \"Projects\" & more".into())
        );
        assert_eq!(s.ran.borrow().as_slice(), std::slice::from_ref(&line));
        s.cmd(
            &line,
            crate::fake::fail("execution error: User canceled. (-128)"),
        );
        assert_eq!(choose_folder_window(&s), FolderPick::Cancelled);
        s.cmd(
            &line,
            crate::fake::fail("No user interaction allowed. (-1713)"),
        );
        assert_eq!(choose_folder_window(&s), FolderPick::NoWindow);
    }

    #[test]
    fn folder_window_on_windows_is_one_fixed_command() {
        let mut s = crate::fake::FakeSystem::new(OsKind::Windows);
        let line = format!("powershell -NoProfile -STA -Command {WINDOWS_FOLDER_SCRIPT}");
        assert!(WINDOWS_FOLDER_SCRIPT.contains("TopMost = $true"));
        assert!(WINDOWS_FOLDER_SCRIPT.contains("ShowDialog($owner)"));
        s.cmd(
            &line,
            crate::fake::ok("C:\\Users\\sam\\Sam's Projects & more\r\n"),
        );
        assert_eq!(
            choose_folder_window(&s),
            FolderPick::Chosen(r"C:\Users\sam\Sam's Projects & more".into())
        );
        s.cmd(&line, crate::fake::ok(""));
        assert_eq!(choose_folder_window(&s), FolderPick::Cancelled);
        s.cmd(&line, crate::fake::fail("Add-Type : could not load"));
        assert_eq!(choose_folder_window(&s), FolderPick::NoWindow);
        // PowerShell missing altogether.
        let s = crate::fake::FakeSystem::new(OsKind::Windows);
        assert_eq!(choose_folder_window(&s), FolderPick::NoWindow);
    }

    #[test]
    fn folder_window_on_linux_uses_zenity_then_kdialog() {
        let mut s = with_display(OsKind::Linux, &["zenity", "kdialog"]);
        let zenity =
            "zenity --file-selection --directory --title Choose the folder for the source code";
        s.cmd(zenity, crate::fake::ok("/home/sam/Code\n"));
        assert_eq!(
            choose_folder_window(&s),
            FolderPick::Chosen("/home/sam/Code".into())
        );
        assert_eq!(s.ran.borrow().as_slice(), [zenity.to_string()]);
        s.cmd(zenity, crate::fake::fail(""));
        assert_eq!(choose_folder_window(&s), FolderPick::Cancelled);

        let mut s = with_display(OsKind::Linux, &["kdialog"]);
        let kdialog =
            "kdialog --title Choose the folder for the source code --getexistingdirectory";
        s.cmd(
            kdialog,
            crate::fake::ok("/home/sam/Sam's \"Projects\" & more\n"),
        );
        assert_eq!(
            choose_folder_window(&s),
            FolderPick::Chosen("/home/sam/Sam's \"Projects\" & more".into())
        );
        assert_eq!(s.ran.borrow().as_slice(), [kdialog.to_string()]);

        // Neither program: no window, and nothing is run.
        let s = with_display(OsKind::Linux, &[]);
        assert_eq!(choose_folder_window(&s), FolderPick::NoWindow);
        assert!(s.ran.borrow().is_empty());
        // No screen at all (for example over SSH): no window, even with zenity.
        let mut s = with_display(OsKind::Linux, &["zenity"]);
        s.env.remove("DISPLAY");
        assert_eq!(choose_folder_window(&s), FolderPick::NoWindow);
        assert!(s.ran.borrow().is_empty());
        s.env.insert("WAYLAND_DISPLAY".into(), "wayland-0".into());
        assert!(folder_window_command(&s).is_some());
    }

    #[test]
    fn folder_names_with_quote_marks() {
        let mut s = crate::fake::healthy(OsKind::Linux);
        s.dir("/home/sam/Sam's \"Projects\" & more", true);
        assert_eq!(
            expand_folder(&s, "/home/sam/Sam's \"Projects\" & more", "/"),
            Ok("/home/sam/Sam's \"Projects\" & more".to_string())
        );
        assert!(expand_folder(&s, "/home/sam/a\u{7}b", "/")
            .unwrap_err()
            .contains("control character"));
        let w = crate::fake::healthy(OsKind::Windows);
        assert!(
            expand_folder(&w, r#"C:\Users\sam\Sam's "Projects""#, r"C:\")
                .unwrap_err()
                .contains("double quote")
        );
        assert!(expand_folder(&w, r"C:\Users\sam\Sam's Projects & more", r"C:\").is_ok());
        // Every command line that shows the folder quotes it safely.
        let f = "/home/sam/Sam's \"Projects\" & more";
        assert_eq!(
            cd_line(OsKind::Linux, f),
            r#"cd '/home/sam/Sam'\''s "Projects" & more'"#
        );
        assert_eq!(
            cd_line(OsKind::Macos, f),
            r#"cd '/home/sam/Sam'\''s "Projects" & more'"#
        );
        assert_eq!(
            cd_line(OsKind::Windows, r"C:\Users\sam\Sam's Projects & more"),
            r#"cd "C:\Users\sam\Sam's Projects & more""#
        );
        assert_eq!(
            command_line(OsKind::Linux, "mkdir", &["-p".to_string(), f.to_string()]),
            r#"mkdir -p '/home/sam/Sam'\''s "Projects" & more'"#
        );
    }
}
