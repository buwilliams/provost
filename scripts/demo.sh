#!/usr/bin/env bash
# The demonstration, one command: scripts/demo.sh
#
# Builds the kernel and the HUD, makes a scratch folder holding a home and a
# bare repository as a made-up Product's remote, starts `provost serve` on
# this machine, makes the first sign-in, makes the Product "Lantern" naming
# the remote, makes an agent's token and loads Lantern through `provost load`
# with every time moved by whole days so that its last day is today.
#
# Then the work, with a stand-in for the agent: the kernel is started with
# PROVOST_AGENT naming kernel/fixtures/fake-agent.sh, a shell script that
# behaves as an agent does and reaches no model. Agents work at the Feature:
# the script writes a line for the stand-in into the documents of three
# Features, sets a limit for a stretch away and resumes. The kernel starts
# the main line's one coordinating session, which starts an agent for each
# of the three at once. Each takes its Feature with `provost run start
# --feature` and is handed that Feature's agent package. The one at FEA-9 builds,
# records two Tasks for what it found, lands its pass and asks for "done",
# which is refused while they are open; Provost starts the next session by
# itself, whose pass closes both, makes none, and "done" is taken. The one
# at FEA-14 builds and marks it done. The one at FEA-10 cannot go on: it
# says why in one Task and parks the Feature. Nothing is spent: every cost
# the stand-in reports is a made-up figure.
#
# Then speaking and vetting, still spending nothing (the stand-in also plays
# Provost's own turns of judgement): a made-up DEV page is started on this
# machine (kernel/fixtures/made-up-dev.mjs) and registered as Lantern's DEV;
# the script says, as he would, a correction at a Feature (answered, placed
# as one Task there, which sets the Feature building again and is closed by
# its next pass), a rule that stands, and a question; an
# agent's token raises an ask that holds the work and a choice that runs on
# its default, and the script answers the first as he would; a paste from
# outside the work is kept under 'From outside'; one change is
# vetted; and his window on DEV is opened by hand as the HUD and the frame
# do it (a code traded once, a second trade refused, words sent with the
# thing pointed at).
#
# Then variations, still spending nothing. The scratch repository's main
# carries Lantern's own made-up deploy step (kernel/fixtures/lantern-deploy/dev.sh
# as deploy/dev.sh, with four small files saying where things are on this
# machine): "putting a line on DEV" serves that line's made-up page on a port
# of this machine and nothing more. With the agent's token the script records
# two forms a DEV can take, 'like the main DEV' and 'small, sample data', with
# made-up prices, their source 'made up for the demonstration' and today's
# date. Then, as he would, it starts five variations from words alone: A of
# the Product (left not on DEV), A of the Outcome OUT-3 (not on DEV; a
# Feature is worked on it, so it reads 'ready for you to check'), A and B of the
# Feature FEA-9 (A put on DEV in the small form after the preview with its
# prices, and served on 127.0.0.1:(8793 + its line number); B left not on
# DEV), and A of the Feature FEA-11, which is worked on its own branch and is
# then chosen: the kernel makes the landing Task, the stand-in merges its
# branch into main, and it reads 'landed' with the landing a change to vet.
# The window's flip is proved by hand: opened over A's DEV, its session asks
# for the main line's DEV and is given it, and is refused B, which is not on
# DEV.
#
# Then a Product brought in: a scratch copy of kernel/fixtures/old-shape
# (Thimble, a made-up recipe box in an older shape, with a notes file that
# numbers its own features) is made a git repository under the scratch
# folder and brought in through `make` as the HUD's one box sends it. The
# stand-in studies it, changing no file, and formalizes it; it is left
# awaiting his vetting.
#
# Then, still spending nothing: passes that do not converge, told by hand
# with the agent's token (two passes over FEA-12, the first making one Task
# and the second two), so Leaving names the Feature; Lantern's agents record
# two made-up machines with their prices (one recorded down again, so its
# few seconds up are counted as hosting spend; nothing is started anywhere);
# the way of working is written, read and edited as he would; Provost's
# branch is taken off the scratch remote, so the kernel pushes it again and
# says so at the head of history; and a Feature no stand-in is written
# for is left owed: its sessions settle nothing, and the glance says when
# Provost starts the next one itself.
#
# It then stays in the foreground until interrupted (Ctrl-C or TERM), stops
# every process it started by its pid (the made-up DEVs, the variations'
# among them by the pid files the deploy step wrote; the runner; the kernel)
# and says where the scratch folder is.
#
# Nothing of it touches the real home folder, and nothing is deployed.
# Lantern and Thimble are made up: an invented reading-list app and an
# invented recipe box.
#
# What the made-up prices do to Lantern's figures: the variation left on DEV
# is costed at its form's hour price (4 cents an hour) each hour it is up
# and at its stop, as hosting spend counted under Lantern's caps. And the
# landing is an ordinary loop, reported by the stand-in: Lantern's Pace then
# shows that made-up loop of a few seconds as its last.
#
#   PROVOST_DEMO_PORT    the port to serve on (8791 with none)
#   PROVOST_DEMO_TZ      the zone calendar days and shown times are in (this
#                        machine's own zone with none; UTC if it cannot be told)
#   PROVOST_DEMO_DEV_PORT  the port the made-up DEV page is served on (8792 with none)
#   PROVOST_DEMO_VAR_PORT  the base of the variations' DEV ports: line n's made-up
#                        DEV is served on this number + n, and the lines made are
#                        2 to 6, so five ports, base + 2 to base + 6 (8793 with
#                        none: 8795 to 8799)
#   PROVOST_DEMO_RUNNER  set to 1: a second process, `provost runner`, is
#                        started with a scratch home of its own, so the
#                        Machines page shows two machines

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${PROVOST_DEMO_PORT:-8791}"
# This machine's own zone, so the clock in the corner reads as the one on the wall.
machine_zone() {
  local zone=""
  if [ -r /etc/timezone ]; then zone="$(head -n 1 /etc/timezone | tr -d '[:space:]')"; fi
  if [ -z "${zone}" ] && [ -L /etc/localtime ]; then zone="$(readlink -f /etc/localtime | sed -n 's|^.*/zoneinfo/||p')"; fi
  printf '%s' "${zone:-UTC}"
}
ZONE="${PROVOST_DEMO_TZ:-$(machine_zone)}"
ORIGIN="http://127.0.0.1:${PORT}"
DEV_PORT="${PROVOST_DEMO_DEV_PORT:-8792}"
DEV="http://127.0.0.1:${DEV_PORT}"
PROVOST="${ROOT}/kernel/target/release/provost"
# The stand-in agent: the only program the kernel starts here. It reaches no model.
STAND_IN="${ROOT}/kernel/fixtures/fake-agent.sh"
WITH_RUNNER="${PROVOST_DEMO_RUNNER:-}"
# A variation's made-up DEV is served on this number + its line's number; the demonstration makes lines 2 to 6.
VAR_PORT="${PROVOST_DEMO_VAR_PORT:-8793}"

say() { printf '%s\n' "$*"; }
fail() { printf 'demo: %s\n' "$*" >&2; exit 1; }

[ "${PORT}" != "${DEV_PORT}" ] || fail "the kernel and the made-up DEV need a port each"
case "${VAR_PORT}" in '' | *[!0-9]*) fail "PROVOST_DEMO_VAR_PORT is a port's number" ;; esac
# The arithmetic, said in every message about these ports: the base is not itself used.
VAR_BASE_SAYS="${VAR_PORT} + 2 = $((VAR_PORT + 2)) to ${VAR_PORT} + 6 = $((VAR_PORT + 6))"
for line in 2 3 4 5 6; do
  taken=$((VAR_PORT + line))
  [ "${taken}" != "${PORT}" ] && [ "${taken}" != "${DEV_PORT}" ] || fail "port ${taken} is needed twice. The demonstration uses seven ports: ${PORT} (PROVOST_DEMO_PORT), ${DEV_PORT} (PROVOST_DEMO_DEV_PORT), and PROVOST_DEMO_VAR_PORT plus 2 to plus 6, which is ${VAR_BASE_SAYS}. Set PROVOST_DEMO_VAR_PORT so that those five are free"
  if curl --silent --max-time 2 --output /dev/null "http://127.0.0.1:${taken}/"; then
    fail "something already answers on port ${taken} (a demonstration still running?). The variations' made-up DEVs go on PROVOST_DEMO_VAR_PORT plus 2 to plus 6, which is ${VAR_BASE_SAYS}; stop what answers there, or set PROVOST_DEMO_VAR_PORT so that those five are free"
  fi
done
for tool in cargo node npm git curl; do
  command -v "${tool}" >/dev/null || fail "${tool} is needed and was not found"
done
# The pages are built with tools that need a Node this new; an older one fails with a stack trace, so it is said here.
node -e 'const [major, minor] = process.versions.node.split(".").map(Number); process.exit(major > 22 || (major === 22 && minor >= 12) ? 0 : 1)' \
  || fail "Node $(node --version) is too old to build the pages: Node 22.12 or newer is needed (hud/package.json says which). Install a newer Node and run this again"
if curl --silent --max-time 2 --output /dev/null "${ORIGIN}/health"; then
  fail "something already answers at ${ORIGIN} (a demonstration still running?); stop it, or set PROVOST_DEMO_PORT"
fi
if curl --silent --max-time 2 --output /dev/null "${DEV}/"; then
  fail "something already answers at ${DEV}, where the made-up DEV page goes; stop it, or set PROVOST_DEMO_DEV_PORT"
fi

# The kernel reads its settings from the environment and refuses a name it
# does not know: none is inherited from the shell this was started in.
for name in $(compgen -e | grep '^PROVOST_' || true); do
  case "${name}" in PROVOST_DEMO_PORT | PROVOST_DEMO_TZ | PROVOST_DEMO_RUNNER | PROVOST_DEMO_DEV_PORT | PROVOST_DEMO_VAR_PORT) ;; *) unset "${name}" ;; esac
done

say "Building the kernel ..."
(cd "${ROOT}/kernel" && cargo build --release --quiet)
say "Building the HUD ..."
(
  cd "${ROOT}/hud"
  # The packages are fetched when they are missing or the lock file is newer than they are.
  if [ ! -d node_modules ] || [ package-lock.json -nt node_modules/.package-lock.json ]; then
    npm ci --no-audit --no-fund --silent
  fi
  npm run build --silent >/dev/null
)
[ -f "${ROOT}/hud/dist/index.html" ] || fail "the HUD did not build: no hud/dist/index.html"

SCRATCH="$(mktemp -d -t provost-demo.XXXXXX)"
KERNEL_PID=""
RUNNER_PID=""
DEV_PID=""
# Where Lantern's made-up deploy step writes each variation's DEV down: dev-<line>.pid, .commit, .log.
DEVS="${SCRATCH}/devs"
stop() {
  trap - EXIT INT TERM
  # The variations' made-up DEVs outlive the runs that started them: each is ended by the pid written down for it.
  for pid_file in "${DEVS}"/dev-*.pid; do
    [ -s "${pid_file}" ] || continue
    var_pid="$(cat "${pid_file}")"
    case "${var_pid}" in '' | *[!0-9]*) continue ;; esac
    if kill -0 "${var_pid}" 2>/dev/null; then
      kill -TERM "${var_pid}" 2>/dev/null || true
    fi
  done
  if [ -n "${DEV_PID}" ] && kill -0 "${DEV_PID}" 2>/dev/null; then
    kill -TERM "${DEV_PID}" 2>/dev/null || true
    wait "${DEV_PID}" 2>/dev/null || true
  fi
  if [ -n "${RUNNER_PID}" ] && kill -0 "${RUNNER_PID}" 2>/dev/null; then
    kill -TERM "${RUNNER_PID}" 2>/dev/null || true
    wait "${RUNNER_PID}" 2>/dev/null || true
  fi
  if [ -n "${KERNEL_PID}" ] && kill -0 "${KERNEL_PID}" 2>/dev/null; then
    say ""
    say "Stopping the kernel (it pushes what waits first) ..."
    kill -TERM "${KERNEL_PID}" 2>/dev/null || true
    wait "${KERNEL_PID}" 2>/dev/null || true
  fi
  say "The kernel and the made-up DEVs are stopped. The scratch folder is ${SCRATCH}"
  say "(its home, the bare remote, the made-up existing repository and the kernel's log; remove it when you are done: rm -rf ${SCRATCH})"
}
trap stop EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# What a call answered, by one field; and a key for a change.
field() { node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{let v=JSON.parse(s);for(const k of process.argv[1].split("."))v=v?.[k];if(v===undefined||v===null){console.error("demo: no "+process.argv[1]+" in: "+s);process.exit(1)}console.log(v)})' "$1"; }
key() { node -e 'console.log(crypto.randomUUID())'; }

# The moment Lantern's figures were worked at, and how many whole days move it to today.
FIXTURE="${ROOT}/kernel/fixtures/lantern.json"
DAYS="$(node -e 'const f=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"));console.log(Math.floor((Date.now()-f.t0_ms)/86400000))' "${FIXTURE}")"
moved_s() { echo $(( ($1 + DAYS * 86400000) / 1000 )); }

# The remote: a bare repository with a first commit on main, and one commit
# for each loop that landed, dated when it landed, so the kernel's own fetch
# finds each landing on main.
REMOTE="${SCRATCH}/remote.git"
WORK="${SCRATCH}/remote-work"
as_made_up() { git -C "${WORK}" -c user.name="Made Up" -c user.email="made-up" -c commit.gpgsign=false "$@"; }
git init --quiet --bare --initial-branch=main "${REMOTE}"
git init --quiet --initial-branch=main "${WORK}"
printf 'Lantern: a made-up reading-list app. This is where its code would be.\n' > "${WORK}/README"
as_made_up add README
as_made_up commit --quiet -m "A first commit"
COMMITS=""
while read -r loop landed_ms; do
  printf '%s landed\n' "${loop}" >> "${WORK}/README"
  as_made_up add README
  GIT_AUTHOR_DATE="@$(moved_s "${landed_ms}") +0000" GIT_COMMITTER_DATE="@$(moved_s "${landed_ms}") +0000" as_made_up commit --quiet -m "${loop} lands"
  COMMITS="${COMMITS}${loop}=$(as_made_up rev-parse HEAD) "
done < <(node -e 'const f=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"));for(const i of f.items)if(i.act==="loop_land")console.log(i.loop,i.happened_ms)' "${FIXTURE}")
# Lantern's own made-up deploy step, on main before any line of work is made from it: `deploy/dev.sh up <line>`
# serves that line's made-up page on 127.0.0.1:(base + line) and writes its pid down. Nothing is deployed anywhere.
mkdir -p "${WORK}/deploy" "${DEVS}"
cp "${ROOT}/kernel/fixtures/lantern-deploy/dev.sh" "${WORK}/deploy/dev.sh"
printf '%s\n' "${VAR_PORT}" > "${WORK}/deploy/base-port"
printf '%s\n' "${ROOT}/kernel/fixtures/made-up-dev.mjs" > "${WORK}/deploy/dev-program"
printf '%s\n' "${DEVS}" > "${WORK}/deploy/pid-folder"
printf '%s\n' "${ORIGIN}" > "${WORK}/deploy/provost"
printf 'FEA-9\n' > "${WORK}/deploy/mark"
as_made_up add deploy
as_made_up commit --quiet -m "The made-up deploy step"
as_made_up push --quiet "${REMOTE}" main

# The demonstration's own names are not settings of the kernel, which refuses a name it does not know.
export -n PROVOST_DEMO_PORT PROVOST_DEMO_TZ PROVOST_DEMO_RUNNER PROVOST_DEMO_DEV_PORT PROVOST_DEMO_VAR_PORT
[ -x "${STAND_IN}" ] || fail "the stand-in agent is not at ${STAND_IN}"
# Set before the kernel starts: with no such setting it would start the real agent tool.
export PROVOST_AGENT="${STAND_IN}"
export PROVOST_HOME="${SCRATCH}/home"
export PROVOST_PORT="${PORT}"
export PROVOST_HUD="${ROOT}/hud/dist"
export PROVOST_TZ="${ZONE}"
# The made-up DEV is asked which commit it serves every two seconds, so the pages follow it as he watches.
export PROVOST_DEV_SECONDS=2
# A limit on starts a minute, where there is none unless he sets one: the demonstration makes a dozen short runs one after another.
export PROVOST_STARTS_PER_MINUTE=30

say "Starting the kernel at ${ORIGIN} ..."
# In a session of its own where that can be done, so Ctrl-C reaches it once, through this script.
if command -v setsid >/dev/null; then
  setsid "${PROVOST}" serve > "${SCRATCH}/kernel.log" 2>&1 &
else
  "${PROVOST}" serve > "${SCRATCH}/kernel.log" 2>&1 &
fi
KERNEL_PID=$!
for _ in $(seq 1 100); do
  curl --silent --max-time 2 --output /dev/null "${ORIGIN}/health" && break
  kill -0 "${KERNEL_PID}" 2>/dev/null || fail "the kernel did not start: $(cat "${SCRATCH}/kernel.log")"
  sleep 0.1
done
curl --silent --max-time 2 --output /dev/null "${ORIGIN}/health" || fail "the kernel did not answer: $(cat "${SCRATCH}/kernel.log")"
# Something answered: it must be this kernel, not another program that holds the port while this one died.
kill -0 "${KERNEL_PID}" 2>/dev/null || fail "the kernel started here did not stay up (is the port taken?): $(cat "${SCRATCH}/kernel.log")"

# The first sign-in, as he would make it: the one-time link, then the page's form.
LINK="$("${PROVOST}" setup | head -n 1)"
CODE="${LINK##*code=}"
PASSWORD="lantern-$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')"
JAR="${SCRATCH}/cookies.txt"
went="$(curl --silent --output /dev/null --write-out '%{http_code} %{redirect_url}' --cookie-jar "${JAR}" -H "Origin: ${ORIGIN}" \
  --data-urlencode "code=${CODE}" --data-urlencode "password=${PASSWORD}" --data-urlencode "again=${PASSWORD}" "${ORIGIN}/setup")"
[ "${went}" = "303 ${ORIGIN}/" ] || fail "the password could not be set: ${went}"

# A change of his, as a page of the HUD sends it: the cookie, the origin, a fresh key.
his() {
  curl --silent --show-error --cookie "${JAR}" -H "Origin: ${ORIGIN}" -H "Content-Type: application/json" -H "Idempotency-Key: $(key)" --data "$2" "${ORIGIN}$1"
}

PRODUCT="$(his /api/make "$(node -e 'const f=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"));console.log(JSON.stringify({kind:"product",name:f.product.name,text:f.product.text,remote:process.argv[2]}))' "${FIXTURE}" "${REMOTE}")" | field product.id)"
TOKEN="$(his /api/token "{\"act\":\"make\",\"kind\":\"agent\",\"product\":\"${PRODUCT}\",\"name\":\"the demonstration\"}" | field secret)"
# Held by him from the start: a Feature that is not done is work owed, and Provost would start a session for Lantern
# as soon as it is loaded. His resume below starts the work, once the script has written what the stand-in works from.
his /api/halt "{\"product\":\"${PRODUCT}\"}" > /dev/null

# Lantern, with every time moved by the same whole days and each landing's commit made real.
LOAD="${SCRATCH}/lantern-load.json"
node -e '
const fs = require("fs");
const [fixture, out, product, days, commits] = process.argv.slice(1);
const by = Number(days), DAY = 86400000;
const commit = Object.fromEntries(commits.trim().split(" ").map(pair => pair.split("=")));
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
const items = moved(JSON.parse(fs.readFileSync(fixture, "utf8")).items);
for (const item of items) if (item.act === "loop_land") item.commit = commit[item.loop];
fs.writeFileSync(out, JSON.stringify({ product, items, cause: "brought in: the made-up Product as it stands" }));
' "${FIXTURE}" "${LOAD}" "${PRODUCT}" "${DAYS}" "${COMMITS}"

export PROVOST_URL="${ORIGIN}"
export PROVOST_KEEP="${SCRATCH}/kept"
loaded="$(PROVOST_TOKEN="${TOKEN}" "${PROVOST}" load --json "@${LOAD}" | tail -n 1)"
case "${loaded}" in "ok load change "*) ;; *) fail "Lantern did not load: ${loaded}" ;; esac

# The record reaches the remote within ten seconds; the glance then says so.
for _ in $(seq 1 40); do
  state="$(curl --silent --cookie "${JAR}" "${ORIGIN}/api/place?product=${PRODUCT}" | field frame.banner.record.state)"
  [ "${state}" = "stored" ] && break
  sleep 0.5
done

# ---- one run, by the stand-in agent ----

read_his() { curl --silent --show-error --cookie "${JAR}" "${ORIGIN}$1"; }
# The runs of Lantern, as "<id> <kind> <state> <task or ->" a line, oldest first.
runs_now() {
  read_his "/api/runs?product=${PRODUCT}&limit=200" | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{for(const r of JSON.parse(s).runs.reverse())console.log(r.id,r.kind,r.state,r.task?r.task.id:"-")})'
}

# A second machine, if asked for: the same binary as `provost runner`, in a home of its own.
if [ "${WITH_RUNNER}" = "1" ]; then
  RUNNER_TOKEN="$(his /api/token '{"act":"make","kind":"runner","name":"the loft"}' | field secret)"
  PROVOST_HOME="${SCRATCH}/loft-home" PROVOST_URL="${ORIGIN}" PROVOST_TOKEN="${RUNNER_TOKEN}" PROVOST_AGENT="${STAND_IN}" \
    "${PROVOST}" runner > "${SCRATCH}/runner.log" 2>&1 &
  RUNNER_PID=$!
fi

say "Three Features of Lantern worked at once by the stand-in agent (no model is called) ..."
# Spent, before any run says a cost.
SPENT_BEFORE="$(read_his "/api/place?product=${PRODUCT}" | field frame.banner.spent.total_cents)"
# His limit for a stretch away: twenty dollars, counted from what the sessions really cost;
# the stand-in's made-up costs are cents.
his /api/limit "{\"product\":\"${PRODUCT}\",\"cents\":2000}" > /dev/null
# One value out of a read, by a small expression over the answer `v`; nothing printed where there is none.
pick() { node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const v=JSON.parse(s);const out=eval(process.argv[1]);if(out!==undefined&&out!==null)console.log(out)})' "$1"; }
# Waits, at most a minute, until a read answers something for the expression; prints it.
until_read() {
  local path="$1" expression="$2" found=""
  for _ in $(seq 1 120); do
    found="$(read_his "${path}" | pick "${expression}")"
    if [ -n "${found}" ]; then printf '%s\n' "${found}"; return 0; fi
    sleep 0.5
  done
  fail "waited a minute at ${path} for: ${expression}; the runs: $(runs_now | tr '\n' ';') the kernel said: $(tail -n 5 "${SCRATCH}/kernel.log")"
}
# A line for the stand-in, added to a Feature's document as he would edit it (a line of work, where it is a variation's).
written_for() {
  local feature="$1" marker="$2" line="${3:-1}"
  his /api/spec/write "$(read_his "/api/spec/read?product=${PRODUCT}&name=features/${feature}.md&line=${line}" | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const [product, feature, marker, line] = process.argv.slice(1); const doc = (JSON.parse(s).doc) || null; const made = { product, name: "features/" + feature + ".md", line: Number(line), text: (doc && doc.text ? doc.text.trimEnd() + "\n\n" : "# " + feature + "\n\n") + "For the stand-in agent: " + marker + "\n" }; if (doc && doc.revision) made.revision = doc.revision; console.log(JSON.stringify(made))})' "${PRODUCT}" "${feature}" "${marker}" "${line}")" | field change > /dev/null
}
# One Task of his on FEA-9, a note of what is owed there: the first pass closes it.
TASK="$(his /api/make "{\"product\":\"${PRODUCT}\",\"kind\":\"task\",\"name\":\"Show a follower the newest page first\",\"text\":\"The newest page is listed last today. It should be first.\",\"features\":[\"FEA-9\"]}" | field id)"
written_for FEA-9 'fake: two'
written_for FEA-14 'fake: work'
written_for FEA-10 'fake: cannot'
his /api/resume "{\"product\":\"${PRODUCT}\"}" > /dev/null

# Waits until a Feature reads as a status, then until every run has ended, and that is still so a moment later.
feature_is() {
  until_read "/api/place?product=${PRODUCT}&thing=$1${3:+&line=$3}" "v.page.thing.status === '$2' ? 'yes' : null" > /dev/null
}
all_ended() {
  local now=""
  for _ in $(seq 1 120); do
    now="$(runs_now)"
    if ! printf '%s\n' "${now}" | grep -Eqv ' (finished|stopped|failed) '; then
      sleep 1
      [ "$(runs_now)" = "${now}" ] && return 0
    fi
    sleep 0.5
  done
  fail "the runs did not all end within a minute: $(runs_now | tr '\n' ';') the kernel said: $(tail -n 5 "${SCRATCH}/kernel.log")"
}
# Waits until a Task is finished and the runs have ended. Sets RUN to the session whose agent closed it:
# the newest coordinating session then.
run_of() {
  until_read "/api/place?product=${PRODUCT}&thing=$1${2:+&line=$2}" "v.page.thing.state === 'finished' ? 'yes' : null" > /dev/null
  all_ended
  RUN="$(runs_now | awk '$2 == "coordinating" { print $1 }' | tail -n 1)"
}
# The three at once: FEA-14 is done, FEA-10 is parked with why, and FEA-9 is refused "done" until its second pass.
feature_is FEA-14 done
feature_is FEA-10 parked
feature_is FEA-9 done
all_ended
FIRST_RUN="$(runs_now | awk '$2 == "coordinating" { print $1 }' | head -n 1)"
SECOND_RUN="$(runs_now | awk '$2 == "coordinating" { print $1 }' | sed -n 2p)"
HOW="$(read_his "/api/run?product=${PRODUCT}&run=${FIRST_RUN}" | field run.end.how)"
AT_ONCE="$(read_his "/api/run?product=${PRODUCT}&run=${FIRST_RUN}&limit=2000" | pick "(e => e ? e.text : null)(v.events.find(e => /^My helpers worked .* at once/.test(e.text || '')))")"
REFUSED="$(read_his "/api/run?product=${PRODUCT}&run=${FIRST_RUN}&limit=2000" | pick "(i => i >= 0 && v.events[i + 1] && v.events[i + 1].ok === false ? 'refused' : null)(v.events.findIndex(e => (e.text || '').includes('feature status --feature FEA-9 --to done')))")"
[ "${REFUSED}" = "refused" ] || fail "FEA-9 was not refused \"done\" while its Tasks were open, in ${FIRST_RUN}"
PASSES="$(read_his "/api/place?product=${PRODUCT}&thing=FEA-9" | pick "(p => p.slice(-2).map(l => l.id + ' made ' + l.tasks_made).join(', then '))(v.page.passes)")"
WHY_PARKED="$(read_his "/api/place?product=${PRODUCT}&thing=FEA-10" | pick "(t => t ? t.id + ' \"' + t.name + '\"' : null)(v.page.tasks.find(t => t.open && t.name.startsWith('Cannot go on')))")"
LANDED="$(git -C "${REMOTE}" log -1 --format='%h %s, by "%cn"' main)"
TASK_STATE="$(read_his "/api/place?product=${PRODUCT}&thing=${TASK}" | field page.thing.state)"
TURNS="$(runs_now | grep -c ' coordinating ' || true)"
dollars() { node -e 'console.log("$"+(Number(process.argv[1])/100).toFixed(2))' "$1"; }

# ---- speaking and vetting, by the stand-in agent: nothing is spent ----

say "Speaking and vetting on Lantern, with the stand-in as Provost's turn (no model is called) ..."
# His words, as the right rail sends them: the text, the level. Prints the SAY's id.
his_words() {
  his /api/say "$(node -e 'console.log(JSON.stringify({product:process.argv[1],text:process.argv[2],about:process.argv[3],at:process.argv[3]}))' "${PRODUCT}" "$1" "$2")" | field id
}
# Provost's reply to a SAY, once it has come: one field of the first reply.
reply_of() {
  until_read "/api/conversation?product=${PRODUCT}" "(r => r && r[\"$2\"] && (typeof r[\"$2\"] === 'object' ? r[\"$2\"].id : r[\"$2\"]))((v.says.find(s => s.id === '$1') || {replies: []}).replies[0])"
}

# The made-up DEV: a small product page of Lantern's, and /version, which answers the commit a file names.
# It begins one commit behind the remote's main, so the run's commit is "not on DEV yet".
DEV_SERVES="${SCRATCH}/dev-serves"
git -C "${REMOTE}" rev-parse main~1 > "${DEV_SERVES}"
node "${ROOT}/kernel/fixtures/made-up-dev.mjs" --port "${DEV_PORT}" --provost "${ORIGIN}" --commit-file "${DEV_SERVES}" --task "${TASK}" > "${SCRATCH}/dev.log" 2>&1 &
DEV_PID=$!
for _ in $(seq 1 50); do
  curl --silent --max-time 2 --output /dev/null "${DEV}/version" && break
  kill -0 "${DEV_PID}" 2>/dev/null || fail "the made-up DEV did not start: $(cat "${SCRATCH}/dev.log")"
  sleep 0.1
done
his /api/change "{\"product\":\"${PRODUCT}\",\"thing\":\"${PRODUCT}\",\"dev_address\":\"${DEV}\"}" | field change > /dev/null

# What changed: the first run's commit is not on DEV yet; then DEV serves it, and the same row says so.
FIRST_COMMIT="$(git -C "${REMOTE}" rev-parse main)"
commit_dev="(v.groups[0].changes.find(c => c.commit && c.commit.name === '${FIRST_COMMIT}') || {}).dev"
CHANGE="$(until_read "/api/changed?product=${PRODUCT}" "(v.groups[0].changes.find(c => c.commit && c.commit.name === '${FIRST_COMMIT}') || {}).id")"
until_read "/api/changed?product=${PRODUCT}" "${commit_dev} === 'not_on_dev' ? 'yes' : null" > /dev/null
printf '%s\n' "${FIRST_COMMIT}" > "${DEV_SERVES}"
until_read "/api/changed?product=${PRODUCT}" "${commit_dev} === 'on_dev' ? 'yes' : null" > /dev/null

# Something that stands, then a correction at a Feature (one Task there, which sets FEA-9 building again; the agent
# that takes the Feature is handed what stands), then a question.
SAY_STANDS="$(his_words 'From now on, never ship a red button.' "${PRODUCT}")"
reply_of "${SAY_STANDS}" text > /dev/null
STANDS="$(until_read "/api/configure?product=${PRODUCT}" "(v.stands[0] || {}).id")"
SAY_FIX="$(his_words 'Put the newest page first in the list, not second.' FEA-9)"
FIX_REPLY="$(reply_of "${SAY_FIX}" text)"
FIX_TASK="$(reply_of "${SAY_FIX}" placed)"
run_of "${FIX_TASK}"
FIX_RUN="${RUN}"
STANDS_LINE="$(read_his "/api/run?product=${PRODUCT}&run=${FIX_RUN}&limit=2000" | pick "(e => e ? e.text.split('\\n').find(line => line.includes('${STANDS}')) : null)(v.events.find(e => (e.text || '').includes('${STANDS}')))")"
[ -n "${STANDS_LINE}" ] || STANDS_LINE="$(read_his "/api/run?product=${PRODUCT}&run=${FIX_RUN}" | pick "v.package.text.split('\\n').find(line => line.includes('${STANDS}'))")"
[ -n "${STANDS_LINE}" ] || fail "what stands (${STANDS}) is not in what ${FIX_RUN} or its agent was handed"
SAY_ASK="$(his_words 'Is the reading list on DEV yet?' "${PRODUCT}")"
ASK_REPLY="$(reply_of "${SAY_ASK}" text)"
# Something from outside the work, pasted as he would on the Menu's 'From outside': kept word for word, nothing changed.
SAY_OUTSIDE="$(his /api/say "$(node -e 'console.log(JSON.stringify({product:process.argv[1],text:"Feedback from a reader:\nThe list is hard to read at night.",outside:true}))' "${PRODUCT}")" | field id)"
OUTSIDE_REPLY="$(reply_of "${SAY_OUTSIDE}" text)"
# The second run's commit is newer than what DEV serves: it stays "not on DEV yet" for him to see.
SECOND_COMMIT="$(git -C "${REMOTE}" rev-parse main)"
until_read "/api/changed?product=${PRODUCT}" "(v.groups[0].changes.find(c => c.commit && c.commit.name === '${SECOND_COMMIT}') || {}).dev === 'not_on_dev' ? 'yes' : null" > /dev/null

# What needs him: an agent raises a choice that runs on its default, and a key only he can give, which holds.
agents() { PROVOST_TOKEN="${TOKEN}" "${PROVOST}" "$@"; }
answer_id() { sed '$d' | field id; }
HOLDING_BEFORE="$(read_his "/api/needs?product=${PRODUCT}" | field frame.banner.needs.holding)"
ASK_CHOICE="$(agents ask raise --product "${PRODUCT}" --holds false --kind choice --question 'Sort by title or by date added?' --default 'By date added' --thing FEA-9 | answer_id)"
ASK_KEY="$(agents ask raise --product "${PRODUCT}" --holds true --kind secrets --question 'A key for the made-up mail sender' --secret MAIL_KEY --thing FEA-12 | answer_id)"
HOLDING_ASKED="$(read_his "/api/needs?product=${PRODUCT}" | field frame.banner.needs.holding)"
# He answers the first that holds the work, Lantern's own: the Release with no dates is given its dates.
ASK_DATES="$(read_his "/api/needs?product=${PRODUCT}" | pick "(v.asks.find(a => a.kind === 'dates' && a.state === 'open') || {}).id")"
ASK_DATES_AT="$(read_his "/api/needs?product=${PRODUCT}" | pick "(v.asks.find(a => a.id === '${ASK_DATES}').thing || {}).id")"
ASK_DATES_Q="$(read_his "/api/needs?product=${PRODUCT}" | pick "v.asks.find(a => a.id === '${ASK_DATES}').question")"
day_from_now() { node -e 'console.log(new Date(Date.now()+Number(process.argv[1])*86400000).toISOString().slice(0,10))' "$1"; }
his /api/give "{\"product\":\"${PRODUCT}\",\"what\":\"date\",\"release\":\"${ASK_DATES_AT}\",\"starts\":\"$(day_from_now 30)\",\"due\":\"$(day_from_now 60)\",\"ask\":\"${ASK_DATES}\"}" | field change > /dev/null
HOLDING_AFTER="$(read_his "/api/needs?product=${PRODUCT}" | field frame.banner.needs.holding)"

# One change vetted, as he would on the page: the first run's commit, which is on DEV.
his /api/vetted "{\"product\":\"${PRODUCT}\",\"change\":\"${CHANGE}\"}" | field change > /dev/null

# The window's door, by hand: the HUD asks for a one-time address; the frame trades its code once, and then
# says, with its own session and from Provost's own page, what he pointed at on the DEV screen.
WINDOW_AT="$(his /api/window/open "{\"product\":\"${PRODUCT}\"}" | field address)"
WINDOW_CODE="${WINDOW_AT##*#provost=}"
trade() { curl --silent --output "$1" --write-out '%{http_code}' -H "Origin: ${ORIGIN}" -H "Content-Type: application/json" --data "{\"code\":\"${WINDOW_CODE}\"}" "${ORIGIN}/window/session"; }
TRADED="$(trade "${SCRATCH}/window-session.json")"
[ "${TRADED}" = "200" ] || fail "the window's code was not traded: ${TRADED} $(cat "${SCRATCH}/window-session.json")"
TRADED_AGAIN="$(trade /dev/null)"
[ "${TRADED_AGAIN}" = "403" ] || fail "the window's code was traded twice: ${TRADED_AGAIN}"
WINDOW_TOKEN="$(field token < "${SCRATCH}/window-session.json")"
rm -f "${SCRATCH}/window-session.json"
SAY_WINDOW="$(curl --silent --show-error -H "Authorization: Bearer ${WINDOW_TOKEN}" -H "Origin: ${ORIGIN}" -H "Content-Type: application/json" -H "Idempotency-Key: $(key)" \
  --data "{\"product\":\"${PRODUCT}\",\"text\":\"This button should say 'Save a page'.\",\"about\":\"FEA-9\",\"pointed\":{\"screen\":\"/\",\"mark\":\"FEA-9\",\"label\":\"Add a page\",\"text\":\"Add a page\",\"path\":\"main > button#add\"}}" "${ORIGIN}/api/say" | field id)"
WINDOW_REFUSED="$(curl --silent --output /dev/null --write-out '%{http_code}' -H "Authorization: Bearer ${WINDOW_TOKEN}" -H "Origin: ${ORIGIN}" -H "Content-Type: application/json" -H "Idempotency-Key: $(key)" \
  --data "{\"product\":\"${PRODUCT}\"}" "${ORIGIN}/api/halt")"
[ "${WINDOW_REFUSED}" = "403" ] || fail "the window's session was let to halt the work: ${WINDOW_REFUSED}"
WINDOW_SAID="$(until_read "/api/conversation?product=${PRODUCT}&thing=FEA-9" "(s => s && s.from + ', at the screen ' + s.pointed.screen + ', pointing at \"' + s.pointed.label + '\"')(v.says.find(s => s.id === '${SAY_WINDOW}'))")"
reply_of "${SAY_WINDOW}" text > /dev/null
WINDOW_TASK="$(reply_of "${SAY_WINDOW}" placed)"
run_of "${WINDOW_TASK}"
# ---- variations, by the stand-in agent: nothing is spent ----

say "Variations on Lantern, their DEVs, and one chosen and landed (no model is called) ..."
# Waits until every run of a Product has ended, and that is still so a moment later.
settled() {
  local product="$1" now=""
  for _ in $(seq 1 120); do
    now="$(read_his "/api/runs?product=${product}&limit=200" | pick "v.runs.map(r => r.id + ' ' + r.state).join(';')")"
    if ! printf '%s' "${now}" | tr ';' '\n' | grep -Eqv ' (finished|stopped|failed)$'; then
      sleep 1
      [ "$(read_his "/api/runs?product=${product}&limit=200" | pick "v.runs.map(r => r.id + ' ' + r.state).join(';')")" = "${now}" ] && return 0
    fi
    sleep 0.5
  done
  fail "the runs of ${product} did not all end within a minute: ${now}; the kernel said: $(tail -n 5 "${SCRATCH}/kernel.log")"
}
# The row of a line on the page of the thing it is a variation of, by one expression over the row `l`.
line_reads() { printf '(l => l && (%s))(v.page.lines.find(l => l.n === %s))' "$2" "$1"; }

# The forms a DEV can take, recorded by the Product's agents: he is shown them, with their prices, before any press.
TODAY="$(TZ="${ZONE}" date +%F)"
agents change --product "${PRODUCT}" --thing "${PRODUCT}" --dev_forms "$(node -e 'const [source, as_of] = process.argv.slice(1); console.log(JSON.stringify([
  { name: "like the main DEV", text: "The same size as the main DEV, with a copy of its data.", month_cents: 6000, hour_cents: 9, leaves_out: null, source, as_of },
  { name: "small, sample data", text: "One small machine with sample data.", month_cents: 2400, hour_cents: 4, leaves_out: "his own data", source, as_of }]))' 'made up for the demonstration' "${TODAY}")" | tail -n 1 | grep -q '^ok change ' || fail "the forms of DEV were not recorded"

# A variation, started as he would from his words alone ('+ New variation'): the thing it is of, or none for the Product. Prints its line's number.
variation() {
  his /api/make "$(node -e 'const [product, of, words] = process.argv.slice(1); console.log(JSON.stringify(Object.assign({ kind: "variation", product, words }, of ? { of } : {})))' "${PRODUCT}" "$1" "$2")" | field thing.n
}
VAR_PRODUCT="$(variation '' 'Try the reading list as a week planner.')"
VAR_OUTCOME="$(variation OUT-3 'Try keeping the whole shelf offline, not page by page.')"
VAR_FOLD="$(variation FEA-9 'Fold each list to one line')"
VAR_TABLE="$(variation FEA-9 'One table for the whole list')"
VAR_PRESS="$(variation FEA-11 'Keep a page offline with one press.')"
settled "${PRODUCT}"

# His control of DEV. The preview first: the forms with their prices and the room under the cap; nothing is written.
PREVIEW="$(his /api/dev "{\"product\":\"${PRODUCT}\",\"variation\":${VAR_FOLD},\"preview\":true}")"
PREVIEW_FORMS="$(printf '%s' "${PREVIEW}" | pick "v.forms.map(f => '\"' + f.name + '\" ~\$' + (f.month_cents / 100).toFixed(2) + ' a month').join(', ')")"
PREVIEW_ROOM="$(printf '%s' "${PREVIEW}" | field room.cap.room_cents)"
# He presses, picking the small form: Lantern's agents put it there by Lantern's own step, and the kernel sees it up.
his /api/dev "{\"product\":\"${PRODUCT}\",\"variation\":${VAR_FOLD},\"form\":\"small, sample data\"}" | field change > /dev/null
VAR_DEV="$(until_read "/api/place?product=${PRODUCT}&thing=FEA-9" "$(line_reads "${VAR_FOLD}" "l.dev.state === 'on_dev' ? l.dev.address : null")")"
[ "${VAR_DEV}" = "http://127.0.0.1:$((VAR_PORT + VAR_FOLD))" ] || fail "the variation's DEV is at ${VAR_DEV}, not on port $((VAR_PORT + VAR_FOLD))"
curl --silent --max-time 2 "${VAR_DEV}/" | grep -q 'data-provost="FEA-9"' || fail "the variation's made-up DEV page does not answer at ${VAR_DEV}"
settled "${PRODUCT}"

# The window's flip, by hand: opened over A's DEV, its session asks for the same screen on the main line's DEV
# and is given a new one-time code there; B is not on DEV, and is refused (the window dims it).
FLIP_AT="$(his /api/window/open "{\"product\":\"${PRODUCT}\",\"line\":${VAR_FOLD}}" | field address)"
[ "${FLIP_AT%%#provost=*}" = "${VAR_DEV}/" ] || fail "the window on the variation opens at ${FLIP_AT}"
FLIP_TOKEN="$(curl --silent -H "Origin: ${ORIGIN}" -H "Content-Type: application/json" --data "{\"code\":\"${FLIP_AT##*#provost=}\"}" "${ORIGIN}/window/session" | field token)"
flips_to() {
  curl --silent --output "$2" --write-out '%{http_code}' -H "Authorization: Bearer ${FLIP_TOKEN}" -H "Origin: ${ORIGIN}" -H "Content-Type: application/json" -H "Idempotency-Key: $(key)" \
    --data "{\"product\":\"${PRODUCT}\",\"line\":$1}" "${ORIGIN}/api/window/open"
}
FLIPPED="$(flips_to 1 "${SCRATCH}/flip.json")"
[ "${FLIPPED}" = "200" ] || fail "the window was not flipped to the main line's DEV: ${FLIPPED} $(cat "${SCRATCH}/flip.json")"
FLIPPED_TO="$(field address < "${SCRATCH}/flip.json")"
rm -f "${SCRATCH}/flip.json"
[ "${FLIPPED_TO%%#provost=*}" = "${DEV}/" ] || fail "the flip went to ${FLIPPED_TO%%#provost=*}, not to the main line's DEV"
FLIP_REFUSED="$(flips_to "${VAR_TABLE}" /dev/null)"
[ "${FLIP_REFUSED}" = "400" ] || fail "the window was let to flip to a line that is not on DEV: ${FLIP_REFUSED}"

# Two variations work a Feature of their own, each on its own branch: one Task of his on the Feature there, closed by
# the pass of that line's agent. The Outcome's variation is then 'ready for you to check'.
own_task() {
  his /api/make "$(node -e 'const [product, line, feature, name] = process.argv.slice(1); console.log(JSON.stringify({ product, kind: "task", line: Number(line), name, text: "Make one small file. fake: make", features: [feature] }))' "${PRODUCT}" "$1" "$2" "$3")" | field id
}
OUTCOME_TASK="$(own_task "${VAR_OUTCOME}" FEA-11 'Say what is kept, shelf by shelf')"
run_of "${OUTCOME_TASK}" "${VAR_OUTCOME}"
PRESS_TASK="$(own_task "${VAR_PRESS}" FEA-11 'Keep a page with one press')"
run_of "${PRESS_TASK}" "${VAR_PRESS}"
until_read "/api/needs?product=${PRODUCT}" "v.vet.variations.length >= 2 ? 'yes' : null" > /dev/null

# He chooses FEA-11's variation: chosen, not yet landed; the kernel makes one landing Task on the main line, the
# stand-in merges the variation's branch into main, and it reads landed. The landing is a change for him to vet.
LANDING_TASK="$(his /api/main "{\"product\":\"${PRODUCT}\",\"variation\":${VAR_PRESS}}" | field task.id)"
LANDED_COMMIT="$(until_read "/api/place?product=${PRODUCT}&thing=FEA-11" "$(line_reads "${VAR_PRESS}" "l.state === 'landed' ? l.chosen.commit : null")")"
[ "${LANDED_COMMIT}" = "$(git -C "${REMOTE}" rev-parse main)" ] || fail "the landing ${LANDED_COMMIT} is not the remote's main"
until_read "/api/changed?product=${PRODUCT}" "(v.groups[0].changes.find(c => c.commit && c.commit.name === '${LANDED_COMMIT}') || {variation: {}}).variation.act === 'landed' ? 'yes' : null" > /dev/null
settled "${PRODUCT}"
# Chosen, FEA-11's is no longer waiting to be checked; the Outcome's still is.
READY="$(read_his "/api/needs?product=${PRODUCT}" | pick "v.vet.variations.map(r => r.line.letter + ' of ' + r.thing.id).join(', ')")"
VARIATIONS_LIVE="$(read_his /api/place | pick "v.page.products.find(p => p.id === '${PRODUCT}').variations_live")"

# ---- passes that do not converge, told by hand with the agent's token: nothing runs and nothing is spent ----

say "Two passes over a Feature that do not converge, told by hand (no model is called) ..."
# Convergence is counted from the Tasks themselves: the Tasks each pass over a Feature made, against the pass
# before it. Here an agent's token tells two passes over FEA-12 as an agent would: the first makes one Task, the
# second two, and none is finished. Leaving then names the Feature, and its page shows the passes.
GROWS="FEA-12"
a_pass() {
  local loop="" at=""
  loop="$(agents loop start --product "${PRODUCT}" --feature "${GROWS}" | answer_id)"
  for name in "$@"; do
    agents make --product "${PRODUCT}" --kind task --name "${name}" --text "Found in ${loop} and not put right." --features "[\"${GROWS}\"]" > /dev/null
  done
  at="$(git -C "${REMOTE}" rev-parse main)"
  agents loop land --product "${PRODUCT}" --loop "${loop}" --commit "${at}" | tail -n 1 | grep -q '^ok loop land ' || fail "the pass ${loop} over ${GROWS} did not land"
}
a_pass 'A note is lost when the device sleeps'
a_pass 'Two notes on one page overwrite each other' 'A note longer than a page is cut short'
NOT_CONVERGING="$(until_read "/api/leaving?product=${PRODUCT}" "(f => f ? 'its passes made ' + f.passes.join(', then ') + ' Tasks, and ' + f.open_tasks + ' are open' : null)(v.thrashing.features.find(f => f.feature.id === '${GROWS}'))")"

# ---- what the last pass added: Lantern's machines, its documents, the record's notices, work that waits for his wake ----

say "A machine of Lantern's recorded with its price, a document edited, a notice from the record, the glance saying when the next session starts ..."
# Two made-up machines, recorded up by Lantern's agents with `deploy record --machine`: nothing is started anywhere.
# The first carries a made-up price of $36.00 an hour, a cent a second, so the few seconds it stands recorded as up
# show as cents once it is recorded down; the second stays up at 9 cents an hour, so Cost and Leaving name it.
agents deploy record --product "${PRODUCT}" --machine build-1 --what 'builds and runs the full check' --host 'made up for the demonstration' --hour_cents 3600 | tail -n 1 | grep -q '^ok deploy record ' || fail "the machine build-1 was not recorded"
agents deploy record --product "${PRODUCT}" --machine preview-1 --what 'serves the pages for the acceptance steps' --host 'made up for the demonstration' --hour_cents 9 | tail -n 1 | grep -q '^ok deploy record ' || fail "the machine preview-1 was not recorded"

# Provost's branch is taken off the scratch remote, as another hand might: at its next push the kernel finds it gone,
# pushes it again from this machine, and says so. That saying reaches the head of the Product's history.
git -C "${REMOTE}" update-ref -d refs/heads/provost

# The documents: Lantern's way of working, which is his to say, is read and edited as he would on the Documents
# tab, with the revision he was shown. (This change is also what the kernel next pushes.)
DOC_NAME="way/working.md"
DOCS="$(read_his "/api/spec/read?product=${PRODUCT}" | pick "v.docs.length")"
DOC_REV="$(read_his "/api/spec/read?product=${PRODUCT}&name=${DOC_NAME}" | field doc.revision)"
his /api/spec/write "$(node -e 'const [product, name, revision] = process.argv.slice(1); console.log(JSON.stringify({ product, name, revision: Number(revision), text: "# The way of working\n\nOne loop is forty minutes or less. Each Feature has acceptance steps, and the full check runs them all.\n\nEdited as he would, on the Documents tab.\n" }))' "${PRODUCT}" "${DOC_NAME}" "${DOC_REV}")" | field change > /dev/null
DOC_REV_NOW="$(read_his "/api/spec/read?product=${PRODUCT}&name=${DOC_NAME}" | field doc.revision)"
NOTICE="$(until_read "/api/history?product=${PRODUCT}" "(s => s.length > 0 ? s[s.length - 1].text : null)(v.record.said)")"

# build-1 is recorded down: what it cost while it was up is counted, as hosting, under Lantern's caps.
sleep 3
agents deploy record --product "${PRODUCT}" --machine build-1 --off true | tail -n 1 | grep -q '^ok deploy record ' || fail "the machine build-1 was not recorded down"
MACHINE_CENTS="$(read_his "/api/cost?product=${PRODUCT}" | pick "v.machines.find(m => m.name === 'build-1').cents")"
MACHINES_UP="$(read_his "/api/leaving?product=${PRODUCT}" | pick "v.machines_up.join(', ')")"

# Nothing waits for a press: Features are still owed that the stand-in is not written for. Each session for them
# ends having settled nothing, and Provost starts the next itself, each later than the last (the one brake). The glance says so.
settled "${PRODUCT}"
OWED_READY="$(until_read "/api/place" "(w => w.owed.ready > 0 && w.again_at_ms ? w.owed.ready : null)(v.page.products.find(p => p.id === '${PRODUCT}').work)")"

# ---- a Product brought in, by the stand-in agent: nothing is spent ----

say "Bringing in a made-up existing Product, Thimble (no model is called) ..."
THIMBLE_AT="${SCRATCH}/thimble"
cp -R "${ROOT}/kernel/fixtures/old-shape" "${THIMBLE_AT}"
git -C "${THIMBLE_AT}" init --quiet --initial-branch=main
git -C "${THIMBLE_AT}" add -A
git -C "${THIMBLE_AT}" -c user.name="Made Up" -c user.email="made-up" -c commit.gpgsign=false commit --quiet -m "Thimble as it stands"
# The one box, as the HUD sends it: his words, which say where it is; nothing else is asked.
BROUGHT="$(his /api/make "$(node -e 'console.log(JSON.stringify({ kind: "product", bring_in: true, words: "It is in the folder " + process.argv[1] + ". Bring it in as it stands, and tell me what is done and what is left." }))' "${THIMBLE_AT}")" | field product.id)"
until_read "/api/place?product=${BROUGHT}" "v.page.bring && v.page.bring.state === 'to_vet' ? 'yes' : (v.page.bring && v.page.bring.state === 'could_not' ? 'could not: ' + v.page.bring.reason : null)" | grep -qx yes || fail "Thimble was not brought in: $(read_his "/api/place?product=${BROUGHT}" | pick 'JSON.stringify(v.page.bring)')"
settled "${BROUGHT}"
BROUGHT_MADE="$(read_his "/api/place?product=${BROUGHT}" | pick "(b => b.brought.features + ' Features under their own numbers, ' + (b.brought.features - (v.page.features || []).filter(f => f.status === 'done').length) + ' of them still owed, ' + b.found.length + ' documents; what was judged is one list in ' + (b.judged_doc || 'no document'))(v.page.bring)")"
BROUGHT_COUNT="$(read_his "/api/place?product=${BROUGHT}" | pick "(c => c ? 'its own files say ' + c.its + ' done; Provost counts ' + c.provosts : 'no count of its own')(v.page.bring.counts[0])")"
[ -z "$(git -C "${THIMBLE_AT}" status --porcelain)" ] || fail "bringing Thimble in changed its code: $(git -C "${THIMBLE_AT}" status --porcelain)"

# The counts he will find, read last.
NOT_VETTED="$(read_his "/api/changed?product=${PRODUCT}" | field counts.not_vetted)"
CHANGED_HERE="$(read_his "/api/place?product=${PRODUCT}&thing=FEA-9" | field frame.changed.not_seen)"

SPENT_AFTER="$(read_his "/api/place?product=${PRODUCT}" | field frame.banner.spent.total_cents)"
SAID="$(read_his "/api/place?product=${PRODUCT}" | field frame.banner.spent.estimated_since_cents)"

say ""
say "Provost is serving a made-up Product, Lantern."
say ""
say "  Open:      ${ORIGIN}"
say "  Password:  ${PASSWORD}"
say "  Record:    ${state} (the remote is ${REMOTE})"
say "  Scratch:   ${SCRATCH}"
say "  Token:     ${TOKEN}"
say ""
say "Lantern was worked by a STAND-IN for the agent: a shell script (kernel/fixtures/fake-agent.sh)."
say "No model was called and nothing was spent. Agents work at the Feature. What it did:"
say ""
say "  One session, ${FIRST_RUN}, started an agent for each of three Features at once: \"${AT_ONCE}\""
say "  Each took its Feature with \`provost run start --feature\` and was handed that Feature's agent package."
say "    FEA-9:   its agent closed your Task ${TASK} (now ${TASK_STATE}), recorded two Tasks for what it found, landed its"
say "             pass and asked for \"done\": ${REFUSED} while they were open. Provost started the next session itself"
say "             (${SECOND_RUN}); that pass closed both and made none, and \"done\" was taken. Its last two passes: ${PASSES}."
say "    FEA-14:  planned; built and marked done by its agent."
say "    FEA-10:  its agent could not go on: it said why in ${WHY_PARKED} and parked the Feature."
say "             'Set it building again' is on its page:  ${ORIGIN}/p/${PRODUCT}/f/FEA-10"
say "  Landed:    ${LANDED} on the scratch remote's main (${FIRST_RUN} ended \"${HOW}\"; ${TURNS} sessions by then)"
say ""
say "  The session (what it was told, what it and its agents ran):  ${ORIGIN}/p/${PRODUCT}/run/${FIRST_RUN}"
say "  The Feature: its Tasks, and its passes with what each made:  ${ORIGIN}/p/${PRODUCT}/f/FEA-9"
say "  A Task, which is a note of what is owed:                     ${ORIGIN}/p/${PRODUCT}/t/${TASK}"
say "  What goes on without you, and what stops it:                 ${ORIGIN}/p/${PRODUCT}/leaving"
say "  The machines:                                                ${ORIGIN}/machines"
if [ -n "${RUNNER_PID}" ]; then
  say "  (a second machine, \"the loft\", is a second process on this one: its log is ${SCRATCH}/runner.log)"
fi
say ""
say "Speaking and vetting (the stand-in also plays Provost's turn of judgement; nothing was spent):"
say ""
say "  1. Your words, answered and placed.  At FEA-9: \"Put the newest page first in the list, not second.\""
say "     Provost: \"${FIX_REPLY}\""
say "     The Task ${FIX_TASK} was made under FEA-9, which set it building again; the session ${FIX_RUN}, woken by your"
say "     words, started an agent for FEA-9, whose pass closed it and marked the Feature done."
say "     A question, answered and nothing changed: \"Is the reading list on DEV yet?\"  Provost: \"${ASK_REPLY}\""
say "       The right rail, with 'take it back':   ${ORIGIN}/p/${PRODUCT}/f/FEA-9"
say "     From outside, a pasted \"Feedback from a reader: ...\" (${SAY_OUTSIDE}).  Provost: \"${OUTSIDE_REPLY}\""
say "       ${ORIGIN}/p/${PRODUCT}/outside"
say "  2. Something that stands.  \"From now on, never ship a red button.\" is ${STANDS}, with 'Change' and 'Lift':"
say "       ${ORIGIN}/p/${PRODUCT}/configure?tab=stands"
say "     What the agent of ${FIX_RUN} was handed carries it:  ${STANDS_LINE}"
say "  3. What needs you.  ${HOLDING_BEFORE} held the work; an agent then asked for a key only you can give (${ASK_KEY}: ${HOLDING_ASKED} held it),"
say "     and raised a choice that runs on its default (${ASK_CHOICE}, under 'Yours to vet', never counted)."
say "     The script answered ${ASK_DATES} as you would (\"${ASK_DATES_Q}\") by giving ${ASK_DATES_AT} its dates:"
say "     ${HOLDING_AFTER} holds the work now, and the banner says so.  ${ASK_KEY} is left for you to answer."
say "       ${ORIGIN}/p/${PRODUCT}/needs"
say "  4. What changed.  The first run's commit read 'not on DEV yet', then 'on DEV' once the made-up DEV served it; the"
say "     script vetted it (${NOT_VETTED} are not vetted now). The later runs' commits are 'not on DEV yet'. To let DEV catch up:"
say "       git -C ${REMOTE} rev-parse main > ${DEV_SERVES}"
say "     'Changed here' on FEA-9's rail counts ${CHANGED_HERE} not seen."
say "       ${ORIGIN}/p/${PRODUCT}/changed"
say "  5. The window on DEV.  Press 'See it on DEV' on Lantern's page:  ${ORIGIN}/p/${PRODUCT}"
say "     It opens ${DEV}/ (a made-up reading list) with Provost's window over it."
say "     The door, proved by hand: a one-time code traded once (${TRADED}), a second trade refused (${TRADED_AGAIN}), the window's"
say "     session refused a halt (${WINDOW_REFUSED}), and words sent with it arrived as ${SAY_WINDOW}: from the ${WINDOW_SAID}."
say "     They became the Task ${WINDOW_TASK}, which the next pass over FEA-9 closed."
say ""
say "Variations (the stand-in plays every run; nothing was spent). The glance now reads 'Variations: ${VARIATIONS_LIVE}' on Lantern."
say ""
say "  6. Started from your words alone, each a line of work with its own branch and documents; starting one deploys nothing:"
say "       A of the Product (line ${VAR_PRODUCT}), A of the Outcome OUT-3 (line ${VAR_OUTCOME}), A and B of the Feature FEA-9 (lines ${VAR_FOLD} and ${VAR_TABLE}),"
say "       A of the Feature FEA-11 (line ${VAR_PRESS}).  The Variations line and the switch:  ${ORIGIN}/p/${PRODUCT}"
say "     The line in view, named in the title, the breadcrumb, the rail and About:      ${ORIGIN}/p/${PRODUCT}/f/FEA-9?v=${VAR_FOLD}"
say "  7. Side by side, the same rows in the same order:"
say "       the Product (A is not on DEV: 'Put it on DEV...' shows the prices first):   ${ORIGIN}/p/${PRODUCT}/variations"
say "       the Outcome (A worked a Feature of its own; not on DEV):                    ${ORIGIN}/p/${PRODUCT}/variations?of=OUT-3"
say "       the Feature (A on DEV with its price and 'Take it off DEV'; B not on DEV):  ${ORIGIN}/p/${PRODUCT}/variations?of=FEA-9"
say "     'Ready for you to check' under 'Yours to vet' (${READY}):                      ${ORIGIN}/p/${PRODUCT}/needs"
say "  8. Your control of DEV.  The agent's token recorded two forms with made-up prices (${PREVIEW_FORMS});"
say "     the preview showed them with \$$(node -e 'console.log((Number(process.argv[1])/100).toFixed(2))' "${PREVIEW_ROOM}") of room under the cap, and wrote nothing. The script then pressed, as you would, the"
say "     small form for FEA-9's A: Lantern's own made-up deploy step serves it at ${VAR_DEV}/"
say "     To take it off, press 'Take it off DEV' on the Feature's side-by-side page: the port stops answering."
say "     The window's flip, proved by hand: opened over A's DEV, its session was given the main line's DEV (${FLIPPED},"
say "     ${FLIPPED_TO%%#provost=*} with a new one-time code) and refused B, which is not on DEV (${FLIP_REFUSED})."
say "  9. Chosen and landed.  FEA-11's A closed ${PRESS_TASK} on its own branch; the script chose it as you would. The kernel made"
say "     the landing Task ${LANDING_TASK}; the stand-in merged variation-${VAR_PRESS} into main ($(git -C "${REMOTE}" log -1 --format=%h main)); it reads 'landed', with 'Undo':"
say "       ${ORIGIN}/p/${PRODUCT}/variations?of=FEA-11"
say "     The landing is a change to vet, naming the variation:  ${ORIGIN}/p/${PRODUCT}/changed"
say "  9b. Passes that do not converge.  Told by hand with the agent's token, two passes over ${GROWS}: ${NOT_CONVERGING}."
say "     Leaving names it, and the Feature's page shows each pass with the Tasks it made:"
say "       ${ORIGIN}/p/${PRODUCT}/leaving      ${ORIGIN}/p/${PRODUCT}/f/${GROWS}      ${ORIGIN}/p/${PRODUCT}/measures"
say "  9c. A Product's machines.  Lantern's agents recorded two made-up machines with \`deploy record --machine\`: build-1 at a"
say "     made-up \$36.00 an hour, recorded down a few seconds later ($(dollars "${MACHINE_CENTS}") counted, as hosting, under Lantern's caps),"
say "     and ${MACHINES_UP}, still recorded as up. Nothing was started anywhere. Listed with what each cost:"
say "       ${ORIGIN}/p/${PRODUCT}/cost      and named on:  ${ORIGIN}/p/${PRODUCT}/leaving"
say "  9d. The documents.  All ${DOCS} of Lantern's, each opening in place with 'Edit':  ${ORIGIN}/p/${PRODUCT}/configure?tab=documents"
say "     ${DOC_NAME}, yours to say, was read at revision ${DOC_REV} and edited as you would: it is at revision ${DOC_REV_NOW} now."
say "  9e. A notice from the record.  Provost's branch was taken off the scratch remote; at its next push the kernel"
say "     said: \"${NOTICE}\""
say "     It is at the head of:  ${ORIGIN}/p/${PRODUCT}/history"
say "  9f. Nothing waits for a press.  Features still owed that the stand-in is not written for: ${OWED_READY}. The sessions"
say "     for them settled nothing, and the glance says on Lantern's row when Provost starts the next one itself:  ${ORIGIN}/"
say ""
say "A Product brought in (the stand-in plays the study and the run that formalizes; nothing was spent):"
say ""
say "  10. Thimble, a made-up recipe box in an older shape, is a scratch repository at ${THIMBLE_AT}"
say "      It was brought in through the one box ('Bring in an existing Product' on the glance) with your words alone."
say "      Provost studied it, changing no file, and made of it: ${BROUGHT_MADE}."
say "      Its count beside Provost's: ${BROUGHT_COUNT}. It awaits your vetting ('It reads right'):"
say "        ${ORIGIN}/p/${BROUGHT}/brought"
say "      Deleting the Product (Configure) removes what is Provost's and leaves that repository's code untouched."
say ""
say "  In a real Chrome, photographed (the window is opened, pointed with and spoken through):"
say "    node ${ROOT}/hud/dev/browser-check.mjs ${ORIGIN} '${PASSWORD}' ${SCRATCH}/shots needs=/p/${PRODUCT}/needs changed=/p/${PRODUCT}/changed configure=/p/${PRODUCT}/configure window=/p/${PRODUCT}"
say "    node ${ROOT}/hud/dev/browser-check.mjs ${ORIGIN} '${PASSWORD}' ${SCRATCH}/shots-6 variations=/p/${PRODUCT}/variations 'feature=/p/${PRODUCT}/variations?of=FEA-9' brought=/p/${BROUGHT}/brought 'flip=/p/${PRODUCT}/f/FEA-9?v=${VAR_FOLD}' use6=/p/${PRODUCT}"
say "  (flip: the window opened over A's DEV and its switch pressed, arriving on the main line's DEV; use6: a variation"
say "  started, the confirm opened and closed with nothing put on DEV, and 'It reads right' pressed on ${BROUGHT}.)"
say "  What the last pass added, used by the pages' own controls (Pause and Resume, a stop pressed in the rail, the mic's"
say "  notice, a file given with words, a document edited, 'Delete…' opened and cancelled; it changes this Lantern):"
say "    node ${ROOT}/hud/dev/browser-check.mjs ${ORIGIN} '${PASSWORD}' ${SCRATCH}/shots-last last=/p/${PRODUCT}"
say "  The step used as you would, by the pages' own controls (your words typed and taken back, a default kept, a secret"
say "  given, a change vetted, what stands changed, a Task and a Product made; it changes this Lantern as it goes):"
say "    node ${ROOT}/hud/dev/browser-check.mjs ${ORIGIN} '${PASSWORD}' ${SCRATCH}/shots-use use=/p/${PRODUCT}/f/FEA-9"
say ""
say "What the stand-in's made-up costs do to Lantern's figures:"
say "  Spent read $(dollars "${SPENT_BEFORE}") before the runs and reads $(dollars "${SPENT_AFTER}") now. Until a run says a cost, model"
say "  spend since your last figure is worked from the rate between your figures; once any run has said one,"
say "  it is what the runs said, here $(dollars "${SAID}"), all of it made up. So Spent and the room under the caps differ from"
say "  the hand-worked figures in kernel/fixtures."
say "What the made-up prices do: FEA-9's A is on DEV in the form 'small, sample data', a made-up 4 cents an hour. It is"
say "  counted each hour it is up, and at its stop, as hosting spend under Lantern's caps: nothing yet, a few cents by noon."
say "  And a landing is an ordinary loop, which the stand-in reports: Pace now shows that made-up loop of a few seconds"
say "  as Lantern's last. Nothing here is a real price or a real cost."
say ""
say "To see a Feature taken, worked and closed on an open page, paste this in a second terminal (it makes a Task on"
say "FEA-9, which sets it building again; the kernel starts the session itself, and its agent's pass closes the Task):"
say ""
say "  PROVOST_URL=${ORIGIN} PROVOST_TOKEN=${TOKEN} ${PROVOST} make --product ${PRODUCT} --kind task --name 'Show the newest page second' --text 'The second page should come second.' --features '[\"FEA-9\"]'"
say ""
say "To see an open page change without a reload, paste this in a second terminal:"
say ""
say "  PROVOST_URL=${ORIGIN} PROVOST_TOKEN=${TOKEN} ${PROVOST} feature status --product ${PRODUCT} --feature FEA-14 --from done --to building"
say ""
say "Times are shown in ${ZONE}. Press Ctrl-C here to stop: the made-up DEVs, the runner and the kernel are ended by"
say "their pids; it takes about ten seconds, because the kernel pushes what waits first."
wait "${KERNEL_PID}" || true
