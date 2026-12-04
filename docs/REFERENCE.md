# setupcheck: reference

For people who look after an app, and for AI assistants. If you only want to get your computer ready, read the README instead.

## About setupcheck

`setupcheck` tells you, in plain words, whether your computer is ready to build an
open-source Rust app, and gets it ready: when something is missing, it lists the
steps and, once you press Enter, does them in the same window.

It is meant for complete beginners: people who do not program, may never have typed
a command into a terminal window, and use an AI assistant to contribute fixes to apps
on GitHub. Every message it shows is written for them: no text names an option on
its own, every command is given whole and ready to paste (with real paths filled in),
and every item that is not ready says what it is, why it is needed, what to do as
numbered steps, the command to copy, what will happen when it runs, and how to tell
that it worked. Before the assistant can help, the computer needs Git, a
GitHub sign-in, the right version of Rust, the system's compiler, and whatever else
the particular app needs. `setupcheck` finds out what is there and what is not.

The program knows nothing about any one app. Everything about an app is in a small
**app file** (a TOML file). This folder comes with app files for 20 apps in `apps/` (VectorCraft and SolidCraft
among them), and a commented `apps/TEMPLATE.toml` for writing new ones. Where this
page uses "ArtCraft" in an example, it is only an example; there is no ArtCraft app
file.

## How to run it

Build it once (needs Rust):

```
cargo build --release
```

The program is then `target/release/setupcheck` (`setupcheck.exe` on Windows).

| Command | What it does |
|---|---|
| `setupcheck` | In a terminal window: shows a numbered list of the app files it can find (each app's name and one-line description), asks which one, and checks that one. Without a terminal (for example when an AI assistant runs it): lists the app files and explains how to run it. setupcheck always deals with one app at a time. |
| `setupcheck apps/vectorcraft.toml` | Checks this computer against that app file. |
| `setupcheck --app vectorcraft` | Looks for `vectorcraft.toml` in an `apps` folder beside the program, then in `apps` in the current folder, then in the current folder. |
| `setupcheck --url <link>` | Fetches an app file over https. Only `github.com` and `raw.githubusercontent.com` links are accepted. A github.com "blob" page link is turned into the file's own link. A file from outside the app's own repository gets a warning (see Safety rules). |

Extra choices:

| Choice | What it does |
|---|---|
| `--fix` | Goes straight to offering each item, one at a time. See "Installing what is missing". |
| `--check-only` | Only checks, and saves the results, the page and the "get ready" script. It never offers to do anything, even with `--fix`. The "get ready" script passes it when it checks again at the end, so that check never offers to run the script again. |
| `--source-folder <folder>` | The folder the app's source code goes in, given without being asked (for an AI assistant). `~` means your home folder. Not saved for next time. |
| `--deep` | For an AI assistant only (never mentioned in text for a person): also checks the app's code with its check command (`cargo check ...`), in the app's folder inside the source folder, once the code has been downloaded there. Nothing is downloaded again. It reports the time taken and the result. |
| `--no-open` | Does not open the results page in the web browser. |
| `--out <folder>` | Where to save the results. Default: `setupcheck-results/<app file name>` in the current folder, so each app has its own results folder and setting up a second app never overwrites the first. |
| `--help`, `--version` | Show help or the version. |

### What it produces

* **A "get ready" script**, `Get ready for <App>.sh` (Linux), `.command` (macOS) or
  `.cmd` (Windows), in the results folder, when there is something a script can do.
  See "The get ready script" below. It does nothing until the person agrees to the
  steps in setupcheck's window, or starts it themselves.
* **A summary in the terminal**, in the same order as the page. At the top, kept
  short: the first line (`Ready to build <App>` or `<N> things to fix`, `1 thing to
  fix` for one), which app file was used and any warning about it, who your fixes
  will be sent as (your Git name and email and your GitHub account), and the folder
  for source code. Then:
  1. **Get this computer ready:** the script's name, where it is, how to start it
     (with the "How to paste a command" guide for this system) and the whole command
     to paste. When nothing needs doing: "This computer is ready for <App>. No script
     is needed."
  2. **What the script does:** its steps in order, each with what it is, why it is
     needed, how long it takes, what it asks for, and the command it runs.
  3. **What is missing from this computer:** every needed item that is not ready,
     numbered in the order it must be done, with full instructions to do it by hand.
  4. **The full report:** every item and its result.

  Optional items (optional tools and `optional_targets`) are never shown to the
  person: not in the terminal, not on the page, never steps of the script, never
  offered in setupcheck's window or with `--fix`, and not counted. A computer where
  only optional items are missing is ready, and no script is written. They are in
  the JSON results only (`optional_extras`), for an AI assistant or a maintainer.
  It ends with the whole command to check again.
* **A results page**, `<app>-setup-check.html`: one self-contained file with nothing
  loaded from the internet, in the same four sections. Every command has a Copy button beside it; this is the page's only small
  script, and the page reads the same with scripts turned off (the commands can then
  be selected and copied by hand). Long lists of links are folded away under a line
  that opens them. The page opens in the web browser unless `--no-open` is given.
* **A results file for an AI assistant**, `<app>-setup-check.json`, with the same
  content (shape below).
* **This page and the JSON file show your name and email; think before sharing them.**
* **After going through the items, a record of what was installed**, `<app>-install-log.txt`, next to
  the results. Each time adds to it.
* **An exit code:** `0` ready to build, `1` things to fix, `2` setupcheck itself could
  not run (for example a bad app file, which is reported with the field and what is wrong).

### Results: ready, needs attention, missing

* **Ready** — nothing to do.
* **Missing** — needed before the app can be built (or before you can contribute, such
  as signing in to GitHub). Only these are counted in "things to fix".
* **Needs attention** — worth a look, but does not stop a build. For example: no copy
  (fork) of the app on your GitHub account yet; the app's code not downloaded yet; an
  optional tool for a web build; a
  pinned Rust version that rustup will fetch by itself on the first build.

## What it checks

In this order:

**Free disk space** is measured on the drive of the folder for source code, and on the
drive of your home folder as well when that is a different drive (Rust and the
packages it downloads go there). With no folder chosen, the home drive is measured as
the drive of the code. When the app file gives `resources.disk_gb`, that figure is
used for the drive of the code: less is "missing". Otherwise, and always for the home
drive, two built-in floors are used. They are general guidance for building a Rust
desktop app, not figures measured for any app, and are named constants in the code
(`DISK_ATTENTION_GB` and `DISK_MISSING_GB` in `src/platform.rs`):

* less than **10 GB** free: "needs attention" ("This may not be enough.");
* less than **3 GB** free: "missing" ("This is not enough to go on.").

Both say: "The app's code, Rust and the build together commonly need several GB, and
a build that runs out of room stops part-way." What to do: free up space (empty the
bin, remove large files you no longer need); or choose a folder on a drive with more
room; on a virtual machine, give it a bigger disk in the virtual machine program's
settings.

Before anything starts, the offer in setupcheck's window shows, below the list of
steps and just above the question, "Warning: there may not be enough disk space:
<figures>. <the sentence above>" when a drive is below the upper floor. Below the lower
floor it does not offer to start: it says "setupcheck will not start the steps: there
is not enough disk space (<figures>). ...", then what to do, then "Then start
setupcheck again." The script, started by double-click, does the same check at its
start (ending with exit code 5 when there is too little room, after "Then start this
script again.").

1. **Your computer:** operating system and version, chip type, free disk space (see
   below), memory, and whether `github.com` and `index.crates.io` can be reached.
   Reachability is a plain connection to port 443; no data is sent. (If the computer
   uses a web proxy, a failed connection is shown as "needs attention", because the
   simple test cannot tell for sure.)
2. **Git and GitHub:** Git installed and at least version 2.30; your name and email set
   in Git; the GitHub command tool `gh` installed and signed in (`gh auth status`);
   whether your GitHub account already has a copy (fork) of the app.
3. **Build tools:** the system's own installer (winget, Homebrew, or apt/dnf/pacman);
   `rustup`, `rustc` at the app's minimum version, `cargo`; the app's pinned Rust
   version, components and targets; the system compiler and linker (macOS: Xcode
   Command Line Tools via `xcode-select -p`; Windows: Microsoft C++ Build Tools, found
   with Microsoft's `vswhere`; Linux: a C compiler and `pkg-config`); each extra tool
   in the app file and its version; and the system libraries the app file lists for
   this system.
4. **The app's source code** (see "The folder for source code"): the folder exists or
   can be made, and can be written to; whether the app's code is already downloaded
   there.
5. **Build and try the app:** once the code is downloaded, how to build it, start it and
   run its tests, with the whole commands (move into the app's folder, then the cargo
   command), how long a first build can take, and what success looks like. If the code
   is not downloaded yet, this says that downloading comes first and gives that step.
   When going through the items with `--fix`, setupcheck offers "Build <App> now?" once the code is
   there (also right after it was downloaded in the same session); a yes builds it in
   that folder and reports the time taken and the result in plain words.

## The get ready script

When something is missing that setupcheck can do, it writes one script into the
results folder, made for this computer and this app: `Get ready for <App>.command`
on macOS (a double-click opens it in Terminal; it is made executable),
`Get ready for <App>.cmd` on Windows (a double-click starts it; it starts PowerShell
with the steps, so Windows' block on PowerShell scripts does not stop it) and
`Get ready for <App>.sh` on Linux (made executable; the page gives the whole command
to paste, `bash '<path>'`, because double-clicking is not reliable there). The page
always also gives the whole command to paste. When nothing needs doing, no script is
written, and an old one in the results folder is removed.

What the script contains:

* Only commands built by the one install-command builder (system installers, the two
  official installers below, Rust's own tools, `cargo install --locked`, the
  fork-and-download, and the app's `cargo build` from `[build]` with its allowlisted
  settings), in the order they must be done. The app's test steps are never in it.
  Its start steps are, in one place only (see "Starting the app at the end").
* **A fresh computer:** the script has a step for everything a fresh computer lacks.
  * **macOS without Homebrew:** the first step is "Installing Homebrew, the installer
    many Mac tools come through, from Homebrew's own website", with Homebrew's own
    command, exactly as shown on https://brew.sh:
    `/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"`.
    Homebrew's installer asks the person to press Return and for their Mac password
    (the list of steps says so beforehand), and installs Apple's command line tools
    if they are missing, so no separate step for those is added. After it, the
    script adds Homebrew's own "Next steps" line to `~/.zprofile` on Apple-chip Macs
    (`eval "$(/opt/homebrew/bin/brew shellenv)"`, once), so new terminal windows find
    Homebrew's programs; in the same run `refresh_path` finds `brew` in
    `/opt/homebrew/bin` (Apple chip) or `/usr/local/bin` (Intel).
  * **Rust on macOS and Linux:** "Installing Rust with Rust's own installer", with
    the command shown on https://rustup.rs, plus `-y` so it installs the usual
    choices without asking: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`.
    Without `curl` (a fresh Ubuntu desktop has `wget` but not `curl`):
    `wget -qO- https://sh.rustup.rs | sh -s -- -y`. With neither, curl is installed
    first with the system's installer. Windows keeps winget (`Rustlang.Rustup`).
    After Rust's installer, the script sets up Rust (`rustup default stable`) and adds
    the parts and targets the app needs (`rustup target add ...`).
  * **Linux system installs:** before the first apt install the script refreshes
    apt's list (`sudo apt-get update`), and every system install in the script has
    the "do not ask again" flag (`-y` for apt and dnf, `--noconfirm` for pacman),
    because the person has agreed once. Going through the items with `--fix` keeps
    asking as before.
  * **Windows without winget:** the item stays "by hand", with numbered steps
    (Microsoft Store, "App Installer"). setupcheck never agrees to a licence or to
    the terms of winget's source for the person: when winget asks, the person reads
    the terms and answers themselves (the steps say so beforehand).
* Things done together with the person: the GitHub sign-in (started; the person
  finishes it in the web browser; it says first that a GitHub account is needed and
  where to make one), the Git name and email (typed by the person), and two questions
  a beginner can answer: "Download <App>'s code now?" (after saying how big it is and
  how much room there is) and, at the very end, "Start <App> now?".
* **The build is not asked about.** It is an ordinary last step, already in the list
  the person agreed to with the one Enter; that line carries its rough time
  ("Building <App> (the longest step: from about 5 minutes to more than an hour)").
  Just before it, the script says: "This is the longest step. It can take from about
  5 minutes to more than an hour, depending on the app and the computer." "The
  computer may be busy and its fan loud, and many lines scroll past (lines starting
  with "warning" are normal)." "There is nothing to do but leave this window open
  until it finishes." Going through the items with `--fix` still asks before each
  item, the build included.
* Every value (folder paths, package names, the app's repository, messages) is
  quoted for the script's language: single quotes in bash, with `'` written as
  `'\''`; single quotes in PowerShell, with every kind of single quote doubled. A
  value with a control character in it cannot be made safe: then no script is
  written and the page says so. In the Windows `.cmd` file only a few fixed first
  lines are read by `cmd.exe`; they hold no value from the app file or a folder (the
  file's own path reaches PowerShell through a setting), so `%` and `!` in paths do
  not matter there.

What it does when started:

1. Says what it is and for which app. For an app file from outside the app's own
   project on GitHub, it shows the warning and asks whether to go on.
2. Lists every step it is about to take, and anything it cannot do (those are done
   by hand; the page explains how).
3. Asks once: "Press Enter to start, or close this window to cancel." (Steps 1 to 3
   are left out when setupcheck started the script after the person agreed in its
   window; see "Getting the computer ready in the same window".) Then it runs
   straight through. It still asks for what only the person can give: their
   password (asked by the computer itself; nothing shows as it is typed), their Git
   name and email, the sign-in in the web browser, whether to download the code, and
   at the end whether to start the app. It does not ask whether to build.
4. For each step prints "Step 3 of 7: installing Git", what it is, why, how long it
   takes and what is normal, then runs it.
5. Stops at the first step that fails (ending with exit code 3) and says, in this
   order: which step failed; "Everything before it is done and kept."; then what it
   finds about the disk (below); "Start
   setupcheck again at any time: it checks this computer and carries on from what is
   still missing."; and "For help, show this file to an AI assistant, or attach it to
   a report on <App>'s Issues page (<link>):" followed by the full path of its log
   file. If the app fails when started at the end, it says the same about the log.

   **The disk after a failed step.** The script looks at the last part of its own
   log for the system's out-of-space messages ("No space left on device", "Disk
   quota exceeded", "There is not enough space on the disk", "not enough space",
   case ignored), and measures the free space now on the drive of the code and the
   home drive. If a message is found, or a drive has under 1 GB free
   (`DISK_FULL_GB`), it says "This computer has run out of disk space: that is why
   this step failed.", then "Free disk space now: <figures>.", then what to do.
   Otherwise it adds only "Free disk space now: <figures>.", so a reader can rule
   the disk out. Going through the items with `--fix` does the same after any
   failed command, from the free space now (its output went to the window, so there
   is no log to search).
6. Keeps a log file beside itself (`Get ready for <App>.log`).
7. At the end runs setupcheck again for the same app file and source folder (with
   the full path of the setupcheck that wrote it), with `--check-only` and
   `--out` set to the script's own folder, so the person sees the new result and
   the new page replaces the old one. That check never offers anything. Then, only
   after a build that worked in this run, it offers to start the app (see "Starting
   the app at the end"). The script ends with that check's exit code.

The bash script is one `{ ... }` block, and in the `.cmd` file `cmd.exe` stops reading
on the line that starts PowerShell (`... & exit /b`), so the check at the end can
write a new copy of the script while it is running.

Making a tool installed by the script usable in the same run:

* **macOS and Linux:** after every step the script runs `refresh_path`, which reads
  Rust's own settings file (`~/.cargo/env`) if it is there, puts `~/.cargo/bin`,
  `/opt/homebrew/bin` and `/usr/local/bin` at the front of the search path when they
  exist, and, when Homebrew is there, loads Homebrew's settings (`brew shellenv`) and
  adds Homebrew's rustup folder (`brew --prefix rustup`/bin, which Homebrew keeps
  apart). Then it clears bash's memory of where programs are (`hash -r`).
* **Windows:** after every step the script reads the search path again from the
  system and user settings (`[Environment]::GetEnvironmentVariable('Path', ...)`), as a
  new window would, and puts `%USERPROFILE%\.cargo\bin` at the front when it exists.
* **Apple's command line tools:** `xcode-select --install` only opens Apple's
  installer window, so the script then waits, checking once a minute, until
  `xcode-select -p` answers.

## Who your fixes will be sent as

The terminal summary, the top of the results page and the JSON show the Git name and
email that will be written on your changes, and the GitHub account you are signed in
as (from `gh`). A part that is missing shows "not set" (or "not signed in"), and the
matching item is shown as missing. Because the results contain your name and email,
think before sharing the page or the JSON file.

## The folder for source code

setupcheck needs to know where the app's source code will be put. The app goes in its
own folder inside the one you choose, named after its repository (for example
`Projects/artcraft`), so several apps sit side by side.

In a terminal it shows the suggested folder (the folder you chose last time, or
`Projects` in your home folder) and the three ways to choose, using this system's name
for the key (Return on macOS, Enter on Windows and Linux). On Linux it reads:

```
ArtCraft's code will be downloaded into a folder of its own, called artcraft, inside a folder you choose.
The suggested folder is: /home/you/Projects
There are three ways to choose:
  - Press Enter to use the suggested folder.
  - Type the letter b and press Enter to choose a folder in a window.
  - Or drag a folder from your file window onto this window, then press Enter.
Which folder should ArtCraft's source code go in? [/home/you/Projects]:
```

On macOS the last way says "from a Finder window" and on Windows "from a File Explorer
window". Typing a folder's full path (or `~/...`) and pressing Enter also works. To
give a folder in the current folder that is really called `b`, type `./b`.

**The folder window.** Typing `b` opens the system's own "choose a folder" window. The
command is fixed and built in; nothing from an app file goes into it, and its title is
always "Choose the folder for the source code":

| System | Command |
|---|---|
| macOS | `osascript -e 'POSIX path of (choose folder with prompt "Choose the folder for the source code")'` |
| Windows | `powershell -NoProfile -STA -Command <fixed script>`: the script shows a `FolderBrowserDialog` over a hidden owner window that is kept on top, so the folder window comes to the front, and prints the chosen folder. |
| Linux | `zenity --file-selection --directory --title "Choose the folder for the source code"` if zenity is installed, otherwise `kdialog --title "Choose the folder for the source code" --getexistingdirectory`. |

On Linux, when there is no screen (neither `DISPLAY` nor `WAYLAND_DISPLAY` is set, as
over SSH) or neither program is installed, setupcheck says that this computer has no
folder window it can open, and that you can drag a folder or type its path instead, and
asks again. If you close the window without choosing, it says so in one line and asks
again. Neither counts as one of the three tries (the question still stops after twenty
answers in all). The folder chosen in the window goes through the same checks as a
typed one.

**Dragging a folder.** When a folder is dragged onto a terminal window, the terminal
types its path. setupcheck accepts one path in any of these forms:

* wrapped in a pair of double quotes, or of single quotes (the pair is removed; inside
  single quotes `'\''` on macOS and Linux, and `''` on Windows, stand for one `'`);
* with backslashes before spaces and other characters, as macOS Terminal types it
  (`/Users/you/My\ Code`); the backslashes are removed;
* with spaces after it (removed);
* as a `file://` link, with `%20` and the like turned back into the characters they
  stand for (on Windows, `file:///C:/Users/you/Code` becomes `C:\Users\you\Code`).

On Windows a backslash is part of the path and is never removed.

**Characters in folder names.** Spaces, `'`, `"`, `&`, `$` and other punctuation are
allowed, and every place that shows or uses the folder quotes it safely: the commands in
the terminal, on the page and in the JSON file, the "get ready" scripts for all three
systems, the settings file and the "check again" command. For example, the folder
`/home/you/Sam's "Projects" & more` is shown as
`cd '/home/you/Sam'\''s "Projects" & more'`, and on Windows
`C:\Users\you\Sam's Projects & more` as `cd "C:\Users\you\Sam's Projects & more"`.
Two kinds of character are refused, with a plain message, and the question is asked
again:

* control characters (such as a tab or a line break inside the name), on every system:
  they cannot be typed in a terminal and cannot be made safe in the scripts;
* the double quote mark `"` on Windows: Windows does not allow it in a folder name, and
  Windows PowerShell 5.1 would not pass it on to programs unchanged.

A remembered folder in the settings file that has either of these is not used.

Your answer is saved in setupcheck's own small settings file, and the terminal says
where:

* Linux: `$XDG_CONFIG_HOME/setupcheck/settings.toml`, or `~/.config/setupcheck/settings.toml`
* macOS: `~/Library/Application Support/setupcheck/settings.toml`
* Windows: `%APPDATA%\setupcheck\settings.toml`

`--source-folder <folder>` is taken as given: the drag-and-drop clean-up above is only
for answers typed at the question.

`--source-folder <folder>` gives the folder without asking (and is not saved). Without a
terminal and without `--source-folder`, the remembered folder is used; if there is none,
the source steps are skipped with a "needs attention" item saying how to give a folder.

The checks:

* **Folder for the source code:** it exists, or the folder it would go in exists, and it
  can be written to (checked without writing anything). If it cannot be written to,
  it is "missing". It also says how much space is free on that folder's drive ("Its
  drive has 410 GB free."). Right after the folder is chosen (by Enter, the folder
  window, a dragged or typed folder, or `--source-folder`) setupcheck says the same
  in one line: "The drive of <folder> has 410 GB free." Figures below 10 GB have one
  decimal ("5.1 GB").
* **<App>'s source code:** if `<folder>/<repo>` is already there, setupcheck reads its
  `.git/config` (it never runs anything in that folder) and says "already downloaded"
  when it is linked to the app's repository or to your own copy, or that a folder with
  that name exists but is not this app's code. If it is not there yet, this is "needs
  attention": it is the next step, not a fault of the computer. setupcheck always shows
  the lines to type, for example:

  ```
  mkdir -p "/home/you/Projects"
  cd "/home/you/Projects"
  gh repo fork storytold/artcraft --clone -- --filter=blob:none --progress
  ```

  (On Windows the first line is `mkdir "C:\Users\you\Projects"`.) `gh repo fork --clone`
  makes your own copy of the app on GitHub (if you have none), downloads it, and links
  the download to both your copy and the app's own repository. The words after `--`
  go to git:

  * `--filter=blob:none` makes the download much smaller. Git brings the current
    version of every file and the whole list of past changes (who changed what, and
    when), but not every old version of every file. Nothing is lost: if an older
    version of a file is ever needed (for example to look at an old change), git
    fetches it from GitHub at that moment. Building, changing the code and sending
    changes all work as usual.
  * `--progress` makes git show the download moving ("Receiving objects: 45%"), even
    though the script's output also goes to its log. In the window the figures count
    up in place on one line. In the log file each update is kept, separated by a
    carriage return, so a text editor may show them as one long line (or with `^M`
    marks); the last figure on that line is where it finished.

  **Before the download**, the script and `--fix` say where the code will go, how
  much space that drive has free now, and how big the app's code is on GitHub
  ("The download is up to about 1.5 GB: that is the size of <App>'s code on GitHub.
  It is usually less, because only the current version of each file comes down.").
  The size comes from GitHub with one fixed, read-only command, built from the
  checked repository link: `gh api repos/<owner>/<repo> --jq .size` (in kilobytes;
  it needs the GitHub sign-in). setupcheck asks it when it checks; the script asks it
  itself when it reaches the download, after the sign-in. When it cannot be had:
  "How big <App>'s code is could not be found out from GitHub, so the size of the
  download is not known." Then: "Building <App> needs a good deal more room than the
  code itself", with ": the app file says to allow about N GB in all." when the app
  file gives `resources.disk_gb`. When the free space is less than the size (or than
  `disk_gb`), it says "There may not be enough room: the drive has X free, and <App>
  needs about Y." Then it asks, apart from the one start question: "Download <App>'s
  code now?" (yes, or just Enter to stop). On no it says "The code was not
  downloaded. <App> cannot be built without it. When you are ready, start setupcheck
  again: it carries on from here." In the script it then runs its last check and ends
  normally with exit code 4 (not a failed step); setupcheck, when it started the
  script, says "You chose not to download <App>'s code now. Everything before that is
  done and kept. When you are ready, start setupcheck again: it carries on from
  here." With `--fix` it stops going through the items there.

  The "get ready" script does the same as one of its steps (after the GitHub sign-in,
  when that is needed). With `--fix`, when you are signed in to GitHub, it is also
  offered as one more item: setupcheck first says plainly that it will make a
  public copy of the app under your GitHub account (if you have none) and download the
  code into `<folder>/<repo>`, then asks yes or no. On yes it makes the folder if
  needed and runs `gh repo fork <owner>/<repo> --clone -- --filter=blob:none --progress` in it. When you are not signed
  in, it is not offered; sign in comes first.

## Installing what is missing

Every item that is not ready gets a plain description of what is wrong and why it is
needed. Where a command exists for this computer, it is shown in the terminal, on the
results page and in the JSON.

### Getting the computer ready in the same window

When a person starts setupcheck in a terminal window (including by double-clicking
it), without `--check-only` or `--fix`, and the "get ready" script has at least one
step, setupcheck does not just point at the page. After the summary it says, in the
same window:

```
This computer is not ready for <App> yet. setupcheck can get it ready now, in this window.
It will do these <N> steps, in this order:
  1. ...
It cannot do these; do them by hand (the results page explains how):    (only when there are some)
  - ...
Some steps ask for your computer's own password. Nothing shows on the screen while you type it; that is normal. Type it and press Enter.
Some steps take a long time and print many lines. That is normal.
Press Enter to start, or type no and press Enter to stop here:
```

The list and the "normal" lines are the script's own (made from the same plan by the
same code). On Windows the password line is "Some steps make Windows ask "Do you
want to allow this app to make changes to your device?": click Yes." On macOS the
question says Return. For an app file from outside the app's own repository the
trust question comes first; a no there is the same as a no here.

This is the one start question. Only an empty line (Enter) or `yes` starts; `no`,
anything else, or the end of the input is a no.

* **On Enter**, setupcheck starts the script itself, in the results folder, attached
  to the same window so its questions and password prompts work, with the fixed
  setting `SETUPCHECK_STARTED_BY_CHECKER=1` (never anything from an app file). How
  each is started: `bash "<results folder>/Get ready for <App>.sh"` on Linux,
  `bash "<results folder>/Get ready for <App>.command"` on macOS, and
  `cmd /D /C call "<results folder>\Get ready for <App>.cmd"` on Windows. With that
  setting the script does not show its list or ask its start question again (or its
  trust question, which setupcheck has asked), does not ask "Press Enter to close
  this window". Its last check opens the page from that check (unless setupcheck
  was started with `--no-open`, which it passes on with the fixed setting
  `SETUPCHECK_NO_OPEN=1`). Everything else is the same: the
  GitHub sign-in, typing the Git name and email, the separate yes or no before the
  build, stopping at the first failure with its plain message, and the log.
  When the script ends, setupcheck says plainly how it went:
  * all steps worked and the last check found nothing missing;
  * the steps are done but the last check found things still needed;
  * a step did not work (the lines above say what), or the script could not be
    started or stopped early: then setupcheck checks the computer again itself and
    saves new results.

  After the script's own last check, that check has opened the page; when
  setupcheck checked again itself, it opens the page from that check now. Only one
  page is opened in a run.
* **On no**, it says "Nothing was changed." and how to start the same steps later:
  on macOS and Windows, open the results folder and double-click the script; on
  Linux, the whole `bash '<path>'` command to paste. Then it opens the page as usual.

With no terminal, with `--check-only`, or when the script has no steps, nothing is
offered. The last line in the terminal says what to do next: that the results page
has opened in the web browser and to do what the top of it says; or, when the page
was not opened, where the page file is and to open it; or, when nothing needs doing,
that the computer is ready and nothing more is needed. The check that the script runs
at its end leaves the window's last line to the setupcheck that started it.

### Starting the app at the end

After a build that worked in this run of the "get ready" script, and after the last
check (and its page), the script asks once:

```
<App> opens in a window of its own. This window waits until <App> is closed.
Start <App> now? Type yes and press Enter to start it, or just press Enter to leave it:
```

On yes it runs the app file's start steps for this system, in order, in the app's
folder; it stops at the first that fails and says so. This is the one place a start
step is ever run, and it is the same whether setupcheck started the script or the
person did (by double-clicking it). Rules:

* Only start steps, never test steps. In the code a start step is its own type
  (`StartStep`), made only from the app file's start steps; `start_commands` is the
  only way to make a command that starts the app, and test steps cannot be passed to
  it.
* When any start step for this system is marked `keeps_running` (ArtCraft on Windows
  needs two windows), nothing is started: the steps are shown as before.
* A cargo start step may run only `cargo run`, `cargo xtask` or `cargo tauri` with
  plain words (checked again); any other is only shown. A script start step runs
  with `bash ./<path>` for a `.sh` file (otherwise `./<path>`) on macOS and Linux,
  and on Windows with `powershell -NoProfile -ExecutionPolicy Bypass -File .\<path>`
  for a `.ps1` file or `cmd /D /C call .\<path>` for a `.cmd` or `.bat` file.
* The trust question for an app file from elsewhere has been asked before the
  script ran at all.

The page's "Build and try" item says the same: the script offers to start the app,
or the person uses the commands shown.

### The closing block

Every run started by a person (in a terminal: setupcheck's own window, or the "get
ready" script started by double-click) ends with one closing block, made by one piece
of code (`src/closing.rs`) from the one report, so both ways say the same. Only "Press
Enter to close this window." comes after it, where the window is setupcheck's own.
The check the script runs at its end (given the fixed setting
`SETUPCHECK_FROM_SCRIPT=1`) prints no block: the script, or setupcheck when it started
the script, prints it last. A run with no terminal (an AI assistant) ends with the
one "What to do next" line instead.

It starts with a line of dashes and "setupcheck has finished." followed by how the
run ended:

| Ending | First line goes on |
|---|---|
| ready, built in this run | "This computer is ready, and <App> was built in this run." |
| ready (nothing to do, or built earlier) | "This computer has everything <App> needs." |
| chose not to download the code | "The steps stopped because you chose not to download <App>'s code." |
| typed no at the start | "You typed no at the start, so nothing was changed." |
| a step did not work | "A step did not work, so the steps stopped there (the message above says which)." |
| too little disk space | "There is not enough disk space to start, so nothing was changed." |
| things still needed, nothing offered | "This computer still needs some things before <App> can be built." |

Then "Where things are", only the lines that are true at the end of the run, each
with its full path: the app's code (when its folder is there), the built app (when a
build worked in this run or the file is there), the results page, and the record of
the run (the script's log, when the script ran). The built app is in the app's code
folder, under `target/release` for a build with `--release`, `target/<profile>` for a
named profile, otherwise `target/debug`; the file is named after `--bin`, else the
package named by `-p` (with `.exe` on Windows); when neither is known, the folder is
given.

Then "What to do next", numbered:

* when ready: how to start the app again later (the whole lines: the move into its
  folder, then the start commands), when it has been built; how to begin working on
  it (open your AI assistant, for example Claude Code or Codex, and choose the app's
  code folder to work in; pick something from the app's list of problems, with the
  Issues link; read its guide for contributors, with that link); and that the
  results page says this again;
* when something is still needed, the steps stopped, or the person said no: start
  setupcheck again (with the whole command), which carries on from what is missing;
  and that the results page lists what is still needed;
* when the disk space was too low: the three things to do, then start setupcheck again.

It ends with a line of dashes. When the computer is ready, the results page shows the
same "Where things are" and "What to do next" near its top, and the JSON has them as
`where_things_are` (each with `what` and `path`) and `what_to_do_next` (each step's
text, with any command on the lines after it). `results_page` is the page's full path.

When setupcheck started the script, the script adds 20 to its exit code when it built
the app in this run, so setupcheck knows which ending to report.

### The message for your AI assistant

Once the app's code is downloaded, setupcheck writes one ready-made message for the
person's AI assistant, filled in for this person, this app and this computer from the
one report (one builder, `src/prompt.rs`). It is plain text with short lines and no
formatting marks, so it pastes cleanly into any assistant. It holds, each only when
known:

* what the person wants: to help fix a problem in the app; that they are a beginner
  who does not write code; that the assistant should do the technical steps and
  explain in plain words;
* the folder with the app's code (full path), as the folder to work in;
* their own copy on GitHub (`https://github.com/<their account>/<repo>`, from the
  signed-in account and the checked repository name) and the original project;
* the Issues link and the guide for contributors, with the request to read the guide
  first and follow the project's rules, including saying which problem you are taking
  before starting;
* the app file's other useful links with their "for" text (a link whose text names
  something optional is left out);
* the commands to build, start and test the app on this system, exactly as setupcheck
  shows them, with the move into the folder;
* where setupcheck's JSON results are (full path), so the assistant can read what is
  installed;
* who fixes will be sent as (Git name, email, GitHub account);
* what the assistant should do, numbered: read the guide; help choose a problem nobody
  is working on, or use the one named; make the change; build and test it; show what
  changed in plain words; ask before posting anything to GitHub;
* a last line for the person: "The problem I want to work on: (paste its link here,
  or write 'help me choose')".

Nothing optional (such as web build tools) is named in it, and nothing in it is run.
It appears:

* on the results page, near the top, in a box headed "A message to give your AI
  assistant", with one sentence on what to do with it and a Copy button (before the
  code is downloaded, one line says it will appear there once the code is downloaded);
* as a text file beside the results, `Message for your AI assistant - <App>.txt`
  (removed again when there is no message), named in the closing block's "Where
  things are" and in its "What to do next" step to open the assistant in the code's
  folder and paste the message in;
* in the JSON as `assistant_message` (the text, or `null`), with
  `assistant_message_file` (where it is saved) and `results_json` (the JSON file's
  full path).

### Going through the items one at a time (`--fix`)

Starting setupcheck with `--fix` (for people and AI assistants who ask for it by name)
goes through the items one at a time.

Going through the items, setupcheck takes them one at a time, in the order they must be
done (the installer before what it installs, Git and the GitHub sign-in before your own
copy of the app, Rust before tools that Rust builds, the download before the build;
optional items are never offered). For each one it shows what it is, what was found, why it is
needed, the exact command and what will happen, then asks (`Install ... now?`,
`Download <App>'s code now?` or `Build <App> now?`, yes or no). Only a
clear `yes` (or `y`) runs it. Afterwards it checks everything again, saves the new
results and adds to the install record.

When setupcheck was started with no app named (for example by double-clicking it), it
asks its questions in a window of its own, and at the end it says "Press Enter to close
this window." and waits, so the window does not vanish.

A mistyped answer is asked again, up to three times, with a reminder of what to type
(for the app number and for the folder; closing the folder window does not count); after that setupcheck stops with a plain
message saying what to do.

Some things are never done for you. For these setupcheck shows what to type and waits
for you to press Enter:

* signing in to GitHub (`gh auth login`),
* setting your name and email in Git (they are yours to type),
* setting up your GitHub account (making your copy of the app is offered with the
  download of the code, see above),
* creating accounts or paying for anything.

## Safety rules

These are built into the program:

* **A check writes only its results folder (including the "get ready" script) and
  its own small settings file** (which remembers the folder you chose for source
  code). Nothing else on the computer is changed unless the person presses Enter at
  the one start question (which runs the "get ready" script), starts the script
  themselves, or, with `--fix`, answers yes for an item.
* **Two official installers are downloaded and run, from these two fixed
  addresses, and nothing else is ever downloaded and run:** Homebrew's installer
  from `https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh` (macOS)
  and Rust's installer from `https://sh.rustup.rs` (macOS and Linux). Each is one
  fixed command built into setupcheck (see "The get ready script"); nothing from an
  app file goes into them. They are the only commands run through a shell
  (`/bin/bash -c` and `sh -c`, with that fixed text).
* **The size of the app's code** is asked of GitHub with one fixed, read-only
  command, `gh api repos/<owner>/<repo> --jq .size`, built from the checked
  repository link, by setupcheck when it checks and by the script before the
  download. Nothing from an app file goes into it except the checked owner and name.
* **Install commands come only from the program's own fixed list of installers:**
  the two official installers above,
  `rustup` (`toolchain install`, `component add`, `target add`, `default`, `update`),
  `cargo install --locked`, `winget install`, `brew install`, `xcode-select --install`,
  `apt-get install` (and `apt-get update` in the script), `dnf install` and
  `pacman -S` through `sudo`, and
  `gh repo fork <owner>/<repo> --clone -- --filter=blob:none --progress` (run in the folder for source code; the
  repository comes only from the app file's checked `links.repository`). With `sudo` your
  computer asks for your password itself; setupcheck never reads, asks for or stores a
  password.
* **An app file supplies names and versions only, never commands.** setupcheck never
  runs a command written in an app file. Every name is checked against a strict
  rule for its installer (table below), and the whole file is refused if anything
  fails. The install-command builder checks each name again before it makes a command. Unknown fields are refused too, so a
  misspelt or extra field cannot slip through. Commands are started directly, never
  through a shell (except the two fixed official installers above).
* **Starting the app** happens only in the one offer at the end of the "get ready"
  script, after a build that worked, from the app file's start steps (see "Starting
  the app at the end").
* **Building the app runs only `cargo check` or `cargo build`**, in the app's downloaded
  folder, with words and settings from short built-in lists (see `[build]` below).
  setupcheck never runs the app, its tests, its scripts or any other shown step; those
  are only shown as commands for the person, and the program's types keep it that way.
  Anything else in an app file's `[build]` or `[deep_check]` makes setupcheck refuse
  the file.
* **Every link in an app file must be `https://github.com/...`.** `--url` only fetches
  from `github.com` and `raw.githubusercontent.com`, and follows redirects only to those.
* **setupcheck never starts a program just because an app file names it.** It starts
  `<program> --version` only for tools on its own built-in list (node, npm, npx, pnpm,
  yarn, bun, deno, python, python3, pip, pip3, cmake, make, ninja, clang, gcc, cc,
  protoc, just, trunk, wasm-pack, wasm-bindgen, wasm-opt, nasm, perl, git-lfs, docker),
  and `cargo <name> --version` only for cargo add-ons on its list (tauri, nextest, deny,
  xwin, binstall, watch, audit, sqlx, make). Any other tool is only looked for as a
  file on the PATH (and, for `cargo-<name>`, in Cargo's own `bin` folder), without
  being started. If such a tool is found and the app file asks for a minimum version,
  the result is "needs attention", because the version could not be confirmed.
* **Where the app file came from is always shown:** the local path, or the link it
  was fetched from, in the terminal, on the results page and in the JSON. If a file
  fetched with `--url` does not come from the app's own repository (the one its
  `links.repository` names), setupcheck shows a warning, and before it installs,
  downloads or builds anything it asks once whether you trust where the file came
  from. On no, nothing is installed, downloaded or built. Local files get no warning.

Allowed names, per installer:

| Where the name is used | Allowed |
|---|---|
| winget (`winget`) | letters, digits, `.` `-` `+` |
| Homebrew (`brew`) | letters, digits, `.` `_` `+` `-` `@` — no `/`, so no third-party taps |
| apt (`apt`) | letters, digits, `.` `_` `+` `-` `@`, and `:` for an architecture suffix — no `/` |
| dnf and pacman (`dnf`, `pacman`) | letters, digits, `.` `_` `+` `-` `@` — no `/` or `:` |
| Rust crates (`cargo_crate`, `-p` in `cargo_args`) | letters, digits, `-` `_` |
| Rust components and targets | lower-case letters, digits, `-` `_` |
| Program names (`program`, `cargo_subcommand`) | letters, digits, `.` `-` `_`; never a path |
| Versions | digits and dots, up to three parts (`20`, `1.95`, `1.99.1`) |

Every name must start with a letter or digit and be at most 100 characters.

## The app file, field by field

An app file is a TOML file. A maintainer can fill in `apps/TEMPLATE.toml` in about ten
minutes. If a fact is not known, leave the field out or the list empty, with a comment
saying so — do not guess.

### Top level

| Field | Required | Meaning |
|---|---|---|
| `format` | yes | Version of the app-file layout. Must be `1`. A future setupcheck that changes the layout will use a new number. |

### `[app]`

| Field | Required | Meaning |
|---|---|---|
| `name` | yes | The app's name (up to 60 characters). |
| `description` | yes | One line saying what the app is (up to 300 characters). |

### `[links]` — every link must start with `https://github.com/`

| Field | Required | Meaning |
|---|---|---|
| `repository` | yes | Exactly `https://github.com/<owner>/<repo>`. Used for the fork check, the download of the code and its folder name. |
| `issues` | yes | The app's issue list. |
| `contributor_guide` | yes | The guide for contributors. |
| `[[links.build_dependencies]]` | no | Each further repository the build downloads: `url` and `for` (a short "what this is for"). |
| `[[links.other]]` | no | Other useful links (for example shared contributor rules): `url` and `for`. |

### `[rust]`

| Field | Required | Meaning |
|---|---|---|
| `minimum` | no | Oldest Rust that builds the app (`rust-version` in Cargo.toml). Older is "missing". |
| `pinned` | no | Exact version from the app's `rust-toolchain.toml`, if it has one. Not installed is "needs attention", because rustup fetches it by itself on the first build. Components and targets are then checked for this version. |
| `components` | no | Rust components needed (for example `clippy`, `rustfmt`). |
| `targets` | no | Build targets always needed (for example `wasm32-unknown-unknown`). |
| `optional_targets` | no | Targets only needed for optional builds; at most "needs attention". |

### `[[tools]]` — one block per extra tool

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Short unique id (letters, digits, `-`, `_`). |
| `name` | yes | The tool's name for a person. |
| `why` | yes | One sentence: why the app needs it. |
| `program` | one of these two | Program name. If it is on setupcheck's built-in list, setupcheck runs `<program> --version`; otherwise it only looks for it on the PATH (see Safety rules). |
| `cargo_subcommand` | one of these two | A cargo add-on. If it is on the built-in list, setupcheck runs `cargo <name> --version`; otherwise it only looks for `cargo-<name>`. |
| `min_version` | no | Oldest version that works. For a tool not on the built-in list, a found tool with a minimum is "needs attention", since its version cannot be read. |
| `known_good` | no | A version the app's guide says works. Shown to the person. For `cargo_crate` tools, this exact version is installed. |
| `optional` | no | `true` if the app builds without it. Then it is at most "needs attention". |
| `[tools.install]` | no | Where it comes from: `cargo_crate` (used on every system, `cargo install <crate> --locked`), or package names `winget`, `brew`, `apt`, `dnf`, `pacman`. If no name is given for a system, setupcheck says it must be installed by hand there. |

### `[system]` — system libraries needed to build

| Field | Meaning |
|---|---|
| `[system.windows] winget` | List of winget ids. |
| `[system.macos] brew` | List of Homebrew names. |
| `[system.linux] apt`, `dnf`, `pacman` | Lists of package names for each kind of Linux. |

setupcheck checks which are installed (`winget list`, `brew list`, `dpkg-query`,
`rpm -q`, `pacman -Q`) and offers one command for all the missing ones (on Windows,
one package per command).

Names differ between kinds of Linux. When the app file lists libraries for some kind
of Linux but none for this computer's kind, the item is "needs attention": it says
that the app file does not yet know the names for this kind of Linux, and shows the
names it has for the other kind as a guide. When it lists fewer for this kind than for
another and all of those are installed, it is also "needs attention" (the list may be
incomplete). An empty Windows or macOS list is not treated this way.

### `[resources]`

| Field | Meaning |
|---|---|
| `disk_gb` | Free disk space needed on the drive of the code, in GB. Less is "missing". `0` or left out means not known: then the built-in floors are used (10 GB "needs attention", 3 GB "missing"). |
| `memory_gb` | Memory needed, in GB. Less is "needs attention". `0` or left out means not known. |

### `[build]` (optional) — the app's own commands

The section has two kinds of command, kept apart on purpose.

**1. Commands setupcheck itself may run** (after a yes, or for an AI assistant's
`--deep`): only `cargo check` and `cargo build`.

| Field | Meaning |
|---|---|
| `check_args` | Cargo's words for the check, first word `check`. |
| `check_env` | Settings (environment variables) for the check. |
| `build_args` | Cargo's words for the build, first word `build`. |
| `build_env` | Settings for the build. |

After the first word only these are allowed: `-p <package>` (any number of times),
`--bin <name>`, `--profile <name>`, `--features <a,b>`, `--release`, `--locked`,
`--workspace`, `--all-features`, `--no-default-features`. Settings come only from a
built-in list: `SQLX_OFFLINE` (`true` or `false`) and `CARGO_BUILD_JOBS` (a whole number
from 1 to 256). No setting may hold a path on the person's computer. Settings are shown
the right way for each system: `NAME=value cargo ...` on macOS and Linux,
`$env:NAME="value"; cargo ...` in PowerShell on Windows.

**2. Steps only shown to the person**, in order: `[[build.start]]` (how to start the
app) and `[[build.test]]` (how to run its tests). setupcheck never runs these: in the
program they are a separate type (`Shown`) that the install-command builder cannot
accept. Each step has exactly one of:

| Field | Meaning |
|---|---|
| `cargo` | Cargo's words: first `run`, `test`, `xtask`, `nextest` or `tauri`; then only plain flags (`--quick`, `-p`) and plain words or numbers (`ci`, `models`, `7990`). |
| `script` | A script inside the app's own folder, as a path with `/`, for example `script/artcraft/unix_dev.sh`: letters, digits, `/ _ - .` only, no `..`, no leading `/` or `./`. Shown as `./script/...` on macOS and Linux and `.\script\...` on Windows. |

and may have:

| Field | Meaning |
|---|---|
| `app_words` | Words for the app itself, written after `--` (cargo steps only): plain flags, words and numbers. |
| `env` | Settings, from the same built-in list (cargo steps only). |
| `note` | A short plain note shown with the step. Where a project's own instructions use a made-up file name (`some.pdf`), leave it out of `app_words` and say in the note that a file name can be added. |
| `systems` | Only on these systems: any of `windows`, `macos`, `linux`. Missing means all. |
| `keeps_running` | `true` when the step keeps running (for example a server); the next step is then shown as going in a new terminal window. |

Every shown step is given whole: the move into the app's folder (`cd "<folder>"`, quoted as described in "The folder for source code"), then
the step. When there are several steps, each is shown as "part 1 of 2", "part 2 of 2".

Older, shorter forms are still accepted: `run_args` (one start step, first word
`run`) and `test_args` (one test step, first word `test`); `[[build.start]]` and
`[[build.test]]` win when both are given. A missing check, build, start or test falls
back to plain `cargo check`, `cargo build`, `cargo run` or `cargo test`, with the
`-p <package>` from any line that has one.

A worked example, one of each kind:

```toml
[build]
check_args = ["check", "-p", "myapp"]
check_env = { SQLX_OFFLINE = "true" }
build_args = ["build", "--release", "-p", "myapp", "-p", "myapp-cli"]
build_env = { CARGO_BUILD_JOBS = "1" }

[[build.start]]                      # a step before starting
cargo = ["xtask", "models"]

[[build.start]]                      # starting, with words for the app
cargo = ["run", "--release", "-p", "myapp"]
app_words = ["--sample"]
note = "To open one of your own files, add its name after --sample."

[[build.test]]                       # tests through the project's own tool
cargo = ["xtask", "test"]
```

A start through the project's own scripts, different per system:

```toml
[[build.start]]
script = "script/myapp/unix_dev.sh"
systems = ["macos", "linux"]

[[build.start]]
script = "script/myapp/windows_frontend_dev.ps1"
systems = ["windows"]
keeps_running = true

[[build.start]]
script = "script/myapp/windows_rust_dev.ps1"
systems = ["windows"]
```

### `[deep_check]` (optional, older form)

| Field | Meaning |
|---|---|
| `cargo_args` | The check command, for example `["check", "-p", "myapp", "--locked"]`. First word `check`, `build` or `test`, then the same short list as above. Still accepted; `[build] check_args` is used instead when both are given. |

## The JSON results file

`<app>-setup-check.json` has this shape (results format `1`):

```json
{
  "results_format": 1,
  "checker_version": "0.0.1-alpha",
  "checked_at": "2026-12-04T12:09:51Z",
  "ready": false,
  "headline": "3 things to fix",
  "counts": { "ready": 18, "needs_attention": 1, "missing": 3 },
  "app": {
    "name": "ArtCraft",
    "description": "...",
    "repository": "https://github.com/storytold/artcraft",
    "issues": "https://github.com/storytold/artcraft/issues",
    "contributor_guide": "https://github.com/...",
    "build_dependencies": [ { "url": "https://github.com/...", "for": "..." } ],
    "other_links": [ { "url": "https://github.com/...", "for": "..." } ]
  },
  "identity": {
    "git_name": "Your Name",
    "git_email": "you@example.com",
    "github_account": "yourlogin"
  },
  "source_folder": "/home/me/Projects",
  "app_file": {
    "kind": "local-file",
    "location": "/home/me/setup-checker/apps/vectorcraft.toml",
    "warning": null
  },
  "computer": {
    "system": "linux",
    "system_name": "Ubuntu 24.04.5 LTS",
    "chip": "Intel or AMD, 64-bit (x86_64)",
    "linux_type": "apt"
  },
  "deep_check_ran": false,
  "check_again_command": "/home/me/setupcheck /home/me/setup-checker/apps/vectorcraft.toml",
  "how_to_paste": ["1. Open a terminal window. ...", "2. Paste the command. ..."],
  "next_steps": [
    { "number": 1, "item_id": "tool-tauri-cli", "name": "Tauri command tool",
      "what_to_do": "Install Tauri command tool.",
      "command": "cargo install tauri-cli --locked --version 2.10.0", "optional": false }
  ],
  "groups": [
    {
      "id": "build-tools",
      "title": "Build tools",
      "items": [
        {
          "id": "tool-tauri-cli",
          "name": "Tauri command tool",
          "what": "Tauri command tool is a tool that ArtCraft uses.",
          "why": "Builds and starts the ArtCraft desktop app (cargo tauri).",
          "status": "missing",
          "found": "Not found. The app's guide says version 2.10.0 works.",
          "optional": false,
          "fix": {
            "advice": "Install Tauri command tool.",
            "steps": ["Open a terminal window (...).", "Copy the command under \"Command to copy\" ...", "Press Enter to run it.", "Wait until it has finished: ..."],
            "what_happens": "It downloads the tool's code and builds it on this computer. ...",
            "how_to_tell": "It has worked when ... Then check again: ...",
            "command": "cargo install tauri-cli --locked --version 2.10.0",
            "more_commands": [ { "label": "Check again", "command": "/home/me/setupcheck /home/me/setup-checker/apps/vectorcraft.toml" } ],
            "covered_by": null,
            "install": {
              "installer": "cargo",
              "program": "cargo",
              "args": ["install", "tauri-cli", "--locked", "--version", "2.10.0"],
              "asks_for_password": false,
              "text": "cargo install tauri-cli --locked --version 2.10.0",
              "run_in": null,
              "what_happens": "It downloads the tool's code and builds it on this computer. ...",
              "how_to_tell": "It has worked when one of the last lines starts with \"Installed package\" ...",
              "env": []
            },
            "do_it_yourself": null,
            "link": null
          }
        }
      ]
    }
  ]
}
```

Field notes:

* `ready` is `true` when no item is `missing`. `headline` is the terminal's first line.
* `app_file.kind` is `local-file` or `link`. `app_file.location` is the full local path,
  or the https link the file was finally fetched from. `app_file.warning` is `null`,
  or a plain-words warning when a fetched file does not come from the app's own
  repository.
* `identity` is who the fixes will be sent as: `git_name`, `git_email` (from Git's
  settings) and `github_account` (the login `gh` is signed in as). Each is `null` when
  not set or not signed in.
* `source_folder` is the folder the app's source code goes in (the app has its own
  folder inside), or `null` when none was given or remembered.
* `check_again_command` is the whole command that checks this computer again, ready to
  paste (the full path of setupcheck and of the app file, quoted when they contain
  spaces). `how_to_paste` is the "How to paste a command" guide for this system.
* `next_steps` lists every needed item that is not ready and has something to do,
  numbered in the order it must be done, each with the main command to copy.
  `optional_extras` lists the optional items that are not ready, numbered on their
  own, in the same form. They are not needed to build the app and are never shown to
  the person: this list is for an AI assistant or a maintainer. `counts` leaves
  optional items out. `code_size_kb` is the size of the app's repository on GitHub
  in kilobytes, or `null` when it could not be had; `disk_gb` is the app file's
  `resources.disk_gb`, or `null`. `disk_low` is the free space in words when a drive
  is below its floor (else `null`), and `disk_too_low` is `true` below the lower
  floor (nothing is then offered).
* `script` describes the "get ready" script: `status` (`script`, `ready` when nothing
  needs doing, `nothing-to-script` when what is left cannot be scripted, `refused`
  when a value could not be made safe), `file_name`, `file_path`, `how_to_start`
  (numbered steps for this system), `start_command` (the whole command to paste),
  `steps` (each with `number`, `item_id`, `title`, `what`, `why`, `how_long`, `asks`
  and `command`), `not_done_by_script` and `refused_reason`.
* `rerun_words` is the full path of setupcheck followed by the app file (or `--url`
  and its link); the script uses it to check again at the end. `build_command` is
  the app's build command in its folder, once the folder is known. `app_start` is
  `null`, or the app's folder (`folder`) and the commands that start it
  (`commands`, each with `program`, `args`, `env` and `text`), used by the script's
  offer at the end; it is `null` when a start step keeps running or cannot be
  started.
* `deep_check_ran` is `true` when an AI assistant's `--deep` check ran the app's check
  command in its downloaded folder.
* `computer.system` is `windows`, `macos`, `linux` or `other`. `computer.linux_type` is
  `apt`, `dnf`, `pacman` or `null`.
* `groups[].id` is `computer`, `git`, `build-tools`, `source` and `build`.
* `items[].status` is `ready`, `needs-attention` or `missing`. `items[].optional` is `true`
  for optional items.
* `items[].what` says what the item is, in one plain sentence.
* `items[].fix` is `null` for ready items (except the build item once a build has
  worked, whose fix holds the commands to start the app and run its tests). Otherwise:
  `advice` (plain words), `steps` (what to do, numbered, one action each), `command`
  (the command to copy, exactly as it should be pasted; it may be several lines, for
  example moving into a folder first), `what_happens` (how long, what it asks, and what
  looks wrong but is normal), `how_to_tell` (how to tell it worked, and to check again),
  `more_commands` (further commands with a label, always including "Check again"),
  `install` (the command setupcheck can run after a yes, or `null`), `do_it_yourself`
  (lines the person types; never run by setupcheck), `link` (a help page, or `null`).
  `covered_by` is the id of another item whose step takes care of this one (for
  example a part of Rust that comes with the exact Rust version the app asks for);
  such items are shown in full but not listed again in `next_steps` or offered on
  their own.
* `install.installer` is one of `rustup`, `cargo`, `winget`, `homebrew`, `xcode-select`,
  `apt`, `dnf`, `pacman`, `gh-fork`, `cargo-build`, `homebrew-official`,
  `rustup-official`. `fix.then_install`, when present, is a command that works only
  once Rust's installer is there (the script uses it after that step). `program` and `args` are exactly
  what would be started on a yes. `install.run_in` is the folder it runs in (made first
  if needed), or `null`. `install.what_happens` and `install.how_to_tell` are the plain
  explanations for that installer. `install.env` lists the settings it runs with, as
  `[name, value]` pairs (only from the built-in list; empty for most commands).

Item ids: `operating-system`, `chip`, `disk-space`, `memory`, `reach-github`,
`reach-crates`, `git`, `git-name`, `git-email`, `gh`, `gh-signed-in`, `fork`,
`package-installer`, `curl` (Linux, only when neither curl nor wget is there),
`rustup`, `rustc`, `cargo`, `rust-pinned`,
`rust-component-<name>`, `rust-target-<name>`, `system-compiler`, `pkg-config` (Linux),
`tool-<id>`, `system-packages`, `source-folder`, `source-code`, `build`.

## How the code is laid out

* `src/system.rs` — the `System` trait: the only place that runs commands or reads the
  computer. `RealSystem` is the real computer.
* `src/platform.rs` — the Windows, macOS and Linux decisions, as plain functions over
  the trait.
* `src/checks.rs` — the one check runner, including the plain words for every item.
  `src/appbuild.rs` — the app's cargo commands and their allowlist.
* `src/report.rs` — the one report model. `src/output/` — terminal, HTML and JSON, all
  drawn from it.
* `src/install.rs` — the one install-command builder. `src/fix.rs` — the questions when
  going through the items.
* `src/settings.rs` — the small settings file that remembers the folder for source code.
* `src/appfile.rs`, `src/validate.rs` — reading and checking app files.
* `src/fake.rs` — a pretend computer used by the tests, so the Windows, macOS and Linux
  logic is tested on any computer.

Run the tests with `cargo test`, and the lint check with `cargo clippy -- -D warnings`.

## Sample output

`sample-output/` has the HTML and JSON from running setupcheck on a Linux (Ubuntu 24.04)
build machine against each of the three app files, with
`--no-open --check-only --source-folder /tmp/setupcheck-sample-src --out sample-output`,
without `--fix` and without `--deep`.
