#!/usr/bin/env bash
# The whole path a person takes, with two real programs and a stand-in release on this machine:
# the one line is pasted, `provost` is typed, a newer release is published, `provost` is typed again.
#
#   scripts/test-update.sh <program n> <program n+1> [folder for the screens]
#
# Both are programs "scripts/release.sh build" made (the stamp is what puts the pages inside one and
# lets it look for a release); n+1 is built from the same tree with only the version changed.
#
# What it does, in a scratch HOME under bwrap with the real home folder hidden:
#   1. serves install.sh and release n from a folder on a spare port, and pastes the one line;
#   2. types `provost` in a terminal (a tmux server of its own): the daemon, the TUI and the UI start,
#      with no folder of pages anywhere; a password is set and a Product made, so the record holds something;
#   3. leaves; publishes n+1 to the folder; types `provost`: the line in the TUI, and in the frame the UI fetches;
#   4. leaves: the last words; types `provost`: n+1 is running, and what the record held is read back.
#
# Each screen is kept as text in the folder. Nothing outside this machine is asked. The agent is the
# stand-in of kernel/fixtures: the real agent tool is never started.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
[ $# -ge 2 ] || { echo "usage: scripts/test-update.sh <program n> <program n+1> [folder for the screens]" >&2; exit 2; }
for program in "$1" "$2"; do
  [ -x "$program" ] || { echo "test-update: no program to run at $program" >&2; exit 2; }
done
for tool in bwrap tmux python3 curl; do
  command -v "$tool" >/dev/null || { echo "test-update: this needs \"$tool\"" >&2; exit 2; }
done
bwrap --ro-bind / / true 2>/dev/null || { echo "test-update: bwrap cannot make a box on this machine" >&2; exit 2; }

n=$("$1" --version | cut -d ' ' -f 2)
next=$("$2" --version | cut -d ' ' -f 2)
[ -n "$n" ] && [ -n "$next" ] && [ "$n" != "$next" ] || { echo "test-update: the two programs must be of two versions (they say \"$n\" and \"$next\")" >&2; exit 2; }
asset=$("$root/scripts/release.sh" asset) || exit 2

work=$(mktemp -d)
shots=${3:-$work/screens}
mkdir -p "$shots"
shots=$(cd "$shots" && pwd)
name=provost-update-$$
server=
box_pid=
t() { TMUX_TMPDIR="$work/tmux" tmux -L "$name" -f /dev/null "$@"; }
ended() {
  t kill-server 2>/dev/null
  [ -z "$box_pid" ] || kill "$box_pid" 2>/dev/null
  [ -z "$server" ] || kill "$server" 2>/dev/null
  case "$shots" in "$work"/*) ;; *) echo "The screens are in $shots." ;; esac
  rm -rf "$work"
}
trap ended EXIT

passed=0
failed=0
ok() { passed=$((passed + 1)); printf 'ok       %s\n' "$1"; }
bad() { failed=$((failed + 1)); printf 'FAILED   %s\n' "$1"; shift; printf '           %s\n' "$@"; }
sum_of() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d ' ' -f 1; else shasum -a 256 "$1" | cut -d ' ' -f 1; fi; }
spare_port() { python3 -I -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }

# ---- The stand-in release: install.sh beside it, as the website holds it.
site=$work/site
publish() { # the program, its version
  mkdir -p "$site/releases/latest/download" "$site/releases/download/v$2"
  cp "$1" "$site/releases/download/v$2/$asset"
  "$root/scripts/release.sh" sums "$site/releases/download/v$2" "$2" > /dev/null 2>&1
  mv "$site/releases/download/v$2/VERSION" "$site/releases/latest/download/VERSION"
}
mkdir -p "$site"
cp "$root/install.sh" "$site/install.sh"
publish "$1" "$n"
release_port=$(spare_port)
python3 -I -m http.server "$release_port" --bind 127.0.0.1 -d "$site" > /dev/null 2> "$work/asked.log" &
server=$!
at=http://127.0.0.1:$release_port
tries=0
until curl -fsS -o /dev/null "$at/install.sh" 2>/dev/null; do
  tries=$((tries + 1)); [ $tries -lt 50 ] || { echo "test-update: the stand-in release did not come up" >&2; exit 2; }
  sleep 0.1
done
asked_for() { grep -c "GET /$1" "$work/asked.log" 2>/dev/null || true; }

# ---- The box: a scratch HOME, the real one hidden, and only these tools.
home=$work/home
tools=$work/tools
mkdir -p "$home" "$tools" "$work/tmux" "$work/fixtures"
for tool in sh bash uname id curl mkdir mv rm chmod grep awk cut tail sleep getconf sha256sum shasum cat ls git ps env sed tr head date dirname basename tmux clear; do
  # The system's own first: the box hides /home, and whatever of PATH is under it.
  at_tool=$(PATH="/usr/bin:/bin:$PATH" command -v "$tool" 2>/dev/null) && ln -s "$at_tool" "$tools/$tool"
done
# "claude" is a stand-in of three lines for the installer's look; the agent the daemon plays is the fixture.
printf '#!/bin/sh\ncase "$*" in --version) echo "9.9.9 (stand-in)" ;; "auth status") echo "{ \\"loggedIn\\": true }" ;; *) exit 2 ;; esac\n' > "$tools/claude"
chmod 755 "$tools/claude"
cp "$root/kernel/fixtures/fake-agent.sh" "$work/fixtures/fake-agent.sh"
port=$(spare_port)
origin=http://127.0.0.1:$port
box() { # the command
  local mask=()
  [ ! -e /usr/bin/claude ] || mask=(--ro-bind /dev/null /usr/bin/claude)
  bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /home --bind "$work" "$work" \
    ${mask[@]+"${mask[@]}"} --unshare-pid --die-with-parent --chdir "$home" \
    /usr/bin/env -i HOME="$home" PATH="$home/.local/bin:$tools" TERM=xterm-256color SHELL="$tools/sh" TMUX_TMPDIR="$work/tmux" \
    PROVOST_RELEASES="$at/releases" PROVOST_PORT="$port" PROVOST_AGENT="$work/fixtures/fake-agent.sh" PROVOST_TUI_MODE=dark "$@"
}

echo "n = $n, n+1 = $next, asset $asset; the stand-in release is at $at; Provost's own address will be $origin."
echo

# ---- 1. The one line.
# PROVOST_RELEASES is what points the installer, and then the program, at the stand-in: nobody else sets it.
line="curl -fsSL $at/install.sh | PROVOST_RELEASES=$at/releases sh"
out=$(box sh -c "$line" 2>&1); code=$?
{ printf '$ %s\n' "$line"; printf '%s\n' "$out"; } > "$shots/1-the-one-line.txt"
if [ $code -eq 0 ] && [ "$(sum_of "$home/.local/bin/provost" 2>/dev/null)" = "$(sum_of "$1")" ] && [ "$(box provost --version 2>&1)" = "provost $n" ]; then
  ok "the one line, pasted: $n is installed at ~/.local/bin/provost, and nothing else was"
else
  bad "the one line" "ended $code" "$out"
fi

# ---- The terminal: a tmux server of its own, inside the box, 45 columns by 20 lines.
box sh -c "tmux -L '$name' -f /dev/null new-session -d -s main -x 45 -y 20 '$tools/sh' && tmux -L '$name' -f /dev/null set -g status off && tmux -L '$name' -f /dev/null set -s escape-time 10 && while tmux -L '$name' -f /dev/null has-session 2>/dev/null; do sleep 1; done" > "$work/box.log" 2>&1 &
box_pid=$!
tries=0
until t has-session 2>/dev/null; do
  tries=$((tries + 1)); [ $tries -lt 100 ] || { echo "test-update: the terminal did not come up: $(cat "$work/box.log")" >&2; exit 2; }
  sleep 0.1
done
screen() { t capture-pane -p -t main; }
keys() { local one; for one in "$@"; do t send-keys -t main "$one"; sleep 0.3; done; }
typed() { t send-keys -t main -l -- "$1"; sleep 0.3; t send-keys -t main Enter; }
shot() { screen > "$shots/$1.txt"; }
seen() { # words, tenths of a second to wait
  local tries=0
  while [ $tries -lt "${2:-150}" ]; do screen | grep -qF -- "$1" && return 0; tries=$((tries + 1)); sleep 0.1; done
  return 1
}
health() { curl -fsS -o /dev/null "$origin/health" 2>/dev/null; }
down() { local tries=0; while [ $tries -lt 300 ] && health; do tries=$((tries + 1)); sleep 0.1; done; ! health; }
# The frame of the first screen, as the UI fetches it: signed in with the password, then /api/place.
frame() {
  curl -fsS -b "$work/jar" "$origin/api/place" 2>/dev/null | python3 -I -c 'import json, sys; print(json.dumps(json.load(sys.stdin)["frame"]))' 2>/dev/null
}
update_in_frame() { frame | python3 -I -c 'import json, sys; print(json.load(sys.stdin).get("update", ""))' 2>/dev/null; }
password=a-made-up-password-for-the-proof
sign_in() {
  rm -f "$work/jar"
  [ "$(curl -s -o /dev/null -w '%{http_code}' -c "$work/jar" -H "Origin: $origin" --data-urlencode "password=$password" --data-urlencode "next=/" "$origin/signin")" = 303 ]
}

# ---- 2. `provost`, typed: the daemon, the TUI and the UI.
typed "clear; provost"
if seen "Tab type · q leave" 300 && health; then
  shot 2-provost-typed
  page=$(curl -fsSL "$origin/" 2>&1)
  folders=$(find "$home" \( -name 'index.html' -o -name 'hud' -o -name 'dist' \) 2>/dev/null | head -n 3)
  if printf '%s' "$page" | grep -qi '<html' && [ -z "$folders" ] && grep -q "inside this program" "$home/.local/share/provost/serve.log"; then
    ok "provost, typed: the daemon, the TUI and the UI are up; $origin answers with a page from inside the program (no folder of pages is anywhere in this HOME)"
  else
    bad "the page from inside the program" "$(printf '%s' "$page" | head -c 200)" "$folders" "$(head -n 5 "$home/.local/share/provost/serve.log")"
  fi
else
  shot 2-provost-typed
  bad "provost, typed: it did not come up" "$(screen)" "$(cat "$home/.local/share/provost/serve.log" 2>&1 | tail -n 12)"
fi
tries=0
while [ $tries -lt 50 ] && [ "$(asked_for "releases/latest/download/VERSION")" -lt 2 ]; do tries=$((tries + 1)); sleep 0.1; done
[ "$(asked_for "releases/latest/download/VERSION")" -eq 2 ] && [ ! -e "$home/.local/bin/provost.new" ] && [ -z "$(update_in_frame)" ] \
  && ok "the daemon looked at the release once (VERSION), found nothing newer than $n, kept nothing and says nothing" \
  || bad "the look with nothing newer" "$(cat "$work/asked.log")" "$(ls -la "$home/.local/bin")"

# The record is given something to hold: a password, and a Product made from words (its first run is the stand-in's).
code=$(box provost setup 2>/dev/null | sed -n 's/.*code=//p' | head -n 1)
status=$(curl -s -o /dev/null -w '%{http_code}' -c "$work/jar" -H "Origin: $origin" --data-urlencode "code=$code" --data-urlencode "password=$password" --data-urlencode "again=$password" "$origin/setup")
made=$(curl -s -b "$work/jar" -H "Origin: $origin" -H 'Content-Type: application/json' -H "Idempotency-Key: update-$$" \
  --data '{"kind":"product","words":"Lantern. A made-up product, for the proof of the update."}' "$origin/api/make")
product=$(printf '%s' "$made" | sed -n 's/.*"product":{"href":"\/p\/[^"]*","id":"\([^"]*\)".*/\1/p' | head -n 1)
tries=0
until curl -s -b "$work/jar" "$origin/api/runs?product=$product" | grep -q '"RUN-1"' || [ $tries -ge 60 ]; do tries=$((tries + 1)); sleep 1; done
if [ "$status" = 303 ] && [ -n "$product" ] && [ $tries -lt 60 ]; then
  ok "the record now holds a password, the Product \"$product\" and its first run"
else
  bad "a password, a Product and a run" "setting the password answered $status" "$(printf '%s' "$made" | head -c 300)"
fi

# He halts the Product: the next start is of a home where nothing is running and nothing changes. That is
# the screen that must still come to say the line by itself (a screen that is only read again when
# something changes would never say it there).
halted=$(curl -s -o /dev/null -w '%{http_code}' -b "$work/jar" -H "Origin: $origin" -H 'Content-Type: application/json' -H "Idempotency-Key: halt-$$" \
  --data "{\"product\":\"$product\"}" "$origin/api/halt")
running_now() { curl -fsS -b "$work/jar" "$origin/api/place" 2>/dev/null | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["page"]["running"])' 2>/dev/null; }
tries=0
while [ $tries -lt 100 ] && [ "$(running_now)" != 0 ]; do tries=$((tries + 1)); sleep 0.1; done
if [ "$halted" = 200 ] && [ "$(running_now)" = 0 ]; then
  ok "he halts \"$product\": nothing is running"
else
  bad "halting the Product" "halt answered $halted" "running: $(running_now)"
fi

# Leaving stops the daemon this terminal started.
# With work running the TUI asks first, and "1" is "Stop the work and leave": that screen is kept too.
leave() { # the name of the screen kept
  local tries=0 asked=no
  keys q
  while [ $tries -lt 700 ] && ! screen | grep -qF "Provost stopped."; do
    if [ $asked = no ] && screen | grep -qF "Stop the work and leave"; then
      asked=yes
      shot "$1-asked-first"
      keys 1
    fi
    tries=$((tries + 1)); sleep 0.1
  done
  down
  sleep 0.5
  shot "$1"
  screen | grep -qF "Provost stopped." && ! health
}
if leave 3-left && ! screen | grep -q "is ready"; then
  ok "q: \"Provost stopped.\", the daemon is gone, and nothing is said of a newer Provost"
else
  bad "leaving the first time" "$(screen)"
fi

# ---- 3. Release n+1 is published. `provost` again: it is fetched, and both forms say so.
publish "$2" "$next"
before=$(asked_for "releases/download/v$next/$asset")
typed "clear; provost"
if seen "Tab type · q leave" 300 && health; then
  tries=0
  while [ $tries -lt 300 ] && [ ! -e "$home/.local/bin/provost.new" ]; do tries=$((tries + 1)); sleep 0.1; done
  if [ "$(sum_of "$home/.local/bin/provost.new" 2>/dev/null)" = "$(sum_of "$2")" ] && [ "$(sum_of "$home/.local/bin/provost")" = "$(sum_of "$1")" ] && [ $(( $(asked_for "releases/download/v$next/$asset") - before )) -eq 1 ]; then
    ok "$next published, provost typed: it was downloaded once, checked, and waits as provost.new; the running program is untouched"
  else
    bad "the download of $next" "$(ls -la "$home/.local/bin")" "$(tail -n 5 "$home/.local/share/provost/serve.log")"
  fi
  words="Provost $next is ready. Quit and start"
  idle=$(sign_in && running_now)
  if seen "$words" 150 && [ "$idle" = 0 ] && [ "$(running_now)" = 0 ]; then
    shot 4-the-line-in-the-TUI
    ok "the TUI's first screen says, with no key pressed and nothing running: Provost $next is ready. Quit and start provost again to use it."
  else
    shot 4-the-line-in-the-TUI
    bad "the line in the TUI" "$(screen)"
  fi
  if sign_in && [ "$(update_in_frame)" = "$next" ]; then
    frame > "$shots/5-the-frame-the-UI-fetches.json"
    ok "the UI's fetch (signed in with the password, /api/place): frame.update is \"$next\""
  else
    bad "the frame the UI fetches" "$(frame)"
  fi
  # For whoever looks with a browser while this waits: the address, and the session's cookie.
  if [ -n "${TEST_UPDATE_PAUSE:-}" ]; then
    printf '%s\n' "$origin" > "$shots/origin"; cp "$work/jar" "$shots/jar"
    echo "         waiting for $TEST_UPDATE_PAUSE to be removed; the address is in $shots/origin"
    while [ -e "$TEST_UPDATE_PAUSE" ]; do sleep 0.5; done
  fi
  leave 6-the-last-words
  if screen | grep -qF "Provost $next is ready: the next" && [ "$(box provost --version 2>&1)" = "provost $n" ] && [ -e "$home/.local/bin/provost.new" ]; then
    ok "q: the last words are \"Provost stopped.\" and \"Provost $next is ready: the next start uses it.\"; the program is still $n until then"
  else
    bad "the last words" "$(screen)" "$(ls -la "$home/.local/bin")"
  fi
else
  shot 4-the-line-in-the-TUI
  bad "provost, typed again: it did not come up" "$(screen)" "$(tail -n 12 "$home/.local/share/provost/serve.log" 2>&1)"
fi

# ---- 4. `provost` once more: n+1 is taken up before any daemon starts, and the record is as it was.
typed "clear; provost"
if seen "Tab type · q leave" 300 && health; then
  shot 7-the-next-start
  if [ ! -e "$home/.local/bin/provost.new" ] && [ "$(sum_of "$home/.local/bin/provost")" = "$(sum_of "$2")" ] && [ "$(box provost --version 2>&1)" = "provost $next" ] && [ -z "$(ls "$home/.local/bin" | grep -v '^provost$')" ]; then
    ok "the next start took it up: provost --version says $next, the daemon and the TUI are up, and nothing waits beside the program"
  else
    bad "the take-up" "$(ls -la "$home/.local/bin")" "$(box provost --version 2>&1)"
  fi
  sleep 3
  place=$(sign_in && curl -s -o "$work/answer" -w '%{http_code}' -b "$work/jar" "$origin/api/place?product=$product")
  runs=$(curl -s -b "$work/jar" "$origin/api/runs?product=$product")
  if [ "$place" = 200 ] && grep -qF "\"$product\"" "$work/answer" && printf '%s' "$runs" | grep -q '"RUN-1"' && screen | grep -qi "lantern" && [ -z "$(update_in_frame)" ]; then
    ok "the record is intact under $next: he signs in with the same password, and \"$product\" and its first run are read back; the TUI lists it; no line about a newer Provost"
  else
    bad "the record under $next" "place answered $place" "$(head -c 300 "$work/answer" 2>/dev/null)" "$(screen)"
  fi
  [ "$(asked_for "releases/download/v$next/$asset")" -eq $(( before + 1 )) ] && ok "$next asked the release for VERSION and downloaded nothing" || bad "$next downloaded again" "$(cat "$work/asked.log")"
  leave 8-left-again && ! screen | grep -q "is ready" && ok "q: \"Provost stopped.\", and no more" || bad "leaving the last time" "$(screen)"
else
  shot 7-the-next-start
  bad "the next start: it did not come up" "$(screen)" "$(tail -n 12 "$home/.local/share/provost/serve.log" 2>&1)"
fi
cp "$home/.local/share/provost/serve.log" "$shots/serve.log" 2>/dev/null
cp "$work/asked.log" "$shots/asked-of-the-release.log" 2>/dev/null

echo
echo "$passed passed, $failed failed."
[ $failed -eq 0 ]
