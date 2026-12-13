#!/bin/sh
# Installs Provost: one prebuilt program, put in ~/.local/bin. It is run by pasting one line into a
# terminal on Linux or macOS (on Windows, inside WSL): curl fetches this file and hands it to sh.
#
# It asks for no password, never calls sudo and refuses to run as root. It installs nothing but
# Provost: it says whether git, Codex and Claude Code are there, and leaves them to you.
#
# The whole body is in main(), which is called on the last line, so a download that was cut short
# runs nothing.

say() { printf '%s\n' "$*"; }

# Stops with words on the error stream. Nothing was installed whenever this is called.
stop() {
  for line in "$@"; do printf '%s\n' "$line" >&2; done
  exit 1
}

# Runs a command for at most ten seconds, with nothing to read. Its output goes to the file
# $scratch (not through a pipe, which anything the command left behind would hold open) and its
# end is this function's end; a command that was stopped ends above 128. The shell's own word about
# a stopped command ("Terminated") is not let through: only this script's lines are printed.
# (A Mac has no "timeout", so the bound is made here.)
bounded() {
  "$@" </dev/null >"$scratch" 2>&1 &
  asked=$!
  (
    trap 'kill "$nap" 2>/dev/null; exit 0' TERM
    sleep 10 &
    nap=$!
    wait "$nap" && { kill "$asked"; sleep 1; kill -9 "$asked"; }
  ) >/dev/null 2>&1 &
  watch=$!
  { wait "$asked"; } 2>/dev/null
  ended=$?
  { kill "$watch"; wait "$watch"; } 2>/dev/null
  return "$ended"
}

# Whether the program at $1 runs here and says it is Provost of version $2.
answers() {
  bounded "$1" --version && [ "$(cat "$scratch")" = "provost $2" ]
}

# The SHA-256 of a file, as hexadecimal.
sum_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

# Fetches an address to standard output, or to the file named second, with curl's bar when a
# person is watching. curl's own words about a failure are kept in $scratch for unfetched().
# $secure is main's: only https, unless this is the proof against a stand-in release.
fetch() {
  if [ $# -eq 1 ]; then
    # shellcheck disable=SC2086
    curl $secure -fsSL "$1" 2>"$scratch"
  elif [ -t 1 ] && [ -t 2 ]; then
    : > "$scratch"
    # shellcheck disable=SC2086
    curl $secure -fL --progress-bar -o "$2" "$1"
  else
    # shellcheck disable=SC2086
    curl $secure -fsSL -o "$2" "$1" 2>"$scratch"
  fi
}

# Says why a fetch failed and stops: the end curl came to, then the words for "the server answered
# that it is not there" (curl ends with 22 then).
unfetched() {
  ended=$1
  shift
  if [ "$ended" -eq 22 ]; then stop "$@"; fi
  cat "$scratch" >&2
  stop "Could not download from $from. Check the connection and run this again. Nothing was installed."
}

# The line about git. It is not installed here.
git_line() {
  if [ "$system" = macOS ]; then
    # Apple puts a stub at /usr/bin/git that only offers to install the tools, so "found on the PATH" proves nothing.
    if xcode-select -p >/dev/null 2>&1 && command -v git >/dev/null 2>&1; then
      say "  git           found"
    else
      say "  git           not found. Run: xcode-select --install"
    fi
  elif command -v git >/dev/null 2>&1; then
    say "  git           found"
  else
    say "  git           not found. Install it (Ubuntu or Debian: sudo apt install git)."
  fi
}

# Never print login output. It can identify the account.
codex_line() {
  command -v codex >/dev/null 2>&1 || return 0
  if bounded codex login status; then
    say "  Codex         found, signed in"
  elif grep -qi 'not logged in' "$scratch"; then
    say "  Codex         found, not signed in. Run codex login."
  else
    say "  Codex         found, could not tell whether it is signed in."
  fi
}

# The line about Claude Code. It is not installed and not signed in here. Anything unexpected
# reads "could not tell", never "not signed in".
claude_line() {
  if ! command -v claude >/dev/null 2>&1; then
    say "  Claude Code   not found. Install it and sign in: https://claude.com/claude-code"
    return
  fi
  # It is there. If it does not answer even its version, it is not asked a second time.
  if ! bounded claude --version; then
    say "  Claude Code   found; could not tell whether it is signed in."
    return
  fi
  bounded claude auth status
  ended=$?
  answer=$(cat "$scratch")
  case "$ended:$answer" in
    0:*'"loggedIn": true'* | 0:*'"loggedIn":true'*)
      say "  Claude Code   found, signed in" ;;
    [01]:*'"loggedIn": false'* | [01]:*'"loggedIn":false'*)
      say "  Claude Code   found, not signed in. Run claude and sign in. That is yours to do." ;;
    *)
      say "  Claude Code   found; could not tell whether it is signed in." ;;
  esac
}

# The line about PATH, printed only when ~/.local/bin is not on it.
path_line() {
  line='export PATH="$HOME/.local/bin:$PATH"'
  file=
  if [ "$path_edit" = add ]; then
    shell=${SHELL:-}
    case "${shell##*/}" in
      zsh) file=.zshrc ;;
      bash) if [ "$system" = macOS ]; then file=.bash_profile; else file=.bashrc; fi ;;
    esac
  fi
  if [ -z "$file" ]; then
    say "  path          ~/.local/bin is not on your PATH. Add it:  $line"
  elif [ -f "$HOME/$file" ] && grep -v '^[[:space:]]*#' "$HOME/$file" | grep -qF '.local/bin'; then
    # The file names the folder already, in this script's line or in a form of its owner's.
    say "  path          ~/$file already adds ~/.local/bin to PATH (new terminals have it)"
  elif {
    # One line, on a line of its own even when the file does not end with a line end.
    if [ -s "$HOME/$file" ] && [ -n "$(tail -c 1 "$HOME/$file")" ]; then
      printf '\n%s\n' "$line" >> "$HOME/$file"
    else
      printf '%s\n' "$line" >> "$HOME/$file"
    fi
  } 2>/dev/null; then
    say "  path          added ~/.local/bin to PATH in ~/$file (new terminals have it)"
  else
    # The file cannot be written: the line is his to add.
    say "  path          ~/.local/bin is not on your PATH. Add it:  $line"
  fi
}

# Only a fresh installation with a terminal. The script itself can be on stdin.
choose_agent() {
  home_dir=${PROVOST_HOME:-"$HOME/.local/share/provost"}
  [ ! -e "$home_dir/settings.json" ] && [ ! -d "$home_dir/own" ] && [ -z "${PROVOST_AGENT:-}" ] || return 0
  say "Which coding agent should Provost use by default?"
  say "  1  Codex     2  Claude Code     3  Antigravity"
  say "Choose only on a trusted machine. Unattended Codex and Antigravity runs disable sandboxing and approvals."
  while :; do
    printf 'Choose 1, 2 or 3, or press Enter to decide when making a Product: '
    IFS= read -r answer || return 0
    case "$answer" in
      1|codex) selected=codex ;;
      2|claude) selected=claude ;;
      3|agy|antigravity) selected=agy ;;
      '') return 0 ;;
      *) continue ;;
    esac
    break
  done
  while :; do
    printf 'Payment for new Products (1 Subscription, 2 Pay as you go, Enter for 2): '
    IFS= read -r answer || answer=''
    case "$answer" in
      1|subscription) billing=subscription ;;
      2|metered|'') billing=metered ;;
      *) continue ;;
    esac
    break
  done
  if (umask 077; set -C; mkdir -p "$home_dir" && printf '{"agent":"%s","billing":"%s"}\n' "$selected" "$billing" >"$home_dir/settings.json"); then
    say "Default saved. Use Agent profiles to choose an agent and model for each Product."
    command -v "$selected" >/dev/null 2>&1 || say "Install $selected and sign in before starting work."
  else
    say "Could not save a default. Choose an Agent profile when making a Product."
  fi
}

main() {
  set -u

  # The public repository: its releases hold the programs, and its runbook is the other way in.
  repository=https://github.com/buwilliams/provost
  # PROVOST_RELEASES is for proving this script against a stand-in release; nobody else sets it.
  releases=${PROVOST_RELEASES:-$repository/releases}
  runbook=$repository/blob/main/RUNBOOK.md
  # The oldest C library the prebuilt Linux program runs on (the build machine's own).
  glibc_oldest=2.35
  # "add" appends one line to the shell's own file when ~/.local/bin is not on PATH; "print" only prints it.
  path_edit=add

  [ -n "${HOME:-}" ] || stop "HOME is not set, so there is nowhere to install Provost."
  if [ "$(id -u)" = 0 ]; then
    stop "Do not run this as root or with sudo. Provost goes into your own home folder: run this as yourself."
  fi
  command -v curl >/dev/null 2>&1 || stop "This needs curl, which is not here. Install it and run this again."
  if ! command -v sha256sum >/dev/null 2>&1 && ! command -v shasum >/dev/null 2>&1; then
    stop "This needs sha256sum or shasum to check the download, and neither is here. Install one and run this again."
  fi

  # 1. The system.
  kernel=$(uname -s)
  machine=$(uname -m)
  case "$kernel" in
    MINGW* | MSYS* | CYGWIN*)
      stop "Provost runs on Linux and macOS. On Windows, run this inside WSL." ;;
    Linux)
      system=Linux
      libc=$(getconf GNU_LIBC_VERSION 2>/dev/null) || libc=
      libc=${libc#glibc }
      major=${libc%%.*}
      minor=${libc#*.}
      minor=${minor%%.*}
      case "$major.$minor" in
        *[!0-9.]* | .* | *.) old=yes ;;
        *)
          if [ "$major" -gt "${glibc_oldest%%.*}" ] || { [ "$major" -eq "${glibc_oldest%%.*}" ] && [ "$minor" -ge "${glibc_oldest#*.}" ]; }; then
            old=no
          else
            old=yes
          fi ;;
      esac
      if [ "$old" = yes ]; then
        stop "This Linux's C library is older than the prebuilt Provost needs. Use the runbook instead:" "  $runbook"
      fi
      case "$machine" in
        x86_64 | amd64) machine=x86_64 ;;
        aarch64 | arm64) machine=aarch64 ;;
        *) machine= ;;
      esac
      shown=$machine
      asset=provost-$machine-linux ;;
    Darwin)
      system=macOS
      # Apple silicon running this under Rosetta says x86_64; it takes the arm64 program.
      if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null)" = 1 ]; then machine=arm64; fi
      case "$machine" in
        arm64 | aarch64) machine=aarch64; shown=arm64 ;;
        x86_64) shown=x86_64 ;;
        *) machine= ;;
      esac
      asset=provost-$machine-macos ;;
    *)
      machine= ;;
  esac
  if [ -z "$machine" ]; then
    stop "There is no prebuilt Provost for this system yet. Use the runbook instead:" "  $runbook"
  fi

  # Only https, unless this is the proof against a stand-in release.
  if [ -n "${PROVOST_RELEASES:-}" ]; then secure=; else secure='--proto =https --tlsv1.2'; fi
  from=${releases#*://}
  from=${from%/releases}

  # Where it goes. The two files made on the way are removed however this ends; a start of Provost
  # removes any "provost.download.*" a killed run left behind.
  bin=$HOME/.local/bin
  program=$bin/provost
  mkdir -p "$bin" 2>/dev/null || stop "Could not make ~/.local/bin. Nothing was installed."
  [ -w "$bin" ] || stop "~/.local/bin cannot be written to, so Provost cannot be put there. Nothing was installed."
  [ ! -d "$program" ] || stop "~/.local/bin/provost is a folder, not a program. Nothing was installed."
  download=$bin/provost.download.$$
  scratch=$download.words
  trap 'rm -f "$download" "$scratch"' EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM HUP
  trap 'exit 141' PIPE

  # 2. The version: one line, N.N.N.
  version=$(fetch "$releases/latest/download/VERSION") || unfetched $? \
    "Provost has no release to install yet. Use the runbook instead:" "  $runbook"
  case "$version" in
    *[!0-9.]* | '') version= ;;
  esac
  if ! printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    stop "The release at $from does not say which version it is. Nothing was installed."
  fi

  # 3. The files, both from that version's own folder, so a release made in between cannot mix versions.
  sums=$(fetch "$releases/download/v$version/SHA256SUMS") || unfetched $? \
    "The release $version at $from has no checksums to check a download against. Nothing was installed."
  want=$(printf '%s\n' "$sums" | awk -v name="$asset" '$2 == name || $2 == "*" name { print $1; exit }')
  case "$want" in
    *[!0-9a-f]* | '') stop "There is no prebuilt Provost for this system yet. Use the runbook instead:" "  $runbook" ;;
  esac

  # What is there already. A file that does not run and say its version is broken, whatever its
  # checksum: it is replaced, so pasting the line again repairs it.
  have=nothing
  was=
  if [ -e "$program" ]; then
    if bounded "$program" --version; then answer=$(cat "$scratch"); else answer=; fi
    case "$answer" in
      "provost "[0-9]*) have=runs; was=${answer#provost } ;;
      *) have=broken ;;
    esac
    if [ "$have" = runs ]; then
      if [ "$(sum_of "$program")" = "$want" ]; then
        have=same
      elif [ -f "$program.new" ] && [ "$(sum_of "$program.new")" = "$want" ]; then
        have=waiting
      fi
    fi
  fi

  if [ "$have" = same ]; then
    # Nothing waits to take its place: a program left waiting from another release is removed.
    rm -f "$program.new"
    say "Provost $version is already installed."
  elif [ "$have" = waiting ]; then
    say "Provost $was is installed; $version is downloaded and will be used the next time you start provost."
  else
    say "Provost $version for $system $shown"
    say "  downloading   from $from"
    fetch "$releases/download/v$version/$asset" "$download" || unfetched $? \
      "There is no prebuilt Provost for this system yet. Use the runbook instead:" "  $runbook"

    # 4. The check.
    if [ "$(sum_of "$download")" != "$want" ]; then
      rm -f "$download"
      stop "The download does not match the release's checksum. Nothing was installed."
    fi
    # And it must run here and say it is that version, before it is put anywhere.
    chmod 755 "$download"
    if ! answers "$download" "$version"; then
      rm -f "$download"
      stop "The program that was downloaded does not run on this system. Nothing was installed. Use the runbook instead:" "  $runbook"
    fi
    say "  checked       sha256 matches the release"

    # 5. Its place, always by a move within the folder. A program that runs is never replaced under
    #    whatever is using it: the new one waits beside it and is taken up at the next start.
    if [ "$have" = runs ]; then
      mv -f "$download" "$program.new"
      say "  downloaded    ~/.local/bin/provost.new"
    else
      mv -f "$download" "$program"
      rm -f "$program.new"
      say "  installed     ~/.local/bin/provost"
    fi
  fi

  # 6. PATH, only if ~/.local/bin is not on it.
  on_path=yes
  case ":${PATH:-}:" in
    *":$bin:"* | *":$bin/:"*) ;;
    *) on_path=no; path_line ;;
  esac

  # 7. What else Provost needs. None of it is installed here.
  say ""
  git_line
  codex_line
  if command -v claude >/dev/null 2>&1 || ! command -v codex >/dev/null 2>&1; then claude_line; fi
  say ""
  if [ "$have" = nothing ] && [ -t 1 ] && ( : </dev/tty ) 2>/dev/null; then
    choose_agent </dev/tty
  fi
  if [ "$have" = runs ]; then
    say "Provost $was is installed; $version is downloaded and will be used the next time you start provost."
    say ""
  fi
  say "Type this to start:"
  say ""
  if [ "$on_path" = yes ]; then say "  provost"; else say "  ~/.local/bin/provost"; fi
}

main "$@"
