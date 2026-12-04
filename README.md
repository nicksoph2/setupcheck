# setupcheck

**Version 0.01 alpha — an early test version.**

setupcheck looks at your computer and tells you, in plain words, whether it is ready
to work on an open-source app written in the Rust language. If something is missing,
it explains what to do, step by step, and can make a "get ready" script that does it
for you after asking you once.

## Getting it

"Alpha" means this is an early test version. It may have mistakes, and some parts
have not been tried on real computers yet (see "What has and has not been tried"
below).

Download the ready-made file for your computer from this project's Releases page on
GitHub. Each one also comes in a zip file of the same name plus `.zip`, which holds
the program together with its `apps` folder (the descriptions of the apps it knows).
Download the zip file and unpack it (double-click it).

| Your computer | The file to download |
|---|---|
| A Mac with an Apple chip (M1, M2, M3 and later) | `setupcheck-macos-apple-silicon.zip` |
| A Mac with an Intel chip | `setupcheck-macos-intel.zip` |
| Windows (most PCs) | `setupcheck-windows-x64.exe.zip` |
| Linux on an ordinary PC | `setupcheck-linux-x64.zip` |
| Linux on an ARM computer (for example a Raspberry Pi) | `setupcheck-linux-arm64.zip` |

To find out which Mac you have: click the Apple menu, then About This Mac. It says
"Chip: Apple M…" for an Apple chip, or "Processor: … Intel …" for an Intel chip.

### Your computer will warn you about it

The ready-made files are not signed (signing is a paid check by Apple and
Microsoft that a file comes from a known maker). So macOS and Windows warn you the
first time you open setupcheck. This is expected. Only go on if you downloaded the
file from this project's own Releases page.

On a Mac:

1. Double-click `setupcheck`. The Mac says it cannot be opened because Apple cannot
   check it for harmful software. Click Done (or OK).
2. Open the Apple menu, then System Settings, then Privacy & Security.
3. Scroll down. Next to the message about setupcheck, click Open Anyway, and type
   your password if asked.
4. Double-click `setupcheck` again and click Open. The Mac remembers this for that
   file only.

On Windows:

1. Double-click `setupcheck-windows-x64.exe`. A blue window says "Windows protected
   your PC".
2. Click More info, then Run anyway. Windows remembers this for that file only.

On Linux, the file may first need permission to run. Open a terminal window in the
unpacked folder and type `chmod +x setupcheck-linux-x64` (or `setupcheck-linux-arm64`),
then press Enter; then type `./setupcheck-linux-x64` and press Enter.

### What has and has not been tried

Tried on real computers:

* The checks, on Linux (Ubuntu) and on one Mac with an Apple chip.

Not yet tried on real computers:

* Windows at all.
* Installing anything (going through the items, or the install commands).
* Making your own copy of an app on GitHub and downloading its code.
* The "get ready" script, on any computer.
* Building an app.

If you try any of these, please report what happened on this project's list of
problems (its "issues") on GitHub.

### Licence

setupcheck is free to use, change and share under either the MIT licence or the
Apache licence 2.0, whichever you prefer (`MIT OR Apache-2.0`).

## About setupcheck

`setupcheck` tells you, in plain words, whether your computer is ready to build an
open-source Rust app — and, if you ask it to, installs what is missing, one item at
a time, after asking you first.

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
**app file** (a TOML file). This folder comes with app files for ArtCraft,
VectorCraft and SolidCraft in `apps/`, and a commented `apps/TEMPLATE.toml` for
writing new ones.

## How to run it

Build it once (needs Rust):

```
cargo build --release
```

The program is then `target/release/setupcheck` (`setupcheck.exe` on Windows).

| Command | What it does |
|---|---|
| `setupcheck` | In a terminal window: shows a numbered list of the app files it can find (each app's name and one-line description), asks which one, and checks that one. Without a terminal (for example when an AI assistant runs it): lists the app files and explains how to run it. setupcheck always deals with one app at a time. |
| `setupcheck apps/artcraft.toml` | Checks this computer against that app file. |
| `setupcheck --app artcraft` | Looks for `artcraft.toml` in an `apps` folder beside the program, then in `apps` in the current folder, then in the current folder. |
| `setupcheck --url <link>` | Fetches an app file over https. Only `github.com` and `raw.githubusercontent.com` links are accepted. A github.com "blob" page link is turned into the file's own link. A file from outside the app's own repository gets a warning (see Safety rules). |

Extra choices:

| Choice | What it does |
|---|---|
| `--fix` | Goes straight to offering each item, one at a time. See "Installing what is missing". |
| `--check-only` | Only checks: never asks whether to go through the items, never offers anything. Without a terminal this is how setupcheck behaves anyway, unless `--fix` is given. Cannot be used with `--fix`. |
| `--source-folder <folder>` | The folder the app's source code goes in, given without being asked (for an AI assistant). `~` means your home folder. Not saved for next time. |
| `--deep` | For an AI assistant only (never mentioned in text for a person): also checks the app's code with its check command (`cargo check ...`), in the app's folder inside the source folder, once the code has been downloaded there. Nothing is downloaded again. It reports the time taken and the result. |
| `--no-open` | Does not open the results page in the web browser. |
| `--out <folder>` | Where to save the results. Default: `setupcheck-results/<app file name>` in the current folder, so each app has its own results folder and setting up a second app never overwrites the first. |
| `--help`, `--version` | Show help or the version. |

### What it produces

* **A "get ready" script**, `Get ready for <App>.sh` (Linux), `.command` (macOS) or
  `.cmd` (Windows), in the results folder, when there is something a script can do.
  See "The get ready script" below. It does nothing until the person starts it.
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
  3. **What is missing from this computer:** every item that is not ready, numbered in
     the order it must be done, with full instructions to do it by hand.
  4. **The full report:** every item and its result.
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

1. **Your computer:** operating system and version, chip type, free disk space on the
   drive of the folder for source code (or of your home folder when there is none), memory, and whether `github.com` and `index.crates.io` can be reached.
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
   When going through the items, setupcheck offers "Build <App> now?" once the code is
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

* Only what going through the items in setupcheck could do: the commands built by
  the one install-command builder (system installers, Rust's installer,
  `cargo install --locked`, the fork-and-download, and the app's `cargo build` from
  `[build]` with its allowlisted settings), in the order they must be done. Steps
  that are only shown to a person (starting the app, its tests, its own scripts) are
  never in it.
* Three things done together with the person: the GitHub sign-in (started; the
  person finishes it in the web browser; it says first that a GitHub account is
  needed and where to make one), the Git name and email (typed by the person), and
  a separate yes or no before the build at the end, because building can take a
  long time.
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
3. Asks once: "Press Enter to start, or close this window to cancel." Then it runs
   straight through. It still asks for what only the person can give: their
   password (asked by the computer itself; nothing shows as it is typed), their Git
   name and email, the sign-in in the web browser, and yes or no before the build.
4. For each step prints "Step 3 of 7: installing Git", what it is, why, how long it
   takes and what is normal, then runs it.
5. Stops at the first step that fails, says which step failed and that nothing after
   it was done, and what to do next, with the name of its log file.
6. Keeps a log file beside itself (`Get ready for <App>.log`).
7. At the end runs setupcheck again for the same app file and source folder (with
   the full path of the setupcheck that wrote it), so the person sees the new result.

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

setupcheck needs to know where the app's source code will be put. In a terminal it
asks "Which folder should <App>'s source code go in?" and offers a default: the folder
you chose last time, or `Projects` in your home folder. Pressing Enter takes the
default. The app goes in its own folder inside, named after its repository (for
example `Projects/artcraft`), so several apps sit side by side.

Your answer is saved in setupcheck's own small settings file, and the terminal says
where:

* Linux: `$XDG_CONFIG_HOME/setupcheck/settings.toml`, or `~/.config/setupcheck/settings.toml`
* macOS: `~/Library/Application Support/setupcheck/settings.toml`
* Windows: `%APPDATA%\setupcheck\settings.toml`

`--source-folder <folder>` gives the folder without asking (and is not saved). Without a
terminal and without `--source-folder`, the remembered folder is used; if there is none,
the source steps are skipped with a "needs attention" item saying how to give a folder.

The checks:

* **Folder for the source code:** it exists, or the folder it would go in exists, and it
  can be written to (checked without writing anything). If it cannot be written to,
  it is "missing".
* **<App>'s source code:** if `<folder>/<repo>` is already there, setupcheck reads its
  `.git/config` (it never runs anything in that folder) and says "already downloaded"
  when it is linked to the app's repository or to your own copy, or that a folder with
  that name exists but is not this app's code. If it is not there yet, this is "needs
  attention": it is the next step, not a fault of the computer. setupcheck always shows
  the lines to type, for example:

  ```
  mkdir -p "/home/you/Projects"
  cd "/home/you/Projects"
  gh repo fork storytold/artcraft --clone
  ```

  (On Windows the first line is `mkdir "C:\Users\you\Projects"`.) `gh repo fork --clone`
  makes your own copy of the app on GitHub (if you have none), downloads it, and links
  the download to both your copy and the app's own repository.

  When you are signed in to GitHub, the same thing is also offered as one more item
  when you go through the items: setupcheck first says plainly that it will make a
  public copy of the app under your GitHub account (if you have none) and download the
  code into `<folder>/<repo>`, then asks yes or no. On yes it makes the folder if
  needed and runs `gh repo fork <owner>/<repo> --clone` in it. When you are not signed
  in, it is not offered; sign in comes first.

## Installing what is missing

Every item that is not ready gets a plain description of what is wrong and why it is
needed. Where a command exists for this computer, it is shown in the terminal, on the
results page and in the JSON.

In a terminal, after the summary, setupcheck asks once: "Do you want to go through
these now? Nothing is done without a yes for each one." (only when at least one item
has something to do). A yes, or starting with `--fix`, goes through the items one at a
time. `--check-only`, or running without a terminal, never asks.

Going through the items, setupcheck takes them one at a time, in the order they must be
done (the installer before what it installs, Git and the GitHub sign-in before your own
copy of the app, Rust before tools that Rust builds, the download before the build;
optional items last). For each one it shows what it is, what was found, why it is
needed, the exact command and what will happen, then asks (`Install ... now?`,
`Make your copy and download the code now?` or `Build <App> now?`, yes or no). Only a
clear `yes` (or `y`) runs it. Afterwards it checks everything again, saves the new
results and adds to the install record.

When setupcheck was started with no app named (for example by double-clicking it), it
asks its questions in a window of its own, and at the end it says "Press Enter to close
this window." and waits, so the window does not vanish.

A mistyped answer is asked again, up to three times, with a reminder of what to type
(for the app number and for the folder); after that setupcheck stops with a plain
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

* **A check writes only its results folder (including the "get ready" script, which
  does nothing until the person starts it) and its own small settings file** (which
  remembers the folder you chose for source code). Nothing else on the computer is
  changed unless you answer yes for that item.
* **Install commands come only from the program's own fixed list of installers:**
  `rustup` (`toolchain install`, `component add`, `target add`, `default`, `update`),
  `cargo install --locked`, `winget install`, `brew install`, `xcode-select --install`,
  `apt-get install`, `dnf install` and `pacman -S` through `sudo`, and
  `gh repo fork <owner>/<repo> --clone` (run in the folder for source code; the
  repository comes only from the app file's checked `links.repository`). With `sudo` your
  computer asks for your password itself; setupcheck never reads, asks for or stores a
  password.
* **An app file supplies names and versions only, never commands.** setupcheck never
  runs a command written in an app file. Every name is checked against a strict
  rule for its installer (table below), and the whole file is refused if anything
  fails. The install-command builder checks each name again before it makes a command. Unknown fields are refused too, so a
  misspelt or extra field cannot slip through. Commands are started directly, never
  through a shell.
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
| `disk_gb` | Free disk space needed, in GB. Less is "missing". `0` or left out means not known. |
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

Every shown step is given whole: the move into the app's folder (`cd "<folder>"`), then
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
    "location": "/home/me/setup-checker/apps/artcraft.toml",
    "warning": null
  },
  "computer": {
    "system": "linux",
    "system_name": "Ubuntu 24.04.5 LTS",
    "chip": "Intel or AMD, 64-bit (x86_64)",
    "linux_type": "apt"
  },
  "deep_check_ran": false,
  "check_again_command": "/home/me/setupcheck /home/me/setup-checker/apps/artcraft.toml",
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
            "more_commands": [ { "label": "Check again", "command": "/home/me/setupcheck /home/me/setup-checker/apps/artcraft.toml" } ],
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
* `next_steps` lists every item that is not ready and has something to do, numbered in
  the order it must be done (optional items last), each with the main command to copy.
* `script` describes the "get ready" script: `status` (`script`, `ready` when nothing
  needs doing, `nothing-to-script` when what is left cannot be scripted, `refused`
  when a value could not be made safe), `file_name`, `file_path`, `how_to_start`
  (numbered steps for this system), `start_command` (the whole command to paste),
  `steps` (each with `number`, `item_id`, `title`, `what`, `why`, `how_long`, `asks`
  and `command`), `not_done_by_script` and `refused_reason`.
* `rerun_words` is the full path of setupcheck followed by the app file (or `--url`
  and its link); the script uses it to check again at the end. `build_command` is
  the app's build command in its folder, once the folder is known.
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
  `apt`, `dnf`, `pacman`, `gh-fork`, `cargo-build`. `program` and `args` are exactly
  what would be started on a yes. `install.run_in` is the folder it runs in (made first
  if needed), or `null`. `install.what_happens` and `install.how_to_tell` are the plain
  explanations for that installer. `install.env` lists the settings it runs with, as
  `[name, value]` pairs (only from the built-in list; empty for most commands).

Item ids: `operating-system`, `chip`, `disk-space`, `memory`, `reach-github`,
`reach-crates`, `git`, `git-name`, `git-email`, `gh`, `gh-signed-in`, `fork`,
`package-installer`, `rustup`, `rustc`, `cargo`, `rust-pinned`,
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
