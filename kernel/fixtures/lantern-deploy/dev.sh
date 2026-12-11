#!/bin/sh
# The scratch Product's own made-up deploy step, for Provost's tests and its
# demonstration. Nothing here deploys anywhere: "a DEV" is the made-up page
# of kernel/fixtures/made-up-dev.mjs, served on this machine only.
#
# The tests and the demonstration commit this file into the scratch
# repository as deploy/dev.sh, beside four small files that say where
# things are on the machine it runs on:
#   deploy/base-port     a number: line <n>'s DEV is served on 127.0.0.1:(base + n)
#   deploy/dev-program   the path of made-up-dev.mjs
#   deploy/pid-folder    a scratch folder for dev-<n>.pid, dev-<n>.commit, dev-<n>.log
#   deploy/provost       Provost's own address, which the page loads its window from
# and, if the page is to carry a mark, deploy/mark (such as FEA-9).
#
#   sh deploy/dev.sh up <line>     serves the commit checked out here as that line's DEV,
#                                  and prints its address; run again, it serves the new commit
#   sh deploy/dev.sh down <line>   ends it, and waits until it is gone
#
# The DEV outlives the run that started it: it is started in a session of
# its own with a clean environment, and its pid is written down.

set -eu
here=$(cd "$(dirname "$0")" && pwd)
act="${1:-}"
line="${2:-}"
case "$line" in '' | *[!0-9]*) echo "dev.sh: which line? $0 up|down <line number>" >&2; exit 2 ;; esac

needs() { [ -s "$here/$1" ] || { echo "dev.sh: deploy/$1 is missing" >&2; exit 2; }; cat "$here/$1"; }
folder=$(needs pid-folder)
pid_file="$folder/dev-$line.pid"
commit_file="$folder/dev-$line.commit"
log="$folder/dev-$line.log"

# A command in a session of its own. Linux has setsid; a Mac has none, and perl does it there.
apart() {
  if command -v setsid > /dev/null 2>&1; then
    exec setsid "$@"
  fi
  exec perl -MPOSIX -e 'setsid(); exec { $ARGV[0] } @ARGV or die "exec: $!\n"' "$@"
}
alive() { [ -s "$pid_file" ] && kill -0 "$(cat "$pid_file")" 2>/dev/null; }

case "$act" in
  up)
    base=$(needs base-port)
    program=$(needs dev-program)
    provost=$(needs provost)
    mark=TSK-3
    [ -s "$here/mark" ] && mark=$(cat "$here/mark")
    port=$((base + line))
    mkdir -p "$folder"
    git -C "$here" rev-parse HEAD > "$commit_file"
    if ! alive; then
      : > "$log"
      # A session of its own, and nothing of the run's environment: it is no part of the run that started it.
      apart env -i PATH="$PATH" HOME="${HOME:-/}" sh -c 'echo $$ > "$1"; shift; exec node "$@"' sh "$pid_file" \
        "$program" --port "$port" --provost "$provost" --commit-file "$commit_file" --task "$mark" > "$log" 2>&1 < /dev/null &
      tries=0
      until grep -q '^listening ' "$log" 2>/dev/null; do
        tries=$((tries + 1))
        if [ "$tries" -gt 100 ]; then
          echo "dev.sh: the made-up DEV of line $line did not start: $(cat "$log" 2>/dev/null)" >&2
          exit 1
        fi
        sleep 0.1
      done
    fi
    echo "http://127.0.0.1:$port"
    ;;
  down)
    if alive; then
      pid=$(cat "$pid_file")
      kill "$pid" 2>/dev/null || true
      tries=0
      while kill -0 "$pid" 2>/dev/null; do
        tries=$((tries + 1))
        [ "$tries" -gt 50 ] && { kill -9 "$pid" 2>/dev/null || true; }
        if [ "$tries" -gt 100 ]; then
          echo "dev.sh: the made-up DEV of line $line (pid $pid) would not end" >&2
          exit 1
        fi
        sleep 0.1
      done
    fi
    rm -f "$pid_file"
    echo "stopped"
    ;;
  *) echo "dev.sh: $0 up|down <line number>" >&2; exit 2 ;;
esac
