#!/bin/bash
# Get ready for ArtCraft: made by setupcheck 0.01 alpha for this computer.
# It runs only commands that setupcheck made itself. Its log is kept beside it.

{
HERE="$(cd "$(dirname "$0")" && pwd)"
LOG="$HERE/"'Get ready for ArtCraft.log'
exec > >(tee -a "$LOG") 2>&1

say() { printf '%s\n' "$1"; }
close_window() {
  # Started by setupcheck in its own window: setupcheck says the last line.
  [ "${SETUPCHECK_STARTED_BY_CHECKER:-}" = 1 ] && return 0
  echo; read -r -p 'Press Enter to close this window.' _ < /dev/tty || true
}
drive_of() { d="$1"; while [ ! -d "$d" ]; do d="$(dirname "$d")"; done; df -Pk "$d" 2>/dev/null | awk 'NR==2 { printf "%.0f %s\n", $4 * 1024, $6 }'; }
room_level() { if [ "$1" -lt "$3" ]; then echo 2; elif [ "$1" -lt "$2" ]; then echo 1; else echo 0; fi; }
room_figures() {
  figures=''; level=0; full=0; src_m=''
  set -- $(drive_of '/tmp/setupcheck-sample-src')
  if [ -n "$1" ]; then
    src_m="$2"; figures="$(gb_text "$1")"' free on the drive of /tmp/setupcheck-sample-src'
    level=$(room_level "$1" 10000000000 3000000000)
    [ "$1" -lt 1000000000 ] && full=1
  fi
  set -- $(drive_of "$HOME")
  if [ -n "$1" ] && [ "$2" != "$src_m" ]; then
    [ -n "$figures" ] && figures="$figures; "
    figures="$figures$(gb_text "$1") free on the drive of your home folder ($HOME)"
    l=$(room_level "$1" 10000000000 3000000000); [ "$l" -gt "$level" ] && level=$l
    [ "$1" -lt 1000000000 ] && full=1
  fi
}
fail() {
  say ''
  say "Step $1 did not work: $2."
  say 'Everything before it is done and kept.'
  sleep 1
  room_figures
  if [ "$full" = 1 ] || tail -c 20000 "$LOG" 2>/dev/null | grep -qiE 'No space left on device|Disk quota exceeded|There is not enough space on the disk|not enough space'; then
    say 'This computer has run out of disk space: that is why this step failed.'
    [ -n "$figures" ] && say 'Free disk space now: '"$figures"'.'
    say 'What to do:'
    say '  1. Free up space: empty the bin (the Trash on a Mac, the Recycle Bin on Windows) and remove large files you no longer need, such as old downloads or videos.'
    say '  2. Or choose a folder on a drive with more room: start setupcheck again and choose that folder when it asks.'
    say '  3. On a virtual machine: give it a bigger disk in the virtual machine program'\''s settings (that program'\''s help says how to make the system use the new space).'
  elif [ -n "$figures" ]; then
    say 'Free disk space now: '"$figures"'.'
  fi
  say 'Start setupcheck again at any time: it checks this computer and carries on from what is still missing.'
  say 'For help, show this file to an AI assistant, or attach it to a report on ArtCraft'\''s Issues page (https://github.com/storytold/artcraft/issues):'
  say "$LOG"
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

last_check() {
  '/home/claude/setup-checker/target/release/setupcheck' '/home/claude/setup-checker/apps/artcraft.toml' '--check-only' '--source-folder' '/tmp/setupcheck-sample-src' '--out' "$HERE"
}
stop_here() {
  # The person chose not to download the code: not a failed step.
  say 'The code was not downloaded. ArtCraft cannot be built without it. When you are ready, start setupcheck again: it carries on from here.'
  last_check
  close_window
  exit 4
}
gb_text() { awk -v b="$1" 'BEGIN { g = b / 1e9; if (g < 10) printf "%.1f GB", g; else printf "%.0f GB", g }'; }
refresh_path
built=''
if [ "${SETUPCHECK_STARTED_BY_CHECKER:-}" != 1 ]; then
say 'This is the "get ready" script for ArtCraft, made by setupcheck for this computer.'
say 'It will do these 6 steps, in this order:'
say '  1. Signing in to GitHub'
say '  2. Refreshing the list of programs this computer can install'
say '  3. Installing System libraries'
say '  4. Installing Tauri command tool'
say '  5. Making your own public copy of ArtCraft on GitHub and downloading its code'
say '  6. Building ArtCraft'
say 'Some steps ask for your computer'\''s own password. Nothing shows on the screen while you type it; that is normal. Type it and press Enter.'
say 'Some steps take a long time and print many lines. That is normal.'
room_figures
if [ "$level" = 2 ]; then
  say 'setupcheck will not start the steps: there is not enough disk space ('"$figures"'). The app'\''s code, Rust and the build together commonly need several GB, and a build that runs out of room stops part-way.'
  say 'What to do:'
  say '  1. Free up space: empty the bin (the Trash on a Mac, the Recycle Bin on Windows) and remove large files you no longer need, such as old downloads or videos.'
  say '  2. Or choose a folder on a drive with more room: start setupcheck again and choose that folder when it asks.'
  say '  3. On a virtual machine: give it a bigger disk in the virtual machine program'\''s settings (that program'\''s help says how to make the system use the new space).'
  say 'Then start this script again.'
  close_window
  exit 5
fi
if [ "$level" = 1 ]; then say 'Warning: there may not be enough disk space: '"$figures"'. The app'\''s code, Rust and the build together commonly need several GB, and a build that runs out of room stops part-way.'; fi
echo
read -r -p 'Press Enter to start, or close this window to cancel. ' _ < /dev/tty
fi

# ---- step 1
say ''
say 'Step 1 of 6: signing in to GitHub'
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
say 'Step 2 of 6: refreshing the list of programs this computer can install'
say 'What it is: Your system keeps a list of the programs it can install. This fetches the newest one.'
say 'Why: With an old list, installing can fail because a package cannot be found.'
say 'It takes about a minute.'
say 'What is normal: It asks for your password (nothing shows while you type it; that is normal), then downloads the newest list of packages. It usually takes under a minute.'
'sudo' 'apt-get' 'update' || fail 2 'refreshing the list of programs this computer can install'
refresh_path

# ---- step 3
say ''
say 'Step 3 of 6: installing System libraries'
say 'What it is: System libraries are pieces of shared code that come with the system. ArtCraft is built on top of them.'
say 'Why: Without them, building ArtCraft stops with an error naming a missing library. The Linux libraries and tools it needs are: libwebkit2gtk-4.1-dev, libappindicator3-dev, librsvg2-dev, libssl-dev, libclang-dev, libasound2-dev, libxdo-dev, libdbus-1-dev.'
say 'It takes about 1 to 10 minutes.'
say 'What is normal: It asks for your password first. Type the password you use to log in to this computer and press Enter. Nothing shows on the screen while you type it; that is normal. Then it installs without asking again. It usually takes 1 to 10 minutes, and many lines scroll past.'
'sudo' 'apt-get' 'install' '-y' 'libwebkit2gtk-4.1-dev' 'libappindicator3-dev' 'librsvg2-dev' 'libclang-dev' 'libasound2-dev' 'libxdo-dev' 'libdbus-1-dev' || fail 3 'installing System libraries'
refresh_path

# ---- step 4
say ''
say 'Step 4 of 6: installing Tauri command tool'
say 'What it is: Tauri command tool is a tool that ArtCraft uses.'
say 'Why: Builds and starts the ArtCraft desktop app (cargo tauri).'
say 'It takes about 5 to 20 minutes.'
say 'What is normal: It downloads the tool'\''s code and builds it on this computer. This can take 5 to 20 minutes. Many lines starting with "Compiling" scroll past, and the computer may be busy and its fan loud. That is normal. It asks no questions.'
'cargo' 'install' 'tauri-cli' '--locked' '--version' '2.10.0' || fail 4 'installing Tauri command tool'
refresh_path

# ---- step 5
say ''
say 'Step 5 of 6: making your own public copy of ArtCraft on GitHub and downloading its code'
say 'What it is: ArtCraft'\''s code, downloaded to this computer (a "clone") from your own copy on GitHub.'
say 'Why: Without it, there is nothing for you or your assistant to change, build or try.'
say 'It takes from under a minute to several minutes.'
say 'This makes a public copy of ArtCraft under your GitHub account (if you have none yet) and downloads the code.'
say 'What is normal: It makes your own copy of the app on GitHub (a "fork") if you do not have one yet. Then it downloads the code to this computer (a "clone"), into a new folder named after the app. It downloads the current version of every file and the list of past changes, not every old version of every file, so the download is much smaller; nothing is lost, as older versions are fetched later if they are ever needed. It asks no questions. It takes from under a minute to many minutes, depending on the size of the app and your internet connection. Lines such as "Receiving objects: 45%" count up while the code comes down; that is normal.'
d='/tmp/setupcheck-sample-src'
while [ ! -d "$d" ]; do d="$(dirname "$d")"; done
free_kb="$(df -Pk "$d" 2>/dev/null | awk 'NR==2 {print $4}')"
size_kb="$(gh api 'repos/storytold/artcraft' --jq .size 2>/dev/null)"
case "$free_kb" in ''|*[!0-9]*) free_b='' ;; *) free_b=$((free_kb * 1024)); free_text="$(gb_text "$free_b")" ;; esac
case "$size_kb" in ''|*[!0-9]*) size_b='' ;; *) size_b=$((size_kb * 1024)); size_text="$(gb_text "$size_b")" ;; esac
say 'ArtCraft'\''s code will go in /tmp/setupcheck-sample-src/artcraft.'
if [ -n "$free_b" ]; then say 'The drive of that folder has '"$free_text"' free now.'; else say 'How much space is free on that drive could not be found out.'; fi
if [ -n "$size_b" ]; then say 'The download is up to about '"$size_text"': that is the size of ArtCraft'\''s code on GitHub. It is usually less, because only the current version of each file comes down.'; else say 'How big ArtCraft'\''s code is could not be found out from GitHub, so the size of the download is not known.'; fi
say 'Building ArtCraft needs a good deal more room than the code itself.'
need_b=0
if [ -n "$size_b" ] && [ "$size_b" -gt "$need_b" ]; then need_b=$size_b; fi
if [ -n "$free_b" ] && [ "$need_b" -gt 0 ] && [ "$free_b" -lt "$need_b" ]; then need_text="$(gb_text "$need_b")"; say 'There may not be enough room: the drive has '"$free_text"' free, and ArtCraft needs about '"$need_text"'.'; fi
read -r -p 'Download ArtCraft'\''s code now? Type yes and press Enter to download it, or just press Enter to stop here: ' download < /dev/tty
case "$download" in yes|y|YES|Yes) ;; *) stop_here ;; esac
mkdir -p '/tmp/setupcheck-sample-src' && ( cd '/tmp/setupcheck-sample-src' && 'gh' 'repo' 'fork' 'storytold/artcraft' '--clone' '--' '--filter=blob:none' '--progress' ) || fail 5 'making your own public copy of ArtCraft on GitHub and downloading its code'
refresh_path

# ---- step 6
say ''
say 'Step 6 of 6: building ArtCraft'
say 'What it is: Building turns ArtCraft'\''s code into a program on this computer.'
say 'Why: Without a build that works, you cannot try ArtCraft or check that your changes work.'
say 'It takes from about 5 minutes to more than an hour.'
say 'What is normal: It downloads the app'\''s Rust packages and builds the app on this computer. A first build can take a long time: from about 5 minutes to more than an hour, depending on the app and the computer. The computer may be busy and its fan loud. Many lines starting with "Compiling" scroll past. Lines starting with "warning" are normal. It asks no questions.'
read -r -p 'Build ArtCraft now? It can take from about 5 minutes to more than an hour. Type yes and press Enter to build, or just press Enter to leave it for later: ' build < /dev/tty
case "$build" in
  yes|y|YES|Yes)
    start=$SECONDS
    ( cd '/tmp/setupcheck-sample-src/artcraft' && SQLX_OFFLINE='true' 'cargo' 'build' '-p' 'artcraft' ) || fail 6 'building ArtCraft'
    built=1
    mins=$(( (SECONDS - start) / 60 ))
    say "The build worked. It took about $mins minutes."
    ;;
  *) say 'The build was left for later.' ;;
esac
refresh_path

say ''
say 'All steps are done. setupcheck now checks this computer again, so you can see the new result.'
last_check
result=$?
if [ "$built" = 1 ]; then
  say ''
  say 'ArtCraft opens in a window of its own. This window waits until ArtCraft is closed.'
  read -r -p 'Start ArtCraft now? Type yes and press Enter to start it, or just press Enter to leave it: ' startapp < /dev/tty
  case "$startapp" in
    yes|y|YES|Yes)
      ( cd '/tmp/setupcheck-sample-src/artcraft' && 'bash' './script/artcraft/unix_dev.sh' ) || { say 'ArtCraft stopped with an error. For help, show this file to an AI assistant, or attach it to a report on ArtCraft'\''s Issues page (https://github.com/storytold/artcraft/issues):'; say "$LOG"; } ;;
  esac
fi
close_window
exit $result
}
