#!/usr/bin/env bash
# Proves install.sh against a stand-in release on this machine. Nothing outside this machine is asked.
#
#   scripts/test-install.sh                      every case of the installer, with a small stand-in program as the release's asset
#   scripts/test-install.sh <stamped program>    the same, with the program "scripts/release.sh build" made as this machine's asset,
#                                                and the cases that need the real program: its start, its pages, the update
#
# The stand-in release is a folder (latest/download/VERSION, download/vN.N.N/ with the programs and
# SHA256SUMS) served on a spare port of 127.0.0.1; PROVOST_RELEASES points install.sh at it.
#
# Every run of the installer has a scratch HOME and a PATH that holds only the tools named below
# and the stand-ins made here for git, claude, uname and the rest. Under bwrap (Linux) the real
# home folder is hidden as well. The real agent tool is never started: "claude" here is always a
# stand-in script of three lines.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
real=${1:-}
if [ -n "$real" ]; then
  [ -x "$real" ] || { echo "test-install: no program to run at $real" >&2; exit 2; }
  real=$(cd "$(dirname "$real")" && pwd)/$(basename "$real")
fi
for tool in python3 curl awk grep; do
  command -v "$tool" >/dev/null || { echo "test-install: this needs \"$tool\"" >&2; exit 2; }
done

work=$(mktemp -d)
server=
daemon=
ended() {
  [ -z "$server" ] || kill "$server" 2>/dev/null
  [ -z "$daemon" ] || kill "$daemon" 2>/dev/null
  rm -rf "$work"
}
trap ended EXIT

cp "$root/install.sh" "$work/install.sh"
passed=0
failed=0
skipped=0
ok() { passed=$((passed + 1)); printf 'ok       %s\n' "$1"; }
bad() { failed=$((failed + 1)); printf 'FAILED   %s\n' "$1"; shift; printf '           %s\n' "$@"; }
not_run() { skipped=$((skipped + 1)); printf 'NOT RUN  %s\n           %s\n' "$1" "$2"; }

# ---- The tools the installer may find, and the stand-ins.

tools=$work/tools
mkdir -p "$tools"
for tool in sh uname id curl mkdir mv rm chmod grep awk cut tail sleep getconf sha256sum shasum cat; do
  at=$(command -v "$tool" 2>/dev/null) && ln -s "$at" "$tools/$tool"
done
# The same, without getconf: a Linux whose C library is not GNU's.
mkdir -p "$work/tools-no-getconf"
for at in "$tools"/*; do
  [ "$(basename "$at")" = getconf ] || ln -s "$(readlink "$at")" "$work/tools-no-getconf/$(basename "$at")"
done

# The same, with nothing that makes a checksum.
mkdir -p "$work/tools-no-sums"
for at in "$tools"/*; do
  case "$(basename "$at")" in sha256sum | shasum) ;; *) ln -s "$(readlink "$at")" "$work/tools-no-sums/$(basename "$at")" ;; esac
done

stub() { # folder, name, body
  mkdir -p "$work/stubs/$1"
  printf '#!/bin/sh\n%s\n' "$3" > "$work/stubs/$1/$2"
  chmod 755 "$work/stubs/$1/$2"
}
stub git git 'exit 0'
stub codex-in codex 'case "$*" in "login status") echo "Logged in using ChatGPT" >&2 ;; *) exit 2 ;; esac'
stub codex-out codex 'echo "Not logged in" >&2; exit 1'
stub claude-in claude 'case "$*" in --version) echo "9.9.9 (stand-in)" ;; "auth status") echo "{ \"loggedIn\": true }" ;; *) exit 2 ;; esac'
stub claude-out claude 'case "$*" in --version) echo "9.9.9 (stand-in)" ;; "auth status") echo "{ \"loggedIn\": false }"; exit 1 ;; *) exit 2 ;; esac'
stub claude-odd claude 'case "$*" in --version) echo "9.9.9 (stand-in)" ;; "auth status") echo "something nobody expected" ;; *) exit 2 ;; esac'
stub claude-hangs claude 'case "$*" in --version) echo "9.9.9 (stand-in)" ;; "auth status") sleep 60 ;; *) exit 2 ;; esac'
stub claude-mute claude 'sleep 60'
stub glibc-old getconf 'echo "glibc 2.31"'
stub glibc-234 getconf 'echo "glibc 2.34"'
stub mingw uname 'case "$1" in -s) echo MINGW64_NT-10.0-19045 ;; -m) echo x86_64 ;; esac'
stub riscv uname 'case "$1" in -s) echo Linux ;; -m) echo riscv64 ;; esac'
stub mac uname 'case "$1" in -s) echo Darwin ;; -m) echo arm64 ;; esac'
stub mac sysctl 'echo 0'
stub mac xcode-select 'echo /Library/Developer/CommandLineTools'
stub mac-no-tools uname 'case "$1" in -s) echo Darwin ;; -m) echo arm64 ;; esac'
stub mac-no-tools sysctl 'echo 0'
stub mac-no-tools xcode-select 'echo "xcode-select: error: unable to get active developer directory" >&2; exit 2'
stub mac-rosetta uname 'case "$1" in -s) echo Darwin ;; -m) echo x86_64 ;; esac'
stub mac-rosetta sysctl 'echo 1'
stub mac-rosetta xcode-select 'echo /Library/Developer/CommandLineTools'
stub mac-intel uname 'case "$1" in -s) echo Darwin ;; -m) echo x86_64 ;; esac'
stub mac-intel sysctl 'echo "sysctl: unknown oid" >&2; exit 1'
stub mac-intel xcode-select 'echo /Library/Developer/CommandLineTools'
s=$work/stubs

# ---- The box every run happens in.

use_bwrap=no
if command -v bwrap >/dev/null 2>&1 && bwrap --ro-bind / / true 2>/dev/null; then use_bwrap=yes; fi
box_extra=()
box_guard=(--unshare-pid --die-with-parent)
box() { # HOME, PATH, then NAME=value ... and the command
  local home=$1 path=$2
  shift 2
  mkdir -p "$home"
  if [ "$use_bwrap" = yes ]; then
    local mask=()
    [ ! -e /usr/bin/claude ] || mask=(--ro-bind /dev/null /usr/bin/claude)
    bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /home --bind "$work" "$work" \
      ${mask[@]+"${mask[@]}"} ${box_guard[@]+"${box_guard[@]}"} ${box_extra[@]+"${box_extra[@]}"} --chdir "$work" \
      /usr/bin/env -i HOME="$home" PATH="$path" "$@"
  else
    (cd "$work" && exec /usr/bin/env -i HOME="$home" PATH="$path" "$@")
  fi
}

# ---- The stand-in release.

stand_in() { # file, version, asset name
  {
    printf '#!/bin/sh\n# A stand-in for the program "provost" (%s): it answers --version and records any other start.\n' "$3"
    printf 'case "${1:-}" in\n  --version) echo "provost %s" ;;\n  *) echo "%s started: $*" >> "$HOME/stand-in-started" ;;\nesac\n' "$2" "$2"
    local n=0
    while [ $n -lt 400 ]; do printf '# %s: a line to give the download some length, %04d\n' "$3" $n; n=$((n + 1)); done
  } > "$1"
  chmod 755 "$1"
}
local_asset=$("$here/release.sh" asset)
release() { # name under the served folder, version, [the real program for this machine's asset]
  local at=$work/served/$1/download/v$2
  mkdir -p "$at" "$work/served/$1/latest/download"
  local name
  for name in provost-x86_64-linux provost-aarch64-linux provost-aarch64-macos provost-x86_64-macos; do
    if [ -n "${3:-}" ] && [ "$name" = "$local_asset" ]; then cp "$3" "$at/$name"; else stand_in "$at/$name" "$2" "$name"; fi
  done
  "$here/release.sh" sums "$at" "$2" 2>/dev/null || { echo "test-install: release.sh sums failed" >&2; exit 2; }
  cp "$at/VERSION" "$work/served/$1/latest/download/VERSION"
}
if [ -n "$real" ]; then
  n=$("$real" --version | sed 's/^provost //')
else
  n=0.2.0
fi
next=9.9.9
release ok "$n" "$real"
release slow "$n"   # always the small stand-in: its download is slowed, and one case waits for the whole of it
release next "$next"
release bad "$n"
echo "not what the checksum was made of" >> "$work/served/bad/download/v$n/$local_asset"
release unnamed "$n"
grep -v "$local_asset" "$work/served/unnamed/download/v$n/SHA256SUMS" > "$work/sums" && mv "$work/sums" "$work/served/unnamed/download/v$n/SHA256SUMS"
release unversioned "$n"
echo "latest" > "$work/served/unversioned/latest/download/VERSION"

# A release whose program for this machine is an empty file, with checksums that match it.
release empty "$n"
: > "$work/served/empty/download/v$n/$local_asset"
"$here/release.sh" sums "$work/served/empty/download/v$n" "$n" 2>/dev/null

cat > "$work/server.py" <<'SERVER'
import http.server, os, sys, time
root, log, port_file = sys.argv[1:4]
class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a, **k):
        super().__init__(*a, directory=root, **k)
    def log_message(self, *a):
        pass
    def do_GET(self):
        with open(log, "a") as f:
            f.write(self.path + "\n")
        if self.path.startswith("/slow/") and "/download/v" in self.path and "/provost-" in self.path:
            with open(os.path.join(root, self.path.lstrip("/").replace("releases/", "", 1)), "rb") as f:
                data = f.read()
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            try:
                for i in range(0, len(data), 256):
                    self.wfile.write(data[i:i + 256])
                    self.wfile.flush()
                    time.sleep(0.2)
            except OSError:
                pass
            return
        super().do_GET()
with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as httpd:
    with open(port_file, "w") as f:
        f.write(str(httpd.server_address[1]))
    httpd.serve_forever()
SERVER
asked=$work/asked.log
: > "$asked"
python3 -I "$work/server.py" "$work/served" "$asked" "$work/port" &
server=$!
tries=0
until [ -s "$work/port" ]; do
  tries=$((tries + 1)); [ $tries -lt 100 ] || { echo "test-install: the stand-in release did not start" >&2; exit 2; }
  sleep 0.1
done
port=$(cat "$work/port")
at=http://127.0.0.1:$port
asked_for() { grep -c "$1" "$asked" || true; }
spare_port() {
  python3 -I -c 'import socket
while True:
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close()
    if p != 8790:
        print(p); break'
}

sum_of() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d ' ' -f 1; else shasum -a 256 "$1" | cut -d ' ' -f 1; fi; }
asset_sum() { sum_of "$work/served/$1/download/v$2/$3"; }
case "$(uname -s)" in Linux) system=Linux; shown=${local_asset#provost-}; shown=${shown%-linux} ;; *) system=macOS; shown=$(uname -m) ;; esac
on_mac=no; [ "$system" = Linux ] || on_mac=yes

sh_at=$(command -v sh)
# The usual run: everything present, ~/.local/bin on PATH, the release named by $1.
install() { # home, release name, [NAME=value ...]
  local home=$1 from=$2
  shift 2
  box "$home" "$home/.local/bin:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/$from/releases" SHELL=/bin/bash "$@" "$sh_at" "$work/install.sh" 2>&1
}
# The served folders hold "download" and "latest" directly, so ".../<name>/releases" must lead there.
for name in ok slow next bad unnamed unversioned empty; do ln -s . "$work/served/$name/releases"; done

fresh_words() { # the release's name, the line to type
  printf 'Provost %s for %s %s\n  downloading   from 127.0.0.1:%s/%s\n  checked       sha256 matches the release\n  installed     ~/.local/bin/provost\n\n  git           found\n  Claude Code   found, signed in\n\nType this to start:\n\n  %s\n' \
    "$n" "$system" "$shown" "$port" "$1" "$2"
}
only_provost() { [ "$(ls -A "$1/.local/bin" 2>/dev/null | tr '\n' ' ')" = "provost " ]; }
nothing_in() { [ -z "$(ls -A "$1/.local/bin" 2>/dev/null)" ]; }
mode_of() { if [ "$on_mac" = yes ]; then stat -f %Lp "$1"; else stat -c %a "$1"; fi; }

echo "The stand-in release is at $at; this machine's asset is $local_asset, version $n$([ -n "$real" ] && echo " (the real program)" || echo " (a stand-in program)"); bwrap: $use_bwrap."
echo

# ---- A fresh install: every word it prints, and the file.
h=$work/h-fresh
out=$(install "$h" ok); code=$?
if [ $code -eq 0 ] && [ "$out" = "$(fresh_words ok provost)" ] && only_provost "$h" && [ "$(sum_of "$h/.local/bin/provost")" = "$(asset_sum ok "$n" "$local_asset")" ] && [ "$(mode_of "$h/.local/bin/provost")" = 755 ]; then
  ok "a fresh install: the words of the plan exactly, one file of mode 755 with the release's checksum, nothing else left"
else
  bad "a fresh install" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
fi

# ---- The same under each shell there is, and piped in as the one-liner pipes it.
for shell in dash bash zsh; do
  if ! shell_at=$(command -v $shell 2>/dev/null); then not_run "run under $shell" "$shell is not on this machine"; continue; fi
  h=$work/h-$shell
  out=$(box "$h" "$h/.local/bin:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/bash "$shell_at" "$work/install.sh" 2>&1); code=$?
  if [ $code -eq 0 ] && [ "$out" = "$(fresh_words ok provost)" ] && only_provost "$h"; then ok "run under $shell: the same words and the same file"; else bad "run under $shell" "ended $code" "$out"; fi
  h=$work/h-$shell-piped
  out=$(box "$h" "$h/.local/bin:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/bash "$shell_at" -c "cat '$work/install.sh' | '$shell_at'" 2>&1); code=$?
  if [ $code -eq 0 ] && [ "$out" = "$(fresh_words ok provost)" ] && only_provost "$h"; then ok "piped into $shell, as the one-liner does: the same"; else bad "piped into $shell" "ended $code" "$out"; fi
done

# ---- Already installed, by checksum: nothing is fetched but VERSION and SHA256SUMS.
h=$work/h-fresh
before=$(asked_for "/ok/download/v$n/provost-")
out=$(install "$h" ok); code=$?
after=$(asked_for "/ok/download/v$n/provost-")
if [ $code -eq 0 ] && [ "$(printf '%s\n' "$out" | head -n 1)" = "Provost $n is already installed." ] && [ "$before" = "$after" ] && only_provost "$h"; then
  ok "already installed, by checksum: it says so, downloads no program and changes nothing"
else
  bad "already installed, by checksum" "ended $code; programs asked for before $before, after $after" "$out"
fi

# ---- The same bytes, but not a program that can be run: said to be broken and replaced, never "already installed".
h=$work/h-unrunnable
mkdir -p "$h/.local/bin"
cp "$work/served/ok/download/v$n/$local_asset" "$h/.local/bin/provost"; chmod 644 "$h/.local/bin/provost"
out=$(install "$h" ok); code=$?
if [ $code -eq 0 ] && only_provost "$h" && [ "$(mode_of "$h/.local/bin/provost")" = 755 ] && printf '%s\n' "$out" | grep -qxF "  installed     ~/.local/bin/provost" && ! printf '%s\n' "$out" | grep -q "already installed"; then
  ok "the release's own bytes at ~/.local/bin/provost, not runnable (mode 644): not called installed; replaced, mode 755"
else
  bad "the release's own bytes, not runnable" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
fi

# ---- A release whose program does not run: it is tried before it is put anywhere.
h=$work/h-empty
out=$(install "$h" empty); code=$?
if [ $code -ne 0 ] && nothing_in "$h" && ! printf '%s\n' "$out" | grep -q "installed  " && ! printf '%s\n' "$out" | grep -q "Type this" \
  && printf '%s\n' "$out" | grep -qxF "The program that was downloaded does not run on this system. Nothing was installed. Use the runbook instead:"; then
  ok "a release whose program is an empty file with a matching checksum: it is run first, does not answer, and nothing is installed"
else
  bad "a release whose program does not run" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
fi

# ---- An update from n to n+1: the new one waits beside the old.
h=$work/h-fresh
old_sum=$(sum_of "$h/.local/bin/provost")
out=$(install "$h" next); code=$?
sentence="Provost $n is installed; $next is downloaded and will be used the next time you start provost."
if [ $code -eq 0 ] && printf '%s\n' "$out" | grep -qxF "$sentence" && [ "$(sum_of "$h/.local/bin/provost")" = "$old_sum" ] \
  && [ "$(sum_of "$h/.local/bin/provost.new")" = "$(asset_sum next "$next" "$local_asset")" ] && [ "$(mode_of "$h/.local/bin/provost.new")" = 755 ] \
  && [ "$(ls -A "$h/.local/bin" | tr '\n' ' ')" = "provost provost.new " ]; then
  ok "an update from $n to $next: the installed program is untouched, the new one is provost.new, and the sentence says so"
else
  bad "an update from $n to $next" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
fi
before=$(asked_for "/next/download/v$next/provost-")
out=$(install "$h" next); code=$?
after=$(asked_for "/next/download/v$next/provost-")
if [ $code -eq 0 ] && [ "$(printf '%s\n' "$out" | head -n 1)" = "$sentence" ] && [ "$before" = "$after" ]; then
  ok "the line pasted again while the new one waits: the same sentence, and no second download"
else
  bad "the line pasted again while the new one waits" "ended $code; asked before $before, after $after" "$out"
fi

# ---- "Latest" goes back to the one installed while another waits: the one waiting is removed.
out=$(install "$h" ok); code=$?
if [ $code -eq 0 ] && [ "$(printf '%s\n' "$out" | head -n 1)" = "Provost $n is already installed." ] && only_provost "$h"; then
  ok "already installed while a program of another release waits: the one waiting is removed, so the next start takes up nothing"
else
  bad "already installed while another waits" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
fi

# ---- An existing source build: the same version, other bytes.
h=$work/h-source
mkdir -p "$h/.local/bin"
printf '#!/bin/sh\n# built from source\n[ "$1" = --version ] && echo "provost %s"\n' "$n" > "$h/.local/bin/provost"; chmod 755 "$h/.local/bin/provost"
old_sum=$(sum_of "$h/.local/bin/provost")
out=$(install "$h" ok); code=$?
if [ $code -eq 0 ] && [ "$(sum_of "$h/.local/bin/provost")" = "$old_sum" ] && [ "$(sum_of "$h/.local/bin/provost.new")" = "$(asset_sum ok "$n" "$local_asset")" ] \
  && printf '%s\n' "$out" | grep -qxF "Provost $n is installed; $n is downloaded and will be used the next time you start provost."; then
  ok "an existing source build of the same version: told apart by checksum; it is left running and the release waits as provost.new"
else
  bad "an existing source build" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
fi

# ---- A broken existing program: replaced directly.
for kind in "answers nothing" "cannot be run" "says something else" "hangs"; do
  h=$work/h-broken-${kind%% *}
  mkdir -p "$h/.local/bin"
  case "$kind" in
    "answers nothing") printf '#!/bin/sh\nexit 1\n' > "$h/.local/bin/provost"; chmod 755 "$h/.local/bin/provost" ;;
    "cannot be run") head -c 300 "$work/served/ok/download/v$n/$local_asset" | tail -c 100 > "$h/.local/bin/provost"; chmod 644 "$h/.local/bin/provost" ;;
    "says something else") printf '#!/bin/sh\necho "hello"\n' > "$h/.local/bin/provost"; chmod 755 "$h/.local/bin/provost" ;;
    "hangs") printf '#!/bin/sh\nsleep 60\n' > "$h/.local/bin/provost"; chmod 755 "$h/.local/bin/provost" ;;
  esac
  out=$(install "$h" ok); code=$?
  if [ $code -eq 0 ] && [ "$out" = "$(fresh_words ok provost)" ] && only_provost "$h" && [ "$(sum_of "$h/.local/bin/provost")" = "$(asset_sum ok "$n" "$local_asset")" ] && printf '%s\n' "$out" | grep -qxF "  installed     ~/.local/bin/provost"; then
    ok "a broken existing program ($kind): replaced directly, so the line pasted again repairs it"
  else
    bad "a broken existing program ($kind)" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
  fi
done

# ---- A bad checksum.
h=$work/h-bad
out=$(install "$h" bad); code=$?
if [ $code -ne 0 ] && printf '%s\n' "$out" | grep -qxF "The download does not match the release's checksum. Nothing was installed." && nothing_in "$h"; then
  ok "a bad checksum: it says so, ends with an error, and leaves nothing in ~/.local/bin"
else
  bad "a bad checksum" "ended $code" "$out" "$(ls -la "$h/.local/bin" 2>&1)"
fi

# ---- A cut script: every piece of it, cut at each 150th byte, does nothing.
h=$work/h-cut
size=$(wc -c < "$work/install.sh" | tr -d ' ')
cut_at=150; cuts=0; did=
before=$(grep -c . "$asked")
while [ $cut_at -lt "$size" ]; do
  head -c $cut_at "$work/install.sh" > "$work/cut.sh"
  for shell in dash bash; do
    shell_at=$(command -v $shell 2>/dev/null) || continue
    out=$(box "$h" "$h/.local/bin:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/bash "$shell_at" -c "cat '$work/cut.sh' | '$shell_at'" 2>/dev/null)
    if [ -n "$out" ] || [ -n "$(ls -A "$h" 2>/dev/null)" ]; then did="$did $shell@$cut_at"; rm -rf "$h"; fi
  done
  cuts=$((cuts + 1)); cut_at=$((cut_at + 150))
done
half=$((size / 2))
if [ -z "$did" ] && [ "$before" = "$(grep -c . "$asked")" ]; then
  ok "a cut script: cut at each of $cuts places (half, byte $half, among them), piped to dash and to bash, it prints nothing, makes nothing and asks the release nothing"
else
  bad "a cut script" "something ran when cut at:$did; the release was asked $(( $(grep -c . "$asked") - before )) time(s)"
fi

# ---- Stopped in the middle of the download: by Ctrl-C, and by whatever read its words going away.
stopped_midway() { # the signal, the case's name
  local h=$work/h-stopped-$1 job tries seen
  mkdir -p "$h"
  local saved_guard=("${box_guard[@]}"); box_guard=()
  set -m
  # The signal is put back to what a terminal gives a program: whatever started this script may have
  # had it ignored, and a shell cannot catch, nor a program die of, a signal ignored when it began.
  box "$h" "$h/.local/bin:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/slow/releases" SHELL=/bin/bash \
    /usr/bin/perl -e '$SIG{shift @ARGV} = "DEFAULT"; exec @ARGV or die "could not start: $!\n"' "$1" "$sh_at" "$work/install.sh" > "$work/stopped.out" 2>&1 &
  job=$!
  set +m
  tries=0; seen=no
  while [ $tries -lt 100 ]; do
    if ls "$h/.local/bin"/provost.download.* >/dev/null 2>&1; then seen=yes; break; fi
    tries=$((tries + 1)); sleep 0.1
  done
  sleep 0.5
  kill "-$1" -- "-$job" 2>/dev/null
  # Ctrl-C ends curl too, and the files go at once. Any other signal is not curl's to die of: the
  # script goes when curl has finished, and removes them then.
  tries=0
  while [ $tries -lt 600 ] && [ -n "$(ls -A "$h/.local/bin" 2>/dev/null)" ]; do tries=$((tries + 1)); sleep 0.1; done
  wait "$job" 2>/dev/null
  box_guard=("${saved_guard[@]}")
  if [ "$seen" = yes ] && nothing_in "$h" && ! grep -q "installed" "$work/stopped.out"; then
    ok "$2: the part that had come is removed and nothing is installed"
  else
    bad "$2" "a download was seen under way: $seen" "$(cat "$work/stopped.out")" "$(ls -la "$h/.local/bin" 2>&1)"
  fi
}
if [ -x /usr/bin/perl ]; then
  stopped_midway INT "Ctrl-C in the middle of the download"
  stopped_midway PIPE "the reader of its words gone in the middle of the download (PIPE)"
else
  not_run "stopped in the middle of the download, by Ctrl-C and by PIPE" "it needs /usr/bin/perl, to hand the installer each signal as a terminal does"
fi

# Exercise the first-install prompt without needing a controlling terminal.
sed '/^main "\$@"/,$d' "$work/install.sh" > "$work/choice.sh"
echo 'choose_agent' >> "$work/choice.sh"
for pair in 1:codex 2:claude 3:agy; do
  h="$work/choice-${pair%:*}"
  printf 'invalid\n%s\n1\n' "${pair%:*}" | box "$h" "$tools" "$sh_at" "$work/choice.sh" >/dev/null
  printf '1\n' | box "$h" "$tools" "$sh_at" "$work/choice.sh" >/dev/null
  if grep -qF '"billing":"subscription"' "$h/.local/share/provost/settings.json" && grep -qF "\"agent\":\"${pair#*:}\"" "$h/.local/share/provost/settings.json"; then
    ok "first install saves ${pair#*:} and leaves existing settings alone"
  else
    bad "the choice of ${pair#*:} did not persist"
  fi
done

# ---- git and coding agents: each line that can be said.
says() { # the case's name, HOME, PATH after ~/.local/bin, the line expected, [NAME=value ...]
  local name=$1 home=$2 path=$3 line=$4
  shift 4
  local out code
  out=$(box "$home" "$home/.local/bin:$path" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/bash "$@" "${says_shell:-$sh_at}" "$work/install.sh" 2>&1); code=$?
  said=$out
  if [ $code -eq 0 ] && printf '%s\n' "$out" | grep -qxF -- "$line" && [ -x "$home/.local/bin/provost" ]; then ok "$name"; else bad "$name" "ended $code; the line looked for: $line" "$out"; fi
}
# The words of a fresh install with another line about Claude Code: nothing else may be among them.
with_claude_line() { fresh_words ok provost | sed "s/^  Claude Code .*/$1/"; }
says "Codex alone is enough" "$work/h-codex" "$s/git:$s/codex-in:$tools" "  Codex         found, signed in"
says "Codex signed out" "$work/h-codex-out" "$s/git:$s/codex-out:$tools" "  Codex         found, not signed in. Run codex login."
says "git absent: it says how to install it, and installs Provost all the same" "$work/h-nogit" "$s/claude-in:$tools" \
  "  git           not found. Install it (Ubuntu or Debian: sudo apt install git)."
says "claude absent: it says where to get it" "$work/h-noclaude" "$s/git:$tools" \
  "  Claude Code   not found. Install it and sign in: https://claude.com/claude-code"
says "claude not signed in: it says that is his to do" "$work/h-out" "$s/git:$s/claude-out:$tools" \
  "  Claude Code   found, not signed in. Run claude and sign in. That is yours to do."
says "claude answers something unexpected: could not tell, never \"not signed in\"" "$work/h-odd" "$s/git:$s/claude-odd:$tools" \
  "  Claude Code   found; could not tell whether it is signed in."
began=$(date +%s)
says "claude does not answer: stopped by the script's own ten-second bound, and could not tell" "$work/h-hangs" "$s/git:$s/claude-hangs:$tools" \
  "  Claude Code   found; could not tell whether it is signed in."
took=$(( $(date +%s) - began ))
if [ $took -ge 9 ] && [ $took -le 20 ]; then ok "that bound took $took seconds"; else bad "the ten-second bound" "it took $took seconds"; fi
could_not_tell="  Claude Code   found; could not tell whether it is signed in."
if [ "$said" = "$(with_claude_line "$could_not_tell")" ]; then
  ok "and nothing but the installer's own lines is printed when the bound stops a command (no \"Terminated\" from the shell)"
else
  bad "the words when the bound stops a command" "$said"
fi
for shell in dash bash; do
  shell_at=$(command -v $shell 2>/dev/null) || continue
  began=$(date +%s)
  says_shell=$shell_at says "claude on the PATH that answers nothing at all, under $shell: found, could not tell; never \"not found\"" "$work/h-mute-$shell" "$s/git:$s/claude-mute:$tools" "$could_not_tell"
  took=$(( $(date +%s) - began ))
  if [ "$said" = "$(with_claude_line "$could_not_tell")" ] && [ $took -le 15 ]; then
    ok "under $shell that took $took seconds (it is asked once, not twice), with no line from the shell among the words"
  else
    bad "claude that answers nothing, under $shell: the words or the time ($took seconds)" "$said"
  fi
done

# ---- A faked Mac: the names of its programs, its git, its shell's file.
mac_words() { # the machine as shown
  printf 'Provost %s for macOS %s\n' "$n" "$1"
}
h=$work/h-mac
out=$(box "$h" "$h/.local/bin:$s/mac:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/zsh "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -eq 0 ] && [ "$(printf '%s\n' "$out" | head -n 1)" = "$(mac_words arm64)" ] && [ "$(sum_of "$h/.local/bin/provost")" = "$(asset_sum ok "$n" provost-aarch64-macos)" ] && printf '%s\n' "$out" | grep -qxF "  git           found"; then
  ok "a faked Mac (Darwin, arm64): it takes provost-aarch64-macos, and git is found when xcode-select says the tools are there"
else
  bad "a faked Mac" "ended $code" "$out"
fi
says "a faked Mac with Apple's git stub and no tools: git is not found, though a git is on the PATH" "$work/h-mac-stub" "$s/mac-no-tools:$s/git:$s/claude-in:$tools" \
  "  git           not found. Run: xcode-select --install"
h=$work/h-rosetta
out=$(box "$h" "$h/.local/bin:$s/mac-rosetta:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/zsh "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -eq 0 ] && [ "$(printf '%s\n' "$out" | head -n 1)" = "$(mac_words arm64)" ] && [ "$(sum_of "$h/.local/bin/provost")" = "$(asset_sum ok "$n" provost-aarch64-macos)" ]; then
  ok "a faked Mac under Rosetta (x86_64, translated): it takes the arm64 program"
else
  bad "a faked Mac under Rosetta" "ended $code" "$out"
fi
h=$work/h-intel
out=$(box "$h" "$h/.local/bin:$s/mac-intel:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/zsh "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -eq 0 ] && [ "$(printf '%s\n' "$out" | head -n 1)" = "$(mac_words x86_64)" ] && [ "$(sum_of "$h/.local/bin/provost")" = "$(asset_sum ok "$n" provost-x86_64-macos)" ]; then
  ok "a faked Intel Mac: it takes provost-x86_64-macos"
else
  bad "a faked Intel Mac" "ended $code" "$out"
fi

# ---- PATH absent: one line in the shell's own file, and the last line is the whole path.
line='export PATH="$HOME/.local/bin:$PATH"'
path_case() { # name, the shell, the stubs before the tools, the file expected ("" for none)
  local name=$1 shell=$2 before=$3 file=$4 home=$work/h-path-$1
  mkdir -p "$home"
  printf 'alias made-up=true' > "$home/.bashrc"   # no line end: the line must still land on a line of its own
  local out code
  out=$(box "$home" "$before$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL="$shell" "$sh_at" "$work/install.sh" 2>&1); code=$?
  local last; last=$(printf '%s\n' "$out" | tail -n 1)
  if [ -n "$file" ]; then
    if [ $code -eq 0 ] && [ "$last" = "  ~/.local/bin/provost" ] && [ "$(grep -cxF "$line" "$home/$file")" = 1 ] \
      && printf '%s\n' "$out" | grep -qxF "  path          added ~/.local/bin to PATH in ~/$file (new terminals have it)" \
      && [ "$(ls -A "$home" | grep -c '^\.\(zshrc\|bashrc\|bash_profile\)$')" = "$([ "$file" = .bashrc ] && echo 1 || echo 2)" ]; then
      # Again, in the same old terminal: the line is not added twice.
      out=$(box "$home" "$before$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL="$shell" "$sh_at" "$work/install.sh" 2>&1)
      if [ "$(grep -cxF "$line" "$home/$file")" = 1 ] && printf '%s\n' "$out" | grep -qxF "  path          ~/$file already adds ~/.local/bin to PATH (new terminals have it)"; then
        ok "PATH absent, $name: one line added to ~/$file and said, the last line is ~/.local/bin/provost, and a second run adds nothing"
      else
        bad "PATH absent, $name, the second run" "$out" "$(cat "$home/$file")"
      fi
    else
      bad "PATH absent, $name" "ended $code" "$out" "$(ls -A "$home")"
    fi
  else
    if [ $code -eq 0 ] && [ "$last" = "  ~/.local/bin/provost" ] && printf '%s\n' "$out" | grep -qxF "  path          ~/.local/bin is not on your PATH. Add it:  $line" \
      && [ "$(cat "$home/.bashrc")" = "alias made-up=true" ] && [ ! -e "$home/.zshrc" ] && [ ! -e "$home/.bash_profile" ]; then
      ok "PATH absent, $name: the line is printed and no file is touched"
    else
      bad "PATH absent, $name" "ended $code" "$out" "$(ls -A "$home")"
    fi
  fi
}
# SHELL not set at all (a container, cron, some ssh runs): the line is printed and the rest follows.
h=$work/h-path-noshell
out=$(box "$h" "$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -eq 0 ] && [ "$(printf '%s\n' "$out" | tail -n 1)" = "  ~/.local/bin/provost" ] && printf '%s\n' "$out" | grep -qxF "  path          ~/.local/bin is not on your PATH. Add it:  $line" \
  && printf '%s\n' "$out" | grep -qxF "  Claude Code   found, signed in" && [ -z "$(ls -A "$h" | grep -v '^\.local$')" ]; then
  ok "PATH absent and SHELL not set: the line is printed, no file is made, and every other line follows"
else
  bad "PATH absent and SHELL not set" "ended $code" "$out"
fi
# The shell's file already names the folder in a form of its owner's: no second line.
h=$work/h-path-own
mkdir -p "$h"
printf '# my own\npath=(~/.local/bin $path)\n' > "$h/.zshrc"
out=$(box "$h" "$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/usr/bin/zsh "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -eq 0 ] && [ "$(wc -l < "$h/.zshrc" | tr -d ' ')" = 2 ] && printf '%s\n' "$out" | grep -qxF "  path          ~/.zshrc already adds ~/.local/bin to PATH (new terminals have it)"; then
  ok "PATH absent, a ~/.zshrc that already names ~/.local/bin its own way: nothing is added"
else
  bad "PATH absent, a ~/.zshrc that already names the folder" "ended $code" "$out" "$(cat "$h/.zshrc")"
fi
# The shell's file cannot be written: the line is printed, with no word from the shell.
h=$work/h-path-readonly
mkdir -p "$h"
printf '# only a comment about .local/bin\n' > "$h/.bashrc"; chmod 444 "$h/.bashrc"
out=$(box "$h" "$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/bash "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -eq 0 ] && [ "$out" = "$(fresh_words ok '~/.local/bin/provost' | sed "s|^  installed .*|&\n  path          ~/.local/bin is not on your PATH. Add it:  $line|")" ] && [ "$(wc -l < "$h/.bashrc" | tr -d ' ')" = 1 ]; then
  ok "PATH absent, a ~/.bashrc that cannot be written: the line is printed instead, and nothing but the installer's own lines"
else
  bad "PATH absent, a ~/.bashrc that cannot be written" "ended $code" "$out"
fi
chmod 644 "$h/.bashrc"
# ~/.local/bin/ on PATH, with the stroke at its end: it is on the PATH.
h=$work/h-path-stroke
out=$(box "$h" "$h/.local/bin/:$s/git:$s/claude-in:$tools" PROVOST_RELEASES="$at/ok/releases" SHELL=/bin/bash "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -eq 0 ] && [ "$out" = "$(fresh_words ok provost)" ] && [ ! -e "$h/.bashrc" ]; then
  ok "~/.local/bin/ on PATH with a stroke at its end: taken as on the PATH"
else
  bad "~/.local/bin/ on PATH" "ended $code" "$out"
fi
path_case bash /bin/bash "" .bashrc
path_case zsh /usr/bin/zsh "" .zshrc
path_case "bash on a faked Mac" /bin/bash "$s/mac:" .bash_profile
path_case "another shell (fish)" /usr/bin/fish "" ""
if [ "$(tail -n 1 "$work/h-path-bash/.bashrc")" = "$line" ] && [ "$(head -n 1 "$work/h-path-bash/.bashrc")" = "alias made-up=true" ] && [ "$(wc -l < "$work/h-path-bash/.bashrc" | tr -d ' ')" = 2 ]; then
  ok "the line lands on a line of its own in a file that did not end with a line end"
else
  bad "the line in a file with no line end" "$(cat "$work/h-path-bash/.bashrc")"
fi

# ---- Systems it does not serve.
refused() { # name, HOME, PATH, first line expected, [second line], then box's extras come from box_extra
  local name=$1 home=$2 path=$3 first=$4 second=${5:-}
  local out code
  out=$(box "$home" "$path" PROVOST_RELEASES="$at/${from:-ok}/releases" SHELL=/bin/bash "$sh_at" "$work/install.sh" 2>&1); code=$?
  if [ $code -ne 0 ] && [ "$(printf '%s\n' "$out" | head -n 1)" = "$first" ] && { [ -z "$second" ] || [ "$(printf '%s\n' "$out" | sed -n 2p)" = "$second" ]; } \
    && [ "$(printf '%s\n' "$out" | wc -l | tr -d ' ')" = "$([ -n "$second" ] && echo 2 || echo 1)" ] && [ ! -e "$home/.local/bin/provost" ] && nothing_in "$home"; then
    ok "$name"
  else
    bad "$name" "ended $code" "$out"
  fi
}
runbook="  https://github.com/$(sed -n 's|^  repository=https://github.com/||p' "$work/install.sh")/blob/main/RUNBOOK.md"
old_libc="This Linux's C library is older than the prebuilt Provost needs. Use the runbook instead:"
none_yet="There is no prebuilt Provost for this system yet. Use the runbook instead:"
if [ "$on_mac" = no ]; then
  refused "a faked old glibc (2.31): the C-library sentence and the runbook's address, nothing installed" "$work/h-old" "$s/glibc-old:$s/git:$s/claude-in:$tools" "$old_libc" "$runbook"
  refused "a faked glibc 2.34 (RHEL 9): the same" "$work/h-234" "$s/glibc-234:$s/git:$s/claude-in:$tools" "$old_libc" "$runbook"
  refused "no getconf at all (not GNU's C library): the same" "$work/h-musl" "$s/git:$s/claude-in:$work/tools-no-getconf" "$old_libc" "$runbook"
  refused "a faked machine with no program (riscv64): no prebuilt Provost yet, and the runbook" "$work/h-riscv" "$s/riscv:$s/git:$s/claude-in:$tools" "$none_yet" "$runbook"
else
  not_run "a faked old glibc, glibc 2.34, no getconf, riscv64" "these fake a Linux, and this is a Mac"
fi
refused "a faked MINGW uname: the Windows sentence" "$work/h-mingw" "$s/mingw:$s/git:$s/claude-in:$tools" "Provost runs on Linux and macOS. On Windows, run this inside WSL."
from=unnamed refused "a release with no program for this system: no prebuilt Provost yet, and the runbook" "$work/h-unnamed" "$s/git:$s/claude-in:$tools" "$none_yet" "$runbook"
from=none refused "no release at all (VERSION not found): it says there is no release yet, and the runbook" "$work/h-none" "$s/git:$s/claude-in:$tools" "Provost has no release to install yet. Use the runbook instead:" "$runbook"
refused "neither sha256sum nor shasum: it says which tool is missing, before anything is asked for" "$work/h-nosums" "$s/git:$s/claude-in:$work/tools-no-sums" "This needs sha256sum or shasum to check the download, and neither is here. Install one and run this again."
mkdir -p "$work/h-locked/.local/bin"; chmod 555 "$work/h-locked/.local/bin"
refused "a ~/.local/bin that cannot be written to: it says so, and not that the download failed" "$work/h-locked" "$s/git:$s/claude-in:$tools" "~/.local/bin cannot be written to, so Provost cannot be put there. Nothing was installed."
chmod 755 "$work/h-locked/.local/bin"
from=unversioned refused "a VERSION that is not N.N.N: refused" "$work/h-unversioned" "$s/git:$s/claude-in:$tools" "The release at 127.0.0.1:$port/unversioned does not say which version it is. Nothing was installed."
h=$work/h-offline
out=$(box "$h" "$s/git:$s/claude-in:$tools" PROVOST_RELEASES="http://127.0.0.1:1/releases" SHELL=/bin/bash "$sh_at" "$work/install.sh" 2>&1); code=$?
if [ $code -ne 0 ] && printf '%s\n' "$out" | grep -qxF "Could not download from 127.0.0.1:1. Check the connection and run this again. Nothing was installed." && nothing_in "$h"; then
  ok "nothing answering at the address: it says so and installs nothing"
else
  bad "nothing answering at the address" "ended $code" "$out"
fi
if [ "$use_bwrap" = yes ]; then
  box_extra=(--unshare-user --uid 0 --gid 0)
  refused "run as root: refused" "$work/h-root" "$s/git:$s/claude-in:$tools" "Do not run this as root or with sudo. Provost goes into your own home folder: run this as yourself."
  box_extra=()
else
  not_run "run as root" "there is no bwrap here to fake root with"
fi

# ---- The real program: its start, its pages from inside itself, the update and the take-up.
# Every start of the real program names the stand-in release (a later NAME=value replaces it): a
# stamped program that is told nothing asks the public address, and no test asks anything outside
# this machine.
start_daemon() { # HOME, port, [NAME=value ...]
  local home=$1 its_port=$2
  shift 2
  box "$home" "$home/.local/bin:$s/claude-in:$work/realgit:$tools" PROVOST_HOME="$home/provost-home" PROVOST_PORT="$its_port" PROVOST_RELEASES="$at/ok/releases" "$@" "$home/.local/bin/provost" serve > "$home/serve.log" 2>&1 &
  daemon=$!
  local tries=0
  until curl -fsS -o /dev/null "http://127.0.0.1:$its_port/health" 2>/dev/null; do
    tries=$((tries + 1))
    if ! kill -0 "$daemon" 2>/dev/null || [ $tries -gt 150 ]; then return 1; fi
    sleep 0.2
  done
}
# Where there is no bwrap the program is not `$daemon` itself but a process under the shell it names, and
# ending that shell alone would leave the program running on its home: so everything under it is ended
# with it, and the program is waited for until it has gone.
under() { # a process: every process under it, nearest first
  local kid
  for kid in $(pgrep -P "$1" 2>/dev/null); do echo "$kid"; under "$kid"; done
}
stop_daemon() {
  [ -n "$daemon" ] || return 0
  local all kid tries=0
  all=$(under "$daemon")
  kill $all "$daemon" 2>/dev/null
  wait "$daemon" 2>/dev/null
  for kid in $all; do
    while kill -0 "$kid" 2>/dev/null && [ $tries -lt 100 ]; do tries=$((tries + 1)); sleep 0.2; done
  done
  daemon=
  sleep 0.5
}
if [ -z "$real" ]; then
  not_run "the whole path: a fresh install, then the start, the address and the setup link, the page from inside the program" "it needs the stamped program: scripts/release.sh build <folder>, then scripts/test-install.sh <folder>/$local_asset"
  not_run "the stamp gate: the installed program serves its pages with no folder of pages anywhere" "the same"
  not_run "the gate on the record: green after itself, red after a program that reads the record otherwise" "the same"
  not_run "the update check and the take-up at the next start" "the same; the whole path as a person takes it, with provost typed in a terminal, is scripts/test-update.sh"
else
  mkdir -p "$work/realgit"
  ln -s "$(command -v git)" "$work/realgit/git"
  h=$work/h-fresh-real
  install "$h" ok > /dev/null
  p=$(spare_port)
  before=$(asked_for "^/ok/releases/latest/download/VERSION")
  if start_daemon "$h" "$p"; then
    page=$(curl -fsSL "http://127.0.0.1:$p/" 2>&1)
    link=$(box "$h" "$h/.local/bin:$tools" PROVOST_HOME="$h/provost-home" PROVOST_PORT="$p" "$h/.local/bin/provost" setup 2>&1)
    if grep -q "serving at http://127.0.0.1:$p " "$h/serve.log" && printf '%s\n' "$link" | grep -q "^http://127.0.0.1:$p/setup?code=" && printf '%s' "$page" | grep -qi "<html"; then
      ok "the whole path with the real program: installed, started, it names its address, hands out a setup link, and answers with a page"
      ok "the stamp gate: no folder of pages is anywhere in this HOME, so the page came from inside the program"
    else
      bad "the whole path with the real program" "$(cat "$h/serve.log")" "$link" "$(printf '%s' "$page" | head -c 300)"
    fi
    # Its look for a newer release went to the stand-in on this machine, and nowhere else: a look that
    # goes anywhere else fails or finds nothing here, and the log names the address it asked.
    tries=0
    while [ $tries -lt 50 ] && [ "$(asked_for "^/ok/releases/latest/download/VERSION")" -le "$before" ]; do tries=$((tries + 1)); sleep 0.2; done
    if [ "$(asked_for "^/ok/releases/latest/download/VERSION")" -gt "$before" ] && ! grep -q "github.com\|newer Provost" "$h/serve.log"; then
      ok "the started program asked the stand-in release for its version, and nothing outside this machine"
    else
      bad "the started program's look for a newer release did not go to the stand-in" "$(cat "$h/serve.log")"
    fi
  else
    bad "the whole path with the real program: it did not come up" "$(cat "$h/serve.log")"
  fi
  stop_daemon
  # The gate on the record, with this program as the last release and as the next one; then with a
  # next one that reads the one person's row another way than the last one wrote it.
  mkdir -p "$work/reads-otherwise"
  cat > "$work/reads-otherwise/provost" <<OTHER
#!/bin/sh
# A stand-in for a next release whose record is not the last one's: before it serves a home that
# is already there, the column sign-in reads is given another name. Then it is the real program.
if [ "\${1:-}" = serve ] && [ -f "\$PROVOST_HOME/own/own.db" ]; then
  python3 -I -c 'import sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.execute("ALTER TABLE person RENAME COLUMN wrong_tries TO tries_wrong")
db.commit()' "\$PROVOST_HOME/own/own.db" || exit 1
fi
exec "$h/.local/bin/provost" "\$@"
OTHER
  chmod 755 "$work/reads-otherwise/provost"
  # The script and the stand-in agent are copied into the box: the box hides the folder this one is in.
  mkdir -p "$work/repo/scripts" "$work/repo/kernel/fixtures"
  cp "$root/scripts/release.sh" "$work/repo/scripts/release.sh"
  cp "$root/kernel/fixtures/fake-agent.sh" "$work/repo/kernel/fixtures/fake-agent.sh"
  # The gate runs whole inside its box, so the box has no network but its own loopback: whatever a
  # program there asked of another machine would fail, and the gate reads the log for it.
  gate() { # the next program
    mkdir -p "$work/gate-tmp"
    [ "$use_bwrap" != yes ] || box_extra=(--unshare-net)
    box "$work/h-gate" "$s/claude-in:/usr/local/bin:/usr/bin:/bin" TMPDIR="$work/gate-tmp" "$work/repo/scripts/release.sh" gate "$h/.local/bin/provost" "$1" "$(spare_port)" 2>&1
    local ended=$?
    box_extra=()
    return $ended
  }
  out=$(gate "$h/.local/bin/provost"); code=$?
  if [ $code -eq 0 ] && printf '%s\n' "$out" | grep -q "the gate on the record is green"; then
    ok "the gate on the record, this program after itself: a password, a Product and a run made, then signed in and read back; green"
    out=$(gate "$work/reads-otherwise/provost"); code=$?
    if [ $code -ne 0 ] && printf '%s\n' "$out" | grep -q "the gate on the record is red" && printf '%s\n' "$out" | grep -q "to signing in with the password the old one kept"; then
      ok "the gate on the record, a next program that reads the record otherwise: it comes up and answers /health, and the gate is red at the sign-in"
    else
      bad "the gate with a next program that reads the record otherwise: it must be red" "ended $code" "$out"
    fi
  else
    bad "the gate on the record, this program after itself" "ended $code" "$out"
  fi
  # The update: only a program that knows PROVOST_RELEASES checks at all.
  p=$(spare_port)
  before=$(asked_for "/next/")
  if start_daemon "$h" "$p" PROVOST_RELEASES="$at/next/releases"; then
    tries=0
    while [ $tries -lt 150 ] && [ ! -e "$h/.local/bin/provost.new" ]; do tries=$((tries + 1)); sleep 0.2; done
    if [ "$(sum_of "$h/.local/bin/provost.new" 2>/dev/null)" = "$(asset_sum next "$next" "$local_asset")" ]; then
      ok "the update on opening: the started program fetched $next from the stand-in release, checked it and left it as provost.new"
      stop_daemon
      p=$(spare_port)
      box "$h" "$h/.local/bin:$s/claude-in:$work/realgit:$tools" PROVOST_HOME="$h/provost-home" PROVOST_PORT="$p" PROVOST_RELEASES="$at/next/releases" "$h/.local/bin/provost" serve > "$h/serve2.log" 2>&1
      if [ ! -e "$h/.local/bin/provost.new" ] && [ "$(sum_of "$h/.local/bin/provost")" = "$(asset_sum next "$next" "$local_asset")" ] && grep -q "^$next started: serve" "$h/stand-in-started" 2>/dev/null; then
        ok "the take-up: the next start moved provost.new into place and ran it with the same words"
      else
        bad "the take-up" "$(cat "$h/serve2.log")" "$(ls -la "$h/.local/bin")"
      fi
    else
      bad "the update on opening" "no provost.new with the release's checksum after 30 seconds; asked of the release: $(( $(asked_for "/next/") - before )) time(s)" "$(tail -n 5 "$h/serve.log")"
    fi
  elif grep -q "PROVOST_RELEASES" "$h/serve.log"; then
    not_run "the update check and the take-up at the next start" "this program does not know PROVOST_RELEASES: the update check (kernel/crates/provost/src/update.rs) is not in it yet"
  else
    bad "the real program with PROVOST_RELEASES set did not come up" "$(cat "$h/serve.log")"
  fi
  stop_daemon
fi

echo
echo "$passed passed, $failed failed, $skipped not run."
[ $failed -eq 0 ]
