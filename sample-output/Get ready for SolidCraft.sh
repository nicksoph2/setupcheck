#!/bin/bash
# Get ready for SolidCraft: made by setupcheck 0.01 alpha for this computer.
# It runs only commands that setupcheck made itself. Its log is kept beside it.

{
HERE="$(cd "$(dirname "$0")" && pwd)"
LOG="$HERE/"'Get ready for SolidCraft.log'
exec > >(tee -a "$LOG") 2>&1

say() { printf '%s\n' "$1"; }
close_window() {
  # Started by setupcheck in its own window: setupcheck says the last line.
  [ "${SETUPCHECK_STARTED_BY_CHECKER:-}" = 1 ] && return 0
  echo; read -r -p 'Press Enter to close this window.' _ < /dev/tty || true
}
fail() {
  say ''
  say "Step $1 did not work: $2."
  say 'Nothing after it was done.'
  say 'What to do: read the lines above to see what went wrong. Then start setupcheck again to see what is still missing.'
  say "You can also show this to an AI assistant: the whole record is in the file $LOG"
  close_window
  exit 3
}
refresh_path() {
  # Make tools installed just now usable in this same run.
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
  for d in "$HOME/.cargo/bin" /opt/homebrew/bin /usr/local/bin; do
    case ":$PATH:" in *":$d:"*) ;; *) [ -d "$d" ] && PATH="$d:$PATH" ;; esac
  done
  if command -v brew > /dev/null 2>&1; then
    eval "$(brew shellenv)"
    r="$(brew --prefix rustup 2>/dev/null)/bin"
    [ -d "$r" ] && PATH="$r:$PATH"
  fi
  export PATH
  hash -r
}

refresh_path
built=''
if [ "${SETUPCHECK_STARTED_BY_CHECKER:-}" != 1 ]; then
say 'This is the "get ready" script for SolidCraft, made by setupcheck for this computer.'
say 'It will do these 5 steps, in this order:'
say '  1. Signing in to GitHub'
say '  2. Installing Rust 1.99.1 (the exact version SolidCraft asks for)'
say '  3. Making your own public copy of SolidCraft on GitHub and downloading its code'
say '  4. Installing Trunk (web build tool)'
say '  5. Building SolidCraft'
say 'Some steps ask for your computer'\''s own password. Nothing shows on the screen while you type it; that is normal. Type it and press Enter.'
say 'Some steps take a long time and print many lines. That is normal.'
echo
read -r -p 'Press Enter to start, or close this window to cancel. ' _ < /dev/tty
fi

# ---- step 1
say ''
say 'Step 1 of 5: signing in to GitHub'
say 'What it is: Signing in links the GitHub command tool on this computer to your account on GitHub.'
say 'Why: Without it, GitHub will not make your copy of the app or accept your fixes.'
say 'It takes a few minutes.'
say 'You need a GitHub account. If you have none, make one first at https://github.com/signup, then come back here.'
say 'It shows a one-time code and asks you to press Enter to open github.com in your web browser. In the browser, sign in if asked, type the code and click Authorize.'
gh auth login --web --git-protocol https < /dev/tty || fail 1 'signing in to GitHub'
gh auth status > /dev/null 2>&1 || fail 1 'signing in to GitHub'
refresh_path

# ---- step 2
say ''
say 'Step 2 of 5: installing Rust 1.99.1 (the exact version SolidCraft asks for)'
say 'What it is: This is the one exact version of Rust that SolidCraft asks for (a "pinned" version).'
say 'Why: Without it, the first build of the app stops to download it first, which adds several minutes. Nothing else goes wrong.'
say 'It takes about 2 to 10 minutes.'
say 'What is normal: It downloads parts of Rust from the internet (often a few hundred megabytes). It usually takes 2 to 10 minutes. Lines showing the download progress appear; that is normal. It asks no questions.'
'rustup' 'toolchain' 'install' '1.99.1' '--profile' 'minimal' '--component' 'rustfmt,clippy' '--target' 'wasm32-unknown-unknown' || fail 2 'installing Rust 1.99.1 (the exact version SolidCraft asks for)'
refresh_path

# ---- step 3
say ''
say 'Step 3 of 5: making your own public copy of SolidCraft on GitHub and downloading its code'
say 'What it is: SolidCraft'\''s code, downloaded to this computer (a "clone") from your own copy on GitHub.'
say 'Why: Without it, there is nothing for you or your assistant to change, build or try.'
say 'It takes from under a minute to several minutes.'
say 'This makes a public copy of SolidCraft under your GitHub account (if you have none yet) and downloads the code.'
say 'What is normal: It makes your own copy of the app on GitHub (a "fork") if you do not have one yet. Then it downloads the code to this computer (a "clone"), into a new folder named after the app. It asks no questions. It takes from under a minute to several minutes, depending on the size of the app and your internet connection. Lines such as "Cloning into" and "Receiving objects" show the progress; that is normal.'
mkdir -p '/tmp/setupcheck-sample-src' && ( cd '/tmp/setupcheck-sample-src' && 'gh' 'repo' 'fork' 'tangency-labs/solidcraft' '--clone' ) || fail 3 'making your own public copy of SolidCraft on GitHub and downloading its code'
refresh_path

# ---- step 4
say ''
say 'Step 4 of 5: installing Trunk (web build tool)'
say 'What it is: Trunk (web build tool) is a tool that SolidCraft uses.'
say 'Why: Builds the optional web version of SolidCraft.'
say 'It takes about 5 to 20 minutes.'
say 'What is normal: It downloads the tool'\''s code and builds it on this computer. This can take 5 to 20 minutes. Many lines starting with "Compiling" scroll past, and the computer may be busy and its fan loud. That is normal. It asks no questions.'
'cargo' 'install' 'trunk' '--locked' || fail 4 'installing Trunk (web build tool)'
refresh_path

# ---- step 5
say ''
say 'Step 5 of 5: building SolidCraft'
say 'What it is: Building turns SolidCraft'\''s code into a program on this computer.'
say 'Why: Without a build that works, you cannot try SolidCraft or check that your changes work.'
say 'It takes from about 5 minutes to more than an hour.'
say 'What is normal: It downloads the app'\''s Rust packages and builds the app on this computer. A first build can take a long time: from about 5 minutes to more than an hour, depending on the app and the computer. The computer may be busy and its fan loud. Many lines starting with "Compiling" scroll past. Lines starting with "warning" are normal. It asks no questions.'
read -r -p 'Build SolidCraft now? It can take from about 5 minutes to more than an hour. Type yes and press Enter to build, or just press Enter to leave it for later: ' build < /dev/tty
case "$build" in
  yes|y|YES|Yes)
    start=$SECONDS
    ( cd '/tmp/setupcheck-sample-src/solidcraft' && 'cargo' 'build' '--release' '-p' 'solidcraft' ) || fail 5 'building SolidCraft'
    built=1
    mins=$(( (SECONDS - start) / 60 ))
    say "The build worked. It took about $mins minutes."
    ;;
  *) say 'The build was left for later.' ;;
esac
refresh_path

say ''
say 'All steps are done. setupcheck now checks this computer again, so you can see the new result.'
'/home/claude/setup-checker/target/release/setupcheck' '/home/claude/setup-checker/apps/solidcraft.toml' '--check-only' '--source-folder' '/tmp/setupcheck-sample-src' '--out' "$HERE"
result=$?
if [ "$built" = 1 ]; then
  say ''
  say 'SolidCraft opens in a window of its own. This window waits until SolidCraft is closed.'
  read -r -p 'Start SolidCraft now? Type yes and press Enter to start it, or just press Enter to leave it: ' startapp < /dev/tty
  case "$startapp" in
    yes|y|YES|Yes)
      ( cd '/tmp/setupcheck-sample-src/solidcraft' && 'cargo' 'run' '--release' '-p' 'solidcraft' '--' '--sample' ) || say 'SolidCraft stopped with an error. The lines above say what went wrong.' ;;
  esac
fi
close_window
exit $result
}
