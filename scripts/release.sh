#!/bin/sh
# Makes the one program a release holds for the machine this runs on, and the two small files that
# go beside the programs.
#
#   scripts/release.sh build <folder>          the HUD's pages, then the stamped program, into <folder>
#   scripts/release.sh sums <folder> [N.N.N]   writes SHA256SUMS and VERSION for the programs in <folder>
#   scripts/release.sh gate <old> <new> [port] <old> makes a home with a password and a Product in it; <new> must sign in and read it
#   scripts/release.sh asset                   prints the name of this machine's program
#   scripts/release.sh version                 prints the version, as kernel/Cargo.toml has it
#
# A published program is built by .github/workflows/release.yml on GitHub's machines, never by hand:
# a program built on somebody's own machine carries that machine's folder names in its messages.
# By hand this is for proving the installer against a stand-in release (scripts/test-install.sh).
set -eu

say() { printf '%s\n' "$*" >&2; }
die() { say "release: $*"; exit 1; }

root=$(cd "$(dirname "$0")/.." && pwd)

# The name of the program for this machine. install.sh names them the same way.
asset() {
  case "$(uname -m)" in
    x86_64 | amd64) machine=x86_64 ;;
    aarch64 | arm64) machine=aarch64 ;;
    *) die "no program is made for a $(uname -m) machine" ;;
  esac
  case "$(uname -s)" in
    Linux) printf 'provost-%s-linux\n' "$machine" ;;
    Darwin) printf 'provost-%s-macos\n' "$machine" ;;
    *) die "no program is made for $(uname -s)" ;;
  esac
}

# The version every crate of the workspace has.
version() {
  found=$(sed -n '/^\[workspace\.package\]/,/^\[workspace\.dependencies\]/s/^version = "\([0-9][0-9.]*\)"$/\1/p' "$root/kernel/Cargo.toml")
  printf '%s\n' "$found" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || die "kernel/Cargo.toml does not give a version of the form N.N.N"
  printf '%s\n' "$found"
}

sum_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d ' ' -f 1; else shasum -a 256 "$1" | cut -d ' ' -f 1; fi
}

build() {
  [ $# -eq 1 ] || die "usage: scripts/release.sh build <folder>"
  mkdir -p "$1"
  out=$(cd "$1" && pwd)
  name=$(asset)
  wanted=$(version)
  say "release: $name, version $wanted"
  # The pages first: the stamped build puts them inside the program.
  (cd "$root/hud" && npm ci && npm run build)
  # RELEASE_ASSET is the stamp. It is set on this one command and nowhere else.
  # The folder names of the machine that builds are kept out of the program: where a message would name
  # a file under the home folder or the clone, it names "~" or "provost" instead.
  flags="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~ --remap-path-prefix=$root=provost"
  (cd "$root/kernel" && RELEASE_ASSET=$name RUSTFLAGS="$flags" cargo build --release --locked -p provost)
  built=${CARGO_TARGET_DIR:-$root/kernel/target}/release/provost
  [ -f "$built" ] || die "the build left no program at $built"
  cp "$built" "$out/$name"
  chmod 755 "$out/$name"
  case "$name" in
    *-linux)
      # Smaller, and nothing in it is needed to run. On a Mac this could break the signature, so only here.
      strip "$out/$name" ;;
    *-macos)
      # Apple silicon runs nothing unsigned; the linker signed it, and this says so.
      codesign -v "$out/$name" || die "$name is not signed" ;;
  esac
  answer=$("$out/$name" --version) || die "$name does not answer --version"
  [ "$answer" = "provost $wanted" ] || die "$name says \"$answer\", and kernel/Cargo.toml says $wanted"
  say "release: made $out/$name ($(wc -c < "$out/$name" | tr -d ' ') bytes)"
}

sums() {
  [ $# -eq 1 ] || [ $# -eq 2 ] || die "usage: scripts/release.sh sums <folder> [N.N.N]"
  [ -d "$1" ] || die "no folder at $1"
  if [ $# -eq 2 ]; then wanted=$2; else wanted=$(version); fi
  printf '%s\n' "$wanted" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || die "\"$wanted\" is not a version of the form N.N.N"
  cd "$1"
  : > SHA256SUMS.new
  count=0
  for name in provost-*; do
    [ -f "$name" ] || continue
    printf '%s  %s\n' "$(sum_of "$name")" "$name" >> SHA256SUMS.new
    count=$((count + 1))
  done
  if [ "$count" -eq 0 ]; then
    rm -f SHA256SUMS.new
    die "no program named provost-* in $1"
  fi
  mv -f SHA256SUMS.new SHA256SUMS
  printf '%s\n' "$wanted" > VERSION
  say "release: SHA256SUMS ($count programs) and VERSION ($wanted) written in $1"
}

# The gate on the record: a home that the last release made, with something in it, must open and
# read under the new program. The record has no way to move between versions, so between releases it
# may only gain optional things, and a table of own.db can gain nothing at all: a table is made only
# where there is none, so a new column never reaches a home that already has the table.
#
# Under the old program: a password is set, a Product is made from words, and its first run begins.
# Under the new one, on the same home: he signs in with that password and the Product, its place and
# its runs are read back. Anything but a plain answer is red.
#
# The agent is the stand-in of kernel/fixtures (or PROVOST_AGENT, when the caller names one), so
# the real agent tool is never asked anything, not even its version.
gate() {
  [ $# -eq 2 ] || [ $# -eq 3 ] || die "usage: scripts/release.sh gate <old program> <new program> [port]"
  port=${3:-8795}
  for program in "$1" "$2"; do
    [ -x "$program" ] || die "no program to run at $program"
  done
  agent=${PROVOST_AGENT:-$root/kernel/fixtures/fake-agent.sh}
  [ -x "$agent" ] || die "no stand-in agent at $agent"
  home=$(mktemp -d)
  running=
  trap 'if [ -n "$running" ]; then kill "$running" 2>/dev/null; fi; rm -rf "$home"' EXIT
  # Each under the name "provost" in a folder of its own: a run finds the program that started it by that name.
  mkdir "$home/old" "$home/new"
  cp "$1" "$home/old/provost"
  cp "$2" "$home/new/provost"
  origin=http://127.0.0.1:$port
  password=a-made-up-password-for-the-gate
  # Neither program looks for a newer release while the gate runs: the gate is about the record, the two
  # programs are the ones named, and nothing outside this machine is asked. (Every release knows the name.)
  export PROVOST_HOME="$home/home" PROVOST_PORT="$port" PROVOST_AGENT="$agent" PROVOST_UPDATE=off

  red() {
    say "release: $*"
    say "release: the program's last words:"
    tail -n 20 "$home/log" >&2
    die "the gate on the record is red: no release"
  }
  up() { # old or new
    "$home/$1/provost" serve > "$home/log" 2>&1 &
    running=$!
    tries=0
    until curl -fsS -o /dev/null "$origin/health" 2>/dev/null; do
      tries=$((tries + 1))
      if ! kill -0 "$running" 2>/dev/null || [ "$tries" -gt 60 ]; then
        red "$("$home/$1/provost" --version 2>&1) did not come up on the home"
      fi
      sleep 1
    done
    grep -q "a stand-in agent is playing" "$home/log" || red "the agent at $agent is not a stand-in, so the gate will not go on"
    say "release: $("$home/$1/provost" --version) is up on the home"
  }
  down() {
    kill "$running"
    wait "$running" 2>/dev/null || true
    running=
    # Held: a program that looked anyway says so in its log, whatever it found or did not find.
    if grep -q "newer Provost\|is downloaded and checked" "$home/log"; then
      red "a program looked for a newer release while the gate ran; the gate sets PROVOST_UPDATE=off, and it must be heeded"
    fi
  }
  # A read as the one signed in: the answer must be a plain 200 and hold the word looked for.
  reads() { # the path, the word
    status=$(curl -s -o "$home/answer" -w '%{http_code}' -b "$home/jar" "$origin$1") || status=none
    [ "$status" = 200 ] || red "the new program answered $status to $1 on a home the old one made: $(head -c 300 "$home/answer")"
    grep -qF -- "$2" "$home/answer" || red "the new program's answer to $1 does not hold $2: $(head -c 300 "$home/answer")"
  }

  # The old program: a password, a Product, its first run.
  up old
  code=$("$home/old/provost" setup 2>/dev/null | sed -n 's/.*code=//p' | head -n 1)
  [ -n "$code" ] || red "the old program gave no setup link"
  status=$(curl -s -o "$home/answer" -w '%{http_code}' -c "$home/jar" -H "Origin: $origin" \
    --data-urlencode "code=$code" --data-urlencode "password=$password" --data-urlencode "again=$password" "$origin/setup") || status=none
  [ "$status" = 303 ] || red "the old program answered $status to setting the password"
  status=$(curl -s -o "$home/answer" -w '%{http_code}' -b "$home/jar" -H "Origin: $origin" -H 'Content-Type: application/json' -H "Idempotency-Key: gate-$$" \
    --data '{"kind":"product","words":"Thimble. A made-up product, for the gate on the record."}' "$origin/api/make") || status=none
  product=$(sed -n 's/.*"product":{"href":"\/p\/[^"]*","id":"\([^"]*\)".*/\1/p' "$home/answer" | head -n 1)
  if [ "$status" != 200 ] || [ -z "$product" ]; then red "the old program made no Product ($status): $(head -c 300 "$home/answer")"; fi
  tries=0
  until curl -s -b "$home/jar" "$origin/api/runs?product=$product" | grep -q '"RUN-1"'; do
    tries=$((tries + 1))
    [ "$tries" -le 60 ] || red "the old program began no run for the Product"
    sleep 1
  done
  down
  say "release: the home now holds a password, the Product \"$product\" and its first run"

  # The new program, on that home: sign in, and read it back.
  up new
  rm -f "$home/jar"
  status=$(curl -s -o "$home/answer" -w '%{http_code}' -c "$home/jar" -H "Origin: $origin" \
    --data-urlencode "password=$password" --data-urlencode "next=/" "$origin/signin") || status=none
  [ "$status" = 303 ] || red "the new program answered $status to signing in with the password the old one kept: $(head -c 300 "$home/answer")"
  reads "/api/place?product=$product" "\"$product\""
  reads "/api/runs?product=$product" '"RUN-1"'
  reads "/api/needs?product=$product" '"'
  kill -0 "$running" 2>/dev/null || red "the new program ended while it was read"
  down
  say "release: the gate on the record is green: under the new program he signs in and reads what the old one kept"
}

case "${1:-}" in
  build) shift; build "$@" ;;
  sums) shift; sums "$@" ;;
  gate) shift; gate "$@" ;;
  asset) asset ;;
  version) version ;;
  *) die "usage: scripts/release.sh build <folder> | sums <folder> [N.N.N] | gate <old> <new> [port] | asset | version" ;;
esac
