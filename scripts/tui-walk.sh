#!/usr/bin/env bash
# The TUI walked, one command: scripts/tui-walk.sh
#
# Builds the kernel, starts `provost serve` in a scratch folder on a free
# port with the stand-in agent (kernel/fixtures/fake-agent.sh, which reaches
# no model and spends nothing), makes the made-up Product Lantern with a
# bare scratch remote and loads it moved to today, brings Thimble in from a
# scratch copy of kernel/fixtures/old-shape, and makes Quill.
#
# THE MENUS. The bare command, `provost`, is started in a tmux server of its
# own (tmux -L tuimenu -f /dev/null, escape-time 10, no status line) once
# for each size (45x20, 80x24, 160x45) in each mode (dark, light, by
# PROVOST_TUI_MODE). It joins the kernel and is walked by keys alone: from
# the first screen the digits and letters that open a screen, then Esc, one
# level at a time, back to the first screen. Each screen is written to
#   /tmp/tui-menu-walk/<size>-<mode>/<nn>-<name>.txt   as plain text
#   /tmp/tui-menu-walk/<size>-<mode>/<nn>-<name>.ansi  with its colours
# after the words expected on it have come. Then, in each: Tab, his words,
# Enter and the reply on its own screen; a coding agent session opened by
# `c`, typed into, left by Ctrl+], read, and ended.
#
# Every screen is held to this, and the script exits 1 where one fails:
#   - the last name of line 1 is the screen's own, and the words expected
#     on it are there;
#   - no cell has a ground colour and none is reversed (read from the
#     escape codes of the capture: no 48;…, no 40-47, no 100-107, no 7),
#     except inside a coding-agent session, whose colours are its own;
#   - no line is wider than 76 columns;
#   - no summary sentence of the work is on it, no line about the record but
#     on the record's own screen, and no "vet" (items 262, 263: the word is
#     "confirm"; what stops the work is the mark at the head of line 2);
#   - Esc, pressed once for each level, is back at the first screen.
#
# THE ONE COMMAND. In a scratch home of its own, at 45x20: `provost` typed
# in a shell starts the daemon, the UI and the TUI; the Web screen makes
# the link that sets the password; leaving with nothing running stops
# everything; started again, Lantern is resumed with the stand-in at work;
# a second terminal joins, and leaving it stops nothing; leaving the first
# asks, and each answer is tried (Stay, Esc, Keep, and after coming back,
# Stop). These go to /tmp/tui-menu-walk/one-command/.
#
# THE COLOUR QUESTION. What the terminal answers when it is asked its
# ground colour, in a tmux pane with no client attached and with one, is
# written to /tmp/tui-menu-walk/colour-question.txt.
#
# It stops everything it started and removes its scratch folder.
#
#   TUI_WALK_OUT    where the screens go (/tmp/tui-menu-walk with none)
#   TUI_WALK_SIZES  the sizes, as "45x20 80x24" (all three with none)
#   TUI_WALK_MODES  the modes, as "dark" (both with none)
#   TUI_WALK_ONLY   "menus" or "one": only that part is walked
#   TUI_WALK_TMUX   the name of the tmux server (tuimenu)
#   TUI_WALK_BIN    a built `provost` to walk; nothing is built
#   TUI_WALK_SCRIPT set to 1: the one command is typed as `./provost` in the
#                   clone, the script he types, which builds what is missing
#   TUI_WALK_KEEP   set to 1: the scratch folder is kept, and said

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${TUI_WALK_OUT:-/tmp/tui-menu-walk}"
PROVOST="${ROOT}/kernel/target/debug/provost"
STAND_IN="${ROOT}/kernel/fixtures/fake-agent.sh"
TMUX_NAME="${TUI_WALK_TMUX:-tuimenu}"
SIZES="${TUI_WALK_SIZES:-45x20 80x24 160x45}"
MODES="${TUI_WALK_MODES:-dark light}"
ONLY="${TUI_WALK_ONLY:-}"
case "${ONLY}" in "" | menus | one) ;; *) printf 'tui-walk: TUI_WALK_ONLY is "menus" or "one"\n' >&2; exit 2 ;; esac
PASSWORD="a made-up password"

say() { printf '%s\n' "$*"; }
fail() { printf 'tui-walk: %s\n' "$*" >&2; exit 2; }

for tool in cargo node git curl tmux python3; do
  command -v "${tool}" >/dev/null || fail "${tool} is needed and was not found"
done
[ -x "${STAND_IN}" ] || fail "the stand-in agent is not at ${STAND_IN}"

# The kernel refuses a setting it does not know, and none is taken from the shell this was started in.
for name in $(compgen -e | grep '^PROVOST_' || true); do unset "${name}"; done

if [ -n "${TUI_WALK_BIN:-}" ]; then
  PROVOST="${TUI_WALK_BIN}"
  [ -x "${PROVOST}" ] || fail "no program is at ${PROVOST}"
else
  say "Building the kernel ..."
  (cd "${ROOT}/kernel" && cargo build --quiet -p provost) || fail "the kernel did not build"
fi

rm -rf "${OUT}"
mkdir -p "${OUT}"
SCRATCH="$(mktemp -d "${OUT}/scratch.XXXXXX")"
MISSING="${OUT}/missing.txt"
: > "${MISSING}"
KERNEL_PID=""
DEV_PID=""
ONE_HOME="${SCRATCH}/one/home"
t() { tmux -L "${TMUX_NAME}" -f /dev/null "$@"; }
to() { tmux -L "${TMUX_NAME}-out" -f /dev/null "$@"; }
stop() {
  trap - EXIT INT TERM
  t kill-server 2>/dev/null || true
  to kill-server 2>/dev/null || true
  for pid in "${DEV_PID}" "${KERNEL_PID}"; do
    if [ -n "${pid}" ] && kill -0 "${pid}" 2>/dev/null; then
      kill -TERM "${pid}" 2>/dev/null || true
      wait "${pid}" 2>/dev/null || true
    fi
  done
  # A daemon the one command started and the walk did not see stop, and any stand-in session: all are under the scratch folder.
  pkill -TERM -f "${SCRATCH}" 2>/dev/null || true
  for _ in $(seq 1 50); do pgrep -f "${SCRATCH}" >/dev/null 2>&1 || break; sleep 0.2; done
  pkill -KILL -f "${SCRATCH}" 2>/dev/null || true
  if [ "${TUI_WALK_KEEP:-}" = "1" ]; then say "The scratch folder is kept: ${SCRATCH}"; else rm -rf "${SCRATCH}"; fi
}
trap stop EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

free_port() {
  local port
  port="$(node -e 'const s=require("net").createServer();s.listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')"
  case "${port}" in 8790) fail "the free port given was Provost's own default; run it again" ;; esac
  printf '%s\n' "${port}"
}

mkdir -p "${SCRATCH}/hud/public"
for page in index signin setup; do printf '<!doctype html><title>made-up %s</title>' "${page}" > "${SCRATCH}/hud/${page}.html"; done

key() { node -e 'console.log(crypto.randomUUID())'; }
# A change of his, as a page sends it. One the kernel refuses ends the walk: the screens would not show what is expected.
his() {
  local answered
  answered="$(curl --silent --show-error --cookie "${JAR}" -H "Origin: ${ORIGIN}" -H "Content-Type: application/json" -H "Idempotency-Key: $(key)" --data "$2" "${ORIGIN}$1")"
  case "${answered}" in '{"error":'*) fail "$1 was refused: ${answered}" ;; esac
  printf '%s\n' "${answered}"
}
read_his() { curl --silent --show-error --cookie "${JAR}" "${ORIGIN}$1"; }
field() { node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{let v=JSON.parse(s);for(const k of process.argv[1].split("."))v=v?.[k];if(v===undefined||v===null){console.error("tui-walk: no "+process.argv[1]+" in: "+s);process.exit(1)}console.log(v)})' "$1"; }
pick() { node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const v=JSON.parse(s);const out=eval(process.argv[1]);if(out!==undefined&&out!==null)console.log(out)})' "$1"; }
until_read() {
  local found=""
  for _ in $(seq 1 120); do
    found="$(read_his "$1" | pick "$2")"
    if [ -n "${found}" ]; then printf '%s\n' "${found}"; return 0; fi
    sleep 0.5
  done
  fail "waited a minute at $1 for: $2"
}
as_made_up() { git -C "$1" -c user.name="Made Up" -c user.email="made-up" -c commit.gpgsign=false "${@:2}"; }
# A bare scratch remote with one commit on main.
bare_remote() {
  local remote="$1" work="$1-work"
  git init --quiet --bare --initial-branch=main "${remote}"
  git init --quiet --initial-branch=main "${work}"
  printf 'Lantern: a made-up reading-list app. This is where its code would be.\n' > "${work}/README"
  as_made_up "${work}" add README
  as_made_up "${work}" commit --quiet -m "A first commit"
  as_made_up "${work}" push --quiet "${remote}" main
}
# The password set by a setup link, as a browser's page sends it; the cookie is kept in JAR.
set_password() {
  local link="$1" went
  went="$(curl --silent --output /dev/null --write-out '%{http_code}' --cookie-jar "${JAR}" -H "Origin: ${ORIGIN}" \
    --data-urlencode "code=${link##*code=}" --data-urlencode "password=${PASSWORD}" --data-urlencode "again=${PASSWORD}" "${ORIGIN}/setup")"
  [ "${went}" = "303" ] || fail "the password could not be set: ${went}"
}

# ---- the screens: looked at, typed into, written down, held to the rules ----

# What is looked at: a pane of the tmux server. Each walk sets its own.
VIEW=""
SHOTS=""
WHERE=""
COUNT=0
PATIENCE=15
screen() { t capture-pane -p -t "${VIEW}"; }
# The screen as one line: each run of spaces and each end of a line one space, so a folded sentence is found.
flat() { tr '\n' ' ' | tr -s ' '; }
has() { screen | flat | grep -qF -- "$(printf '%s' "$1" | flat)"; }
line_one() { screen | head -n 1 | sed 's/ *$//'; }
waits() {
  local words="$1" tries=$(( ${2:-${PATIENCE}} * 5 ))
  for _ in $(seq 1 "${tries}"); do has "${words}" && return 0; sleep 0.2; done
  return 1
}
# Waits for line 1 to end with these words: the screen's own name is the last on it, and is never cut.
waits_last() {
  local words="$1" tries=$(( ${2:-${PATIENCE}} * 5 ))
  for _ in $(seq 1 "${tries}"); do case "$(line_one)" in *"${words}") return 0 ;; esac; sleep 0.2; done
  return 1
}
missing() {
  printf '%s%s\n' "${WHERE}" "$1" >> "${MISSING}"
  say "  MISSING ${WHERE}$1"
}
keys() { local one; for one in "$@"; do t send-keys -t "${VIEW}" "${one}"; sleep 0.2; done; }
typed() { t send-keys -t "${VIEW}" -l -- "$1"; sleep 0.25; }
# The rules of every screen, read from the two captures. `session`: inside a coding-agent session the colours are its own.
held() {
  local file="$1" kind="${2:-menu}" said
  said="$(python3 - "${file}" "${kind}" <<'RULES'
import re, sys
file, kind = sys.argv[1], sys.argv[2]
text = open(file + ".txt", encoding="utf-8").read().split("\n")
ansi = open(file + ".ansi", encoding="utf-8").read()
said = []
if kind != "session":
    for found in re.finditer(r"\x1b\[([0-9;]*)m", ansi):
        codes = [code for code in found.group(1).split(";")]
        at = 0
        while at < len(codes):
            code = codes[at]
            if code == "38":
                # A colour of the text: its own numbers are skipped, so that a 7 or a 48 among them is not misread.
                at += 4 if at + 1 < len(codes) and codes[at + 1] == "2" else 2
            elif code == "7":
                said.append("reverse video is set (" + found.group(1) + ")")
            elif code == "48" or (code.isdigit() and (40 <= int(code) <= 47 or 100 <= int(code) <= 107)):
                said.append("a ground colour is set (" + found.group(1) + ")")
            at += 1
    wide = max((len(line.rstrip()) for line in text), default=0)
    if wide > 76:
        said.append("a line is %d columns wide" % wide)
if not text or not text[0].strip():
    said.append("line 1 is empty")
if kind != "session":
    # Items 262 and 263: no summary sentence of the work, no line about the record but on the record's own
    # screen, and "confirm" where it said "vet".
    whole = " ".join(line.strip() for line in text)
    own = text[0].rstrip().endswith(("Record", "The record"))
    for gone in ["Paused by you since", "everything was stopped", "Figures marked ~", "agents running.", "agent running.", "Nearest first.", "It is done only when none is open", "n past the end reads all", "A row opens it:", "Latest checks: ", " token; ", "The record: Record"] + ([] if own else ["Record stored on the remote"]):
        if gone in whole:
            said.append("\"%s\" is on the screen" % gone)
    word = re.search(r"\b[Vv]et(s|ted|ting)?\b", whole)
    if word:
        said.append("\"%s\" is on the screen: the word is \"confirm\"" % word.group(0))
    # Line 2 fits a phone.
    if len(text) > 1 and len(text[1].rstrip()) > 45 and max(len(line) for line in text) <= 45:
        said.append("line 2 is wider than the window")
print("; ".join(sorted(set(said))))
RULES
)"
  [ -z "${said}" ] || missing "$(basename "${file}"): ${said}"
}
# One screen written down: its name, the kind ("menu" or "session"), then each sentence that must be on it.
shot() {
  local name="$1" kind="$2" words file
  shift 2
  COUNT=$((COUNT + 1))
  file="$(printf '%s/%02d-%s' "${SHOTS}" "${COUNT}" "${name}")"
  for words in "$@"; do
    waits "${words}" || missing "${name}: \"${words}\" is not on the screen"
  done
  sleep 0.2
  screen > "${file}.txt"
  t capture-pane -p -e -t "${VIEW}" > "${file}.ansi"
  held "${file}" "${kind}"
}
# Esc, one level at a time, to the first screen: at most the levels of line 1, and two more for a field and its form.
home() {
  local name="$1" most
  most=$(( $(line_one | grep -o ' > ' | wc -l) + 2 ))
  for _ in $(seq 1 "${most}"); do
    [ "$(line_one)" = "Products" ] && has "q leave" && return 0
    keys Escape
    sleep 0.15
  done
  for _ in $(seq 1 25); do [ "$(line_one)" = "Products" ] && has "q leave" && return 0; sleep 0.2; done
  missing "${name}: Esc, once a level, did not come back to the first screen; line 1 is \"$(line_one)\""
  # So that the walk can go on: as many more as it takes.
  for _ in $(seq 1 12); do [ "$(line_one)" = "Products" ] && has "q leave" && return 0; keys Escape; sleep 0.3; done
}
# One screen of the tree: its name, the keys that open it from the first screen, the last name of line 1, and
# any sentences that must be on it. Then Esc back to the first screen.
at() {
  local name="$1" pressed="$2" last="$3" one
  shift 3
  for one in ${pressed}; do keys "${one}"; done
  waits_last "${last}" || missing "${name}: line 1 does not end with \"${last}\"; it is \"$(line_one)\""
  shot "${name}" menu "$@"
  home "${name}"
}

# ---- the kernel the menus are walked against ----

start_kernel() {
  PORT="$(free_port)"
  ORIGIN="http://127.0.0.1:${PORT}"
  JAR="${SCRATCH}/cookies.txt"
  export PROVOST_AGENT="${STAND_IN}"
  export PROVOST_HOME="${SCRATCH}/home"
  export PROVOST_PORT="${PORT}"
  export PROVOST_HUD="${SCRATCH}/hud"
  export PROVOST_TZ="UTC"
  export PROVOST_PUSH_SECONDS=1
  export PROVOST_STARTS_PER_MINUTE=120
  export PROVOST_KEEP="${SCRATCH}/kept"
  export PROVOST_URL="${ORIGIN}"
  # What a pane is given: the tmux server was started before these were set, and a pane has its server's.
  KERNEL_ENV="PROVOST_AGENT='${STAND_IN}' PROVOST_HOME='${SCRATCH}/home' PROVOST_PORT='${PORT}' PROVOST_HUD='${SCRATCH}/hud' PROVOST_TZ=UTC PROVOST_PUSH_SECONDS=1 PROVOST_STARTS_PER_MINUTE=120 PROVOST_KEEP='${SCRATCH}/kept'"

  say "Starting the kernel at ${ORIGIN} with the stand-in agent ..."
  setsid "${PROVOST}" serve > "${SCRATCH}/kernel.log" 2>&1 &
  KERNEL_PID=$!
  for _ in $(seq 1 300); do
    curl --silent --max-time 2 --output /dev/null "${ORIGIN}/health" && break
    kill -0 "${KERNEL_PID}" 2>/dev/null || fail "the kernel did not start: $(cat "${SCRATCH}/kernel.log")"
    sleep 0.1
  done
  curl --silent --max-time 2 --output /dev/null "${ORIGIN}/health" || fail "the kernel did not answer: $(cat "${SCRATCH}/kernel.log")"
  set_password "$("${PROVOST}" setup | head -n 1)"

  REMOTE="${SCRATCH}/remote.git"
  bare_remote "${REMOTE}"
  local fixture="${ROOT}/kernel/fixtures/lantern.json" load="${SCRATCH}/lantern-load.json" token loaded
  his /api/limit '{"machine":"here","memory_floor_mb":1,"disk_floor_mb":1}' > /dev/null
  PRODUCT="$(his /api/make "$(node -e 'const f=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"));console.log(JSON.stringify({kind:"product",name:f.product.name,text:f.product.text,remote:process.argv[2]}))' "${fixture}" "${REMOTE}")" | field product.id)"
  token="$(his /api/token "{\"act\":\"make\",\"kind\":\"agent\",\"product\":\"${PRODUCT}\",\"name\":\"the walk\"}" | field secret)"
  # Held by him, so the screens hold still while they are read.
  his /api/halt "{\"product\":\"${PRODUCT}\"}" > /dev/null
  node -e '
const fs = require("fs");
const [fixture, out, product] = process.argv.slice(1);
const held = JSON.parse(fs.readFileSync(fixture, "utf8"));
const DAY = 86400000, by = Math.floor((Date.now() - held.t0_ms) / DAY);
const day = text => new Date(Date.parse(text + "T00:00:00Z") + by * DAY).toISOString().slice(0, 10);
const moved = value => {
  if (Array.isArray(value)) return value.map(moved);
  if (value === null || typeof value !== "object") return value;
  const made = {};
  for (const [name, inner] of Object.entries(value)) {
    if (name.endsWith("_ms") && typeof inner === "number") made[name] = inner + by * DAY;
    else if ((name === "starts" || name === "due") && typeof inner === "string") made[name] = day(inner);
    else made[name] = moved(inner);
  }
  return made;
};
fs.writeFileSync(out, JSON.stringify({ product, items: moved(held.items), cause: "brought in: the made-up Product as it stands" }));
' "${fixture}" "${load}" "${PRODUCT}"
  loaded="$(PROVOST_TOKEN="${token}" "${PROVOST}" load --json "@${load}" | tail -n 1)"
  case "${loaded}" in "ok load change "*) ;; *) fail "Lantern did not load: ${loaded}" ;; esac

  # A variation of the Product, words from outside, and words of his with a reply.
  his /api/make "{\"product\":\"${PRODUCT}\",\"kind\":\"variation\",\"words\":\"The same list, with the newest page first\"}" > /dev/null
  his /api/say "{\"product\":\"${PRODUCT}\",\"outside\":true,\"text\":\"Feedback from a reviewer: the reading list is hard to scan on a small window.\"}" > /dev/null
  his /api/say "{\"product\":\"${PRODUCT}\",\"text\":\"From now on, always say the day a Release is due in the report.\"}" > /dev/null
  # One Task of his on FEA-9, and the made-up DEV (kernel/fixtures/made-up-dev.mjs) registered as Lantern's.
  local task
  task="$(his /api/make "{\"product\":\"${PRODUCT}\",\"kind\":\"task\",\"name\":\"Show a follower the newest page first\",\"text\":\"The newest page is listed last today. It should be first.\",\"features\":[\"FEA-9\"]}" | field id)"
  git -C "${REMOTE}" rev-parse main > "${SCRATCH}/dev-serves"
  node "${ROOT}/kernel/fixtures/made-up-dev.mjs" --port 0 --provost "${ORIGIN}" --commit-file "${SCRATCH}/dev-serves" --task "${task}" > "${SCRATCH}/dev.log" 2>&1 &
  DEV_PID=$!
  for _ in $(seq 1 50); do grep -q '^listening ' "${SCRATCH}/dev.log" && break; sleep 0.1; done
  his /api/change "{\"product\":\"${PRODUCT}\",\"thing\":\"${PRODUCT}\",\"dev_address\":\"http://127.0.0.1:$(sed -n 's/^listening //p' "${SCRATCH}/dev.log" | head -n 1)\"}" > /dev/null

  # Thimble, brought in from a scratch copy of the fixture; the stand-in studies and formalizes it.
  local thimble="${SCRATCH}/code/thimble"
  mkdir -p "${SCRATCH}/code"
  cp -R "${ROOT}/kernel/fixtures/old-shape" "${thimble}"
  git -C "${thimble}" init --quiet --initial-branch=main
  as_made_up "${thimble}" add -A
  as_made_up "${thimble}" commit --quiet -m "Thimble as it stands"
  his /api/make "$(node -e 'console.log(JSON.stringify({kind:"product",bring_in:true,words:"It is in the folder "+process.argv[1]+". Bring it in as it stands, and tell me what is done and what is left."}))' "${thimble}")" > /dev/null
  until_read "/api/place?product=thimble" "v.page.bring && v.page.bring.state === 'to_vet' ? 'yes' : null" > /dev/null
  his /api/halt '{"product":"thimble"}' > /dev/null
  his /api/make '{"kind":"product","name":"Quill"}' > /dev/null
  # Quill's sessions are set to run on another tool, with the stand-in as its command: the screens that name
  # the tool are read there. Nothing runs on Quill, and no real tool is ever started.
  his /api/change "$(node -e 'console.log(JSON.stringify({product:"quill",thing:"quill",agent:"codex",agent_command:process.argv[1]}))' "${STAND_IN}")" > /dev/null
  his /api/halt '{"product":"quill"}' > /dev/null
  # A run that has ended, for the run's own screens: one session of his own, opened and ended.
  local opened
  opened="$(his /api/terminal/open "{\"product\":\"${PRODUCT}\",\"cols\":80,\"rows\":24}" | field terminal.id)"
  his /api/halt "{\"product\":\"${PRODUCT}\",\"run\":\"${opened}\"}" > /dev/null
}

# ---- the menus, at one size in one mode ----

# The digit that opens the item whose line holds these words, on the screen as it stands.
digit_of() { screen | grep -F -- "$1" | sed -n 's/^ \([1-9]\) .*/\1/p' | head -n 1; }

walk_menus() {
  local size="$1" mode="$2" wide high lantern thimble quill
  wide="${size%x*}"
  high="${size#*x}"
  VIEW="walk-${size}-${mode}"
  SHOTS="${OUT}/${size}-${mode}"
  WHERE="${size} ${mode}: "
  COUNT=0
  mkdir -p "${SHOTS}"
  t new-session -d -s "${VIEW}" -x "${wide}" -y "${high}" \
    "env -u PROVOST_URL ${KERNEL_ENV} PROVOST_TUI_MODE='${mode}' '${PROVOST}'; echo \"left with \$?\"; sleep 600"
  t resize-window -t "${VIEW}" -x "${wide}" -y "${high}" > /dev/null

  if ! waits " 9 More" 30; then
    missing "the first screen never came: $(screen | head -n 3 | flat)"
    t kill-session -t "${VIEW}" 2>/dev/null || true
    return 0
  fi
  waits "Lantern" 10 || true
  lantern="$(digit_of "Lantern")"
  thimble="$(digit_of "himble")"
  quill="$(digit_of "Quill")"
  local L="${lantern:-2}" T="${thimble:-4}" Q="${quill:-3}"

  # The first screen, and what is on it.
  shot products menu "Products" "3 Products" "Nothing is running." "Web ${ORIGIN}" " · halted" " 1 Needs you" " 9 More" "a New" "b Bring in" "w Web" "1-9 open" "Tab type" "q leave"
  at products-needs "1" "Needs you"
  at products-more "9" "More" " 1 Provost Agent" "Coding agent sessions" "Machines" "Tokens" "Agent profiles"
  at agent-profiles "9 5" "Agent profiles" "Add profile" "Provost Agent"
  at agent-profile-new "9 5 1" "Add profile" "Name" "Command" "Save"
  at products-new "a" "New Product" "Its words" "Agent profile" "Plan with Agent"
  at products-bring "b" "Bring in a Product" "Agent profile" "Plan with Agent"
  # A refusal: "Start it" with nothing said. The kernel's or the form's words stand on the says' last line, marked ×.
  keys a
  waits_last "New Product" || missing "the refusal: New Product did not open"
  keys "$(screen | sed -n 's/^ \([1-9]\) Start it *$/\1/p' | head -n 1)"
  shot products-new-refused menu "× "
  home products-new-refused
  at web "w" "Web" "${ORIGIN}" "Copy the address"
  at sessions "9 2" "Coding agent sessions"
  at machines "9 3" "Machines"
  at machine "9 3 1" "this machine" "Its limits"
  at machine-limits "9 3 1 1" "Its limits"
  at machine-lines "9 3 1 2" "Lines on it"
  at tokens "9 4" "Tokens" "Make a token"
  at tokens-make "9 4 1" "Make a token"
  at tokens-list "9 4 2" "The tokens"
  at provost-agent "9 1" "Provost Agent"

  # A Product.
  at product "${L}" "Lantern" "halted · V " " 1 Needs you" " 2 Activity" " 3 Outcomes" " 4 Releases" " 5 Runs and sessions" " 6 Measures" " 7 Cost and limits" " 8 Configure" " 9 Settings" "r Resume" "t Features" "Esc back"
  at needs "${L} 1" "Needs you" " 1 ASK-1 !" "f Filter" "s Sort"
  at need "${L} 1 1" "ASK-1" " 1 Answer" " 3 Later" " 9 The run that raised it" "Or say it to the Provost Agent (Tab)."
  at need-answer "${L} 1 1 1" "Answer"
  at need-nothing "${L} 1 1 6" "If you say nothing"
  at need-record "${L} 1 1 7" "Full question and context"
  at need-touches "${L} 1 1 8" "What it touches"
  at changed "${L} 2" "What changed"
  at outcomes "${L} 3" "Outcomes" "a New"
  at outcome "${L} 3 1" "OUT-1" " 1 Needs you here" " 2 Changed here" " 3 Features" " 4 Its document" " 5 Variations" " 6 History" " 7 Provost Agent"
  at outcome-features "${L} 3 1 3" "Features"
  at outcome-document "${L} 3 2 4" "Its document"
  at feature "${L} 3 1 3 1" "FEA-1" " 3 Tasks" " 4 Passes" " 5 Latest checks" " 9 More"
  at feature-tasks "${L} 3 1 3 1 3" "Tasks"
  at feature-passes "${L} 3 1 3 1 4" "Passes"
  at feature-checks "${L} 3 1 3 1 5" "Latest checks"
  at feature-variations "${L} 3 1 3 1 7" "Variations"
  at feature-more "${L} 3 1 3 1 9" "More" "Provost Agent" "Runs" "Its Outcome" "Its Release"
  at releases "${L} 4" "Releases" "a New"
  at release "${L} 4 1" "REL-1" " 3 Features" " 4 Budget and dates"
  at release-dates "${L} 4 2 4" "Budget and dates" "Starts" "Due" "Budget"
  at release-velocity "${L} 4 1 8" "Its Velocity"
  at release-runs "${L} 4 1 9" "Runs"
  at runs-and-sessions "${L} 5" "Runs and sessions" " 1 Runs" " 2 Your Claude Code sessions"
  at runs "${L} 5 1" "Runs"
  at all-runs "${L} 5 1 1" "Runs" "RUN-" "Stopped"
  at product-sessions "${L} 5 2" "Your Claude Code sessions"
  at measures "${L} 6" "Measures" "Velocity" "Pace" "Estimate for completion" "~ about: " " 1 Velocity, term by term" " 2 Pace, loop by loop"
  at measures-velocity "${L} 6 1" "Velocity"
  at measures-pace "${L} 6 2" "Pace"
  at measures-estimate "${L} 6 3" "Estimate"
  at cost-and-limits "${L} 7" "Cost and limits" " 1 Leaving" " 2 Cost figure" " 3 Limits" " 4 Budget and dates"
  at budget-and-dates "${L} 7 4" "Budget and dates" " 1 Lantern" "of its own" "REL-2"
  at leaving "${L} 7 1" "Leaving" "Nothing is running, and nothing starts without your word." "What goes on" "What would stop it" "The bill" " 5 The record · up to change "
  at leaving-goes-on "${L} 7 1 1" "What goes on"
  at leaving-stops "${L} 7 1 2" "What would stop it"
  at leaving-bill "${L} 7 1 3" "The bill"
  at leaving-record "${L} 7 1 5" "The record"
  at cost "${L} 7 2" "Cost figure" "Give a new figure" "Your last figure"
  at cost-give "${L} 7 2 1" "Give a new figure" "Give it"
  at cost-last "${L} 7 2 2" "Your last figure"
  at cost-comes-to "${L} 7 2 3" "What it comes to"
  at cost-budgets "${L} 7 2 4" "Budgets"
  at cost-machines "${L} 7 2 5" "Its machines"
  at limits "${L} 7 3" "Limits" "A stretch away" "Each session and agent"
  at limits-stretch "${L} 7 3 1" "A stretch away"
  at limits-silence "${L} 7 3 2" "Each session and agent"
  at limits-budgets "${L} 7 3 3" "The budgets"
  at limits-fixed "${L} 7 3 4" "Fixed"
  at configure "${L} 8" "Configure" "Provost Agent (Tab)" " 1 Budget and dates" " 6 What stands" " 7 Documents" " 8 Coding agent · Claude Code" "(Provost's default)" "x Delete"
  at configure-budget "${L} 8 1" "Budget and dates"
  at configure-by-release "${L} 8 1 3" "By Release"
  at configure-outcomes "${L} 8 2" "Outcomes"
  at configure-releases "${L} 8 3" "Releases"
  at configure-features "${L} 8 4" "Features" "n next"
  at configure-feature "${L} 8 4 1" "FEA-1" "Change it"
  at configure-feature-change "${L} 8 4 1 1" "Change it"
  at configure-tasks "${L} 8 5" "Tasks"
  at task "${L} 8 5 1 5" "TSK-1" "Changed here" "Its Features" "The Tasks beside it"
  at configure-stands "${L} 8 6" "What stands"
  at configure-documents "${L} 8 7" "Documents"
  at configure-delete "${L} 8 x" "Delete Lantern"
  # The coding agent Lantern's sessions run on (items 254 to 256, 259): the choices as a numbered menu, what
  # differs for each read before one is picked, and the command as a line he types.
  at agent "${L} 8 8" "Coding agent" "Claude Code · command" "(Provost's default)" "It takes hold at the next session started." " 1 Claude Code · in use" " 2 Codex · codex" "7 things differ: open it to read them" "Set the command" "Back to Provost's default · as it is now"
  at agent-claude "${L} 8 8 1" "Claude Code" "Nothing differs for a Product on Claude Code." " 1 Use Claude Code · in use"
  at agent-codex "${L} 8 8 2" "Codex" "Codex · command codex" "7 things differ for a Product on Codex:" "Codex reports tokens, not dollars." " 1 Use Codex"
  at agent-antigravity "${L} 8 8 3" "Antigravity" "Antigravity · command agy" "5 things differ for a Product on Antigravity:" " 1 Use Antigravity"
  at agent-command "${L} 8 8 4" "Set the command" "one program's name" "Enter"
  # Another tool in use, read on Quill, which the kernel was given set to Codex with the stand-in as its
  # command. No walk changes the setting: the walks run side by side on one kernel, and a tool picked by one
  # would be started by another's `c`. Picking, the command typed and the way back are proven by the tests
  # (kernel/crates/tui/tests/page_configure.rs), each on a kernel of its own.
  at agent-other "${Q} 8" "Configure" " 8 Coding agent · Codex"
  at agent-other-list "${Q} 8 8" "Coding agent" "Codex · command" "It takes hold at the next session started." " 1 Claude Code" " 2 Codex · in use" " 3 Antigravity" " 4 Set the command" " 5 Back to Provost's default"
  at agent-other-choice "${Q} 8 8 2" "Codex" "7 things differ for a Product on Codex:" " 1 Use Codex · in use"
  at agent-other-named "${Q} 5" "Runs and sessions" " 2 Your Codex sessions" "c Codex"
  at agent-other-sessions "${Q} 5 2" "Your Codex sessions" "No Codex session of yours is open here."
  at product-settings "${L} 9" "Settings" " 1 Provost Agent" " 2 History" " 3 The report" " 4 Documents" " 5 Variations" " 6 DEV" " 7 From outside" " 9 Record · up to change "
  at product-record "${L} 9 9" "Record" "Record: stored on the remote up to"
  at product-says "${L} 9 1" "Provost Agent" "What was said about Lantern, newest first."
  at product-said "${L} 9 1 1" "What was said" "You · " "always say the day a Release is due" "Provost · "
  at history "${L} 9 2" "History" "Every change, newest first"
  at history-changes "${L} 9 2 2" "Changes"
  at history-change "${L} 9 2 2 1" "" "Changes > Change " "Things"
  at report "${L} 9 3" "The report" "Copy"
  at documents "${L} 9 4" "Documents"
  at document "${L} 9 4 1" "Vision"
  at variations "${L} 9 5" "Variations" "Main line" "a New"
  at variations-compare "${L} 9 5 1" "Compare"
  at variation "${L} 9 5 3" "A" "Put it in view"
  at dev "${L} 9 6" "DEV" "See it on DEV"
  at dev-address "${L} 9 6 1" "See it on DEV" "Open it in Chrome" "Copy the address"
  at outside "${L} 9 7" "From outside" "Give it to Provost" "What was given"
  at outside-given "${L} 9 7 2" "What was given"
  at product-pause-or-resume "${L} r" "Resume" " 1 Yes, " " 2 No"
  # A Product brought in, and what Provost made of it.
  at thimble "${T}" "himble" "1 to confirm" " 9 Settings · to confirm"
  at thimble-settings "${T} 9" "Settings" " 8 What Provost made of it · to confirm"
  at brought "${T} 9 8" "What Provost made of it" "for you to confirm"
  at quill "${Q}" "Quill"

  # Typing to Provost: Tab, his words, Enter; the reply on its own screen; Esc back to the menu he was on.
  keys "${L}"
  waits_last "Lantern" || missing "typing: Lantern did not open"
  keys Tab
  typed "dim it over ten minutes, not at once"
  shot typing menu "About Lantern" "> dim it over ten minutes, not at once" "Enter send" "Esc keep, leave"
  keys Enter
  waits_last "Provost Agent" || missing "the reply: line 1 does not end with \"Provost Agent\""
  shot reply menu "You · " "dim it over ten minutes, not at once" "Provost · " "Esc back"
  keys Escape
  waits_last "Lantern" || missing "the reply: Esc did not return to the menu he was on; line 1 is \"$(line_one)\""

  # A coding agent session (the stand-in's) by `c`: one line of the TUI, every other row and every key the session's.
  keys c
  if waits "Ctrl+] leaves" 30; then
    waits "stand-in agent: session" 30 || missing "the session: the stand-in never spoke"
    typed "hello q 9"
    keys Enter
    shot session-inside session "Ctrl+] leaves" "you typed: hello q 9"
    keys "C-]"
    shot session-menu menu "The session is still open." "Type in it" "Read its screen" "End it"
    keys 2
    waits_last "Its screen" || missing "the session's screen did not open"
    shot session-read menu "you typed: hello q 9"
    keys Escape
    waits "The session is still open." || true
    # Ended by its number, after its confirm.
    keys "$(digit_of "End it")"
    shot session-end menu " 1 Yes, end it" " 2 No"
    keys 1
    shot session-ended menu "This session has ended."
  else
    missing "the session: c did not open one; line 1 is \"$(line_one)\""
  fi
  home session

  # `q` leaves at once: this TUI joined a Provost started by hand, and stops nothing.
  keys q
  waits "Provost is still running at ${ORIGIN}" 20 || missing "leaving: \"Provost is still running at ${ORIGIN}\" was not said"
  # The address is whole on one line, at any width: it can be opened by Ctrl+click.
  screen | grep -qF -- "${ORIGIN}" || missing "leaving: the address was folded in two"
  waits "left with 0" 10 || missing "leaving: the program did not end with 0"
  t kill-session -t "${VIEW}" 2>/dev/null || true
  say "  ${size} ${mode}: ${COUNT} screens in ${SHOTS}"
}

# ---- the colour question ----

colour_question() {
  local file="${OUT}/colour-question.txt" probe="${SCRATCH}/probe.py"
  cat > "${probe}" <<'PROBE'
import os, select, sys, termios, tty
out = sys.argv[1]
fd = os.open("/dev/tty", os.O_RDWR)
kept = termios.tcgetattr(fd)
tty.setraw(fd)
os.write(fd, b"\x1b]11;?\x1b\\\x1b[c")
got = b""
try:
    while select.select([fd], [], [], 1.0)[0]:
        got += os.read(fd, 256)
        if got.rstrip().endswith(b"c") and b"\x1b[?" in got:
            break
finally:
    termios.tcsetattr(fd, termios.TCSADRAIN, kept)
open(out, "w").write(repr(got) + "\n")
PROBE
  {
    printf 'What the terminal answers to "ESC ] 11 ; ? ESC \\" (its ground colour) and then "ESC [ c" (device attributes),\n'
    printf 'read for one second, in a pane of %s:\n\n' "$(tmux -V)"
  } > "${file}"
  # No client attached.
  t new-session -d -s probe-detached -x 80 -y 24 "python3 '${probe}' '${SCRATCH}/probe-detached.txt'; sleep 5"
  for _ in $(seq 1 30); do [ -s "${SCRATCH}/probe-detached.txt" ] && break; sleep 0.2; done
  printf 'no client attached:  %s\n' "$(cat "${SCRATCH}/probe-detached.txt" 2>/dev/null || echo 'no answer was written')" >> "${file}"
  t kill-session -t probe-detached 2>/dev/null || true
  # A client attached: the client's own terminal is a pane of a second tmux server, which answers as tmux does.
  t new-session -d -s probe-attached -x 80 -y 24 "sleep 2; python3 '${probe}' '${SCRATCH}/probe-attached.txt'; sleep 5"
  to new-session -d -s outer -x 80 -y 24 "env -u TMUX tmux -L '${TMUX_NAME}' -f /dev/null attach -t probe-attached"
  for _ in $(seq 1 40); do [ -s "${SCRATCH}/probe-attached.txt" ] && break; sleep 0.2; done
  printf 'a client attached:   %s\n' "$(cat "${SCRATCH}/probe-attached.txt" 2>/dev/null || echo 'no answer was written')" >> "${file}"
  printf '\n(The attached client is itself a pane of a second tmux server: a terminal that answers as tmux does.\nWith no answer to the colour the TUI is dark; PROVOST_TUI_MODE=light or dark settles it.)\n' >> "${file}"
  to kill-server 2>/dev/null || true
  t kill-session -t probe-attached 2>/dev/null || true
  say "  the colour question: ${file}"
}

# ---- the one command ----

walk_one() {
  local port origin_one
  port="$(free_port)"
  origin_one="http://127.0.0.1:${port}"
  ORIGIN="${origin_one}"
  JAR="${SCRATCH}/one/cookies.txt"
  SHOTS="${OUT}/one-command"
  WHERE="one command: "
  COUNT=0
  VIEW="one"
  mkdir -p "${SHOTS}" "${SCRATCH}/one"
  local settings="PROVOST_HOME='${ONE_HOME}' PROVOST_PORT='${port}' PROVOST_HUD='${SCRATCH}/hud' PROVOST_AGENT='${STAND_IN}' PROVOST_TZ=UTC PROVOST_STARTS_PER_MINUTE=120 PROVOST_KEEP='${SCRATCH}/one/kept' PROVOST_TUI_MODE=dark"
  # A shell in a pane of 45 by 20, as a person's: the command is typed into it, and its last words are read there.
  local shell_line="env -u PROVOST_URL ${settings} PS1='\$ ' bash --norc --noprofile"
  t new-session -d -s one -x 45 -y 20 "${shell_line}"
  t resize-window -t one -x 45 -y 20 > /dev/null
  local run="'${PROVOST}'"
  [ "${TUI_WALK_SCRIPT:-}" = "1" ] && run="'${ROOT}/provost'"
  alive() { curl --silent --max-time 2 --output /dev/null "${origin_one}/health"; }
  gone_away() { for _ in $(seq 1 100); do alive || return 0; sleep 0.2; done; return 1; }

  say "The one command, at ${origin_one}"
  # The first start: nothing is running; the daemon, the UI and the TUI start, and the web address is shown.
  alive && missing "something already answers at ${origin_one}"
  typed "${run}"; keys Enter
  waits " 9 More" 60 || missing "the first start: the first screen never came"
  shot first-start menu "Products" "Web ${origin_one}" "The browser has no password yet: w" "a New" "w Web" "q leave"
  alive || missing "the first start: the UI does not answer at ${origin_one}"
  keys w
  waits_last "Web" || missing "Web did not open"
  shot web-first-time menu "${origin_one}" "The browser has no password yet." "Copy the address" "Make the link that sets the password"
  keys 2
  waits "/setup?code=" 20 || missing "Web: the link that sets the password was not shown"
  shot web-link menu "/setup?code="
  # The link, read whole from the screen as he would copy it, sets the password.
  local link
  link="$(screen | tr -d '\n' | grep -o 'http://127\.0\.0\.1:[0-9]*/setup?code=[A-Za-z0-9_-]*' | head -n 1)"
  if [ -n "${link}" ]; then set_password "${link}"; else missing "Web: the link could not be read whole from the screen"; fi
  home web
  # Lantern, made by him in the browser's place: one Feature and one Task for the stand-in, five minutes long. Held.
  bare_remote "${SCRATCH}/one/remote.git"
  his /api/limit '{"machine":"here","memory_floor_mb":1,"disk_floor_mb":1}' > /dev/null
  his /api/make "{\"kind\":\"product\",\"name\":\"Lantern\",\"remote\":\"${SCRATCH}/one/remote.git\"}" > /dev/null
  his /api/halt '{"product":"lantern"}' > /dev/null
  his /api/make '{"product":"lantern","kind":"feature","name":"Dim the lamp at dusk"}' > /dev/null
  his /api/make '{"product":"lantern","kind":"task","name":"Dim over ten minutes","text":"Make one small file. fake: busy 300","features":["FEA-1"]}' > /dev/null
  # The password was set while the TUI was open: it goes on with no sign-in screen, and shows Lantern.
  waits "Lantern" 20 || missing "after the password was set, the TUI did not go on to show Lantern"
  has "Sign in" && missing "after the password was set, the TUI asked for a sign-in"
  shot after-password menu "Products" "Lantern"

  # Leaving with nothing running: everything stops.
  keys q
  waits "Provost stopped." 70 || missing "leaving with nothing running: \"Provost stopped.\" was not said"
  shot left-nothing-running menu "Stopping Provost" "Provost stopped."
  gone_away || missing "leaving with nothing running: the UI still answers at ${origin_one}"
  pgrep -f "${ONE_HOME}" >/dev/null 2>&1 && missing "leaving with nothing running: a process of that home is still there"

  # Started again: Lantern is there. It is resumed by `r` and its confirm, and the stand-in is at work.
  keys C-l
  typed "${run}"; keys Enter
  waits " 9 More" 60 || missing "the second start: the first screen never came"
  waits "Lantern" 20 || missing "the second start: Lantern is not there"
  shot second-start menu "Products" "Lantern" "Web ${origin_one}"
  keys "$(digit_of Lantern)"
  waits_last "Lantern" || missing "Lantern did not open"
  shot product-paused menu "halted · " "r Resume"
  keys r
  shot resume-asks menu " 1 Yes, " " 2 No"
  keys 1
  waits "u Pause" 30 || missing "Lantern was not resumed"
  waits "1 running" 60 || missing "the stand-in never came to work"
  shot product-at-work menu "u Pause" "h Halt" "1 running"
  # The run at work, by numbers: 5 Runs and sessions, 1 Runs, its row; then what it ran, followed to its end.
  keys 5
  waits_last "Runs and sessions" || missing "Runs and sessions did not open"
  shot runs-and-sessions menu " 1 Runs" " 2 Your Claude Code sessions"
  keys 1
  waits_last "Runs" || missing "Runs did not open"
  shot runs menu "RUN-1"
  keys 1
  waits_last "RUN-1" || missing "the run did not open"
  shot run menu "Its agent package" "What it ran" "h Halt"
  keys 2
  waits_last "What it ran" || missing "What it ran did not open"
  shot run-ran menu "sleep 300"
  keys Escape Escape Escape Escape Escape
  waits "1 running" 30 || true
  [ "$(line_one)" = "Products" ] || missing "from the run, five Esc did not come to the first screen; line 1 is \"$(line_one)\""
  shot first-screen-at-work menu "Products" "1 running"

  # A second terminal joins, and leaving it stops nothing.
  VIEW="two"
  t new-session -d -s two -x 45 -y 20 "${shell_line}"
  t resize-window -t two -x 45 -y 20 > /dev/null
  typed "${run}"; keys Enter
  waits " 9 More" 60 || missing "the second terminal: the first screen never came"
  shot second-terminal-joined menu "Products" "Lantern" "1 running"
  keys q
  waits "Provost is still running at ${origin_one}" 20 || missing "the second terminal: \"Provost is still running at ${origin_one}\" was not said"
  screen | grep -qF -- "${origin_one}" || missing "the second terminal: the address was folded in two"
  shot second-terminal-left menu "Provost is still running at"
  alive || missing "the second terminal left, and Provost stopped"
  t kill-session -t two 2>/dev/null || true
  VIEW="one"

  # Leaving with work running: it asks. Stay, and Esc, stay.
  keys q
  waits_last "Leave" || missing "leaving with work running did not ask"
  shot leave-asks menu "1 agent is working." " 1 Stop the work and leave" "it goes on at the next start" " 2 Keep Provost running in the background" " 3 Stay" "Esc stay"
  keys 3
  waits " 9 More" 10 || missing "Stay did not return to the first screen"
  [ "$(line_one)" = "Products" ] || missing "Stay: line 1 is \"$(line_one)\""
  keys q
  waits_last "Leave" || missing "leaving asked only once"
  keys Escape
  waits " 9 More" 10 || missing "Esc on the Leave question did not stay"
  alive || missing "after Stay, Provost is not answering"
  # Keep: the TUI goes, Provost and the work stay.
  keys q
  waits_last "Leave" || true
  keys 2
  waits "Type ./provost to come back." 20 || missing "Keep: the last words were not said"
  shot kept-running menu "Provost is still running at" "Type ./provost to come back."
  alive || missing "Keep: Provost stopped"
  [ -n "$(read_his '/api/runs?product=lantern' | pick 'v.runs.some(r => r.state === "running") ? "yes" : null')" ] || missing "Keep: the work did not stay running"

  # Coming back: it says Provost was left running; leaving now asks again, and Stop ends the work and Provost.
  keys C-l
  typed "${run}"; keys Enter
  waits " 9 More" 60 || missing "coming back: the first screen never came"
  shot came-back menu "Provost was left running since" "Lantern"
  keys q
  waits_last "Leave" || missing "coming back: leaving did not ask"
  keys 1
  waits "Provost stopped." 70 || missing "Stop: \"Provost stopped.\" was not said"
  shot stopped-with-work menu "Stopping Provost" "Provost stopped."
  gone_away || missing "Stop: the UI still answers at ${origin_one}"
  sleep 1
  pgrep -f "${ONE_HOME}" >/dev/null 2>&1 && missing "Stop: a process of that home is still there: $(pgrep -af "${ONE_HOME}" | head -n 3)"
  t kill-session -t one 2>/dev/null || true
  say "  the one command: ${COUNT} screens in ${SHOTS}"
}

# ---- the walk ----

t new-session -d -s keep -x 80 -y 24 "sleep 100000"
t set-option -s escape-time 10 > /dev/null
t set-option -g status off > /dev/null

if [ "${ONLY}" != "one" ]; then
  colour_question
  start_kernel
  say "Walking the menus; the screens go to ${OUT}/<size>-<mode>/"
  PIDS=()
  for size in ${SIZES}; do
    for mode in ${MODES}; do
      ( trap - EXIT INT TERM; walk_menus "${size}" "${mode}" ) &
      PIDS+=("$!")
    done
  done
  for pid in "${PIDS[@]}"; do wait "${pid}"; done
  # The kernel of the menus is stopped before the one command starts its own.
  kill -TERM "${DEV_PID}" 2>/dev/null; wait "${DEV_PID}" 2>/dev/null; DEV_PID=""
  kill -TERM "${KERNEL_PID}" 2>/dev/null; wait "${KERNEL_PID}" 2>/dev/null; KERNEL_PID=""
  for name in $(compgen -e | grep '^PROVOST_' || true); do unset "${name}"; done
fi

if [ "${ONLY}" != "menus" ]; then
  walk_one
fi

if [ -s "${MISSING}" ]; then
  say ""
  say "NOT AS EXPECTED ($(wc -l < "${MISSING}")):"
  sed 's/^/  /' "${MISSING}"
  exit 1
fi
say ""
say "Every screen was as expected: its words there, line 1 its own, no ground colour, no reverse video, Esc back one level at a time."
say "The screens are under ${OUT}"
