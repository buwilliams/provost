// A small stand-in for the kernel, for building and photographing the HUD while the real one is built.
// It serves hud/dist as the kernel would and answers the addresses of the contract from dev/fixtures/*.json.
// It is a tool, not a test double of logic: the figures are written in the fixtures, not worked out here
// (the one exception is marked at `give`). Node only, no packages. It is always "signed in".
//
//   npm run fake                      serves http://127.0.0.1:8792
//   curl -X POST :8792/dev/change     writes one change (FEA-9 done, or back to building) and sends the event
//   curl -X POST :8792/dev/run        RUN-7 runs one more command: its kept stream grows and the `run` event is sent
//   curl -X POST ":8792/dev/run?end=1"   RUN-7 ends, finished, with a made-up cost
//   curl -X POST ":8792/dev/leaving?verdict=waits_on_you"   the leaving page's answer becomes that verdict's
//   curl -X POST ":8792/dev/record?product=lantern"   its branch on the remote is moved by another hand (history shows both ends)
//   curl -X POST ":8792/dev/update?version=0.2.0"   a newer Provost is ready: every frame carries `update` (no version: none is). FAKE_UPDATE=0.2.0 starts so
//   curl -X POST ":8792/dev/bars?product=lantern&line=1&main=pass&dev=red&prod=none"   where a line's three bars stand (the Deploy tab): each pass, red or none
//       (&silent=1: Lantern's DEV has not answered; &beside=main: it is worked on a branch beside the repository's own main)
//   curl -X POST ":8792/dev/signin?old=1"   his sign-in becomes too old for a terminal (old=0: fresh again)
//   A terminal here is a stand-in: it echoes what is typed and runs no program.
//   Speaking: `say` keeps the words and, FAKE_REPLY_MS later (600), a made-up turn answers them. What it answers
//   follows the words: "From now on ..." stands; "Make it due 2026-03-20." at a Release changes its date; a line
//   ending in "?" gets a reply only; "Feedback from ..." is from outside; "fake: offer" offers a button that is
//   his alone; "fake: mute" is answered by the program; "fake: fail" is a turn that failed; "fake: refuse" is
//   refused outright; anything else is a correction that makes one Task (at a Feature or a Task).
//   What needs him: `needs` lists the asks of the fixture (a choice that ran on its default is under "Yours to vet"
//   and is not counted); `decide`, `park`, `dismiss`, `vetted` (an ask) and `give` (a date, a secret, a figure) settle them.
//   A secret's value is dropped here: only its name and when are kept.
//   Making and configuring: `configure` gives every row with its revision; `make` makes an Outcome, a Release, a Feature
//   or a Task from his words (its name is their first line); `change`, `move` (a Feature's Outcome and Release), `drop`
//   and `standard` take his plain edits. A change that names an older `rev` is refused as stale.
//   What changed: `changed` lists the made-up changes of dev/fixtures/changes.json in their two groups; `seen` and
//   `vetted` mark them; the frame counts them for the place in view. A change's difference is written in the fixture.
//   Lines of work: dev/fixtures/lines.json holds Lantern's main line and its made-up variations (A of the Product,
//   A of OUT-3, A and B of FEA-9, A of FEA-11, landed). `place` with `line` answers that line in view: page.lines,
//   banner.stopped (what stops the work at the place in view: his halt or pause, his limit, the Product's own budget, a
//   Feature the agents parked; the banner's one short mark is drawn from it),
//   frame.in_view, banner.of_line (a Product's variation has its own figures, written in the fixture), and every
//   address of the answer carrying ?v=. `make` with kind "variation" adds a line from his words; it deploys nothing.
//   Side by side: `place` with compare=true adds `compare` (dev/fixtures/compare.json: where each variation stands
//   and what differs, written, not worked out). `dev` shows the made-up sizes first (preview), then moves a line
//   through putting (FAKE_DEV_MS, 6 seconds, stands in for the agents' deploying), on DEV, and stopping; `main`
//   previews, chooses and takes a choice back; `drop`, `change` and `delete` with `variation` set one aside, bring
//   it back, and delete it with its letter typed.
//   The window on DEV: with FAKE_DEV_PORT set, a made-up product page (dev/made-up-dev/index.html) is served on
//   that port as Lantern's DEV, and its /version says the commit it serves. With FAKE_VAR_DEV_PORT set too, the
//   same page is served there as the DEV of every variation that is on DEV, so the window's switch can flip the
//   screen between the two (a window's session may call `window/open` for another line of its own Product; a line
//   that is not on DEV is refused, reason not_on_dev). `window/open` gives a one-time code;
//   /window is the frame's page, /dev/provost.js the script the DEV page loads, POST /window/session trades the
//   code for a token that may call only the window's own commands, for its own Product and line.
//   curl -X POST :8792/dev/version    the made-up DEV now serves the newest commit (every commit is "on DEV")
//   curl -X POST :8792/dev/window     every window's session ends (its next call is answered 401)
//   Documents: `spec/read` with no name lists a Product's documents; `spec/write` takes his plain edit, whole, with the
//   revision it replaces (any other is refused as stale, with the document as it stands). `delete` with `thing`
//   removes a thing or a cost figure; with a Product's name typed, the Product. `report` takes `at` (a change number).
//   `cost` carries Lantern's made-up machines (dev/fixtures/lantern.json, "machines"); `history` carries what was
//   noticed about a record ("record_said" in a fixture; Thimble has one) and, while its state is "remote_moved", both
//   ends, ruled by `change` with `record` ours|theirs. `delete` with `preview` writes nothing and says what would go.
//   `tokens` gives each Product's live lines; `say` takes `file_name` and `file_text`, kept as a document.
//   A new Product is made from his words alone (its name is their first line): it has no remote, so it is on this
//   machine only and its first ask is of kind "remote"; `change` with `remote` on the Product attaches one.
//   Bringing one in: `make` with bring_in takes the place from his words (the first word that is a path or a git
//   address; none: refused, reason no_place). A place that holds the word "held" is refused as held by another
//   Provost (take_over makes it here, restored); one that holds "unreachable" is refused as a remote that failed.
//   A place whose last part is "thimble" brings in the made-up Thimble (dev/fixtures/thimble.json).
//   curl -X POST ":8792/dev/bring?product=thimble&state=formalizing"   what Provost is doing with it moves on:
//   studying, formalizing, to_vet (the tree is loaded then) or could_not. `vetted` with `brought` is "It reads right".

import { createServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { randomUUID } from "node:crypto";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIST = join(HERE, "..", "dist");
const PORT = Number(process.env.FAKE_PORT ?? 8792);
const DEV_PORT = process.env.FAKE_DEV_PORT ? Number(process.env.FAKE_DEV_PORT) : null;
// A second made-up DEV, for the variations that are on DEV: another origin, so the window's flip can be tried.
const VAR_DEV_PORT = process.env.FAKE_VAR_DEV_PORT ? Number(process.env.FAKE_VAR_DEV_PORT) : null;
const VAR_DEV = VAR_DEV_PORT !== null ? "http://127.0.0.1:" + VAR_DEV_PORT : null;
if (DEV_PORT === PORT) throw new Error("the made-up DEV needs a port of its own");
const OWN_ORIGIN = "http://127.0.0.1:" + PORT;

const SECURITY = {
  "Content-Security-Policy": "default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
  "X-Frame-Options": "DENY",
};

/** A time is written as text in the fixtures, in every key that ends in _ms. */
function withTimes(value, key = "") {
  if (Array.isArray(value)) return value.map((v) => withTimes(v, key));
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, withTimes(v, k)]));
  }
  if (typeof value === "string" && key.endsWith("_ms")) {
    const ms = Date.parse(value);
    if (Number.isNaN(ms)) throw new Error("fixture time not understood: " + key + " = " + value);
    return ms;
  }
  return value;
}

function fixture(name) {
  return withTimes(JSON.parse(readFileSync(join(HERE, "fixtures", name + ".json"), "utf8")));
}

const own = fixture("own");
const products = new Map([
  ["lantern", fixture("lantern")],
  ["quill", fixture("quill")],
]);
const blank = JSON.stringify(fixture("quill"));

// What runs: made-up rows for Lantern, the kept stream of one of its runs, the machines, and what Leaving says.
const runsFixture = fixture("runs");
const detail = fixture("run-RUN-7");
const machines = fixture("machines").machines;
const leavingFixture = fixture("leaving").verdicts;
let leavingForced = null;
const NO_WORK = { hold: "none", hold_since_ms: null, hold_from_start: false, coordinating: { at_work: null, last: null, wake_at_ms: null, wake_reason: null }, machine: { id: "here", name: "this machine", here: true, state: "heard" } };
function withRuns(p, from) {
  p.runs = from ? from.runs : [];
  p.work = from ? from.work : structuredClone(NO_WORK);
  p.limits = { stretch: from ? leavingFixture.runs_within_limits.limits.stretch : null, run: leavingFixture.runs_within_limits.limits.run };
  p.product.halted = false;
  return p;
}
withRuns(products.get("lantern"), runsFixture);
withRuns(products.get("quill"), null);
// What was said and what stands: Lantern's are made up in the fixture; another Product starts with none.
const saysFixture = fixture("says");
function withSays(p, from) {
  p.says = from ? from.says : [];
  p.standing = from ? from.standing : [];
  return p;
}
withSays(products.get("lantern"), saysFixture.lantern);
withSays(products.get("quill"), null);
// What changed, and Lantern's made-up DEV: an address only when this stand-in also serves the made-up product page.
const changesFixture = fixture("changes");
function withChanges(p, from) {
  p.changes = from ? from.changes : [];
  p.devServes = from ? { ...from.dev } : null;
  if (from && DEV_PORT !== null) p.dev = { address: "http://127.0.0.1:" + DEV_PORT, commit_at: "/version" };
  return p;
}
withChanges(products.get("lantern"), changesFixture.lantern);
// The lines of work: Lantern's main line and its made-up variations; another Product starts with its main line alone.
const linesFixture = fixture("lines");
const MAIN_ALONE = { n: 1, main: true, letter: null, words: null, state: "live", of: null, made_ms: null, made_from: null, running: 0, waiting_for_room: false, behind: null, chosen: null, set_aside_ms: null, dev: null };
function withLines(p, from) {
  p.lines = from ? structuredClone(from.lines) : [structuredClone(MAIN_ALONE)];
  // A variation that is on DEV answers at the second made-up DEV, where this stand-in serves one.
  if (VAR_DEV !== null) for (const line of p.lines) if (line.dev?.address) line.dev.address = VAR_DEV;
  p.lineFigures = from ? from.figures : {};
  return p;
}
withLines(products.get("lantern"), linesFixture.lantern);
// Side by side: where each variation stands and what differs, and the sizes a variation's DEV can be put up in.
const compareFixture = fixture("compare");
const comparedOf = (p) => compareFixture[p.product.id] ?? { dev_forms: [], note: "No price is recorded for " + p.product.name + ". The host's bill is the truth.", last_loop_cents: null, owed: "Agents deploy it by the Product's own steps.", columns: {} };
// Where the three bars stand (the Deploy tab): Lantern's canned checks; another Product has none recorded.
const deployFixture = fixture("deploy");
const DEV_MS = Number(process.env.FAKE_DEV_MS ?? 6000);
const devTimers = new Map(); // "<product>/<line>" -> the timer that stands in for the agents' deploying, or for the stop
withChanges(products.get("quill"), null);
withLines(products.get("quill"), null);
const windowCodes = new Map(); // one-time code -> { product, line, used }
const windowSessions = new Map(); // token -> { product, line }
// A newer Provost, downloaded and waiting: FAKE_UPDATE=0.2.0 at the start, or /dev/update while it runs.
let updateReady = /^\d+\.\d+\.\d+$/.test(process.env.FAKE_UPDATE ?? "") ? process.env.FAKE_UPDATE : null;
const REPLY_MS = Number(process.env.FAKE_REPLY_MS ?? 600);
const replying = new Set(); // the timers of turns not answered yet
const streams = new Set();
const answered = new Map(); // Idempotency-Key -> the first answer

class Refusal extends Error {
  constructor(status, code, message, detail) {
    super(message);
    this.status = status;
    this.code = code;
    this.detail = detail;
  }
}

function productOf(id) {
  const product = products.get(id ?? "");
  if (!product) throw new Refusal(404, "not_found", "There is no Product named " + (id ?? "(none)") + ".");
  return product;
}

// ---- the contract's shapes, put together from the fixtures ----

const KIND_LETTER = { OUT: "o", REL: "r", FEA: "f", TSK: "t" };
const hrefOf = (p, id) => "/p/" + p.product.id + (id ? "/" + KIND_LETTER[id.split("-")[0]] + "/" + id : "");
const withHref = (p, row) => ({ ...row, href: hrefOf(p, row.id) });
// ---- Features, their Tasks and the passes over them ----

/** One of Provost's own jobs: a landing, its undoing, a DEV put up or taken down. It is never an open Task of a Feature. */
const isJob = (task) => ["land", "unland", "dev_up", "dev_down"].includes(task.role);
/** Still owed: neither finished nor dropped. Every open Task holds its Features' "done". */
const isOpen = (task) => !isJob(task) && task.state !== "finished" && task.state !== "dropped";
const tasksOn = (p, feature) => p.tasks.filter((t) => t.features.includes(feature) && !isJob(t));
/** A Feature's row with its Tasks counted: open, finished, and all that were not dropped. */
const counted = (p, row) => {
  const tasks = tasksOn(p, row.id).filter((t) => t.state !== "dropped");
  return { ...row, attempts: attemptsOf(p, row.id), tasks_open: tasks.filter(isOpen).length, tasks_done: tasks.filter((t) => t.state === "finished").length, tasks_total: tasks.length };
};
/** Every pass, landed and open, oldest first. A pass is one go of one agent at one Feature. */
const allPasses = (p) => [...p.pace.loops, ...(p.loops_open ?? [])].sort((a, b) => Number(a.id.split("-")[1]) - Number(b.id.split("-")[1]));
function attemptsOf(p, id) {
  const ages = allPasses(p).filter((l) => l.feature === id).map((l) => own.now_ms - l.launched_ms);
  const recent = (days) => ages.filter((age) => age >= 0 && age < days * 86400000).length;
  return { day: recent(1), week: recent(7), month: recent(30) };
}
const madeIn = (p, loop) => p.tasks.filter((t) => t.loop === loop && !isJob(t));
/** The passes over one Feature, oldest first, each with the Tasks it made and how many of those are still open. */
const passesOf = (p, feature) => allPasses(p).filter((l) => l.feature === feature).map((l) => ({ id: l.id, run: l.run, run_href: l.run && hrefOf(p) + "/run/" + l.run, tasks_left: l.tasks_left, launched_ms: l.launched_ms, landed_ms: l.landed_ms, tasks_made: madeIn(p, l.id).length, tasks_open: madeIn(p, l.id).filter(isOpen).length }));
/** A landed loop as the banner and the measures give it: the Tasks it made, against the pass before it over the same Feature. */
function loopFigure(p, loop) {
  const before = allPasses(p).filter((l) => l.feature === loop.feature && l.feature && Number(l.id.split("-")[1]) < Number(loop.id.split("-")[1])).pop();
  const made = madeIn(p, loop.id).length;
  return { ...loop, feature: loop.feature ?? null, tasks_made: made, convergence: made - (before ? madeIn(p, before.id).length : 0) };
}
/** The run that has a pass open over a Feature on a line: the line's session, with an agent at it. */
const atWorkOn = (p, feature, line = 1) => p.runs.filter((r) => unattended(r) && going(r) && r.line === line && (r.features ?? []).includes(feature));

const featureRow = (p, row) => ({ ...withHref(p, counted(p, row)), variations: variationsOf(p, row.id, mainLine(p)) });
// A cap is on the whole spend: the row carries it from the Release's own cost term.
const releaseRow = (p, row) => ({ ...withHref(p, row), spent_whole_cents: p.velocities[row.id]?.cost?.spent_cents ?? null });
const taskRow = (p, task) => {
  const { features, text, ...row } = task;
  return { ...withHref(p, row), open: isOpen(task) };
};

// ---- the lines of work: the main line and the variations of a Product, an Outcome or a Feature ----

const mainLine = (p) => p.lines.find((l) => l.main);
const productLevel = (p, l) => l.main || l.of === null || l.of === p.product.id;

/** The line a read is for: `line` of the query, or the main line when none is given. */
function viewOf(p, n) {
  if (n === null || n === undefined || n === "") return mainLine(p);
  const line = p.lines.find((l) => l.n === Number(n));
  if (!line) throw new Refusal(404, "not_found", "There is no line " + n + " in " + p.product.name + ".");
  return line;
}

/** The Product-level line a line is seen on: itself, or the line it was made from, up to the main line or a variation of the Product. */
function baseOf(p, line) {
  let at = line;
  while (!productLevel(p, at) && at.made_from) at = p.lines.find((l) => l.n === at.made_from.line) ?? mainLine(p);
  return at;
}

/** The thing a line is a variation of, named and linked; null for a line that began as the main line. */
function lineThing(p, line) {
  if (line.of === null) return null;
  if (line.of === p.product.id) return { kind: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) };
  const [list, kind] = line.of.startsWith("OUT-") ? ["outcomes", "outcome"] : ["features", "feature"];
  return { kind, id: line.of, name: find(p, list, line.of).name, href: hrefOf(p, line.of) };
}

/** Where a line's DEV stands. The main line's own is the Product's, as the frame's `dev` has it. */
function lineDev(p, line) {
  if (line.dev) return line.dev;
  const own = devOf(p);
  return { state: own.state, his: false, address: own.address, form: null, month_cents: null, hour_cents: null, since_ms: null, owed: null, spent_cents: 0 };
}

/**
 * The contract's LineRow. `page` is the address of the thing's page the row is drawn on and `compared` the thing
 * whose side-by-side view it leads to: a variation's own are its thing's; the base line's (`base`) are the page's.
 */
function lineRow(p, line, view, page, compared, base = false) {
  const of = lineThing(p, line);
  const own = of !== null && !line.main && !base;
  const from = line.made_from ? p.lines.find((l) => l.n === line.made_from.line) : null;
  const comparedId = own ? of.id : compared;
  return {
    n: line.n,
    main: line.main,
    letter: line.letter,
    words: line.words,
    state: line.state,
    of,
    href: (own ? of.href : page) + (line.main ? "" : "?v=" + line.n),
    compare_href: hrefOf(p) + "/variations" + (comparedId && comparedId !== p.product.id ? "?of=" + comparedId : ""),
    made_ms: line.made_ms,
    made_from: line.made_from ? { line: line.made_from.line, change: line.made_from.change, letter: from?.letter ?? null, main: from?.main ?? false } : null,
    in_view: line.n === view.n,
    running: line.running,
    waiting_for_room: line.waiting_for_room,
    behind: line.behind,
    chosen: line.chosen ? { ...line.chosen, task_href: line.chosen.task ? hrefOf(p, line.chosen.task) : null } : null,
    set_aside_ms: line.set_aside_ms,
    dev: lineDev(p, line),
  };
}

/**
 * The lines of a thing's page, in the contract's order. The Product: the main line, then every variation of the
 * Product. Below it: the Product-level line the thing is seen on, then every variation of the thing made from it.
 */
function linesOf(p, thing, view) {
  const page = hrefOf(p, thing ?? undefined);
  if (!thing) return [mainLine(p), ...p.lines.filter((l) => !l.main && productLevel(p, l))].map((l, i) => lineRow(p, l, view, page, null, i === 0));
  const base = baseOf(p, view);
  return [base, ...p.lines.filter((l) => l.of === thing && l.made_from?.line === base.n)].map((l, i) => lineRow(p, l, view, page, thing, i === 0));
}

/** How many variations of a thing are live, made from the Product-level line in view. */
const variationsOf = (p, thing, view) => p.lines.filter((l) => l.of === thing && l.state === "live" && l.made_from?.line === baseOf(p, view).n).length;

/** With a variation in view, every address of a page of the Product carries it, so the line holds as he moves. */
function inLine(value, n) {
  if (Array.isArray(value)) return value.map((item) => inLine(item, n));
  if (value === null || typeof value !== "object") return value;
  const out = {};
  for (const [key, item] of Object.entries(value)) {
    out[key] = key === "href" && typeof item === "string" && item.startsWith("/p/") && !/[?&]v=/.test(item) ? item + (item.includes("?") ? "&" : "?") + "v=" + n : inLine(item, n);
  }
  return out;
}

function docRef(p, name) {
  const doc = p.docs[name];
  return doc ? { name, revision: doc.revision, bytes: Buffer.byteLength(doc.text), changed_ms: doc.changed_ms } : null;
}

// ---- runs ----

const unattended = (r) => r.kind !== "terminal";
const going = (r) => ["waiting", "running", "paused"].includes(r.state);
const paused = (p, r) => going(r) && unattended(r) && r.kind !== "conversation" && p.work.hold === "paused" && (r.state === "waiting" || r.machine.here);
const numberOf = (r) => Number(r.id.split("-")[1]);

/** A run's row as the contract gives it: its Product, its address, the Features a session has an agent at, the job it works, or the thing a terminal was opened at. */
function runRow(p, r) {
  const link = (id) => {
    if (!id) return null;
    const list = { FEA: "features", TSK: "tasks", OUT: "outcomes", REL: "releases" }[id.split("-")[0]];
    return { id, name: find(p, list, id).name, href: hrefOf(p, id) + (r.line > 1 ? "?v=" + r.line : "") };
  };
  return {
    // The model the tool named when it started; none before that, and none for a terminal.
    model: r.started_ms !== null && r.kind !== "terminal" ? "claude-made-up-1" : null,
    ...r,
    ...(paused(p, r) ? { state: "paused", waiting_for: "pause", warning: undefined } : {}),
    product: { id: p.product.id, name: p.product.name, href: hrefOf(p) },
    href: hrefOf(p) + (r.kind === "terminal" ? "/terminal/" : "/run/") + r.id,
    task: link(r.task),
    at: link(r.at),
    // A session's Features are those it has a pass open over; one that ended has none.
    features: r.features === undefined ? undefined : (going(r) ? r.features : []).map(link),
  };
}

/** Work as it stands, counted in Features: the counts follow the rows; the rest is as the fixture or his commands left it. */
function workOf(p) {
  const mine = p.runs.filter((r) => unattended(r) && r.line === 1);
  // A pause holds the work in place. It is counted separately from queued Runs.
  const active = mine.filter((r) => !paused(p, r));
  const left = p.features.filter((f) => f.status === "planned" || f.status === "building");
  const parked = p.features.filter((f) => f.status === "parked");
  // A Feature an ask of his holds: the ask is at it, or at its Release or Outcome, and no agent is at work on it.
  const holding = p.asks.filter((a) => a.state === "open" && a.holds && !a.ran_on_default && a.thing);
  const his = left.filter((f) => atWorkOn(p, f.id).length === 0 && holding.some((a) => [f.id, f.release, f.outcome].includes(a.thing.id)));
  const link = (f) => ({ id: f.id, name: f.name, href: hrefOf(p, f.id) });
  // What the line owes: Provost starts the next session itself. Nothing waits for a press of his.
  const owed = { ready: left.length - his.length, his: his.length, stopped: 0, idle_sessions: 0, last_end_ms: p.work.coordinating.last?.ended_ms ?? null };
  const going_ = mine.find(going);
  const work = {
    ...p.work,
    running: active.filter((r) => r.state === "running").length,
    waiting: active.filter((r) => r.state === "waiting").length,
    coordinating: { ...p.work.coordinating, at_work: going_?.kind === "coordinating" ? going_.id : null },
    // `hold_from_start`: the halt is the one the Product was made with, and no work has started on it yet.
    hold_from_start: p.work.hold === "halted" && p.work.hold_from_start === true,
    owed,
    again_at_ms: null,
    nothing_left: left.length === 0,
    parked_features: parked.length,
    parked: parked.slice(-3).map(link),
    features_left: p.features.filter((f) => f.status !== "done" && f.status !== "dropped").length,
    // What stops the line's work now: his limit for the stretch when nothing is left of it, or the Product's own
    // budget when it is the nearer and nothing is left of it. The stand-in tells no Release's budget or date reached.
    short:
      p.limits.stretch && p.limits.stretch.room_cents <= 0
        ? { what: "stretch_limit", release: null }
        : ownCap(p)?.nearest && ownCap(p).room_cents <= 0
          ? { what: "product_cap", release: null, product: { id: p.product.id, name: p.product.name, href: hrefOf(p) } }
          : null,
    // The stand-in pushes nothing, so no push of its fails.
    not_pushed: null,
  };
  work.overview = workOverview(work);
  return work;
}

function workOverview(work, branch) {
  if (work.hold === "halted") return { text: work.hold_from_start ? "Waiting for you to start work." : "Work stopped. Press Start when you’re ready.", action: "resume" };
  if (work.hold === "paused") return { text: work.running ? "Pausing. Waiting for the remote machine to confirm." : "Paused by you.", action: "resume" };
  if (work.short?.what === "product_cap") return { text: "Budget reached.", action: "budget" };
  if (work.short?.what === "stretch_limit") return { text: "Spending limit reached.", action: "limit" };
  if (work.running > 0) return { text: branch ? "Working on branch " + branch + "." : "Work is underway.", action: "pause" };
  if (work.subscription_wait) return { text: "Waiting for subscription usage to reset. " + work.subscription_wait, action: null };
  if (work.waiting > 0) return { text: "Waiting to start. Provost will retry automatically.", action: "pause" };
  if (work.owed.ready > 0) return { text: "Work is ready to start.", action: "pause" };
  if (work.owed.his) return { text: "Work is waiting for your answer.", action: "needs" };
  return { text: "No work scheduled.", action: null };
}

function findRun(p, id) {
  const r = p.runs.find((row) => row.id === id);
  if (!r) throw new Refusal(404, "not_found", "There is no " + (id ?? "run") + " in " + p.product.name + ".");
  return r;
}

/** The ids a run may be at to count as a run of a thing: a Task itself; a Feature and the Tasks recorded on it; an Outcome's or a Release's Features and their Tasks. */
function thereOf(p, thing) {
  const withTasks = (features) => [...p.tasks.filter((t) => t.features.some((f) => features.includes(f))).map((t) => t.id), ...features];
  const kind = thing.split("-")[0];
  if (kind === "TSK") return [find(p, "tasks", thing).id];
  if (kind === "FEA") return withTasks([find(p, "features", thing).id]);
  if (kind === "OUT") return find(p, "outcomes", thing) && withTasks(p.features.filter((f) => f.outcome === thing).map((f) => f.id));
  if (kind === "REL") return find(p, "releases", thing) && withTasks(p.features.filter((f) => f.release === thing).map((f) => f.id));
  throw new Refusal(400, "invalid", "\"" + thing + "\" is not an Outcome, a Release, a Feature or a Task", { field: "thing" });
}

function runs(query) {
  const id = query.get("product");
  const from = id ? [productOf(id)] : [...products.values()];
  const thing = query.get("thing");
  const state = query.get("state") ?? "all";
  if (!["waiting", "running", "paused", "finished", "stopped", "failed", "live", "ended", "all"].includes(state)) throw new Refusal(400, "invalid", "Unknown Run state.", { field: "state" });
  const limit = Math.min(200, Math.max(1, Number(query.get("limit") ?? 50)));
  const before = query.get("before") ? Number(query.get("before").split("-")[1]) : Infinity;
  if (thing && !id) throw new Refusal(400, "invalid", "\"thing\" goes with one Product: which Product?", { field: "thing" });
  // As the kernel has it: the runs of a Feature are the sessions that had a pass over it, the runs that work a job
  // recorded on it and the terminals opened at it; of an Outcome or a Release, those of its Features and their Tasks.
  const there = thing ? thereOf(from[0], thing) : null;
  const atThing = (r) => there === null || there.includes(r.task) || there.includes(r.at) || (r.features ?? []).some((f) => there.includes(f));
  const rows = from
    .flatMap((p) =>
      p.runs
        .filter((r) => !query.get("line") || r.line === Number(query.get("line")))
        .filter((r) => !query.get("kind") || r.kind === query.get("kind"))
        .filter(atThing)
        .filter((r) => numberOf(r) < before)
        .map((r) => runRow(p, r))
        .filter((r) => state === "all" || (state === "live" ? going(r) : state === "ended" ? !going(r) : r.state === state)),
    )
    .sort((a, b) => numberOf(b) - numberOf(a));
  return { frame: frame(id ? from[0] : null), runs: rows.slice(0, limit), more: rows.length > limit };
}

/** The kept stream of a run. RUN-7's is the fixture's; another's is its start and its end, from its row. */
function eventsOf(r) {
  if (r.id === "RUN-7") return detail.events;
  const made = [];
  const one = (at_ms, kind, text) => made.push({ seq: made.length + 1, at_ms, runner_ms: null, kind, tool: null, text, seconds: null, ok: null, cut: false });
  if (r.started_ms !== null) one(r.started_ms, "start", "session " + r.session + " started");
  if (r.in_flight !== null) made.push({ seq: made.length + 1, at_ms: r.last_heard_ms ?? r.started_ms, runner_ms: null, kind: "command", tool: "Bash", text: r.in_flight, seconds: null, ok: null, cut: false });
  if (r.ended_ms !== null) one(r.ended_ms, "end", r.end?.note ?? "ended: " + r.end?.how);
  return made;
}

function run(query) {
  const p = productOf(query.get("product"));
  const r = findRun(p, query.get("run"));
  const after = Number(query.get("after") ?? 0);
  const limit = Number(query.get("limit") ?? 500);
  if (!Number.isInteger(after) || after < 0) throw new Refusal(400, "invalid", "after is an event's number.", { field: "after" });
  if (!Number.isInteger(limit) || limit < 1 || limit > 2000) throw new Refusal(400, "invalid", "limit is 1 to 2000.", { field: "limit" });
  const all = eventsOf(r);
  const message = p.says?.find((s) => s.turn.run === r.id);
  const rest = all.filter((e) => e.seq > after);
  const own7 = r.id === "RUN-7";
  const commit = query.get("commit");
  if (commit && !(own7 && detail.diffs[commit])) throw new Refusal(404, "not_found", "That run made no commit " + commit + ".");
  const told = r.kind === "terminal" || r.started_ms === null ? null : own7 ? detail.package : { ...detail.package, sent_ms: r.started_ms, bytes: 64, text: "# A made-up package for " + r.id + "\n\nThe stand-in keeps one whole agent package only: RUN-7's.", made_of: { task: r.task ?? null, docs: [], words: [], on_dev: false } };
  return {
    frame: r.task ? place(new URLSearchParams({ product: p.product.id, thing: r.task })).frame : frame(p),
    run: runRow(p, r),
    conversation: message ? sayRow(p, message) : undefined,
    package: told,
    events: rest.slice(0, limit),
    events_total: all.length,
    events_more: rest.length > limit,
    commits: own7 ? detail.commits : [],
    checks: own7 ? detail.checks : [],
    dev: r.kind === "terminal" ? null : detail.dev,
    diff: commit ? { commit, ...detail.diffs[commit] } : null,
  };
}

function machinesRead() {
  return { machines };
}

/** Whether the agents are thrashing, seen at the Feature: its last pass made as many Tasks as the one before or more, and Tasks on it are open. */
function thrashingOf(p) {
  const open = p.tasks.filter(isOpen);
  const features = p.features
    .filter((f) => f.status !== "done" && f.status !== "dropped")
    .map((f) => ({ feature: { id: f.id, name: f.name, href: hrefOf(p, f.id) }, passes: passesOf(p, f.id).filter((l) => l.landed_ms !== null).map((l) => l.tasks_made), open_tasks: tasksOn(p, f.id).filter(isOpen).length }))
    .filter((row) => row.passes.length >= 2 && row.open_tasks > 0 && row.passes[row.passes.length - 1] > 0 && row.passes[row.passes.length - 1] >= row.passes[row.passes.length - 2]);
  return { label: p.pace.label, features, open_tasks: open.length, idle_sessions: 0, problem: features.length > 0 };
}

function repeatedWork(p) {
  const evidence = thrashingOf(p);
  const features = evidence.features.map(row => ({
    ...row,
    recent: allPasses(p).filter(l => l.feature === row.feature.id && l.landed_ms !== null).slice(-2).map(l => ({
      id: l.id,
      run: l.run && p.runs.some(run => run.id === l.run) ? { id: l.run, href: hrefOf(p) + "/run/" + l.run } : null,
      at_ms: l.landed_ms, made: madeIn(p, l.id).length, left: l.tasks_left ?? null,
    })),
  }));
  const reason = evidence.problem ? "The last two passes added as many Tasks or more, and work is still open." : "No repeated work detected.";
  return { ...evidence, features, reason, cause: null, idle_runs: [] };
}

function leaving(query) {
  const p = productOf(query.get("product"));
  const work = workOf(p);
  const live = p.runs.filter(going);
  const verdict = leavingForced ?? (work.hold !== "none" || live.filter(unattended).length === 0 ? "nothing_runs" : p.limits.stretch ? "runs_within_limits" : "runs_without_limit");
  const said = leavingFixture[verdict];
  const worked = (f) => f.status === "planned" || f.status === "building";
  return {
    frame: frame(p),
    ...said,
    work,
    goes_on: work.hold === "halted" ? [] : live.filter(unattended).map((r) => runRow(p, r)),
    // What is next: the Features planned or building that no agent is at work on.
    ready: p.features.filter((f) => worked(f) && atWorkOn(p, f.id).length === 0).slice(0, 5).map((f) => ({ id: f.id, name: f.name, href: hrefOf(p, f.id) })),
    terminals: live.filter((r) => !unattended(r)).map((r) => runRow(p, r)),
    thrashing: thrashingOf(p),
    // The budgets written in the fixture are Lantern's; another made-up Product has none.
    room: p.product.id === "lantern" ? said.room : { nearest_cap: null },
    limits: { ...said.limits, stretch: p.limits.stretch, run: p.limits.run, caps: p.product.id === "lantern" ? said.limits.caps : [] },
    machines: machines.filter((m) => m.lines.some((l) => l.product === p.product.id)),
    record: p.record,
    local: true,
    devs_up: 0,
    unbounded: !p.limits.stretch && !(p.product.id === "lantern" && said.limits.caps.length > 0),
    machines_up: (p.machines ?? []).filter((m) => m.up).map((m) => m.name),
  };
}

/** The Product's own budget, above its Releases': what is left of it, and whether it is nearer than the nearest Release's. Null: it has none. */
function ownCap(p) {
  const cap = p.product.cap_cents ?? null;
  if (cap === null) return null;
  const room = cap - p.spent.total_cents;
  const nearest = p.spent.nearest_cap ?? null;
  return { cap_cents: cap, room_cents: room, nearest: nearest === null || room < nearest.room_cents };
}

/**
 * What stops the work at a place, as the kernel's banner says it (`stopped`), for the banner's one short mark: his
 * halt or his pause first, then what stops the whole line (`short`), then a parked Feature, at that
 * Feature and its Tasks alone. Where a hold and another both stand, the other is `also`. Null while the work goes.
 */
function stoppedAt(p, at) {
  const work = workOf(p);
  // A Task of a parked Feature is not worked either: the mark is at the Feature and at its Tasks.
  const task = at ? (p.tasks.find((t) => t.id === at) ?? null) : null;
  const feature = at ? (p.features.find((f) => f.id === at || (task !== null && (task.features ?? []).includes(f.id))) ?? null) : null;
  const inner =
    work.short !== null
      ? { what: work.short.what, thing: work.short.product ?? work.short.release ?? null }
      : feature !== null && feature.status === "parked"
        ? { what: "parked", thing: { id: feature.id, name: feature.name, href: hrefOf(p, feature.id) } }
        : null;
  if (work.hold !== "none") return { what: work.hold, thing: null, since_ms: work.hold_since_ms, ...(work.hold_from_start ? { from_start: true } : {}), ...(inner ? { also: inner.what } : {}) };
  return inner ? { ...inner, since_ms: null } : null;
}

function banner(p, velocityOf = "product", view = mainLine(p), at = null) {
  const stopped = stoppedAt(p, at);
  const base = baseOf(p, view);
  // A Product's variation shows its own figures, as they are written in the fixture.
  const own = p.lineFigures[base.n] ?? null;
  const asks = p.asks.filter((a) => a.state === "open" && !a.ran_on_default);
  const loops = p.pace.loops.slice(-10).map((loop) => loopFigure(p, loop));
  return {
    product: { id: p.product.id, name: p.product.name, href: hrefOf(p), paused: p.product.paused, halted: p.product.halted, running: workOf(p).running },
    velocity: own ? own.velocity : (p.velocities[velocityOf] ?? p.velocities.product),
    pace: own ? own.pace : { ...p.pace, loops, last: loops[loops.length - 1] ?? null },
    estimate: own ? own.estimate : p.estimate,
    needs: { open: asks.length, holding: asks.filter((a) => a.holds).length, href: hrefOf(p) + "/needs",
      thrashing: thrashingOf(p).problem && !asks.some(a => a.kind === "thrashing") ? hrefOf(p) + "?tab=needs&review=runs" + (view.main ? "" : "&v=" + view.n) : undefined,
      to_vet: p.bring?.state === "to_vet" ? hrefOf(p) + "/brought" : null },
    spent: p.spent,
    ...(ownCap(p) !== null ? { product_cap: ownCap(p) } : {}),
    record: p.record,
    of_line: { n: base.n, main: base.main, letter: base.letter },
    no_figures_yet: own !== null && own.velocity.value === null && own.pace.last === null,
    ...(stopped !== null ? { stopped } : {}),
  };
}

const PRODUCTS_CRUMB = { stop: "products", id: null, name: "Products", href: "/" };
const crumb = (p, stop, row) => ({ stop, id: row.id, name: row.name, href: hrefOf(p, row.id) });

const NO_DEV = { state: "no_dev", address: null, commit: null, short: null, asked_ms: null, said: null };

/** Where the line's DEV stands: no address, or the commit the made-up DEV serves against the newest one. */
function devOf(p) {
  const address = p.dev?.address ?? null;
  if (address === null) return NO_DEV;
  const serves = p.devServes;
  if (!serves) return { state: "not_known", address, commit: null, short: null, asked_ms: null, said: "DEV has not been asked yet." };
  return { state: serves.serves === serves.newest ? "on_dev" : "behind", address, commit: serves.serves, short: serves.serves.slice(0, 7), asked_ms: serves.asked_ms, said: null };
}

/** True when a change is tied to a thing: named by it, or (an Outcome, a Release) made for a Feature under it. */
function changeHits(p, row, id) {
  if (!id || id === p.product.id) return true;
  if (row.thing === id || row.features.includes(id) || row.tasks.includes(id)) return true;
  const field = id.startsWith("OUT-") ? "outcome" : id.startsWith("REL-") ? "release" : null;
  return field !== null && row.features.some((f) => p.features.find((x) => x.id === f)?.[field] === id);
}
const countsOf = (rows) => ({ total: rows.length, not_seen: rows.filter((r) => r.seen_ms === null).length, not_vetted: rows.filter((r) => r.vetted_ms === null).length });

// The coding agents a Product's sessions may run on (items 254 to 256), as the kernel lists them: its default first.
// The words under "differs" are the kernel's own (front/src/tools.rs).
const TOOLS = [
  { name: "claude", shown: "Claude Code", command: "claude", loads: ["CLAUDE.md", ".claude/CLAUDE.md"], differs: [], cost_about: false },
  {
    name: "codex",
    shown: "Codex",
    command: "codex",
    loads: ["AGENTS.md"],
    differs: [
      "Codex reports tokens, not dollars. Cost here is an estimate at the published rate, shown as \"about\". It leaves out Codex's own helpers and any session stopped and never resumed, so it runs low; it is not your bill.",
      "Codex's own sign-in pays here. Where that is your plan, the plan's own limit bounds what is spent.",
      "Codex tells its usage only when a session ends, so a stop at a budget or at your limit lands then: the overrun can be a whole session.",
      "A Feature being built by Codex's helpers is unseen: the stream shows only that the session waits for them.",
      "Codex asks once for each folder whether to trust it, and saves the answer in its own settings. A terminal may stop at that question, which is yours to answer.",
      "A terminal session begun fresh is reopened with `codex resume --last` in its folder, which can pick the wrong one where two sessions share a folder.",
      "Codex runs with its sandbox and its approvals off (`--dangerously-bypass-approvals-and-sandbox`): it refuses nothing. Claude Code's auto mode still refuses some things.",
    ],
    cost_about: true,
  },
];
// Owner-local profiles survive navigation and remain independent of existing Products.
const profiles = TOOLS.map(tool => ({ id: tool.name, name: tool.shown, command: tool.command }));
function profileOf(id) {
  const profile = profiles.find(item => item.id === id);
  if (!profile) throw new Refusal(404, "not_found", "That agent profile is no longer available.");
  return profile;
}
function profileSettings(command) {
  const [, quoted, single, bare, model] = /^(?:"([^"]+)"|'([^']+)'|(\S+))(?:\s+(?:--model|-m)(?:=|\s+)([^\s;&|`$<>]+))?$/.exec(command) ?? [];
  const program = quoted ?? single ?? bare;
  const tool = TOOLS.find(item => item.command === program || (program?.startsWith("/") && program.endsWith("/" + item.command)));
  if (!tool) throw new Refusal(400, "invalid", "Use a supported program and an optional model.", { field: "command" });
  return { agent: tool.name, agent_model: model ?? null, agent_command: tool.command === program ? null : program };
}
const generalTasks = [];
function general(body) {
  if (body.action === "add") {
    const id = generalTasks.length + 1;
    generalTasks.unshift({id, action:body.words, assignee:body.assignee, finished_ms:null, result:null});
    return {number:id};
  }
  const row = generalTasks.find(r => r.id === body.number);
  if (!row) throw new Refusal(404, "not_found", "No such General Task.");
  row.finished_ms = own.now_ms;
  row.result = body.action === "consult" ? "Sample advice from the stand-in agent." : "Completed by you.";
  return {number:row.id};
}

function saveProfile(body) {
  const name = body.name?.trim(), command = body.command?.trim();
  if (!name || profiles.some(item => item.id !== body.id && item.name.toLowerCase() === name.toLowerCase())) {
    throw new Refusal(400, "invalid", "Choose a unique name for this profile.", { field: "name" });
  }
  profileSettings(command);
  const profile = { id: body.id ?? randomUUID(), name, command };
  if (body.id) profiles[profiles.indexOf(profileOf(body.id))] = profile;
  else profiles.push(profile);
  send("products", {});
  return { profile };
}
function deleteProfile({ id }) {
  profiles.splice(profiles.indexOf(profileOf(id)), 1);
  send("products", {});
  return { deleted: id };
}
function homeTurn({ text, home }) {
  if (home.scope === "profiles") {
    if (/\?\s*$/.test(text)) return { message: "A profile keeps a name and the command to start your agent. You choose one for each Product." };
    const profile = home.profile ?? {};
    const command = /sonnet/i.test(text) ? "claude --model sonnet" : "codex --model gpt-test";
    return { profile: { id: profile.id, name: profile.name || "Quick", command }, message: "Review the name and command, then save the profile." };
  }
  if (!/\?\s*$/.test(text) && /^(?:a notebook|build |create |bring in |import )/i.test(text)) {
    return { message: "Review your plan and choose the agent to use.", creation: { words: text, bring: /^(?:bring in |import )/i.test(text) } };
  }
  return { message: "You can plan a new Product, bring one in or select a Product to ask about its work." };
}
/** The tool a Product's next session starts on: its own setting, else the first of the list. */
const toolOf = (p) => TOOLS.find((tool) => tool.name === p.product.agent) ?? TOOLS[0];
/** `frame.agent`: the coding agent of the Product in view. */
const agentShown = (p) => (({ name, shown, cost_about }) => ({ name, shown, cost_about }))(toolOf(p));

/** His setting of a Product's coding agent and its command, as the kernel takes it: another tool named empties the command. */
function setAgent(p, body) {
  notStale(p, p.product.id, body.rev, p.product);
  const clear = body.clear ?? [];
  const before = { agent: p.product.agent ?? null, agent_command: p.product.agent_command ?? null, agent_model: p.product.agent_model ?? null, billing: p.product.billing ?? "metered" };
  if (body.billing !== undefined && !["subscription", "metered"].includes(body.billing)) throw new Refusal(400, "invalid", "Choose a payment method.", { field: "billing" });
  if (body.agent_profile !== undefined && (body.agent !== undefined || body.agent_command !== undefined || body.agent_model !== undefined || clear.some(key => key.startsWith("agent")))) {
    throw new Refusal(400, "invalid", "Choose one Agent profile.", { field: "agent_profile" });
  }
  if (body.agent !== undefined && !TOOLS.some((tool) => tool.name === String(body.agent).trim())) {
    throw new Refusal(400, "invalid", "\"" + String(body.agent).trim() + "\" is not a coding agent Provost can start; it can start: " + TOOLS.map((tool) => tool.name).join(", "), { field: "agent" });
  }
  const command = body.agent_command === undefined ? undefined : String(body.agent_command).trim();
  if (command === "") throw new Refusal(400, "invalid", "the command a coding agent is started by is a program's name or its path; to go back to the tool's own, empty it with clear", { field: "agent_command" });
  if (command !== undefined && /[\n\r\0]/.test(String(body.agent_command))) throw new Refusal(400, "invalid", "the command a coding agent is started by is one line: a program's name or its path", { field: "agent_command" });
  if (clear.includes("agent")) {
    delete p.product.agent;
    delete p.product.agent_model;
    delete p.product.agent_command;
  } else if (body.agent !== undefined) {
    if (p.product.agent !== String(body.agent).trim()) {
      delete p.product.agent_command;
      delete p.product.agent_model;
    }
    p.product.agent = String(body.agent).trim();
  }
  if (clear.includes("agent_command")) delete p.product.agent_command;
  else if (command !== undefined) p.product.agent_command = command;
  if (body.agent_profile !== undefined) Object.assign(p.product, profileSettings(profileOf(body.agent_profile).command));
  if (body.billing !== undefined) p.product.billing = body.billing;
  const changed = Object.entries(before).map(([key, value]) => [key, value, p.product[key] ?? (key === "billing" ? "metered" : null)]).filter(([, from, to]) => from !== to).map(([field, from, to]) => ({ kind: "product", id: p.product.id, field, from, to }));
  moved(p, p.product.id);
  const change = wrote(p, "change", [{ kind: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) }], changed);
  return { kind: "product", id: p.product.id, thing: p.product, change };
}

function frame(p, lower = [], velocityOf = "product", view = p ? mainLine(p) : null) {
  // A newer Provost that is ready is carried on every frame, as the kernel carries it; absent when none is.
  const base = { provost: own.provost, zone: own.zone, now_ms: own.now_ms, line: view?.n ?? 1, ...(updateReady !== null ? { update: updateReady } : {}) };
  if (!p) return { ...base, in_view: null, change: null, path: [PRODUCTS_CRUMB], banner: null, changed: null, dev: null, agent: null };
  const crumbs = [{ stop: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) }, ...lower];
  const path = [PRODUCTS_CRUMB, ...(view.main ? crumbs : inLine(crumbs, view.n))];
  const last = lower[lower.length - 1];
  const here = hrefOf(p, last?.id);
  const counts = countsOf(p.changes.filter((row) => changeHits(p, row, last?.id)));
  const changed = { total: counts.total, not_seen: counts.not_seen, href: hrefOf(p) + "/changed" + (last ? "?thing=" + last.id : "") };
  return { ...base, in_view: lineRow(p, view, view, here, last?.id ?? null), change: p.change, path, banner: banner(p, velocityOf, view, last?.id ?? null), changed, dev: devOf(p), agent: agentShown(p) };
}

function find(p, list, id) {
  const row = p[list].find((r) => r.id === id);
  if (!row) throw new Refusal(404, "not_found", "There is no " + id + " in " + p.product.name + ".");
  return row;
}

/** A Feature's path below the Product: its Outcome if it has one, its Release if it has one, then itself. */
function featurePath(p, feature) {
  const lower = [];
  if (feature.outcome) lower.push(crumb(p, "outcome", find(p, "outcomes", feature.outcome)));
  if (feature.release) lower.push(crumb(p, "release", find(p, "releases", feature.release)));
  lower.push(crumb(p, "feature", feature));
  return lower;
}

function glance() {
  const rows = [...products.values()].map((p) => {
    const current = p.releases.find((r) => r.current);
    return {
      id: p.product.id,
      name: p.product.name,
      text: p.product.text,
      href: hrefOf(p),
      banner: banner(p),
      trend: p.trend.slice(-14),
      outcomes_total: p.outcomes.length,
      outcomes_achieved: p.outcomes.filter(o => o.achieved).length,
      variations_live: p.lines.filter((l) => !l.main && l.of === p.product.id && l.state === "live").length,
      current_release: current ? releaseRow(p, current) : null,
      running: workOf(p).running,
      work: workOf(p),
      // What needs him here, as the real kernel lists it on the glance: the open questions, those that pause work first.
      asks: p.asks.filter((a) => a.state === "open" && !a.ran_on_default).sort((a, b) => Number(b.holds) - Number(a.holds)).map((a) => askRow(p, a)),
      changed: { total: countsOf(p.changes).total, not_seen: countsOf(p.changes).not_seen, href: hrefOf(p) + "/changed" },
      bring: p.bring && p.bring.state !== "vetted" ? { state: p.bring.state, since_ms: p.bring.since_ms, href: hrefOf(p) + "/brought" } : null,
    };
  });
  const running = rows.reduce((sum, row) => sum + row.running, 0);
  const holding = rows.reduce((sum, row) => sum + row.banner.needs.holding, 0);
  return { frame: frame(null), stop: "products", page: { profiles, holding, running, products: rows, shut: [], general:generalTasks } };
}

/** A page of a Product on the line asked for: with a variation in view its rows' addresses carry it; the lines' own are theirs. */
function place(query) {
  if (!query.get("product")) {
    if (query.get("deploy") === "true") throw new Refusal(400, "invalid", "Only a Product's own page carries where its bars stand.", { field: "deploy" });
    return glance();
  }
  const p = productOf(query.get("product"));
  const view = viewOf(p, query.get("line"));
  const answer = placeOn(p, query, view);
  if (["product", "outcome", "release", "feature"].includes(answer.stop)) {
    const thing = answer.page.thing;
    const held = p.scopes ?? {};
    const paused = p.product.paused || p.product.halted || p.work.hold !== "none";
    const control = row => ({
      paused: !!held[row.id],
      inherited: paused ? "Product" : [row.outcome, row.release].find((id) => id && held[id]) ?? null,
    });
    answer.page.control = answer.stop === "product" ? { paused, inherited: null } : control(thing);
    for (const key of ["outcomes", "features", "releases"]) {
      if (answer.page[key]) answer.page[key] = answer.page[key].map(row => ({ ...row, control: control(row) }));
    }
  }
  if (answer.stop === "product") {
    answer.page.delivery = deliveryOf(p, view, answer.page);
    answer.page.work.overview = workOverview(answer.page.work, answer.page.delivery.branch);
  }
  if (query.get("deploy") === "true") {
    if (answer.stop !== "product") throw new Refusal(400, "invalid", "Only a Product's own page carries where its bars stand.", { field: "deploy" });
    answer.page.deploy = deployOf(p, view);
  }
  if (query.get("compare") === "true") {
    if (!["product", "outcome", "feature"].includes(answer.stop)) throw new Refusal(400, "invalid", "Only a Product, an Outcome or a Feature has variations to set side by side.", { field: "compare" });
    answer.compare = compareOf(p, query.get("thing"), answer.page.lines);
  }
  if (view.main) return answer;
  const { lines, ...rest } = answer.page;
  return { ...answer, page: lines ? { ...inLine(rest, view.n), lines } : inLine(rest, view.n) };
}

// Keep the demo's summaries tied to the same made-up Runs, commits and checks as their details.
function deliveryOf(p, view, page) {
  const { line, bars, dev, not_on_dev } = deployOf(p, view);
  const active = [];
  const running = page.runs.filter((run) => run.line === view.n && run.state === "running");
  for (const run of running) {
    for (const link of run.features ?? []) {
      const feature = active.find((f) => f.id === link.id);
      if (feature) feature.runs.push(run.id);
      else active.push({ ...link, attempts: attemptsOf(p, link.id), runs: [run.id] });
    }
  }
  const progress = (n, item) => n + " " + item + (n === 1 ? "" : "s") + " in progress";
  const commits = view.main ? p.changes.filter((c) => c.kind === "commit").slice(0, 5)
    .map((c) => ({ commit: c.commit.name, subject: c.title, at_ms: c.at_ms })) : [];
  const tip = commits[0]?.commit ?? null;
  const { standing, commit, at_ms } = bars[2];
  const main_tip = line.branch === "main" ? tip : p.promoted ?? null;
  const verified_main = standing === "pass" && commit === main_tip ? main_tip : null;
  const can_promote = !!(view.main && tip && tip !== main_tip && standing === "pass" && commit === tip);
  const destinations = targets(p).map((target) => ({ ...target, desired: target.version || verified_main,
    commit: null, at_ms: null, healthy: null, note: null, state: "unconfirmed" }));
  return {
    working: active.length ? progress(active.length, "Feature") : running.length ? progress(running.length, "Run") : "No active Runs",
    committed: tip ? line.branch + " · " + tip.slice(0, 8) : "No commits seen",
    dev: !dev ? "Not configured" : !dev.commit ? "Version unknown" : dev.state === "behind" ? not_on_dev.commits + (not_on_dev.commits === 1 ? " commit" : " commits") + " behind" : "On latest commit",
    primary: view.main, main_tip, verified_main, can_promote, automatic: !!p.automatic,
    main: verified_main ? "Verified" : can_promote ? "Ready for review" : "Unverified",
    reason: can_promote ? "The candidate passed its checks." : verified_main ? "This commit passed its checks." : "Waiting for checks on this commit.",
    destinations: view.main ? destinations : [], production: !view.main ? "See the main line" : destinations.length > 1 ? "0 of " + destinations.length + " healthy" : destinations.some(d => d.status_url || d.instructions || d.version || d.commit) ? "Awaiting report" : "Not configured",
    branch: line.branch, base: line.apart_from, tip, base_tip: null, ahead: null, behind: null, last_seen: false,
    active, commits, workspaces: [], compare_url: null, changes_href: hrefOf(p) + "/changed" + (view.main ? "" : "?v=" + view.n),
    dev_version: dev ?? NO_DEV, not_on_dev: not_on_dev?.commits ?? null, production_check: { standing, commit, at_ms },
  };
}

// ---- the three bars of quality: where each stands on the line in view (the Deploy tab) ----

/** Provost's default words for each bar, as the kernel carries them: its question, what it asks, what a red costs. */
const BARS = [
  { bar: "main", question: "May it join the line?", asks: "The change builds with the line, the product still starts, and the checks written for this change pass.", red: "It goes back to the agent that made it. Nothing else waits." },
  { bar: "dev", question: "May it be put where you look at it?", asks: "The main thing each Outcome is for can still be done by a person, start to finish. Small faults do not fail it.", red: "It is not put on DEV; where there is a DEV, it keeps what it serves. The failure is a Task." },
  { bar: "prod", question: "May it be released?", asks: "Everything the Product checks, run whole on one commit, passes, with its speed checks where it has them.", red: "The failures are Tasks. Only the Release waits; the work does not." },
];

/** A Product's own words for its bars: the parts of `way/bars.md` under "## MAIN", "## DEV", "## PROD" (any case); an empty part is not one. */
function ownBars(p) {
  const found = {};
  let at = null;
  for (const line of (p.docs["way/bars.md"]?.text ?? "").split("\n")) {
    const head = /^##\s+(.*?)\s*$/.exec(line);
    if (head || /^#\s/.test(line)) at = head && ["main", "dev", "prod"].includes(head[1].toLowerCase()) ? head[1].toLowerCase() : null;
    else if (at !== null) found[at] = (found[at] ?? "") + line + "\n";
  }
  return Object.fromEntries(Object.entries(found).map(([bar, text]) => [bar, text.trim()]).filter(([, text]) => text !== ""));
}

/** Where a line's three bars stand, as written (dev/fixtures/deploy.json) or as POST /dev/bars last set them: "none" for all else. */
function marksOf(p, n) {
  p.bars ??= structuredClone(deployFixture[p.product.id]?.standing ?? {});
  return { main: "none", dev: "none", prod: "none", ...(p.bars[n] ?? {}) };
}

/** The contract's `page.deploy`: nothing is worked out, the checks a mark stands on are the fixture's. */
function deployOf(p, view) {
  const made = deployFixture[p.product.id] ?? null;
  const stands = marksOf(p, view.n);
  const own = ownBars(p);
  const landed = view.main && made?.landed ? { ...made.landed, name: p.features.find((f) => f.id === made.landed.feature)?.name ?? null, short: made.landed.commit.slice(0, 8), no_bar: made.landed.no_bar ?? 0 } : null;
  // The pass that landed a commit, so a commit can be said by its Feature: the stand-in knows the one landing.
  const same = (a, b) => typeof a === "string" && typeof b === "string" && (a.startsWith(b) || b.startsWith(a));
  const passOf = (commit) => (landed !== null && same(landed.commit, commit) ? landed : null);
  let dev = null;
  if (view.main) {
    const its = devOf(p);
    if (its.address !== null) dev = { ...its, short: its.commit !== null ? its.commit.slice(0, 8) : null, since_ms: its.commit !== null ? (made?.served_since_ms ?? null) : null, pass: passOf(its.commit), asked: null };
  } else if (view.dev?.address && ["on_dev", "behind"].includes(view.dev.state)) dev = { state: "on_dev", address: view.dev.address, commit: null, short: null, asked_ms: null, said: null, since_ms: view.dev.since_ms, pass: null, asked: null };
  const bars = BARS.map((words) => {
    const standing = made ? stands[words.bar] : "none";
    const canned = standing === "none" ? null : made.checks[words.bar];
    const checks = canned ? canned[standing] : [];
    return {
      ...words,
      ...(own[words.bar] !== undefined ? { asks: own[words.bar], red: "", own: true } : { own: false }),
      standing,
      commit: canned?.commit ?? null,
      short: canned ? canned.commit.slice(0, 8) : null,
      at_ms: checks.length > 0 ? Math.max(...checks.map((check) => check.at_ms)) : null,
      checks,
      pass: canned ? passOf(canned.commit) : null,
      since: !canned || !view.main ? null : (made.since?.[words.bar] ?? (words.bar === "main" ? 0 : null)),
    };
  });
  // Whether DEV serves the commit its bar stands on: said only where both are known.
  if (dev !== null && dev.commit !== null && bars[1].commit !== null) dev.asked = same(dev.commit, bars[1].commit);
  // What is coming up at MAIN (POST /dev/bars?coming=red|pass|none): one pass at work over the first Feature being built.
  const building = p.features.find((f) => f.status === "building") ?? null;
  const coming = view.main && made && building !== null && (p.coming === "red" || p.coming === "pass") ? [{ loop: "LOOP-90", feature: building.id, name: building.name, standing: p.coming, checks: [{ ...made.checks.main[p.coming][0], id: "CHK-90" }] }] : [];
  return {
    line: { n: view.n, main: view.main, branch: view.main ? (p.besideOwn ? "agents-work" : (p.product.main_branch ?? "main")) : "provost/line-" + view.n, apart_from: view.main ? (p.besideOwn ?? p.bring?.apart_from ?? null) : null },
    bars,
    landed,
    coming,
    no_bar: view.main ? (made?.no_bar ?? 0) : 0,
    dev,
    not_on_dev: dev !== null && dev.commit !== null ? { commits: dev.state === "behind" ? (made?.not_on_dev ?? 1) : 0 } : null,
    marks: p.lines.filter((l) => !l.main && l.state === "live" && productLevel(p, l)).map((l) => ({ line: l.n, ...marksOf(p, l.n) })),
    machines: p.machines ?? [],
  };
}

/** POST /dev/bars?product=lantern&line=1&main=pass&dev=red&prod=none: where a line's bars stand is set by hand. */
function barsMove(query) {
  const p = productOf(query.get("product") ?? "lantern");
  const n = Number(query.get("line") ?? 1);
  const now = marksOf(p, n);
  for (const bar of ["main", "dev", "prod"]) {
    const to = query.get(bar);
    if (to === null) continue;
    if (!["pass", "red", "none"].includes(to)) throw new Refusal(400, "invalid", "A bar stands at pass, red or none.", { field: bar });
    now[bar] = to;
  }
  p.bars[n] = now;
  // silent=1: its DEV has not answered. beside=<branch>: it is worked on a branch beside the repository's own.
  if (query.get("silent") === "1") p.devServes = null;
  if (query.get("beside") !== null) p.besideOwn = query.get("beside") || null;
  if (query.get("coming") !== null) p.coming = query.get("coming");
  wrote(p, "check record", []);
  return { line: n, ...now };
}

function placeOn(p, query, view) {
  const thing = query.get("thing");
  const outcomeRow = (r) => ({ ...withHref(p, r), variations: variationsOf(p, r.id, view) });
  const featureRow = (q, r) => ({ ...withHref(q, counted(q, r)), variations: variationsOf(q, r.id, view) });
  if (!thing) {
    const { paused, halted, ...about } = p.product;
    const mine = p.runs.filter((r) => unattended(r) && r.line === 1);
    return {
      frame: frame(p, [], "product", view),
      stop: "product",
      page: {
        thing: about,
        lines: linesOf(p, null, view),
        outcomes: p.outcomes.map(outcomeRow),
        releases: p.releases.map((r) => releaseRow(p, r)),
        features: p.features.map((r) => featureRow(p, r)),
        doc: docRef(p, "vision.md"),
        work: workOf(p),
        runs: [...mine.filter(going), ...mine.filter((r) => !going(r)).slice(0, 5)].map((r) => runRow(p, r)),
        terminals: p.runs.filter((r) => !unattended(r) && going(r)).map((r) => runRow(p, r)),
        bring: bringOf(p),
      },
    };
  }
  const kind = thing.split("-")[0];
  if (kind === "OUT") {
    const row = find(p, "outcomes", thing);
    return {
      frame: frame(p, [crumb(p, "outcome", row)], "product", view),
      stop: "outcome",
      page: { thing: outcomeRow(row), lines: linesOf(p, thing, view), features: p.features.filter((f) => f.outcome === thing).map((f) => featureRow(p, f)), doc: docRef(p, "outcomes/" + thing + ".md") },
    };
  }
  if (kind === "REL") {
    const row = find(p, "releases", thing);
    return {
      frame: frame(p, [crumb(p, "release", row)], thing, view),
      stop: "release",
      page: { thing: releaseRow(p, row), features: p.features.filter((f) => f.release === thing).map((f) => featureRow(p, f)), doc: docRef(p, "releases/" + thing + ".md") },
    };
  }
  if (kind === "FEA") {
    const row = find(p, "features", thing);
    const link = (list, id) => (id ? { id, name: find(p, list, id).name, href: hrefOf(p, id) } : null);
    return {
      frame: frame(p, featurePath(p, row), row.release ?? "product", view),
      stop: "feature",
      page: {
        thing: featureRow(p, row),
        outcome: link("outcomes", row.outcome),
        release: link("releases", row.release),
        lines: linesOf(p, thing, view),
        tasks: p.tasks.filter((t) => t.features.includes(thing)).map((t) => taskRow(p, t)),
        passes: passesOf(p, thing),
        checks: p.checks.filter((c) => c.features.includes(thing)).map(({ features, ...check }) => check),
        doc: docRef(p, "features/" + thing + ".md"),
        // Who is at work on it: the session of the line in view, with a pass open over it.
        runs: atWorkOn(p, thing, baseOf(p, view).n).map((r) => runRow(p, r)),
      },
    };
  }
  if (kind === "TSK") {
    const task = find(p, "tasks", thing);
    const by = query.get("f");
    const inView = by && task.features.includes(by) ? by : (task.features[0] ?? null);
    const feature = inView ? find(p, "features", inView) : null;
    const lower = feature ? featurePath(p, feature) : [];
    lower.push(crumb(p, "task", task));
    const landed = task.loop ? p.pace.loops.find((l) => l.id === task.loop) : null;
    const open = task.loop ? (p.loops_open ?? []).find((l) => l.id === task.loop) : null;
    const loop = landed ? loopFigure(p, landed) : open ? { id: open.id, launched_ms: open.launched_ms, landed_ms: null } : null;
    return {
      frame: frame(p, lower, feature?.release ?? "product", view),
      stop: "task",
      page: {
        thing: { ...taskRow(p, task), text: task.text },
        features: task.features.map((id) => ({ id, name: find(p, "features", id).name, href: hrefOf(p, id) })),
        feature: inView,
        loop,
        siblings: inView ? p.tasks.filter((t) => t.features.includes(inView)).map((t) => taskRow(p, t)) : [taskRow(p, task)],
      },
    };
  }
  throw new Refusal(404, "not_found", "There is no " + thing + " in " + p.product.name + ".");
}

/** True for a choice that ran on its default and that he has not vetted: listed under "Yours to vet", never counted. */
const toVet = (a) => a.ran_on_default && !a.vetted_ms && (a.state === "open" || a.state === "decided");
/** True for what is on the list he works through: open or parked, and not gone on by a default; and, last, what he dismissed (kept, to bring back). */
const listed = (a) => ((a.state === "open" || a.state === "parked") && !a.ran_on_default) || a.state === "dismissed";

/** An ask as the contract gives it: the fixture's row, its place as a link, and the fields a fixture may leave out. */
function askRow(p, a) {
  const { touches, run, ...row } = a;
  return {
    his_alone: false, answer: null, decided_ms: null, settled_by: null, vetted_ms: null, gives: null, secret_name: null,
    ...row,
    thing: a.thing ? { ...a.thing, href: hrefOf(p, a.thing.id) } : null,
    href: hrefOf(p) + "/needs/" + a.id,
  };
}

function findAsk(p, id) {
  const ask = p.asks.find((a) => a.id === id);
  if (!ask) throw new Refusal(404, "not_found", "There is no " + (id ?? "such ask") + " in " + p.product.name + ".");
  return ask;
}

/** "Ready for you to check": a live variation, not chosen, with work of its own finished (the fixture's `ready_ms`) and nothing running. */
function readyOf(p) {
  return p.lines
    .filter((l) => !l.main && l.state === "live" && l.chosen === null && l.running === 0 && l.ready_ms != null)
    .map((l) => {
      const line = lineRow(p, l, mainLine(p), hrefOf(p), null);
      return { line, thing: line.of, href: line.compare_href, ready_ms: l.ready_ms };
    });
}

function needs(query) {
  const p = productOf(query.get("product"));
  const rank = (a) => (a.state === "open" ? (a.holds ? 0 : 1) : a.state === "dismissed" ? 3 : 2);
  const asks = p.asks
    .filter(listed)
    .map((a) => askRow(p, a))
    .sort((a, b) => rank(a) - rank(b) || b.raised_ms - a.raised_ms);
  const vet = { defaults: p.asks.filter(toVet).map((a) => askRow(p, a)), changes: { not_seen: countsOf(p.changes).not_seen, not_vetted: countsOf(p.changes).not_vetted, href: hrefOf(p) + "/changed" }, variations: readyOf(p), brought: p.bring?.state === "to_vet" ? { state: "to_vet", href: hrefOf(p) + "/brought", since_ms: p.bring.since_ms } : null };
  const assignments = asks.filter(a => a.state === "open").map(a => ({
    key:a.id, assignee:"user", action:a.question, scope:a.kind, state:a.holds ? "holding" : "open", href:a.href, links:[a.thing ?? thingLink(p,p.product.id)]
  }));
  const product = thingLink(p,p.product.id);
  if (vet.brought) assignments.push({key:"Plan", assignee:"user", action:"Review the proposed plan.", scope:"Plan", state:"review", href:vet.brought.href, links:[product]});
  const answer = { frame: frame(p), asks, vet, thrashing: repeatedWork(p), assignments };
  if (answer.frame.banner.needs.thrashing) assignments.push({key:"Runs", assignee:"agent", action:"Review repeated work", scope:"Runs", state:"open", href:answer.frame.banner.needs.thrashing, links:[product]});
  if (query.get("tasks")) for (const task of p.tasks) {
    const ids = new Set(task.features);
    for (const f of p.features.filter(f => ids.has(f.id))) for (const id of [f.outcome,f.release]) if (id) ids.add(id);
    assignments.push({key:task.id, assignee:"agent", action:task.name, state:task.state, scope:"", href:taskRow(p,task).href,
      links: task.linked ? [task.linked] : [...Array.from(ids,id => thingLinkOrGone(p,id)), product]});
  }
  if (query.get("ask")) {
    const a = findAsk(p, query.get("ask"));
    answer.detail = {
      ask: askRow(p, a),
      raised: { by: a.raised_by, at_ms: a.raised_ms, run_href: a.run ? hrefOf(p) + "/run/" + a.run : null },
      touches: (a.touches ?? []).map((id) => thingLink(p, id)),
      says: p.says.filter((say) => say.ask === a.id).map((say) => sayRow(p, say)),
    };
  }
  return answer;
}

function measures(query) {
  const p = productOf(query.get("product"));
  const number = (r) => Number(r.id.split("-")[1]);
  const figured = p.releases.filter((r) => p.velocities[r.id]).sort((a, b) => (a.state === "met") - (b.state === "met") || number(a) - number(b));
  const dated = new Set(p.releases.filter((r) => r.starts && r.due).map((r) => r.id));
  const b = banner(p);
  return {
    frame: frame(p),
    velocities: [p.velocities.product, ...figured.map((r) => p.velocities[r.id])],
    trend: p.trend.slice(-30),
    pace: b.pace,
    estimate: p.estimate,
    outside: p.releases
      .filter((r) => !dated.has(r.id))
      .map((r) => ({ id: r.id, name: r.name, href: hrefOf(p, r.id), features: r.features_total })),
    features: p.features.filter((f) => dated.has(f.release)).map((f) => featureRow(p, f)),
    no_figures_yet: false,
  };
}

function cost(query) {
  const p = productOf(query.get("product"));
  // The Product's own machines, as its agents recorded them: written in the fixture, where it has any.
  return { frame: frame(p), spent: p.spent, figures: p.figures.slice(0, 20), caps: p.caps, machines: p.machines ?? [] };
}

function reportAt(p, at) {
  if (at === null) return p.change;
  if (!/^[0-9]+$/.test(at) || Number(at) > p.change) throw new Refusal(400, "invalid", "There is no change " + at + " in " + p.product.name + ".", { field: "at" });
  return Number(at);
}

function report(query) {
  const p = productOf(query.get("product"));
  const dated = p.releases.filter((r) => r.starts && r.due && r.state !== "dropped");
  const scope = p.velocities.product.scope;
  return {
    frame: frame(p),
    at_ms: own.now_ms,
    // `at`: the report as it was at that change. The stand-in holds no past figures: it answers today's, named as that change.
    change: reportAt(p, query.get("at")),
    velocity: p.velocities.product,
    spent: p.spent,
    estimate: p.estimate,
    progress: {
      done: scope.done,
      of: scope.of,
      outcomes_achieved: p.report.outcomes_achieved,
      outcomes_total: p.outcomes.length,
      releases: dated.map((r) => ({ id: r.id, name: r.name, state: r.state, done: r.features_done, of: r.features_total, due: r.due })),
    },
    outside: p.releases.filter((r) => !(r.starts && r.due)).map((r) => ({ id: r.id, name: r.name, features: r.features_total })),
  };
}

/** The two ends of a record in question, made up: this machine's last change, and a remote one change further on another way. */
function movedOf(p) {
  return {
    ours: { change: p.change, commit: "9b1d3e5a", at_ms: own.now_ms - 3600000 },
    theirs: { change: p.change - 1, commit: "4f2a91c0", at_ms: own.now_ms - 600000 },
    ours_only: 2,
    theirs_only: 1,
  };
}

/** POST /api/change with `record`, his alone: which record stands. Either way the record is stored again. */
function ruleRecord(p, body) {
  if (body.thing !== p.product.id) throw new Refusal(400, "invalid", "The record is the Product's own: name the Product's id as the thing.", { field: "record" });
  if (body.record !== "ours" && body.record !== "theirs") throw new Refusal(400, "invalid", "Which record stands: ours (this machine's) or theirs (the remote's).", { field: "record" });
  if (p.record.state !== "remote_moved") throw new Refusal(400, "invalid", "The record on the remote is not in question: there is nothing to rule on.", { field: "record" });
  const was = movedOf(p);
  p.record = { ...p.record, state: "stored", reason: null, read_only: false, waiting: 0, waiting_since_ms: null };
  const change = wrote(p, "change", [{ kind: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) }], [{ id: p.product.id, field: "record", from: "moved on the remote by another hand, to " + was.theirs.commit, to: body.record === "ours" ? "this machine's stands, at his word" : "the remote's stands, at his word" }]);
  return { kind: "product", id: p.product.id, ruled: body.record, over: body.record === "ours" ? was.theirs.commit : null, dropped: body.record === "theirs" ? was.ours_only : 0, change, record: p.record };
}

function history(query) {
  const p = productOf(query.get("product"));
  const thing = query.get("thing");
  const before = query.get("before") ? Number(query.get("before")) : Infinity;
  const limit = Math.min(200, Math.max(1, Number(query.get("limit") ?? 50)));
  const rows = p.history.filter((h) => h.n < before && (!thing || h.things.some((t) => t.id === thing)));
  // The record's own part: what was noticed about it, and both ends while its branch on the remote stands moved.
  const record = { said: p.record_said ?? [], said_before: 0, moved: p.record.state === "remote_moved" ? movedOf(p) : null };
  return { frame: frame(p), entries: rows.slice(0, limit), more: rows.length > limit, record };
}

function specRead(query) {
  const p = productOf(query.get("product"));
  const name = query.get("name");
  if (!name) return { docs: Object.keys(p.docs).map((n) => docRef(p, n)) };
  const doc = docRef(p, name);
  if (!doc) throw new Refusal(404, "not_found", "text not found");
  return { doc, text: p.docs[name].text };
}

function since(query) {
  const p = productOf(query.get("product"));
  const after = Number(query.get("after"));
  const changes = p.history.filter((h) => h.n > after).map((h) => ({ n: h.n, line: h.line, command: h.command, things: h.things.map((t) => t.id) }));
  const gap = !Number.isInteger(after) || after > p.change || changes.length !== p.change - after;
  return { product: p.product.id, change: p.change, gap, changes: gap ? [] : changes.reverse() };
}

// ---- speaking: his words, Provost's replies, what stands ----

const LISTS = { OUT: ["outcomes", "outcome"], REL: ["releases", "release"], FEA: ["features", "feature"], TSK: ["tasks", "task"] };

/** A thing as a link, from its id: the Product's own id, an ask, or an Outcome, Release, Feature or Task. Refused when it is not there. */
function thingLink(p, id, field = "thing") {
  if (id === p.product.id) return { kind: "product", id, name: p.product.name, href: hrefOf(p) };
  if (typeof id !== "string") throw new Refusal(400, "invalid", field + " is a thing's id.", { field });
  if (id.startsWith("ASK-")) {
    const ask = p.asks.find((a) => a.id === id);
    if (!ask) throw new Refusal(404, "not_found", "There is no " + id + " in " + p.product.name + ".");
    return { kind: "ask", id, name: ask.question, href: hrefOf(p) + "/needs/" + id };
  }
  const list = LISTS[id.split("-")[0]];
  if (!list) throw new Refusal(404, "not_found", "There is no " + id + " in " + p.product.name + ".");
  return { kind: list[1], id, name: find(p, list[0], id).name, href: hrefOf(p, id) };
}

/** A thing that may have been taken away since (a Task made and then taken back): named as it was, with no page. */
function thingLinkOrGone(p, id) {
  try {
    return thingLink(p, id);
  } catch (error) {
    if (!(error instanceof Refusal)) throw error;
    return { kind: "task", id, name: "(taken back)", href: hrefOf(p) };
  }
}

function sayRow(p, say) {
  const run = say.turn.run;
  return {
    file: null,
    ...say,
    level: thingLinkOrGone(p, say.level),
    at: say.at ? thingLinkOrGone(p, say.at) : null,
    turn: { state: say.turn.state, run, href: run ? hrefOf(p) + "/run/" + run : null },
    replies: say.replies.map((reply) => ({
      ...reply,
      placed: reply.placed ? thingLinkOrGone(p, reply.placed) : null,
      did: reply.did.map(({ undo, ...row }) => ({ ...row, thing: row.thing ? thingLinkOrGone(p, row.thing) : null })),
      can_take_back: reply.can_take_back && say.taken_back_ms === null,
    })),
  };
}

const standingRow = (p, row) => ({ ...row, thing: thingLink(p, row.thing) });
const sayNumber = (say) => Number(say.id.split("-")[1]);

function conversation(query) {
  const p = productOf(query.get("product"));
  const thing = query.get("thing");
  const ask = query.get("ask");
  const about = ask ? thingLink(p, ask, "ask") : thing ? thingLink(p, thing) : null;
  const line = Number(query.get("line") ?? 1);
  const limit = Number(query.get("limit") ?? 30);
  if (!Number.isInteger(limit) || limit < 1 || limit > 100) throw new Refusal(400, "invalid", "limit is 1 to 100.", { field: "limit" });
  const before = query.get("before") ? Number(query.get("before")) : Infinity;
  if (Number.isNaN(before)) throw new Refusal(400, "invalid", "before is a SAY's number.", { field: "before" });
  const rows = p.says
    .filter((say) => say.line === line && sayNumber(say) < before)
    .filter((say) => (ask ? say.ask === ask : !thing || say.level === thing || say.at === thing))
    .filter((say) => query.get("outside") !== "true" || say.outside);
  const lower = thing && !ask && thing !== p.product.id ? place(new URLSearchParams({ product: p.product.id, thing })).frame : frame(p);
  return { frame: lower, about, says: rows.slice(-limit).map((say) => sayRow(p, say)), more: rows.length > limit };
}

function notReadOnly(p) {
  if (p.record.read_only) throw new Refusal(503, "read_only", "This Product can only be read here.", { reason: "not_holder" });
}

/** The made-up turn's answer to his words: what it says, and what it changes. Only enough to see the rail work. */
function answerOf(p, say) {
  const text = say.text;
  const level = thingLink(p, say.level);
  const reply = { by: "provost", will: null, text: "", intervention: "none", placed: null, did: [], offers: [], can_take_back: false };
  const due = /^Make it due (\d{4}-\d{2}-\d{2})\.?$/.exec(text.trim());
  if (text.includes("fake: mute")) {
    return { ...reply, by: "program", text: "Kept. No turn answered these words, and nothing was changed." };
  }
  if (text.includes("fake: offer")) {
    const offer = { label: "Pause " + p.product.name, command: "pause", input: { product: p.product.id }, spends: false };
    return { ...reply, intervention: "answer", will: "Pausing is yours alone.", text: "I do not pause the work myself. Press the button and it is paused at your word.", offers: [offer] };
  }
  if (say.thrashing) return { ...reply, intervention: "answer", text: repeatedWork(p).reason };
  if (say.view_run) return { ...reply, intervention: "answer", text: say.view_run + " is " + findRun(p, say.view_run).state + "." };
  if (say.delivery) {
    const form = say.delivery;
    const saved = targets(p).find((target) => target.id === form.id);
    const name = form.name || saved?.name;
    if (text.trim() === "fake: save destination" && name) {
      try {
        saveDestination({ product: p.product.id, ...form, name });
        return { ...reply, text: name + " saved. Nothing was deployed." };
      } catch (error) {
        return { ...reply, text: error.message };
      }
    }
    return { ...reply, text: saved
      ? saved.name + (saved.version ? " is pinned to " + saved.version.slice(0, 8) + "." : " follows verified main.")
      : "Production destinations for " + p.product.name + ": " + (targets(p).map((row) => row.name).join(", ") || "none") + "." };
  }
  if (say.outside || text.startsWith("Feedback from")) {
    return { ...reply, intervention: "outside", placed: say.level, will: "Something from outside, about " + (level.kind === "product" ? level.name : level.id) + ".", text: "Kept with what came from outside. Nothing is changed on it until you say what to do with it." };
  }
  if (/^From now on\b/i.test(text.trim())) {
    const row = { id: "STD-" + (p.standing.length + 1), kind: "how", text: text.trim().replace(/^From now on,?\s*/i, "").replace(/^./, (c) => c.toUpperCase()), state: "stands", thing: say.level, ask_kind: null, words: { say: say.id, text, said_ms: say.said_ms }, made_ms: own.now_ms, changed_ms: null, doc: null };
    p.standing.push(row);
    const n = wrote(p, "stand", [{ kind: "standing", id: row.id, name: null, href: null }]);
    return { ...reply, intervention: "standing", placed: say.level, will: "It stands, until you lift it.", text: "Kept as " + row.id + ". Every agent that works below " + (level.kind === "product" ? level.name : level.id) + " is told it.", did: [{ change: n, command: "stand", thing: say.level, field: null, from: null, to: row.id, undo: { standing: row.id } }], can_take_back: true };
  }
  if (due && level.kind === "release") {
    const release = find(p, "releases", level.id);
    const from = release.due;
    release.due = due[1];
    const n = wrote(p, "change", [{ kind: "release", id: release.id, name: release.name, href: level.href }], [{ kind: "release", id: release.id, field: "due", from, to: release.due }]);
    return { ...reply, intervention: "redirection", placed: level.id, will: "Its due date moves. Nothing else of " + level.id + " is touched.", text: level.id + " is due " + release.due + " now.", did: [{ change: n, command: "change", thing: level.id, field: "due", from, to: release.due, undo: { due: from } }], can_take_back: true };
  }
  if (text.trim().endsWith("?")) {
    return { ...reply, intervention: "question", text: "A made-up answer: this stand-in has no turn that can weigh a question. The real one reads the record and answers in a sentence or two." };
  }
  if (level.kind === "feature" || level.kind === "task") {
    const features = level.kind === "feature" ? [level.id] : find(p, "tasks", level.id).features;
    const task = { id: "TSK-" + (Math.max(0, ...p.tasks.map((t) => Number(t.id.split("-")[1]))) + 1), name: text.split("\n")[0].slice(0, 80), features, role: null, loop: null, state: "ready", result: null, landed_ms: null, claimed: false, text };
    p.tasks.push(task);
    const n = wrote(p, "make", [{ kind: "task", id: task.id, name: task.name, href: hrefOf(p, task.id) }]);
    return { ...reply, intervention: "correction", placed: features[0] ?? level.id, will: "One Task under " + (features[0] ?? level.id) + ". Nothing wider.", text: "It goes to " + (features[0] ?? level.id) + " as one Task, " + task.id + ". It holds the Feature's \"done\" until it is finished or dropped.", did: [{ change: n, command: "make", thing: task.id, field: null, from: null, to: null, undo: { task: task.id } }], can_take_back: true };
  }
  return { ...reply, intervention: "change", placed: say.level, will: "A change, at " + (level.kind === "product" ? level.name : level.id) + ".", text: "Kept at " + (level.kind === "product" ? level.name : level.id) + ". This stand-in changes nothing on words like these; the real turn would say what it will do with them." };
}

/** The made-up turn ends: its reply is written, its run is ended, and open pages are told. */
function answerSay(p, say) {
  const r = say.turn.run ? p.runs.find((row) => row.id === say.turn.run) : null;
  if (say.text.includes("fake: fail")) {
    say.turn.state = "failed";
    if (r) endRun(p, r, "crashed", "The made-up turn failed, as asked.");
    return;
  }
  const made = answerOf(p, say);
  own.now_ms += 1000;
  say.replies.push({ id: "RPL-" + (p.says.reduce((sum, row) => sum + row.replies.length, 0) + 1), at_ms: own.now_ms, ...made });
  say.turn.state = made.by === "program" ? "none" : "answered";
  if (r) endRun(p, r, "finished", "Answered " + say.id + ".");
  wrote(p, "reply", [{ kind: "say", id: say.id, name: null, href: null }]);
}

function say(body, from = "hud") {
  if (body.home) return homeTurn(body);
  const p = productOf(body.product);
  notReadOnly(p);
  const text = body.text;
  if (typeof text !== "string" || text.length < 1 || text.length > 200000) throw new Refusal(400, "invalid", "Your words are 1 to 200,000 characters.", { field: "text" });
  if (text.includes("fake: refuse")) throw new Refusal(400, "invalid", "The stand-in refuses these words, as asked.", { field: "text" });
  const level = body.about ?? p.product.id;
  const at = body.at ?? level;
  thingLink(p, level, "about");
  thingLink(p, at, "at");
  if (body.ask !== undefined) thingLink(p, body.ask, "ask");
  if ((body.file_name === undefined) !== (body.file_text === undefined)) throw new Refusal(400, "invalid", "A file is given whole, with its name.", { field: body.file_name === undefined ? "file_name" : "file_text" });
  if (body.file_name !== undefined && (typeof body.file_name !== "string" || body.file_name.trim() === "" || body.file_name.length > 120 || /[\\/]/.test(body.file_name) || body.file_name.startsWith("."))) throw new Refusal(400, "invalid", "A file's name is one plain name of at most 120 characters, with no folder in it.", { field: "file_name" });
  own.now_ms += 1000;
  const id = "SAY-" + (p.says.length + 1);
  // A file given with the words is kept whole as a document, written before the words' own entry.
  let file = null;
  if (body.file_name !== undefined) {
    const name = "given/" + id + "/" + body.file_name;
    p.docs[name] = { revision: 1, changed_ms: own.now_ms, text: body.file_text };
    file = { name, bytes: Buffer.byteLength(body.file_text, "utf8"), revision: 1 };
  }
  // The turn is a run of its own kind: it works for a moment and ends when it has answered.
  const session = randomUUID();
  const run = {
    id: "RUN-" + (Math.max(0, ...p.runs.map(numberOf)) + 1), kind: "conversation", line: body.line ?? 1, task: null, at: null, role: null,
    machine: { id: "here", name: "this machine", here: true }, state: "running", waiting_for: null, made_ms: own.now_ms, started_ms: own.now_ms, ended_ms: null, last_heard_ms: own.now_ms,
    in_flight: null, attempts: 1, woke: null, end: null, cost_cents: 0, cost_counted: true, paid_by: "sign_in", session, of_run: null, held_by: null,
    can: { halt: true, open_session: false, open_session_why: "live" },
  };
  p.runs.unshift(run);
  const kept = { id, line: body.line ?? 1, text, delivery: body.delivery, view_run: body.view_run, thrashing: body.thrashing, said_ms: own.now_ms, from, level, at, ask: body.ask ?? null, pointed: body.pointed ?? null, outside: body.outside === true, taken_back_ms: null, turn: { state: "working", run: run.id }, replies: [], file };
  p.says.push(kept);
  const change = wrote(p, "say", [{ kind: "say", id, name: null, href: null }]);
  const timer = setTimeout(() => {
    replying.delete(timer);
    answerSay(p, kept);
  }, REPLY_MS);
  replying.add(timer);
  return { kind: "say", id, thing: sayRow(p, kept), change };
}

function takeBack(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const kept = p.says.find((row) => row.id === body.say);
  if (!kept) throw new Refusal(404, "not_found", "There is no " + (body.say ?? "such words") + " in " + p.product.name + ".");
  if (kept.taken_back_ms !== null) throw new Refusal(409, "stale", "Those words were already taken back.", { current: sayRow(p, kept) });
  const did = kept.replies.flatMap((reply) => reply.did);
  if (did.length === 0) throw new Refusal(400, "invalid", "Nothing was changed on those words, so there is nothing to take back.", { field: "say" });
  const put_back = [];
  const left = [];
  for (const row of did) {
    const link = row.thing ? thingLinkOrGone(p, row.thing) : null;
    if (row.undo?.standing) {
      const standing = p.standing.find((s) => s.id === row.undo.standing);
      if (standing.state === "lifted") {
        left.push({ thing: link, why: standing.id + " was already lifted by you." });
        continue;
      }
      standing.state = "lifted";
      standing.changed_ms = own.now_ms;
      put_back.push({ change: p.change + 1, command: "standing", thing: link, field: standing.id, from: "stands", to: "lifted" });
    } else if (row.undo && "due" in row.undo) {
      const release = find(p, "releases", row.thing);
      put_back.push({ change: p.change + 1, command: "change", thing: link, field: "due", from: release.due, to: row.undo.due });
      release.due = row.undo.due;
    } else if (row.undo?.task) {
      const task = p.tasks.find((t) => t.id === row.undo.task);
      if (!task || !isOpen(task)) {
        left.push({ thing: link, why: "It is finished or dropped already." });
        continue;
      }
      task.state = "dropped";
      put_back.push({ change: p.change + 1, command: "drop", thing: link, field: "state", from: "open", to: "dropped" });
    }
  }
  kept.taken_back_ms = own.now_ms + 60000;
  const change = wrote(p, "take back", [{ kind: "say", id: kept.id, name: null, href: null }]);
  return { kind: "say", id: kept.id, thing: sayRow(p, kept), put_back, left, change };
}

function standing(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const text = typeof body.text === "string" ? body.text.trim() : "";
  let row;
  if (body.id !== undefined) {
    row = p.standing.find((s) => s.id === body.id);
    if (!row) throw new Refusal(404, "not_found", "There is no " + body.id + " in " + p.product.name + ".");
    if (row.state === "lifted") throw new Refusal(409, "stale", row.id + " was already lifted.", { current: standingRow(p, row) });
    if (body.lift === true) row.state = "lifted";
    else if (text !== "") row.text = text;
    else throw new Refusal(400, "invalid", "Say its new words, or lift it.", { field: "text" });
    row.changed_ms = own.now_ms;
  } else {
    if (text === "") throw new Refusal(400, "invalid", "What stands needs its words.", { field: "text" });
    if (body.kind !== undefined && !["how", "product", "answer"].includes(body.kind)) throw new Refusal(400, "invalid", "kind is how, product or answer.", { field: "kind" });
    const thing = body.thing ?? p.product.id;
    thingLink(p, thing);
    row = { id: "STD-" + (p.standing.length + 1), kind: body.kind ?? "how", text, state: "stands", thing, ask_kind: null, words: { say: null, text, said_ms: own.now_ms }, made_ms: own.now_ms, changed_ms: null, doc: null };
    p.standing.push(row);
  }
  const change = wrote(p, "standing", [{ kind: "standing", id: row.id, name: null, href: null }]);
  return { kind: "standing", id: row.id, thing: standingRow(p, row), change };
}

// ---- configuring: every row with its revision ----

/** A thing's revision: 1 as the fixture has it, one more with each change of it. */
function revOf(p, id) {
  return (p.revs ??= {})[id] ?? 1;
}
function moved(p, id) {
  (p.revs ??= {})[id] = revOf(p, id) + 1;
}
/** A change that names the revision its page read is refused when the thing has moved on since. */
function notStale(p, id, rev, current) {
  if (rev !== undefined && rev !== revOf(p, id)) throw new Refusal(409, "stale", id + " has changed since it was read.", { current });
}

function configure(query) {
  const p = productOf(query.get("product"));
  // Configure is left as it is (item 251): the Product's own budget is not among its rows.
  const { paused, halted, cap_cents: _own, ...about } = p.product;
  const withRev = (row) => ({ ...row, rev: revOf(p, row.id) });
  // The coding agent: what he set (null where none), the one the next session starts on, and the ones he may choose.
  const tool = toolOf(p);
  const set = { agent: p.product.agent ?? null, agent_command: p.product.agent_command ?? null, agent_model: p.product.agent_model ?? null, billing: p.product.billing ?? "metered" };
  const match = profiles.find(({ command }) => {
    const profile = profileSettings(command);
    return profile.agent === tool.name && (profile.agent_command ?? tool.command) === (set.agent_command ?? tool.command) && profile.agent_model === set.agent_model;
  });
  return {
    frame: frame(p),
    product: withRev({ ...about, ...set }),
    agent: { name: tool.name, shown: tool.shown, command: set.agent_command ?? tool.command, default: set.agent === null, command_default: set.agent_command === null, differs: tool.differs, cost_about: tool.cost_about },
    profiles,
    agent_profile: match?.id ?? null,
    agents: TOOLS,
    budget: { cap_cents: null, capped: [], starts: null, due: null, ...(p.budget ?? {}), spent: p.spent },
    releases: p.releases.map((r) => withRev(releaseRow(p, r))),
    outcomes: p.outcomes.map((r) => withRev({ ...withHref(p, r), variations: variationsOf(p, r.id, mainLine(p)) })),
    features: p.features.map((r) => withRev(featureRow(p, r))),
    tasks: p.tasks.map((t) => withRev({ ...taskRow(p, t), features: t.features })),
    stands: p.standing.filter((s) => s.state !== "lifted").map((s) => standingRow(p, s)),
    lifted: p.standing.filter((s) => s.state === "lifted").map((s) => standingRow(p, s)),
    standard: { loop_minutes: p.pace.standard_minutes },
    secrets: p.secrets ?? [],
    dev: p.dev ?? { address: null, commit_at: null },
  };
}

// ---- the lines of work side by side, his control of their DEVs, and choosing ----

const NO_FIGURES = {
  velocity: { of: null, value: null, standing: "none", approx: false, frozen: false, time: null, cost: null, scope: { value: 0, done: 0, of: 0 }, quality: { value: 1, measured: false, correctness: { value: 1, passed: 0, done: 0, measured: false }, speed: { value: 1, measured: false, kinds: [] } } },
  pace: { standard_minutes: 60, label: "loop", last: null, loops: [] },
  estimate: { date: null, reason: "no_dated_release", left: 0, done_3d: 0, regressed_3d: 0, rate_per_day: 0, due: null, needed_per_day: null },
};

/** Where a line stands at its thing's level: written in the fixture for a variation, read from the thing's own row otherwise. */
function standingOf(p, thing, line, isBase) {
  const written = comparedOf(p).columns[line.n]?.standing;
  if (written && !isBase) return written;
  if (!thing) {
    const figures = line.main ? banner(p) : (p.lineFigures[line.n] ?? { ...NO_FIGURES, velocity: { ...NO_FIGURES.velocity, of: { kind: "product", id: p.product.id, name: p.product.name } } });
    return { level: "product", velocity: figures.velocity, pace: figures.pace, estimate: figures.estimate };
  }
  if (thing.startsWith("OUT-")) {
    const row = find(p, "outcomes", thing);
    return { level: "outcome", features_done: row.features_done, features_total: row.features_total, achieved: row.achieved, test: row.test };
  }
  const row = find(p, "features", thing);
  const row_ = counted(p, row);
  return { level: "feature", status: row.status, tasks_done: row_.tasks_done, tasks_total: row_.tasks_total, tasks_own: 0, tasks_open: tasksOn(p, row.id).filter(isOpen).length, check: row.check };
}

const thingKind = (id) => (id.startsWith("OUT-") ? "outcome" : id.startsWith("FEA-") ? "feature" : "task");
const devUp = (line) => line.dev !== null && (line.dev.state === "on_dev" || line.dev.state === "behind");

/** The contract's `compare`: the page's own lines as columns, the base line first. */
function compareOf(p, thing, rows) {
  const of = thing ? { kind: thingKind(thing), id: thing, name: find(p, thing.startsWith("OUT-") ? "outcomes" : "features", thing).name, href: hrefOf(p, thing) } : { kind: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) };
  const columns = rows.map((row, i) => {
    const line = p.lines.find((l) => l.n === row.n);
    const differs = comparedOf(p).columns[row.n]?.differs ?? { commits: 0, documents: [], things: [] };
    const chosenHere = row.chosen !== null && row.chosen.state !== "undoing";
    return {
      line: row,
      tries: i === 0 ? null : row.words,
      standing: standingOf(p, thing, line, i === 0),
      differs: i === 0 ? null : { ...differs, things: differs.things.map((t) => ({ ...t, href: hrefOf(p, t.id) + "?v=" + row.n })) },
      can_choose: i > 0 && row.state === "live" && row.chosen === null,
      can_undo: i === 0 ? p.choice?.line === row.n : chosenHere,
      can_bring_back: i > 0 && row.state === "set_aside",
      can_delete: i > 0 && row.state === "set_aside",
    };
  });
  // Things lower down that have variations made from the base line.
  const lower = thing ? (thing.startsWith("OUT-") ? p.features.filter((f) => f.outcome === thing) : []) : [...p.outcomes, ...p.features];
  const below = lower
    .map((row) => ({ row, lines: p.lines.filter((l) => l.of === row.id && l.state === "live" && l.made_from?.line === rows[0].n) }))
    .filter((found) => found.lines.length > 0)
    .map(({ row, lines }) => ({ thing: { kind: thingKind(row.id), id: row.id, name: row.name, href: hrefOf(p, row.id) }, variations: lines.length, on_dev: lines.filter(devUp).length, href: hrefOf(p) + "/variations?of=" + row.id }));
  return { of, level: of.kind, columns, below };
}

/** A line as an answer names it, on its own thing's page. */
const lineAnswer = (p, line) => lineRow(p, line, mainLine(p), hrefOf(p, line.of && line.of !== p.product.id ? line.of : undefined), null);
const lineNamed = (p, line) => ({ n: line.n, letter: line.letter, of: lineThing(p, line) });
const NOT_ON_DEV = { state: "not_on_dev", his: true, address: null, form: null, month_cents: null, hour_cents: null, since_ms: null, owed: null, spent_cents: 0 };

/** A variation named by its number in a body; the main line is refused where the act is a variation's alone. */
function variationOf(p, body, mainToo = false) {
  const line = p.lines.find((l) => l.n === body.variation);
  if (!line) throw new Refusal(404, "not_found", "There is no line " + body.variation + " in " + p.product.name + ".");
  if (line.main && !mainToo) throw new Refusal(400, "invalid", "That is the main line.", { field: "variation", reason: "main_line" });
  return line;
}

function stopDevTimer(p, line) {
  const key = p.product.id + "/" + line.n;
  clearTimeout(devTimers.get(key));
  devTimers.delete(key);
}

function afterDevMs(p, line, then) {
  stopDevTimer(p, line);
  const timer = setTimeout(() => {
    devTimers.delete(p.product.id + "/" + line.n);
    then();
  }, DEV_MS);
  timer.unref();
  devTimers.set(p.product.id + "/" + line.n, timer);
}

/** A line's DEV comes down at once: its work and its data are kept. Answers whether it had been asked for or up. */
function offDev(p, line) {
  if (line.dev === null || line.dev.state === "not_on_dev") return false;
  stopDevTimer(p, line);
  line.dev = { ...NOT_ON_DEV, spent_cents: line.dev.spent_cents };
  return true;
}

/** Set a line aside with every kept line made from it; all of them come off DEV. Answers what was set aside and what came off. */
function setAside(p, line, found = { aside: [], off: [] }, keep = null) {
  if (line.state !== "live" || line === keep) return found;
  line.state = "set_aside";
  line.set_aside_ms = own.now_ms;
  line.running = 0;
  found.aside.push(line);
  if (offDev(p, line)) found.off.push(line);
  for (const made of p.lines.filter((l) => l.made_from?.line === line.n)) setAside(p, made, found, keep);
  return found;
}

/** POST /api/dev: his alone. The sizes and the room first; then putting it there; stopping it or taking it off. */
function dev(body) {
  const p = productOf(body.product);
  const compared = comparedOf(p);
  if (body.preview === true) {
    const line = variationOf(p, body, true);
    const release = p.releases.find((r) => r.current && r.cap_cents !== null);
    const cap = release ? { release: release.id, cap_cents: release.cap_cents, room_cents: Math.max(0, release.cap_cents - release.spent_cents) } : null;
    const enough = cap === null || cap.room_cents > 0;
    const refused = line.main
      ? { reason: "main_line", message: "The main line's DEV is " + p.product.name + "'s own. It is not put there or taken off here." }
      : line.state !== "live"
        ? { reason: "set_aside", message: "This variation is set aside. Bring it back first." }
        : !enough
          ? { reason: "no_room", message: "Nothing is left under the nearest budget: a DEV costs for as long as it is up. Raise the budget first." }
          : null;
    return { preview: true, line: lineAnswer(p, line), forms: compared.dev_forms, room: { cap, enough }, last_loop_cents: compared.last_loop_cents, refused, note: compared.note };
  }
  notReadOnly(p);
  const line = variationOf(p, body);
  const things = [{ kind: "variation", id: String(line.n), name: "variation " + line.letter, href: lineAnswer(p, line).href }];
  if (body.off === true) {
    if (line.dev.state === "not_on_dev" || line.dev.state === "stopping") throw new Refusal(400, "invalid", "It is not on DEV.", { field: "variation", reason: "not_on_dev" });
    if (line.dev.state === "putting") offDev(p, line);
    else {
      line.dev = { ...line.dev, state: "stopping", since_ms: own.now_ms };
      afterDevMs(p, line, () => {
        line.dev = { ...NOT_ON_DEV, spent_cents: line.dev.spent_cents };
        wrote(p, "deploy record", things);
      });
    }
    const change = lineChanged(p, line, "dev_off", wrote(p, "dev", things));
    return { change, line: lineAnswer(p, line) };
  }
  if (line.state !== "live") throw new Refusal(400, "invalid", "This variation is set aside. Bring it back first.", { field: "variation", reason: "not_live" });
  if (line.dev.state !== "not_on_dev") throw new Refusal(400, "invalid", "It is on DEV already, or agents are putting it there.", { field: "variation", reason: "already" });
  let form = null;
  if (compared.dev_forms.length > 0) {
    if (body.form === undefined) throw new Refusal(400, "invalid", "Pick a size first: none is picked for you.", { field: "form", reason: "pick_one" });
    form = compared.dev_forms.find((f) => f.name === body.form);
    if (!form) throw new Refusal(400, "invalid", "There is no size named " + String(body.form) + ".", { field: "form", reason: "no_such_form" });
  }
  line.dev = { ...NOT_ON_DEV, state: "putting", form: form?.name ?? null, month_cents: form?.month_cents ?? null, hour_cents: form?.hour_cents ?? null, since_ms: own.now_ms, owed: compared.owed, spent_cents: line.dev.spent_cents };
  afterDevMs(p, line, () => {
    // The stand-in's "deploy": the line's DEV answers at the made-up product page, where this stand-in serves one.
    line.dev = { ...line.dev, state: "on_dev", address: VAR_DEV ?? p.dev?.address ?? "http://127.0.0.1:" + (8793 + line.n), since_ms: own.now_ms, owed: null };
    wrote(p, "deploy record", things);
  });
  const change = lineChanged(p, line, "dev_asked", wrote(p, "dev", things));
  return { change, line: lineAnswer(p, line) };
}

const productLevelOf = (p, line) => line.of === p.product.id || line.of === null;

/** POST /api/main: his alone. What choosing would do; choosing; and the page's "Undo". */
function main(body) {
  const p = productOf(body.product);
  const line = variationOf(p, body, true);
  const level = productLevelOf(p, line) ? "product" : thingKind(line.of);
  const things = [{ kind: "variation", id: String(line.n), name: line.letter ? "variation " + line.letter : "the earlier main line", href: lineAnswer(p, line).href }];
  if (body.back === true) return mainBack(p, line, level, things);
  if (line.main) throw new Refusal(400, "invalid", "It is the main line already.", { field: "variation", reason: "main_line" });
  if (line.state !== "live") throw new Refusal(400, "invalid", "This variation is set aside. Bring it back first.", { field: "variation", reason: "not_live" });
  const earlier = mainLine(p);
  // What it sets aside: at the Product's level the earlier main line and every other variation of the Product, with
  // what was made from them; below it, the other variations of the same thing made from the same line.
  const others = level === "product" ? p.lines.filter((l) => l !== line && l.state === "live" && productLevel(p, l)) : p.lines.filter((l) => l !== line && l.state === "live" && l.of === line.of && l.made_from?.line === line.made_from?.line);
  const another = level === "product" ? null : others.find((l) => l.chosen !== null);
  if (another) throw new Refusal(400, "invalid", "Variation " + another.letter + " is chosen already. Undo that first.", { field: "variation", reason: "another_chosen", line: another.n });
  if (body.preview === true) {
    const would = { aside: [], off: [] };
    const walk = (l) => {
      if (l.state !== "live") return;
      would.aside.push(l);
      if (l.dev !== null && l.dev.state !== "not_on_dev") would.off.push(l);
      p.lines.filter((made) => made.made_from?.line === l.n && made !== line).forEach(walk);
    };
    others.forEach(walk);
    const hasDev = (p.dev?.address ?? null) !== null;
    return {
      preview: true,
      line: lineAnswer(p, line),
      level,
      at_once: level === "product",
      landings_not_in_it: level === "product" ? (line.behind?.landings ?? 0) : null,
      sets_aside: would.aside.map((l) => lineNamed(p, l)),
      comes_off_dev: would.off.map((l) => lineNamed(p, l)),
      dev: level !== "product" ? "unchanged" : devUp(line) ? "keeps_its_dev" : hasDev ? "main_dev_shows_earlier_line" : "no_dev",
    };
  }
  notReadOnly(p);
  const found = { aside: [], off: [] };
  let task = null;
  if (level === "product") {
    earlier.main = false;
    line.main = true;
    for (const other of others) setAside(p, other, found, line);
    p.choice = { line: line.n, earlier: earlier.n, aside: found.aside.map((l) => l.n) };
  } else {
    for (const other of others) setAside(p, other, found);
    const id = nextId(p.tasks, "TSK");
    p.tasks.push({ id, name: "Land variation " + line.letter + " of " + line.of, features: line.of.startsWith("FEA-") ? [line.of] : [], role: "land", loop: null, state: "ready", result: null, landed_ms: null, claimed: false, text: "Join variation " + line.letter + " of " + line.of + " with what the line it was made from did since, and land it there." });
    line.chosen = { state: "not_landed", at_ms: own.now_ms, task: id, reason: null, commit: null, aside: found.aside.map((l) => l.n) };
    task = { id, href: hrefOf(p, id) };
  }
  const change = lineChanged(p, line, "chosen", wrote(p, "main", things));
  return { change, line: lineAnswer(p, line), level, at_once: level === "product", set_aside: found.aside.map((l) => lineNamed(p, l)), came_off_dev: found.off.map((l) => lineNamed(p, l)), task };
}

function bringBack(p, n) {
  const line = p.lines.find((l) => l.n === n);
  if (!line || line.state !== "set_aside") return null;
  line.state = "live";
  line.set_aside_ms = null;
  return line;
}

function mainBack(p, line, level, things) {
  notReadOnly(p);
  let back = [];
  let task = null;
  if (level === "product") {
    if (p.choice?.line !== line.n) throw new Refusal(400, "invalid", "It was not chosen, so there is nothing to undo.", { field: "variation", reason: "not_chosen" });
    const earlier = p.lines.find((l) => l.n === p.choice.earlier);
    line.main = false;
    back = p.choice.aside.map((n) => bringBack(p, n)).filter((l) => l !== null);
    earlier.main = true;
    p.choice = null;
  } else if (line.chosen === null || line.chosen.state === "undoing") {
    throw new Refusal(400, "invalid", "It was not chosen, so there is nothing to undo.", { field: "variation", reason: "not_chosen" });
  } else if (line.chosen.state === "landed") {
    const id = nextId(p.tasks, "TSK");
    p.tasks.push({ id, name: "Undo the landing of variation " + line.letter + " of " + line.of, features: line.of.startsWith("FEA-") ? [line.of] : [], role: "unland", loop: null, state: "ready", result: null, landed_ms: null, claimed: false, text: "Take what variation " + line.letter + " landed back out of the line it was landed on." });
    line.chosen = { ...line.chosen, state: "undoing", task: id };
    task = { id, href: hrefOf(p, id) };
  } else {
    p.tasks = p.tasks.filter((t) => t.id !== line.chosen.task);
    back = (line.chosen.aside ?? []).map((n) => bringBack(p, n)).filter((l) => l !== null);
    line.chosen = null;
  }
  const change = wrote(p, "main", things);
  return { change, line: lineAnswer(p, line), brought_back: back.map((l) => lineNamed(p, l)), task };
}

/** POST /api/drop with `variation`: set aside and kept, with the lines made from it. */
function dropVariation(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const line = variationOf(p, body);
  if (line.state !== "live") throw new Refusal(400, "invalid", "It is set aside already.", { field: "variation", reason: "not_live" });
  const found = setAside(p, line);
  const change = lineChanged(p, line, "set_aside", wrote(p, "drop", [{ kind: "variation", id: String(line.n), name: "variation " + line.letter, href: lineAnswer(p, line).href }]));
  return { change, line: lineAnswer(p, line), set_aside: found.aside.map((l) => lineNamed(p, l)), came_off_dev: found.off.map((l) => lineNamed(p, l)) };
}

/** POST /api/change with `variation` and state "live": a line set aside stands beside the line it was made from again. */
function bringBackVariation(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const line = variationOf(p, body);
  if (body.state !== "live" || line.state !== "set_aside") throw new Refusal(400, "invalid", "Only a variation that is set aside is brought back.", { field: "variation", reason: "not_set_aside" });
  const from = p.lines.find((l) => l.n === line.made_from?.line);
  if (from && from.state === "set_aside") throw new Refusal(400, "invalid", "The line it was made from is set aside. Bring that one back first.", { field: "variation", reason: "base_set_aside" });
  bringBack(p, line.n);
  const change = lineChanged(p, line, "brought_back", wrote(p, "change", [{ kind: "variation", id: String(line.n), name: "variation " + line.letter, href: lineAnswer(p, line).href }]));
  return { change, line: lineAnswer(p, line) };
}

/** POST /api/delete with `variation`: the one act that cannot be taken back; its letter is typed first. */
function deleteVariation(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const line = variationOf(p, body);
  if (line.state !== "set_aside") throw new Refusal(400, "invalid", "Only a variation that is set aside is deleted. Set it aside first.", { field: "variation", reason: "not_set_aside" });
  if (line.dev !== null && line.dev.state !== "not_on_dev") throw new Refusal(400, "invalid", "It is still on DEV. Take it off first.", { field: "variation", reason: "on_dev" });
  const readBy = p.lines.filter((l) => l.made_from?.line === line.n).map((l) => l.n);
  if (readBy.length > 0) throw new Refusal(400, "invalid", "Lines made from it are kept. Delete those first.", { field: "variation", reason: "read_by", lines: readBy });
  if (body.name !== line.letter) throw new Refusal(400, "invalid", "Type its letter, " + line.letter + ", to delete it.", { field: "name" });
  p.lines = p.lines.filter((l) => l !== line);
  lineChanged(p, line, "deleted", wrote(p, "delete", [ownThing(line)]));
  return { product: p.product.id, variation: line.n, deleted: true, branch: "removed", said: "Its branch, its working copy and its documents are removed. What it cost stays counted under its number." };
}

/** POST /api/spec/write: a document's new text, whole, with the revision it replaces. Any other revision is refused as stale, with the document as it stands. */
function specWrite(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  if (typeof body.name !== "string" || typeof body.text !== "string") throw new Refusal(400, "invalid", "A document is written by its name, with its text whole.", { field: "name" });
  const doc = p.docs[body.name];
  if ((doc ? doc.revision : undefined) !== (body.revision ?? undefined)) {
    throw new Refusal(409, "stale", doc ? body.name + " is at revision " + doc.revision + "; read it again before writing it" : body.name + " is not there, so there is no revision of it to replace", { current: docRef(p, body.name) });
  }
  own.now_ms += 60000;
  p.docs[body.name] = { revision: (doc ? doc.revision : 0) + 1, changed_ms: own.now_ms, text: body.text };
  const change = wrote(p, "spec write", [{ kind: "doc", id: body.name, name: body.name, href: null }]);
  return { name: body.name, change };
}

/** POST /api/delete with `thing`: after it no read shows the thing; its entries stay in the history. */
function deleteThing(body) {
  const p = productOf(body.product);
  if (body.preview !== true) notReadOnly(p);
  if (body.name !== undefined) throw new Refusal(400, "invalid", "The name is typed only to delete the Product itself.", { field: "name" });
  const id = String(body.thing);
  const list = id.startsWith("COST-") ? "figures" : LISTS[id.split("-")[0]]?.[0];
  if (!list || !p[list].some((row) => row.id === id)) throw new Refusal(404, "not_found", "There is no " + id + " in " + p.product.name + ".");
  if (body.preview === true) {
    const row = p[list].find((one) => one.id === id);
    const asks = p.asks.filter((a) => a.state === "open" && (a.thing === id || a.thing?.id === id)).map((a) => a.id);
    const named = id.startsWith("FEA-") ? p.tasks.filter((t) => (t.features ?? []).includes(id)).map((t) => ({ kind: "task", id: t.id, name: t.name })) : [];
    return { preview: true, deleted: false, of: "thing", kind: list === "figures" ? "cost" : list.replace(/s$/, ""), id, name: row.name ?? null, removes: { thing: true, asks_lapsed: asks }, keeps: { history: true, named_by: named, runs_live: p.runs.filter((r) => going(r) && r.task === id).map((r) => r.id) } };
  }
  p[list] = p[list].filter((row) => row.id !== id);
  wrote(p, "delete", [{ kind: list.replace(/s$/, ""), id, name: null, href: null }]);
  return { kind: list === "figures" ? "cost" : list.replace(/s$/, ""), id, deleted: true };
}

function del(body) {
  if (body.variation !== undefined) return deleteVariation(body);
  if (body.thing !== undefined) return deleteThing(body);
  const p = productOf(body.product);
  if (body.preview === true) {
    const remote = p.product.remote ?? null;
    return {
      preview: true, deleted: false, of: "product", product: p.product.id, name: p.product.name,
      removes: { record_here: true, remote_branch: remote ? "removed" : "no_remote", code_here: !remote, work_folders: true, work_branch: null, tokens: own.tokens.filter((t) => t.product === p.product.id && t.struck_ms === null && t.kind === "agent").length, secrets: (p.secrets ?? []).length, runs_ended: p.runs.filter(going).length, unpushed: p.record.waiting ?? 0 },
      keeps: { code: !!remote, remote, devs_up: p.lines.filter((l) => devUp(l)).map((l) => ({ line: l.n, letter: l.letter, address: l.dev.address ?? null })), machines_up: (p.machines ?? []).filter((m) => m.up).map((m) => m.name) },
    };
  }
  if (body.name !== p.product.name) throw new Refusal(400, "invalid", "Type its name, " + p.product.name + ", to delete it.", { field: "name" });
  products.delete(p.product.id);
  send("products", {});
  return { product: p.product.id, deleted: true, remote_branch: p.product.remote ? "left_as_it_is" : "none", said: "All that was Provost's of " + p.product.name + " is removed from this machine: its record and its folders. Its code is untouched." };
}

/** The tokens, each Product's live lines (the main line first) and the setup links made since the password: none here. */
function tokensRead() {
  const lines = [...products.values()].map((p) => ({
    product: p.product.id,
    name: p.product.name,
    lines: p.lines
      .filter((l) => l.state === "live")
      .sort((a, b) => Number(b.main) - Number(a.main) || a.n - b.n)
      .map((l) => ({ n: l.n, main: l.main, letter: l.letter, of: l.main || l.of === null ? null : { kind: l.of === p.product.id ? "product" : thingKind(l.of), id: l.of }, words: l.words ?? null })),
  }));
  return { tokens: own.tokens, lines, setup_links: [] };
}

const READS = { agents: () => ({ frame: frame(null), profiles }), changed, configure, conversation, place, needs, measures, cost, report, history, "spec/read": specRead, since, tokens: tokensRead, runs, run, machines: machinesRead, leaving };

// ---- the changes ----

function send(event, data) {
  for (const stream of streams) stream.write("event: " + event + "\ndata: " + JSON.stringify(data) + "\n\n");
}

/** One more change in a Product's record: its number, a history row, and the event to open pages. */
function wrote(p, command, things, changed = []) {
  p.change += 1;
  own.now_ms += 60000;
  p.history.unshift({ n: p.change, at_ms: own.now_ms, happened_ms: null, line: 1, command, cause: null, who: { kind: "owner", name: null }, things, changed });
  if (p.record.state === "stored") p.record = { ...p.record, pushed_change: p.change, pushed_ms: own.now_ms };
  send("change", { product: p.product.id, n: p.change, line: 1, command, things: things.map((t) => t.id) });
  return p.change;
}

const ownThing = (line) => ({ kind: "variation", id: String(line.n), name: "variation " + line.letter, href: null });

/** An act on a line of work is a change in what changed: a row at the thing it is a variation of, naming the variation and the act. */
function lineChanged(p, line, act, n) {
  const of = line.of ?? p.product.id;
  p.changes.push({
    id: "e-" + n, group: "management", kind: "thing", at_ms: own.now_ms, title: thingLink(p, of).name, by: "you", run: null,
    features: of.startsWith("FEA-") ? [of] : [], tasks: [], thing: of, commit: null, doc: null, moved: [],
    seen_ms: own.now_ms, vetted_ms: null, difference: null, variation: { n: line.n, letter: line.letter, act },
  });
  return n;
}

const nextId = (rows, letters) => letters + "-" + (Math.max(0, ...rows.map((row) => Number(row.id.split("-")[1]))) + 1);

/** An Outcome, a Release, a Feature or a Task, made from his words: its name is their first line, and they are kept at it. */
function makeBelow(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const words = typeof body.words === "string" && body.words.trim() !== "" ? body.words : null;
  const name = (typeof body.name === "string" && body.name.trim() !== "" ? body.name.trim() : (words ?? "").trim().split("\n")[0].slice(0, 80)).trim();
  if (name === "") throw new Refusal(400, "invalid", "It needs a name, or your words to take one from.", { field: "name" });
  let row;
  let list;
  if (body.kind === "outcome") {
    list = "outcomes";
    row = { id: nextId(p.outcomes, "OUT"), name, features_done: 0, features_total: 0, achieved: false, test: "none", needs: 0, variations: 0 };
  } else if (body.kind === "release") {
    list = "releases";
    row = { id: nextId(p.releases, "REL"), name, state: "open", starts: body.starts ?? null, due: body.due ?? null, met_ms: null, current: false, features_done: 0, features_total: 0, cap_cents: body.cap_cents ?? null, spent_cents: null, needs: 0 };
  } else if (body.kind === "feature") {
    list = "features";
    const outcome = body.outcome ? find(p, "outcomes", body.outcome) : null;
    const release = body.release ? find(p, "releases", body.release) : null;
    row = { id: nextId(p.features, "FEA"), name, outcome: outcome?.id ?? null, release: release?.id ?? null, status: "planned", since_ms: own.now_ms, check: "none", needs: 0, variations: 0 };
    for (const parent of [outcome, release]) if (parent) parent.features_total += 1;
  } else if (body.kind === "task") {
    list = "tasks";
    if (body.features !== undefined && (!Array.isArray(body.features) || !body.features.every((id) => typeof id === "string"))) throw new Refusal(400, "invalid", "features is a list of Features' ids.", { field: "features" });
    const features = (body.features ?? []).map((id) => find(p, "features", id));
    row = { id: nextId(p.tasks, "TSK"), name, linked: features.length ? undefined : thingLink(p,body.outcome ?? body.release ?? p.product.id), features: features.map((f) => f.id), role: body.role ?? null, loop: null, state: "ready", result: null, landed_ms: null, claimed: false, text: words };
  } else {
    throw new Refusal(400, "invalid", "kind is product, outcome, release, feature or task.", { field: "kind" });
  }
  p[list].push(row);
  if (body.paused) (p.scopes ??= {})[row.id] = true;
  let say = null;
  if (words !== null) {
    say = "SAY-" + (Math.max(0, ...p.says.map(sayNumber)) + 1);
    p.says.push({ id: say, line: 1, text: words, said_ms: own.now_ms, from: "hud", level: row.id, at: row.id, ask: null, pointed: null, outside: false, taken_back_ms: null, turn: { state: "none", run: null }, replies: [] });
  }
  const change = wrote(p, "make", [{ kind: body.kind, id: row.id, name, href: hrefOf(p, row.id) }]);
  return { kind: body.kind, id: row.id, thing: body.kind === "feature" ? counted(p, row) : row, say, change };
}

const CHANGEABLE = { product: ["name", "text", "main_branch", "dev_address", "dev_commit_at", "cap_cents"], outcomes: ["name", "text"], releases: ["name", "text", "starts", "due", "cap_cents"], features: ["name", "text"], tasks: ["name", "text", "role"] };

/** A plain edit of his: a name, words, a Release's dates and cap, the Product's DEV address. Only what is named moves. */
function changeThing(body) {
  if (body.variation !== undefined) return bringBackVariation(body);
  const p = productOf(body.product);
  if (body.record !== undefined) return ruleRecord(p, body);
  notReadOnly(p);
  const own_ = body.thing === p.product.id;
  if (own_ && body.remote !== undefined) return attachRemote(p, body);
  if (own_ && (body.agent_profile !== undefined || body.billing !== undefined || body.agent !== undefined || body.agent_command !== undefined || (body.clear ?? []).some((field) => field === "agent" || field === "agent_command"))) return setAgent(p, body);
  // A Feature the agents parked is set building again by him: the line then owes it, and Provost starts a session.
  if (String(body.thing).startsWith("FEA-") && body.state !== undefined) {
    const feature = find(p, "features", body.thing);
    if (body.state !== "building" || feature.status !== "parked") throw new Refusal(400, "invalid", "Only a parked Feature is set building again.", { field: "state" });
    feature.status = "building";
    feature.since_ms = own.now_ms;
    const change = wrote(p, "change", [{ kind: "feature", id: feature.id, name: feature.name, href: hrefOf(p, feature.id) }], [{ kind: "feature", id: feature.id, field: "status", from: "parked", to: "building" }]);
    return { kind: "feature", id: feature.id, thing: counted(p, feature), change };
  }
  const list = own_ ? "product" : LISTS[String(body.thing).split("-")[0]]?.[0];
  if (!list) throw new Refusal(404, "not_found", "There is no " + body.thing + " in " + p.product.name + ".");
  const row = own_ ? p.product : find(p, list, body.thing);
  notStale(p, row.id, body.rev, row);
  const clear = body.clear ?? [];
  const named = Object.keys(body).filter((field) => !["product", "thing", "rev", "cause", "clear"].includes(field));
  const refused = [...named, ...clear].find((field) => !CHANGEABLE[list].includes(field));
  if (refused) throw new Refusal(400, "invalid", (own_ ? "A Product" : row.id) + " has no \"" + refused + "\" to change.", { field: refused });
  if (named.length + clear.length === 0) throw new Refusal(400, "invalid", "Say what to change.", { field: "thing" });
  if (body.name !== undefined && String(body.name).trim() === "") throw new Refusal(400, "invalid", "A name cannot be empty.", { field: "name" });
  if (body.cap_cents !== undefined && (!Number.isInteger(body.cap_cents) || body.cap_cents < 0)) throw new Refusal(400, "invalid", "A cap is whole cents.", { field: "cap_cents" });
  if (body.dev_address !== undefined && !/^https?:\/\/[^/?#\s]+(\/[^?#\s]*)?$/.test(body.dev_address)) throw new Refusal(400, "invalid", "A DEV address is an http or https address with no query.", { field: "dev_address" });
  const changed = [];
  const put = (field, to) => {
    if (field === "dev_address" || field === "dev_commit_at") {
      p.dev ??= { address: null, commit_at: null };
      const key = field === "dev_address" ? "address" : "commit_at";
      changed.push({ kind: "product", id: row.id, field, from: p.dev[key], to });
      p.dev[key] = to;
      if (key === "address") p.dev.commit_at = to === null ? null : (p.dev.commit_at ?? "/version");
      return;
    }
    changed.push({ kind: own_ ? "product" : LISTS[row.id.split("-")[0]][1], id: row.id, field, from: row[field] === undefined || row[field] === null ? null : String(row[field]), to: to === null ? null : String(to) });
    row[field] = to;
  };
  for (const field of named) put(field, typeof body[field] === "string" && field !== "text" ? body[field].trim() : body[field]);
  for (const field of clear) put(field, null);
  moved(p, row.id);
  const kind = own_ ? "product" : LISTS[row.id.split("-")[0]][1];
  const change = wrote(p, "change", [{ kind, id: row.id, name: row.name, href: own_ ? hrefOf(p) : hrefOf(p, row.id) }], changed);
  return { kind, id: row.id, thing: row, change };
}

/** A Feature to another Outcome or Release, or out of one. */
function moveThing(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  if (!String(body.thing).startsWith("FEA-")) throw new Refusal(400, "invalid", "This stand-in moves a Feature only.", { field: "thing" });
  const feature = find(p, "features", body.thing);
  notStale(p, feature.id, body.rev, featureRow(p, feature));
  const changed = [];
  const place = (field, list, to) => {
    const from = feature[field];
    if (to !== null) find(p, list, to);
    if (from === to) return;
    const done = feature.status === "done" ? 1 : 0;
    if (from) Object.assign(find(p, list, from), { features_total: find(p, list, from).features_total - 1, features_done: find(p, list, from).features_done - done });
    if (to) Object.assign(find(p, list, to), { features_total: find(p, list, to).features_total + 1, features_done: find(p, list, to).features_done + done });
    feature[field] = to;
    changed.push({ kind: "feature", id: feature.id, field, from, to });
  };
  for (const [field, list] of [["outcome", "outcomes"], ["release", "releases"]]) {
    if (body[field] !== undefined) place(field, list, body[field]);
    else if ((body.clear ?? []).includes(field)) place(field, list, null);
  }
  if (changed.length === 0) throw new Refusal(400, "invalid", feature.id + " is there already.", { field: "thing" });
  moved(p, feature.id);
  const change = wrote(p, "move", [{ kind: "feature", id: feature.id, name: feature.name, href: hrefOf(p, feature.id) }], changed);
  return { kind: "feature", id: feature.id, thing: featureRow(p, feature), change };
}

/** Set aside: kept, as dropped. An Outcome has no state of its own here, so it leaves the list. */
function drop(body) {
  if (body.variation !== undefined) return dropVariation(body);
  const p = productOf(body.product);
  notReadOnly(p);
  const lists = LISTS[String(body.thing).split("-")[0]];
  if (!lists) throw new Refusal(404, "not_found", "There is no " + body.thing + " in " + p.product.name + ".");
  const row = find(p, lists[0], body.thing);
  const field = lists[1] === "feature" ? "status" : "state";
  if (row[field] === "dropped") throw new Refusal(409, "stale", row.id + " is dropped already.", { current: row });
  if ((lists[1] === "outcome" || lists[1] === "release") && p.features.some((f) => f[lists[1]] === row.id && f.status !== "dropped")) {
    throw new Refusal(400, "invalid", row.id + " still has Features; move or drop them first.", { field: "thing" });
  }
  if (lists[1] === "outcome") p.outcomes = p.outcomes.filter((o) => o.id !== row.id);
  else row[field] = "dropped";
  moved(p, row.id);
  const change = wrote(p, "drop", [{ kind: lists[1], id: row.id, name: row.name, href: hrefOf(p, row.id) }], [{ kind: lists[1], id: row.id, field, from: null, to: "dropped" }]);
  return { kind: lists[1], id: row.id, thing: row, change };
}

/** His standard: what a loop is meant to take. */
function standard(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  if (!Number.isInteger(body.loop_minutes) || body.loop_minutes < 1 || body.loop_minutes > 10080) throw new Refusal(400, "invalid", "A loop's standard is whole minutes, from 1 to 10080.", { field: "loop_minutes" });
  const from = p.pace.standard_minutes;
  p.pace = { ...p.pace, standard_minutes: body.loop_minutes };
  const change = wrote(p, "standard", [], [{ kind: "standard", id: "standard", field: "loop_minutes", from: String(from), to: String(body.loop_minutes) }]);
  return { kind: "standard", id: "standard", thing: { loop_minutes: body.loop_minutes }, change };
}

/** The next letter of a thing's variations: in the order started, never used again. */
function nextLetter(p, of) {
  p.letters ??= {};
  const used = p.lines.filter((l) => l.of === of && l.letter).map((l) => l.letter.charCodeAt(0) - 64);
  p.letters[of] = Math.max(p.letters[of] ?? 0, ...used) + 1;
  return String.fromCharCode(64 + p.letters[of]);
}

/** A variation, from his words alone: one more line of the thing, made from the Product-level line in view. It deploys nothing. */
function makeVariation(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  if (typeof body.words !== "string" || body.words.trim() === "") throw new Refusal(400, "invalid", "Say what to try differently: a variation starts from your words.", { field: "words" });
  const from = viewOf(p, body.line ?? null);
  if (!productLevel(p, from)) throw new Refusal(400, "invalid", "A variation is made from the main line or from a variation of the Product.", { field: "line", reason: "not_product_line" });
  if (from.state !== "live") throw new Refusal(400, "invalid", "That line is set aside. Bring it back first.", { field: "line", reason: "not_live" });
  const of = body.of ?? p.product.id;
  if (body.of !== undefined && !(p.outcomes.some((r) => r.id === of) || p.features.some((r) => r.id === of))) {
    throw new Refusal(400, "invalid", "A variation is of the Product, an Outcome or a Feature. " + String(body.of) + " is none of " + p.product.name + "'s.", { field: "of" });
  }
  const line = {
    n: Math.max(...p.lines.map((l) => l.n)) + 1, main: false, letter: nextLetter(p, of), words: body.words, state: "live", of,
    made_ms: own.now_ms, made_from: { line: from.n, change: p.change }, running: 0, waiting_for_room: false, behind: null, chosen: null, set_aside_ms: null,
    dev: { state: "not_on_dev", his: true, address: null, form: null, month_cents: null, hour_cents: null, since_ms: null, owed: null, spent_cents: 0 },
  };
  p.lines.push(line);
  const say = "SAY-" + (Math.max(0, ...p.says.map(sayNumber)) + 1);
  p.says.push({ id: say, line: line.n, text: body.words, said_ms: own.now_ms, from: "hud", level: of, at: of, ask: null, pointed: null, outside: false, taken_back_ms: null, turn: { state: "none", run: null }, replies: [] });
  const thing = lineRow(p, line, line, hrefOf(p), null);
  const change = lineChanged(p, line, "started", wrote(p, "make", [{ kind: "variation", id: String(line.n), name: "variation " + line.letter, href: thing.href }]));
  return { kind: "variation", id: String(line.n), thing, say, change };
}

// ---- a new Product from his words, and bringing one in ----

const thimbleFixture = JSON.stringify(fixture("thimble"));
const slugOf = (name) => name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
/** The first word of his words that is a path or a git address: a plain pattern, no judgement. */
function placeIn(words) {
  const found = words.split(/\s+/).map((word) => word.replace(/^["'“(]+|["'”).,;]+$/g, "")).find((word) => /^(\/|\.\/|\.\.\/|~\/)/.test(word) || word.includes("://") || /^[\w.-]+@[\w.-]+:.+/.test(word));
  return found ?? null;
}

/** A run of the study or of the formalizing, as a row among the Product's runs. */
function bringRun(p, kind, state) {
  const id = "RUN-" + (Math.max(0, ...p.runs.map(numberOf)) + 1);
  p.runs.push({
    id, kind, line: 1, task: null, at: null, role: kind, machine: { id: "here", name: "this machine", here: true }, state, waiting_for: null,
    made_ms: own.now_ms, started_ms: own.now_ms, ended_ms: null, last_heard_ms: own.now_ms, in_flight: null, attempts: 1, woke: null, end: null,
    cost_cents: 0, cost_counted: true, paid_by: "sign_in", session: randomUUID(), of_run: null, held_by: null,
    can: { halt: true, open_session: false, open_session_why: null },
  });
  return id;
}
function endBringRun(p, id) {
  const r = p.runs.find((row) => row.id === id);
  if (r && going(r)) Object.assign(r, { state: "finished", ended_ms: own.now_ms, end: { how: "finished", turn: null, note: null }, can: { halt: false, open_session: true, open_session_why: null } });
}

/** The Features a resume would start, by their Release; last, those in no Release. */
function readyByRelease(p) {
  const groups = [];
  for (const feature of p.features.filter((f) => f.status === "planned" || f.status === "building")) {
    const release = feature.release === null ? null : (p.releases.find((row) => row.id === feature.release) ?? null);
    const key = release === null ? null : release.id;
    const group = groups.find((g) => g.release === key);
    if (group) group.features += 1;
    else groups.push({ release: key, name: release?.name ?? null, href: release ? hrefOf(p, release.id) : null, dated: release !== null && release.starts !== null && release.due !== null, features: 1 });
  }
  return groups.sort((a, b) => (a.release === null) - (b.release === null) || numberOf({ id: a.release ?? "X-0" }) - numberOf({ id: b.release ?? "X-0" }));
}

/** What Provost is doing with, or made of, a Product from a spec or brought in: the contract's Bring, from the stand-in's own row. */
function bringOf(p) {
  const b = p.bring;
  if (!b) return null;
  const runOf = (id) => {
    const r = p.runs.find((row) => row.id === id);
    return r ? { run: r.id, href: hrefOf(p) + "/run/" + r.id, state: r.state } : null;
  };
  const made = b.state === "to_vet" || b.state === "vetted";
  return {
    from: b.from, where: b.where, words: b.words, say: b.say, state: b.state, since_ms: b.since_ms, reason: b.reason,
    study: runOf(b.study), formalize: runOf(b.formalize),
    brought: made ? { change: b.loaded_change, commit: b.commit, short: b.commit ? b.commit.slice(0, 7) : null, outcomes: p.outcomes.length, releases: p.releases.length, features: p.features.length, tasks: p.tasks.length, documents: Object.keys(p.docs).length } : null,
    judged_doc: Object.keys(p.docs).find((name) => name === "way/how-it-works-today.md" || name === "judged.md") ?? (b.made.judged && b.formalize !== null ? "way/working.md" : null),
    asks: p.asks.filter((a) => a.state === "open" && !a.ran_on_default).map((a) => askRow(p, a)),
    counts: made ? b.counts : [],
    found: Object.keys(p.docs).map((name) => docRef(p, name)).map(({ name, revision, bytes }) => ({ name, revision, bytes })),
    vetted_ms: b.vetted_ms, one_machine: p.record.state === "no_remote",
    // Where it is worked, whether his halt holds it, what its two runs cost, and the Features a resume would start.
    branch: p.product.main_branch ?? "main", apart_from: b.apart_from ?? null, branch_made: b.branch_made === true,
    halted: p.product.halted === true, halted_from_start: p.product.halted === true && p.work.hold_from_start === true,
    runs_cents: p.runs.filter((r) => r.id === b.study || r.id === b.formalize).reduce((sum, r) => sum + (r.cost_cents ?? 0), 0),
    ready: made ? readyByRelease(p) : [],
  };
}

/** The stand-in for the study and the loader: where it stands is set by hand (POST /dev/bring), and each step writes what that step makes. */
function bringMoves(p, state) {
  const b = p.bring;
  if (!b) throw new Refusal(400, "invalid", p.product.name + " was not started from a spec or brought in.", { field: "product" });
  const order = ["studying", "formalizing", "to_vet"];
  if (state !== "could_not" && !order.includes(state)) throw new Refusal(400, "invalid", "state is studying, formalizing, to_vet or could_not.", { field: "state" });
  own.now_ms += 60000;
  const reached = (step) => state !== "could_not" && order.indexOf(state) >= order.indexOf(step);
  if (reached("formalizing") && b.formalize === null) {
    // The study is over: its documents are written, and what it had to judge is one list in them, and no ask.
    endBringRun(p, b.study);
    Object.assign(p.docs, b.made.docs);
    b.formalize = bringRun(p, "formalize", "running");
  }
  if (reached("to_vet") && b.loaded_change === null) {
    endBringRun(p, b.formalize);
    for (const list of ["outcomes", "releases", "features", "tasks"]) p[list] = structuredClone(b.made.loaded[list]);
    b.loaded_change = p.change + 1;
  }
  if (state === "could_not") {
    endBringRun(p, b.study);
    endBringRun(p, b.formalize);
    b.reason = "The study ended before it had read the repository. Nothing was made of it.";
  }
  b.state = state;
  b.since_ms = own.now_ms;
  wrote(p, state === "to_vet" ? "load" : "run", [{ kind: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) }]);
  return bringOf(p);
}

/** "It reads right", and taking it back. Work does not wait on it. */
function vettedBrought(p, body) {
  const b = p.bring;
  if (!b || (b.state !== "to_vet" && b.state !== "vetted")) throw new Refusal(400, "invalid", "What Provost makes of " + p.product.name + " is not ready to confirm yet.", { field: "brought", reason: "not_ready" });
  own.now_ms += 1000;
  b.state = body.undo === true ? "to_vet" : "vetted";
  b.vetted_ms = body.undo === true ? null : own.now_ms;
  const change = wrote(p, "vetted", [{ kind: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) }]);
  return { change, bring: bringOf(p) };
}

/** The remote of a Product that had none: the record is stored there, and the open ask of kind "remote" is settled. */
function attachRemote(p, body) {
  const remote = typeof body.remote === "string" ? body.remote.trim() : "";
  if (remote === "") throw new Refusal(400, "invalid", "A remote is a git address or a path.", { field: "remote" });
  if (remote.includes("unreachable")) throw new Refusal(502, "remote_failed", "fatal: '" + remote + "' does not appear to be a git repository");
  const from = p.product.remote;
  p.product.remote = remote;
  p.record = { state: "stored", pushed_change: p.change, pushed_ms: own.now_ms, waiting: 0, waiting_since_ms: null, reason: null, read_only: false, holder: own.provost };
  for (const a of p.asks) if (a.kind === "remote" && a.state === "open") settle(a, remote);
  const change = wrote(p, "change", [{ kind: "product", id: p.product.id, name: p.product.name, href: hrefOf(p) }], [{ kind: "product", id: p.product.id, field: "remote", from, to: remote }]);
  return { kind: "product", id: p.product.id, thing: p.product, change };
}

function make(body) {
  if (body.kind === "variation") return makeVariation(body);
  if (body.kind !== "product") return makeBelow(body);
  const words = typeof body.words === "string" && body.words.trim() !== "" ? body.words : null;
  const bringIn = body.bring_in === true;
  if (bringIn && words === null) throw new Refusal(400, "invalid", "Say where it is and what you want of it.", { field: "words", reason: "empty" });
  const where = bringIn ? placeIn(words) : null;
  if (bringIn && where === null) throw new Refusal(400, "invalid", "No word of them is a path or a git address. Say where it is: a folder such as ../thimble, or a git address.", { field: "words", reason: "no_place" });
  // A name left out: the first line of his words, or the last part of the place brought in.
  const taken = bringIn ? where.replace(/\/+$/, "").replace(/\.git$/, "").split(/[/:]/).pop() : (words ?? "").trim().split("\n")[0].split(/[:.]/)[0].trim();
  const name = typeof body.name === "string" && body.name.trim() !== "" ? body.name.trim() : taken.charAt(0).toUpperCase() + taken.slice(1);
  const id = slugOf(name);
  if (id === "") throw new Refusal(400, "invalid", "A Product needs a name, and none could be taken from your words.", { field: "name" });
  if (products.has(id)) throw new Refusal(400, "invalid", "A Product named " + id + " is already here.", { field: "name" });
  // Only a restored Product names a remote: `remote` as before, or a place whose record is held by another Provost.
  const remote = typeof body.remote === "string" && body.remote !== "" ? body.remote : bringIn && where.includes("held") ? where : null;
  if ((remote ?? where ?? "").includes("unreachable")) throw new Refusal(502, "remote_failed", "fatal: '" + (remote ?? where) + "' does not appear to be a git repository");
  // The door's own inputs, as the kernel takes them: a branch to work on, made halted.
  const branch = typeof body.main_branch === "string" && body.main_branch.trim() !== "" ? body.main_branch.trim() : null;
  if (branch !== null && (branch.startsWith("-") || /\s/.test(branch))) throw new Refusal(400, "invalid", "that is not a branch's name", { field: "main_branch" });
  if (branch !== null && (branch === "provost" || branch.startsWith("variation-"))) throw new Refusal(400, "invalid", '"' + branch + '" is a name Provost keeps for itself; give the work another branch', { field: "main_branch" });
  const thimble = bringIn && id === "thimble";
  const p = JSON.parse(thimble ? thimbleFixture : blank);
  const made = thimble ? p.bring : { commit: bringIn ? "7e3a51c9d0b24f68a1c3e5d7f9b0a2c4e6d8f0a1" : null, loaded: { outcomes: [], releases: [], features: [], tasks: [] }, docs: {}, judged: null, counts: [] };
  p.product = { id, name, text: thimble ? p.product.text : (body.text ?? null), remote, main_branch: branch ?? (bringIn ? "provost-main-line" : words ? "provost-work" : "main"), paused: false };
  withRuns(p, null);
  withSays(p, null);
  withChanges(p, null);
  withLines(p, null);
  // His first words about a new Product are kept as they are; no turn is started for them.
  if (words !== null) p.says.push({ id: "SAY-1", line: 1, text: words, said_ms: own.now_ms, from: "hud", level: id, at: id, ask: null, pointed: null, outside: false, taken_back_ms: null, turn: { state: "none", run: null }, replies: [] });
  p.velocities.product.of = { kind: "product", id, name };
  p.history[0].things = [{ kind: "product", id, name, href: "/p/" + id }];
  p.history[0].at_ms = own.now_ms;
  const held = remote !== null && remote.includes("held") && body.take_over !== true;
  const restored = remote !== null && remote.includes("held");
  if (!restored && body.agent_profile) Object.assign(p.product, profileSettings(profileOf(body.agent_profile).command));
  p.record = held
    ? { state: "not_holder", pushed_change: 1, pushed_ms: own.now_ms, waiting: 0, waiting_since_ms: null, reason: null, read_only: true, holder: "provost-other" }
    : remote
      ? { state: "stored", pushed_change: 1, pushed_ms: own.now_ms, waiting: 0, waiting_since_ms: null, reason: null, read_only: false, holder: own.provost }
      : { ...p.record, waiting_since_ms: own.now_ms };
  // What Provost does with it next. A Product from a spec has no study: the run that formalizes it reads his spec.
  p.bring = null;
  if (!restored && words !== null) {
    p.bring = { from: bringIn ? "repository" : "spec", where, words, say: "SAY-1", state: bringIn ? "studying" : "formalizing", since_ms: own.now_ms, reason: null, study: null, formalize: null, commit: made.commit, loaded_change: null, counts: made.counts, vetted_ms: null, made };
    // A Product brought in with no branch named, or on one its repository does not have: Provost makes the branch from the repository's own main, which no run then writes.
    if (bringIn && branch !== "main") Object.assign(p.bring, { apart_from: "main", branch_made: true });
    // Made halted: its study and the run that formalizes it run all the same; no work starts until his resume.
    if (body.halted === true) {
      p.product.halted = true;
      p.work = { ...p.work, hold: "halted", hold_since_ms: own.now_ms, hold_from_start: true };
    }
    if (body.paused) {
      p.product.paused = true;
      p.work = { ...p.work, hold: "paused", hold_since_ms: own.now_ms };
    } else if (bringIn) p.bring.study = bringRun(p, "study", "running");
    else p.bring.formalize = bringRun(p, "formalize", "running");
  }
  // A new Product with no remote raises no ask: its page says so in one quiet line.
  products.set(id, p);
  send("products", {});
  if (held) throw new Refusal(409, "held_by_another", "The record on the remote names another Provost as its holder.", { holder: "provost-other" });
  return { change: 1, product: { id, name, href: "/p/" + id }, restored, record: p.record, say: words !== null ? "SAY-1" : null, bring: bringOf(p) };
}

/** His answer settles an ask: it leaves the list, and open pages are told by the change that follows. */
function settle(a, answer) {
  a.state = "decided";
  a.answer = answer;
  a.decided_ms = own.now_ms;
  if (a.ran_on_default) a.vetted_ms = own.now_ms;
}

/** An ask that his word can still settle; anything else is stale, with the row as it stands. */
function askToSettle(p, id) {
  const a = findAsk(p, id);
  if (a.state !== "open" && a.state !== "parked" && !toVet(a)) throw new Refusal(409, "stale", a.id + " is " + a.state + " already.", { current: askRow(p, a) });
  return a;
}

function decide(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const a = askToSettle(p, body.ask);
  const words = typeof body.answer === "string" && body.answer.trim() !== "";
  if (words === (body.keep_default === true)) throw new Refusal(400, "invalid", "An answer is your words, or the default kept: one of the two.", { field: "answer" });
  if (body.keep_default === true && a.default === null) throw new Refusal(400, "invalid", a.id + " has no default to keep.", { field: "keep_default" });
  own.now_ms += 1000;
  settle(a, words ? body.answer : a.default);
  const answer = { kind: "ask", id: a.id };
  if (body.always === true) {
    const row = { id: "STD-" + (p.standing.length + 1), kind: "answer", text: a.answer, state: "stands", thing: p.product.id, ask_kind: a.kind, words: { say: null, text: a.answer, said_ms: own.now_ms }, made_ms: own.now_ms, changed_ms: null, doc: null };
    p.standing.push(row);
    answer.standing = standingRow(p, row);
  }
  const change = wrote(p, "decide", [{ kind: "ask", id: a.id, name: null, href: null }]);
  return { ...answer, thing: askRow(p, a), change };
}

function park(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const a = findAsk(p, body.ask);
  const from = body.back === true ? "parked" : "open";
  if (a.state !== from) throw new Refusal(409, "stale", a.id + " is " + a.state + ", not " + from + ".", { current: askRow(p, a) });
  a.state = body.back === true ? "open" : "parked";
  const change = wrote(p, "park", [{ kind: "ask", id: a.id, name: null, href: null }]);
  return { kind: "ask", id: a.id, thing: askRow(p, a), change };
}

/** Dismiss: he says an ask does not need him; it is kept as dismissed, and `back` makes it open again. */
function dismiss(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  const a = findAsk(p, body.ask);
  const fits = body.back === true ? a.state === "dismissed" : a.state === "open" || a.state === "parked";
  if (!fits) throw new Refusal(409, "stale", a.id + " is " + a.state + (body.back === true ? ", not dismissed." : " already."), { current: askRow(p, a) });
  own.now_ms += 1000;
  a.state = body.back === true ? "open" : "dismissed";
  a.decided_ms = body.back === true ? null : own.now_ms;
  const change = wrote(p, "dismiss", [{ kind: "ask", id: a.id, name: null, href: null }]);
  return { kind: "ask", id: a.id, thing: askRow(p, a), change };
}

/** Vetted: a choice that ran on a default (by its ask), or a change (by its own id). Exactly one of the two. */
function vetted(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  if (body.brought === true) return vettedBrought(p, body);
  if ((typeof body.ask === "string") === (typeof body.change === "string")) throw new Refusal(400, "invalid", "Vetted names one ask or one change.", { field: body.ask === undefined ? "change" : "ask" });
  if (typeof body.change === "string") return vettedChange(p, body);
  const a = findAsk(p, body.ask);
  if (!a.ran_on_default) throw new Refusal(400, "invalid", a.id + " did not run on a default.", { field: "ask" });
  own.now_ms += 1000;
  a.vetted_ms = body.undo === true ? null : own.now_ms;
  const change = wrote(p, "vetted", [{ kind: "ask", id: a.id, name: null, href: null }]);
  return { marked: [a.id], counts: countsOf(p.changes), change };
}

// ---- what changed, seen and vetted, and the window on DEV ----

function findChange(p, id) {
  const row = p.changes.find((r) => r.id === id);
  if (!row) throw new Refusal(404, "not_found", "There is no change " + id + " in " + p.product.name + ".");
  return row;
}

/** A change as the contract gives it: its things as links, and whether the made-up DEV serves it. */
function changeRow(p, row) {
  const { group, on_dev, difference, ...rest } = row;
  const address = p.dev?.address ?? null;
  return {
    ...rest,
    run_href: row.run ? hrefOf(p) + "/run/" + row.run : null,
    features: row.features.map((id) => thingLink(p, id)),
    tasks: row.tasks.map((id) => thingLink(p, id)),
    thing: row.thing ? thingLink(p, row.thing) : null,
    dev: row.kind !== "commit" ? null : address === null ? "no_dev" : !p.devServes ? "not_known" : on_dev ? "on_dev" : "not_on_dev",
    has_difference: difference !== null && difference.kind !== "none",
    href: hrefOf(p) + "/changed?change=" + row.id,
    variation: row.variation ?? null,
  };
}

function changed(query) {
  const p = productOf(query.get("product"));
  const thing = query.get("thing");
  if (thing) thingLink(p, thing);
  const named = (query.get("features") ?? "").split(",").filter((id) => id !== "");
  for (const id of named) if (!/^(FEA|TSK)-\d+$/.test(id)) throw new Refusal(400, "invalid", "features is a list of Feature and Task ids.", { field: "features" });
  const view = viewOf(p, query.get("line"));
  // A variation's own page lists what was done to it and on it; the main line's lists everything.
  const rows = p.changes
    .filter((row) => view.main || row.variation?.n === view.n)
    .filter((row) => changeHits(p, row, thing))
    .filter((row) => named.length === 0 || named.some((id) => changeHits(p, row, id)))
    .sort((a, b) => b.at_ms - a.at_ms)
    .slice(0, 200);
  const lower = thing && thing !== p.product.id ? place(new URLSearchParams({ product: p.product.id, thing })).frame : frame(p, [], "product", view);
  const answer = {
    frame: lower,
    line: view.n,
    counts: countsOf(rows),
    dev: devOf(p),
    groups: ["product", "management"].map((key) => ({ key, changes: rows.filter((row) => row.group === key).map((row) => changeRow(p, row)) })),
  };
  const open = query.get("change");
  if (open) {
    const row = findChange(p, open);
    answer.difference = { change: row.id, ...(row.difference ?? { kind: "none", text: "Nothing more is kept of this change than the row itself.", cut: false }) };
  }
  return answer;
}

function vettedChange(p, body) {
  const row = findChange(p, body.change);
  own.now_ms += 1000;
  row.vetted_ms = body.undo === true ? null : own.now_ms;
  // Vetted implies seen; taking the tick away leaves it seen.
  row.seen_ms ??= own.now_ms;
  const change = wrote(p, "vetted", [{ kind: "change", id: row.id, name: null, href: null }]);
  return { marked: [row.id], counts: countsOf(p.changes), change };
}

/** Seen: one change, the changes of one thing, or (with neither) everything on the line up to now. */
function seen(body) {
  const p = productOf(body.product);
  notReadOnly(p);
  if (body.change !== undefined && body.thing !== undefined) throw new Refusal(400, "invalid", "Seen names one change, one thing, or neither.", { field: "change" });
  if (body.thing !== undefined) thingLink(p, body.thing);
  const rows = (body.change !== undefined ? [findChange(p, body.change)] : p.changes.filter((row) => changeHits(p, row, body.thing))).filter((row) => row.seen_ms === null);
  own.now_ms += 1000;
  for (const row of rows) row.seen_ms = own.now_ms;
  const change = wrote(p, "seen", rows.map((row) => ({ kind: "change", id: row.id, name: null, href: null })));
  return { marked: rows.map((row) => row.id), counts: countsOf(p.changes), change };
}

/** The window's one-time code, in the address of the line's DEV. */
function windowOpen(body) {
  const p = productOf(body.product);
  const line = viewOf(p, body.line ?? null);
  // A variation's DEV is its own, and only once he has put it there and it is up.
  if (!line.main && !devUp(line)) throw new Refusal(400, "invalid", "That line is not on DEV. Put it there first, from its page.", { field: "line", reason: "not_on_dev" });
  const address = line.main ? (p.dev?.address ?? null) : line.dev.address;
  if (address === null) throw new Refusal(400, "invalid", "No DEV address is registered for this line. Give one in Configure.", { field: "product" });
  const path = body.path ?? "/";
  if (typeof path !== "string" || !path.startsWith("/") || /[\s#]/.test(path)) throw new Refusal(400, "invalid", "A path on DEV begins with '/'.", { field: "path" });
  const code = randomUUID();
  windowCodes.set(code, { product: p.product.id, line: line.n, used: false });
  return { address: address.replace(/\/$/, "") + path + "#provost=" + code, expires_ms: own.now_ms + 60000 };
}

/** POST /window/session: the code is good once. */
function windowSession(body) {
  const kept = windowCodes.get(body?.code ?? "");
  if (!kept || kept.used) throw new Refusal(403, "not_allowed", "That code is not known, was used already, or has run out.");
  kept.used = true;
  const p = productOf(kept.product);
  const line = viewOf(p, kept.line);
  const token = randomUUID();
  windowSessions.set(token, { product: kept.product, line: kept.line });
  return { token, product: kept.product, line: kept.line, dev_origin: new URL(line.main ? p.dev.address : line.dev.address).origin, hud: OWN_ORIGIN, expires_ms: own.now_ms + 8 * 3600000 };
}

const WINDOW_READS = ["place", "needs", "changed", "conversation", "since"];
const WINDOW_CHANGES = ["say", "seen", "vetted"];

/** The window's caller, from its Bearer token; null where the call carries none (the HUD's own, always signed in here). */
function windowCaller(req) {
  const header = req.headers.authorization;
  if (!header) return null;
  const session = windowSessions.get(header.replace(/^Bearer /, ""));
  if (!session) throw new Refusal(401, "not_signed_in", "This window's session has ended.");
  return session;
}

/** What a window's session may do: its few commands, for its own Product and line, from Provost's own pages. */
function windowMay(session, req, name, product, line) {
  const allowed = req.method === "GET" ? WINDOW_READS : WINDOW_CHANGES;
  // The flip: the one call it may make for another line, and only of its own Product.
  const flip = req.method === "POST" && name === "window/open";
  if (!allowed.includes(name) && !flip) throw new Refusal(403, "not_allowed", "The window on DEV cannot do that. Do it in the HUD.");
  if (req.method === "POST" && req.headers.origin !== OWN_ORIGIN) throw new Refusal(403, "bad_origin", "That call did not come from Provost's own page.");
  if (flip && product === session.product) return;
  if (product !== session.product || (line !== undefined && line !== null && Number(line) !== session.line)) throw new Refusal(403, "not_allowed", "This window is for " + session.product + ", line " + session.line + ", and nothing else.");
}

/** The frame's page alone may be framed, and only by a registered DEV. */
function windowHeaders() {
  const addresses = [...products.values()].flatMap((p) => [p.dev?.address, ...p.lines.map((l) => l.dev?.address)]).filter((a) => typeof a === "string");
  const origins = [...new Set(addresses.map((a) => new URL(a).origin))];
  return { "Content-Security-Policy": "default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors " + (origins.length > 0 ? origins.join(" ") : "'none'") + "; base-uri 'none'; form-action 'none'" };
}

const DAY = /^\d{4}-\d{2}-\d{2}$/;

/** A date of a Release, given by him: only what was named moves. */
function giveDate(p, body) {
  const release = find(p, "releases", body.release);
  for (const field of ["starts", "due"]) {
    if (body[field] !== undefined && (typeof body[field] !== "string" || !DAY.test(body[field]))) throw new Refusal(400, "invalid", "A date is a day, as 2026-03-20.", { field });
  }
  const a = body.ask !== undefined ? askToSettle(p, body.ask) : null;
  for (const field of ["starts", "due"]) if (body[field] !== undefined) release[field] = body[field];
  for (const field of body.clear ?? []) if (field === "starts" || field === "due") release[field] = null;
  moved(p, release.id);
  own.now_ms += 1000;
  if (a) settle(a, "Given: " + release.id + (release.starts ? " starts " + release.starts : "") + (release.due ? ", due " + release.due : "") + ".");
  const change = wrote(p, "give", [{ kind: "release", id: release.id, name: release.name, href: hrefOf(p, release.id) }, ...(a ? [{ kind: "ask", id: a.id, name: null, href: null }] : [])]);
  return { kind: "release", id: release.id, thing: releaseRow(p, release), change };
}

/** A secret, given by him. Only its name and when are kept here: the value is dropped, as the kernel never writes it. */
function giveSecret(p, body) {
  if (typeof body.name !== "string" || !/^[A-Za-z0-9_]{1,64}$/.test(body.name)) throw new Refusal(400, "invalid", "A secret's name is letters, digits and _ only, 64 at most.", { field: "name" });
  if (typeof body.value !== "string" || body.value.length < 1 || body.value.length > 8192) throw new Refusal(400, "invalid", "A secret's value is 1 to 8,192 characters.", { field: "value" });
  const a = body.ask !== undefined ? askToSettle(p, body.ask) : null;
  own.now_ms += 1000;
  const kept = { name: body.name, given_ms: own.now_ms };
  p.secrets = [...(p.secrets ?? []).filter((row) => row.name !== body.name), kept];
  if (a) settle(a, "Given: the secret " + body.name + ".");
  const change = wrote(p, "give", a ? [{ kind: "ask", id: a.id, name: null, href: null }] : []);
  return { kind: "secret", id: body.name, thing: kept, change };
}

function give(body) {
  const p = productOf(body.product);
  if (p.record.read_only) throw new Refusal(503, "read_only", "This Product can only be read here.", { reason: "not_holder" });
  if (body.what === "date") return giveDate(p, body);
  if (body.what === "secret") return giveSecret(p, body);
  const parts = body.parts;
  const good = (part) => part && typeof part.label === "string" && ["model", "hosting", "other"].includes(part.kind) && Number.isInteger(part.cents) && part.cents >= 0;
  if (body.what !== "figure" || !Array.isArray(parts) || parts.length === 0 || !parts.every(good)) {
    throw new Refusal(400, "invalid", "A cost figure needs at least one part, each with a label, a kind and whole cents.", { field: "parts" });
  }
  const asked = body.ask !== undefined ? askToSettle(p, body.ask) : null;
  const total = parts.reduce((sum, part) => sum + part.cents, 0);
  const figure = { id: "COST-" + (p.figures.length + 1), given_ms: own.now_ms, as_of_ms: body.as_of_ms ?? own.now_ms, total_cents: total, parts };
  p.figures.unshift(figure);
  // The one place this tool works a figure out, so that a figure given is seen to move Spent and Velocity:
  // Spent becomes his figure with nothing estimated since, and each cost term follows it.
  // The real arithmetic is the kernel's (architecture, section 6); this is only enough to see the page change.
  const cap = p.spent.nearest_cap;
  p.spent = { total_cents: total, approx: false, figure_cents: total, figure_as_of_ms: figure.as_of_ms, estimated_since_cents: 0, hosting_since_cents: 0, nearest_cap: cap ? { ...cap, room_cents: cap.cap_cents - total } : null };
  p.caps = p.caps.map((c) => (c.nearest ? { ...c, room_cents: c.cap_cents - total } : c));
  for (const [key, v] of Object.entries(p.velocities)) {
    if (v.frozen || !v.cost) continue;
    const costValue = (total - v.cost.spent_at_start_cents) / (v.cost.cap_cents - v.cost.spent_at_start_cents);
    const value = Math.max(v.time?.value ?? -Infinity, costValue) - v.scope.value * v.quality.value;
    p.velocities[key] = { ...v, approx: false, value, standing: Math.abs(value) < 0.005 ? "on_plan" : value > 0 ? "behind" : "ahead", cost: { ...v.cost, value: costValue, spent_cents: total, approx: false } };
  }
  if (asked) settle(asked, "Given: " + figure.id + ".");
  const change = wrote(p, "give", [{ kind: "cost", id: figure.id, name: null, href: hrefOf(p) + "/cost" }]);
  return { change, figure, spent: p.spent };
}

function token(body) {
  if (body.act === "make" && body.kind === "runner") {
    if (typeof body.name !== "string" || body.name.trim() === "") throw new Refusal(400, "invalid", "A machine needs a name.", { field: "name" });
    const row = { id: "tok-" + (100 + machines.length + 1), kind: "runner", name: body.name.trim(), product: "", line: 0, made_ms: own.now_ms, last_used_ms: null, struck_ms: null };
    machines.push({ id: "mac-" + (machines.length + 1), name: row.name, here: false, state: "never", heard_ms: null, version: null, free_memory_mb: null, free_disk_mb: null, unpushed_commits: null, running: 0, waiting: 0, limits: { ...machines[0].limits }, lines: [], token: row, start_command: "PROVOST_HOME=~/.provost-runner PROVOST_URL=http://127.0.0.1:" + PORT + " PROVOST_TOKEN=<the token> provost runner" });
    send("machines", {});
    return { token: row, secret: "made-up-secret-" + randomUUID() };
  }
  if (body.act === "strike" && machines.some((m) => m.token?.id === body.id)) {
    const machine = machines.find((m) => m.token?.id === body.id);
    machine.token.struck_ms = machine.token.struck_ms ?? own.now_ms;
    machine.state = "ended";
    send("machines", {});
    return { token: machine.token };
  }
  if (body.act === "make") {
    const p = productOf(body.product);
    if (typeof body.name !== "string" || body.name.trim() === "") throw new Refusal(400, "invalid", "A token needs a name.", { field: "name" });
    const row = { id: "tok-" + (own.tokens.length + 1), kind: "agent", name: body.name.trim(), product: p.product.id, line: body.line ?? 1, made_ms: own.now_ms, last_used_ms: null, struck_ms: null };
    own.tokens.push(row);
    send("products", {});
    return { token: row, secret: "made-up-secret-" + randomUUID() };
  }
  if (body.act === "strike") {
    const row = own.tokens.find((t) => t.id === body.id);
    if (!row) throw new Refusal(404, "not_found", "There is no such token.");
    row.struck_ms = row.struck_ms ?? own.now_ms;
    send("products", {});
    return { token: row };
  }
  throw new Refusal(400, "invalid", "A token is made or struck.", { field: "act" });
}

/** A run is ended as halted by him; the event tells open pages its row moved. */
function endRun(p, r, how, note = null) {
  r.state = how === "finished" ? "finished" : how === "halted" ? "stopped" : "failed";
  delete r.warning;
  r.waiting_for = null;
  r.in_flight = null;
  r.ended_ms = own.now_ms;
  r.end = { how, turn: null, note };
  r.can = { halt: false, open_session: r.started_ms !== null && unattended(r), open_session_why: r.started_ms === null ? "never_started" : null };
  if (r.kind === "terminal") terminalEnded(p, r, how);
  send("run", { product: p.product.id, run: r.id, seq: eventsOf(r).length, moved: true });
}

function halt(body) {
  const from = body.product ? [productOf(body.product)] : [...products.values()];
  const halted = [];
  const terminals = [];
  const parked = [];
  for (const p of from) {
    let rows = p.runs.filter(going);
    if (body.run) rows = [findRun(p, body.run)].filter(going);
    else if (body.under) {
      const kind = { OUT: "outcomes", REL: "releases", FEA: "features", TSK: "tasks" }[String(body.under).split("-")[0]];
      if (!kind) throw new Refusal(400, "invalid", "under names an Outcome, a Release, a Feature or a Task.", { field: "under" });
      find(p, kind, body.under);
      // As the kernel has it: under a thing it ends the runs of Provost's own jobs there, and the session with an
      // agent at a Feature under it; that Feature is parked, and his to set building again.
      const under = (task) => task.id === body.under || task.features.some((f) => f === body.under || [find(p, "features", f).outcome, find(p, "features", f).release].includes(body.under));
      const at = p.features.filter((f) => f.status === "building" && [f.id, f.outcome, f.release].includes(body.under) && allPasses(p).some((l) => l.feature === f.id && l.landed_ms === null && l.run && rows.some((r) => r.id === l.run)));
      const sessions = at.flatMap((f) => allPasses(p).filter((l) => l.feature === f.id && l.landed_ms === null).map((l) => l.run));
      rows = rows.filter((r) => unattended(r) && ((r.task && under(find(p, "tasks", r.task))) || sessions.includes(r.id)));
      for (const f of at) {
        f.status = "parked";
        parked.push(f.id);
      }
    }
    for (const r of rows) {
      endRun(p, r, "halted");
      (unattended(r) ? halted : terminals).push(r.id);
    }
    const whole = !body.run && !body.under;
    if (whole) {
      p.product.halted = true;
      // His own halt, also of a Product made halted: from then on it is held at his word.
      p.work = { ...p.work, hold: "halted", hold_since_ms: own.now_ms, hold_from_start: false };
    }
    if (rows.length > 0 || whole) wrote(p, "halt", rows.map((r) => ({ kind: "run", id: r.id, name: null, href: runRow(p, r).href })));
  }
  if (terminals.length > 0) send("terminals", {});
  return { halted, terminals, ...(parked.length > 0 ? { parked } : {}), held: !body.run && !body.under, devs_left_up: 0 };
}

function pause(body) {
  const p = productOf(body.product);
  if (body.thing) {
    (p.scopes ??= {})[body.thing] = true;
    return { change: wrote(p, "pause", []) };
  }
  p.product.paused = true;
  if (p.work.hold === "none") p.work = { ...p.work, hold: "paused", hold_since_ms: own.now_ms };
  return { change: wrote(p, "pause", []) };
}

function resume(body) {
  const p = productOf(body.product);
  if (body.thing) {
    delete p.scopes?.[body.thing];
    return { change: wrote(p, "resume", []) };
  }
  p.product.paused = false;
  p.product.halted = false;
  p.work = { ...p.work, hold: "none", hold_since_ms: null, hold_from_start: false, coordinating: { ...p.work.coordinating, wake_reason: "his_word" } };
  return { change: wrote(p, "resume", []) };
}

function wholeAboveZero(body, fields) {
  for (const field of fields) {
    if (body[field] !== undefined && !(Number.isInteger(body[field]) && body[field] > 0)) throw new Refusal(400, "invalid", field + " is a whole number above 0.", { field });
  }
}

function limit(body) {
  if (body.machine !== undefined) {
    const machine = machines.find((m) => m.id === body.machine);
    if (!machine) throw new Refusal(404, "not_found", "There is no such machine.");
    const fields = ["runs_at_once", "memory_floor_mb", "disk_floor_mb", "lost_minutes"];
    wholeAboveZero(body, fields);
    for (const field of fields) if (body[field] !== undefined) machine.limits = { ...machine.limits, [field]: body[field] };
    send("machines", {});
    return { machine: machine.id, limits: machine.limits };
  }
  const p = productOf(body.product);
  if (body.lift === true) p.limits.stretch = null;
  else if (body.cents !== undefined) {
    wholeAboveZero(body, ["cents"]);
    p.limits.stretch = { cents: body.cents, set_ms: own.now_ms, spent_since_cents: 0, room_cents: body.cents };
  } else {
    wholeAboveZero(body, ["stall_minutes"]);
    p.limits.run = { stall_minutes: body.stall_minutes ?? p.limits.run.stall_minutes };
  }
  return { change: wrote(p, "limit", []) };
}

function move(body) {
  if (body.machine === undefined) return moveThing(body);
  const p = productOf(body.product);
  const to = machines.find((m) => m.id === body.machine);
  if (!to || to.state === "ended") throw new Refusal(400, "invalid", "There is no such machine to move it to.", { field: "machine" });
  if (!p.product.remote) throw new Refusal(400, "invalid", "A Product with no remote cannot be moved.", { field: "product", reason: "no_remote" });
  const line = body.line ?? 1;
  for (const m of machines) m.lines = m.lines.filter((l) => !(l.product === p.product.id && l.line === line));
  to.lines.push({ product: p.product.id, product_name: p.product.name, line, href: hrefOf(p) + (line > 1 ? "?v=" + line : "") });
  for (const r of p.runs.filter((row) => going(row) && unattended(row) && row.line === line)) endRun(p, r, "halted", "its line was moved to " + to.name);
  if (line === 1) p.work = { ...p.work, machine: { id: to.id, name: to.name, here: to.here, state: to.state } };
  send("machines", {});
  return { change: wrote(p, "move", []) };
}

// ---- his terminals: a stand-in that echoes what is typed; no program is run and nothing typed is kept past its echo ----

const TERMINAL_SIGNIN_MINUTES = 720;
const SCREEN_MOST = 256 * 1024;
const KEYS_MOST = 64 * 1024;
const PROMPT = "\u276f ";
const terminals = new Map(); // "<product>/<run>" -> { held: Buffer, cols, rows, streams: Set }
let signInOld = false;

function freshSignIn() {
  if (signInOld) throw new Refusal(403, "sign_in_again", "A terminal needs a sign-in from the last 12 hours.", { minutes: TERMINAL_SIGNIN_MINUTES });
}

function terminalOf(p, r) {
  const key = p.product.id + "/" + r.id;
  if (!terminals.has(key)) {
    const greeting = "Claude Code is not here: this is a stand-in that echoes what you type. No model is called.\r\n" + PROMPT;
    terminals.set(key, { held: Buffer.from(greeting, "utf8"), cols: 80, rows: 24, streams: new Set() });
  }
  return terminals.get(key);
}

function topOf(p, r) {
  return {
    working_copy: "/srv/provost/work/" + p.product.id + "/line-" + r.line,
    line: r.line,
    branch: r.line === 1 ? "main" : "provost/line-" + r.line,
    pushed_only: !r.machine.here,
    runs_at_work: p.runs.filter((row) => unattended(row) && row.line === r.line && row.state === "running").map((row) => row.id),
    of_run: r.of_run,
    idle_minutes: 30,
    deploy_soon: false,
  };
}

function sse(res, event, data) {
  res.write("event: " + event + "\ndata: " + JSON.stringify(data) + "\n\n");
}

/** Bytes from the stand-in "program" to every open page of that terminal, in two events when a character can be cut in two. */
function terminalSays(t, bytes) {
  t.held = Buffer.concat([t.held, bytes]).subarray(-SCREEN_MOST);
  const lead = bytes.findIndex((b) => b >= 0xc0);
  const parts = lead >= 0 && lead + 1 < bytes.length ? [bytes.subarray(0, lead + 1), bytes.subarray(lead + 1)] : [bytes];
  for (const stream of t.streams) for (const part of parts) sse(stream, "out", { data: part.toString("base64") });
}

function terminalOpen(body) {
  freshSignIn();
  const p = productOf(body.product);
  for (const field of ["cols", "rows"]) {
    if (!Number.isInteger(body[field]) || body[field] < 1 || body[field] > 1000) throw new Refusal(400, "invalid", field + " is a whole number above 0.", { field });
  }
  let of = null;
  let at = body.at ?? null;
  let session = randomUUID();
  if (body.run) {
    const from = findRun(p, body.run);
    const holder = from.kind === "terminal" && going(from) ? from : p.runs.find((row) => going(row) && row.kind === "terminal" && row.of_run === from.id);
    if (holder) return { terminal: runRow(p, holder), existing: true };
    if (going(from)) throw new Refusal(400, "invalid", from.id + " is still going. Stop it first, then open its session.", { field: "run", reason: "live" });
    if (!from.machine.here) throw new Refusal(400, "invalid", from.id + " worked on " + from.machine.name + "; its session is there.", { field: "run", reason: "elsewhere" });
    if (from.started_ms === null) throw new Refusal(400, "invalid", from.id + " never started, so it has no session.", { field: "run", reason: "never_started" });
    // A terminal of his that ended is opened again as it was; a run's own session is held while the terminal is open.
    of = from.kind === "terminal" ? from.of_run : from.id;
    at = from.kind === "terminal" ? from.at : from.task;
    session = from.session;
  } else if (at) {
    const list = { FEA: "features", TSK: "tasks" }[String(at).split("-")[0]];
    if (!list) throw new Refusal(400, "invalid", "at names a Feature or a Task.", { field: "at" });
    find(p, list, at);
  }
  const id = "RUN-" + (Math.max(0, ...p.runs.map(numberOf)) + 1);
  const r = {
    id, kind: "terminal", line: body.line ?? 1, task: null, at, role: null,
    machine: { id: "here", name: "this machine", here: true },
    state: "running", waiting_for: null, made_ms: own.now_ms, started_ms: own.now_ms, ended_ms: null, last_heard_ms: own.now_ms,
    in_flight: null, attempts: 1, woke: null, end: null, cost_cents: null, cost_counted: false,
    paid_by: "sign_in", session, of_run: of, held_by: null,
    can: { halt: true, open_session: false, open_session_why: "live" },
  };
  p.runs.unshift(r);
  if (of) {
    const held = findRun(p, of);
    held.held_by = id;
    held.can = { ...held.can, open_session: false, open_session_why: "held" };
  }
  const t = terminalOf(p, r);
  t.cols = body.cols;
  t.rows = body.rows;
  wrote(p, "terminal open", [{ kind: "run", id, name: null, href: runRow(p, r).href }]);
  send("terminals", {});
  return { terminal: runRow(p, r), existing: false };
}

function terminalType(body) {
  freshSignIn();
  const p = productOf(body.product);
  const r = findRun(p, body.run);
  if (r.kind !== "terminal") throw new Refusal(404, "not_found", r.id + " is not a terminal.");
  if (!going(r)) throw new Refusal(400, "invalid", "That session has ended.", { field: "run", reason: "ended" });
  const t = terminalOf(p, r);
  for (const field of ["cols", "rows"]) {
    if (body[field] === undefined) continue;
    if (!Number.isInteger(body[field]) || body[field] < 1 || body[field] > 1000) throw new Refusal(400, "invalid", field + " is a whole number above 0.", { field });
    t[field] = body[field];
  }
  if (body.keys !== undefined) {
    if (typeof body.keys !== "string") throw new Refusal(400, "invalid", "keys is base64.", { field: "keys" });
    const typed = Buffer.from(body.keys, "base64");
    if (typed.length > KEYS_MOST) throw new Refusal(400, "invalid", "At most 64 KB of keys in one call.", { field: "keys" });
    // The echo: Enter starts a new line with the prompt, Backspace rubs one character out, the rest comes back as typed.
    const echo = [];
    for (const b of typed) {
      if (b === 0x0d) echo.push(Buffer.from("\r\n" + PROMPT, "utf8"));
      else if (b === 0x7f) echo.push(Buffer.from("\b \b"));
      else echo.push(Buffer.from([b]));
    }
    if (echo.length > 0) terminalSays(t, Buffer.concat(echo));
  }
  return { ok: true };
}

/** GET /terminal/{run}/stream?product=: the screen held, then bytes as they come. */
function terminalStream(req, res, url) {
  if (req.headers["sec-fetch-site"] !== undefined && req.headers["sec-fetch-site"] !== "same-origin") throw new Refusal(403, "not_allowed", "A terminal's stream is read from Provost's own pages only.");
  freshSignIn();
  const p = productOf(url.searchParams.get("product"));
  const r = findRun(p, decodeURIComponent(url.pathname.split("/")[2]));
  if (r.kind !== "terminal") throw new Refusal(404, "not_found", r.id + " is not a terminal.");
  const t = terminalOf(p, r);
  res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store", Connection: "keep-alive", ...SECURITY });
  sse(res, "screen", { cols: t.cols, rows: t.rows, data: t.held.toString("base64"), ended: !going(r), top: topOf(p, r) });
  if (!going(r)) {
    sse(res, "end", { how: r.end?.how ?? "closed" });
    res.end();
    return;
  }
  t.streams.add(res);
  req.on("close", () => t.streams.delete(res));
}

/** A terminal ended: its open pages are told how and their streams close; the run whose session it held is free again. */
function terminalEnded(p, r, how) {
  const t = terminals.get(p.product.id + "/" + r.id);
  if (t) {
    for (const stream of t.streams) {
      sse(stream, "end", { how });
      stream.end();
    }
    t.streams.clear();
  }
  for (const held of p.runs.filter((row) => row.held_by === r.id)) {
    held.held_by = null;
    held.can = { ...held.can, open_session: true, open_session_why: null };
  }
  r.can = { halt: false, open_session: true, open_session_why: null };
}

function targets(p) {
  return p.targets ??= [{ id: "production", name: "Production", version: "", instructions: "", status_url: "" }];
}

function saveDestination(body) {
  const p = productOf(body.product);
  const rows = targets(p);
  const name = body.name?.trim();
  if (!name || rows.some((item) => item.id !== body.id && item.name.toLowerCase() === name.toLowerCase())) throw new Refusal(400, "invalid", "Choose a unique destination name.");
  if (body.version && !/^[a-f0-9]{40}$/i.test(body.version)) throw new Refusal(400, "invalid", "Use a full Git commit hash or leave it empty to follow main.");
  const destination = { id: body.id ?? randomUUID(), name, version: body.version || "", instructions: body.instructions || "", status_url: body.status_url || "" };
  if (body.id) Object.assign(find(p, "targets", body.id), destination);
  else rows.push(destination);
  return { destination, change: wrote(p, "destination save", []) };
}

function deleteDestination(body) {
  const p = productOf(body.product);
  const rows = targets(p);
  rows.splice(rows.indexOf(find(p, "targets", body.id)), 1);
  return { change: wrote(p, "destination delete", []) };
}

function deliveryAutomatic(body) {
  const p = productOf(body.product);
  p.automatic = body.enabled;
  return { message: "Saved.", change: wrote(p, "delivery automatic", []) };
}

function promote(body) {
  const p = productOf(body.product);
  const query = new URLSearchParams({ product: body.product });
  const delivery = place(query).page.delivery;
  if (!delivery.can_promote || body.commit !== delivery.tip) throw new Refusal(400, "invalid", "Check the candidate before updating main.");
  p.promoted = body.commit;
  return { message: "Main updated.", change: wrote(p, "delivery promote", []) };
}

const CHANGES = {
  "destination/save": saveDestination, "destination/delete": deleteDestination,
  "delivery/automatic": deliveryAutomatic, "delivery/promote": promote,
  general, "agent/save": saveProfile, "agent/delete": deleteProfile, say, "spec/write": specWrite, "take/back": takeBack, standing, decide, park, dismiss, vetted, seen, "window/open": windowOpen, make, change: changeThing, drop, delete: del, main, dev, standard, give, token, halt, pause, resume, limit, move, "terminal/open": terminalOpen, "terminal/type": terminalType };

/** For trying the live view by hand: RUN-7 runs one more command, or (end) ends as finished with a made-up cost. */
function devRun(query) {
  const p = productOf("lantern");
  const r = findRun(p, "RUN-7");
  own.now_ms += 5000;
  const events = detail.events;
  const add = (kind, tool, text, seconds, ok) => events.push({ seq: events.length + 1, at_ms: own.now_ms, runner_ms: null, kind, tool, text, seconds, ok, cut: false });
  if (query.get("end")) {
    add("end", null, "Built. The reader's name is on the link.", null, true);
    r.cost_cents = 37;
    r.cost_counted = true;
    endRun(p, r, "finished", "Built. The reader's name is on the link.");
    wrote(p, "run end", [{ kind: "run", id: r.id, name: null, href: runRow(p, r).href }]);
    return { run: r.id, seq: events.length, ended: true };
  }
  if (!going(r)) throw new Refusal(400, "invalid", "RUN-7 has ended in this stand-in; start it again to try more.");
  add("command", "Bash", "npm test -- invitations (try " + (events.length - 29) + ")", 3, true);
  r.last_heard_ms = own.now_ms;
  send("run", { product: p.product.id, run: r.id, seq: events.length, moved: false });
  return { run: r.id, seq: events.length, ended: false };
}

/** For trying the live stream by hand: FEA-9 reaches done, or goes back to building. */
function devChange() {
  const p = productOf("lantern");
  const feature = find(p, "features", "FEA-9");
  const to = feature.status === "done" ? "building" : "done";
  const from = feature.status;
  // A Feature is done only when none of its Tasks is open: the made-up pass closes them first.
  if (to === "done") for (const task of tasksOn(p, feature.id).filter(isOpen)) Object.assign(task, { state: "finished", result: "Closed by the made-up pass.", landed_ms: own.now_ms });
  feature.status = to;
  feature.since_ms = own.now_ms;
  p.estimate = { ...p.estimate, left: p.estimate.left + (to === "done" ? -1 : 1) };
  const n = wrote(p, "feature status", [{ kind: "feature", id: feature.id, name: feature.name, href: hrefOf(p, feature.id) }], [{ kind: "feature", id: feature.id, field: "status", from, to }]);
  return { change: n, feature: feature.id, status: to };
}

/** For trying "on DEV" by hand: the made-up DEV now serves the newest commit. */
function devVersion() {
  const p = productOf("lantern");
  own.now_ms += 60000;
  p.devServes = { ...p.devServes, serves: p.devServes.newest, asked_ms: own.now_ms };
  for (const row of p.changes) if (row.kind === "commit") row.on_dev = true;
  wrote(p, "dev seen", []);
  return { serves: p.devServes.serves };
}

// ---- the server ----

const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".json": "application/json" };

function sendJson(res, status, body) {
  res.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store", ...SECURITY });
  res.end(JSON.stringify(body));
}

function sendError(res, error) {
  if (error instanceof Refusal) {
    sendJson(res, error.status, { error: { code: error.code, message: error.message, ...(error.detail ? { detail: error.detail } : {}) } });
    return;
  }
  console.error(error);
  sendJson(res, 500, { error: { code: "internal", message: String(error) } });
}

function sendFile(res, relative, cache, headers = SECURITY) {
  const file = join(DIST, relative);
  if (!existsSync(file)) {
    res.writeHead(404, { "Content-Type": "text/plain", ...SECURITY });
    res.end("not found" + (relative === "index.html" ? ": build the HUD first (npm run build)" : ""));
    return;
  }
  const type = TYPES[relative.slice(relative.lastIndexOf("."))] ?? "application/octet-stream";
  res.writeHead(200, { "Content-Type": type, "Cache-Control": cache, ...headers });
  res.end(readFileSync(file));
}

function redirect(res, to) {
  res.writeHead(303, { Location: to, ...SECURITY });
  res.end();
}

function bodyOf(req) {
  return new Promise((resolve, reject) => {
    let text = "";
    req.on("data", (chunk) => (text += chunk));
    req.on("end", () => resolve(text));
    req.on("error", reject);
  });
}

const HUD_ADDRESS = /^\/($|(agents|emergency-stop|tokens|machines|terminals)$|p\/[^/]+($|\/(needs|measures|cost|report|history|leaving|limits|changed|configure|outside|variations|brought)$|\/needs\/ASK-\d+$|\/([ortf]|run|terminal)\/[A-Z]+-\d+$))/;

async function handle(req, res) {
  const url = new URL(req.url, "http://127.0.0.1");
  const path = url.pathname;

  if (req.method === "GET") {
    if (path === "/health") return sendJson(res, 200, { ok: true, version: "fake" });
    if (path === "/signin") return sendFile(res, "signin.html", "no-cache");
    if (path === "/setup") return sendFile(res, "setup.html", "no-cache");
    if (path === "/public/sign.css" || path === "/public/sign.js") return sendFile(res, path.slice(1), "no-cache");
    if (path === "/stream") {
      res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store", Connection: "keep-alive", ...SECURITY });
      const numbers = Object.fromEntries([...products.values()].map((p) => [p.product.id, p.change]));
      res.write("event: hello\ndata: " + JSON.stringify({ provost: own.provost, products: numbers }) + "\n\n");
      streams.add(res);
      req.on("close", () => streams.delete(res));
      return;
    }
    if (/^\/terminal\/[^/]+\/stream$/.test(path)) return terminalStream(req, res, url);
    if (path === "/window") return sendFile(res, "window.html", "no-cache", windowHeaders());
    if (path === "/dev/provost.js") return sendFile(res, "dev/provost.js", "no-cache", { ...SECURITY, "Cross-Origin-Resource-Policy": "cross-origin" });
    if (path.startsWith("/api/")) {
      const session = windowCaller(req);
      if (session) windowMay(session, req, path.slice(5), url.searchParams.get("product"), url.searchParams.get("line"));
      const readOf = READS[path.slice(5)];
      if (!readOf) return sendError(res, new Refusal(404, "not_found", "There is no such command."));
      return sendJson(res, 200, readOf(url.searchParams));
    }
    if (/^\/assets\/[\w.-]+$/.test(path)) return sendFile(res, path.slice(1), "public, max-age=31536000, immutable");
    if (HUD_ADDRESS.test(path)) return sendFile(res, "index.html", "no-cache");
  }

  if (req.method === "POST") {
    if (path === "/signin") {
      const next = new URLSearchParams(await bodyOf(req)).get("next") ?? "/";
      return redirect(res, next.startsWith("/") && !next.startsWith("//") ? next : "/");
    }
    if (path === "/signout") return redirect(res, "/signin");
    if (path === "/dev/change") return sendJson(res, 200, devChange());
    if (path === "/dev/version") return sendJson(res, 200, devVersion());
    if (path === "/dev/window") {
      windowSessions.clear();
      return sendJson(res, 200, { ended: true });
    }
    if (path === "/window/session") {
      if (req.headers.origin !== OWN_ORIGIN) return sendError(res, new Refusal(403, "bad_origin", "That call did not come from Provost's own page."));
      let code;
      try {
        code = JSON.parse(await bodyOf(req));
      } catch {
        return sendError(res, new Refusal(400, "invalid", "The body is not JSON."));
      }
      return sendJson(res, 200, windowSession(code));
    }
    if (path === "/dev/run") {
      try {
        return sendJson(res, 200, devRun(url.searchParams));
      } catch (error) {
        return sendError(res, error);
      }
    }
    if (path === "/dev/bring") {
      try {
        return sendJson(res, 200, bringMoves(productOf(url.searchParams.get("product")), url.searchParams.get("state")));
      } catch (error) {
        return sendError(res, error);
      }
    }
    if (path === "/dev/record") {
      // Lantern's branch on the remote is moved by another hand: nothing is written until he rules which stands.
      const p = productOf(url.searchParams.get("product") ?? "lantern");
      p.record = { ...p.record, state: "remote_moved", read_only: true, reason: "the remote is at 4f2a91c0, this machine pushed 9b1d3e5a" };
      p.record_said = [...(p.record_said ?? []), { at_ms: own.now_ms, text: "The push was refused: Provost's branch on the remote was moved by another hand." }];
      send("record", { product: p.product.id });
      return sendJson(res, 200, { record: p.record });
    }
    if (path === "/dev/bars") {
      try {
        return sendJson(res, 200, barsMove(url.searchParams));
      } catch (error) {
        return sendError(res, error);
      }
    }
    if (path === "/dev/signin") {
      signInOld = url.searchParams.get("old") === "1";
      return sendJson(res, 200, { old: signInOld });
    }
    if (path === "/dev/update") {
      const version = url.searchParams.get("version");
      if (version && !/^\d+\.\d+\.\d+$/.test(version)) return sendError(res, new Refusal(400, "invalid", "A version is three numbers, such as 0.2.0.", { field: "version" }));
      updateReady = version || null;
      return sendJson(res, 200, { update: updateReady });
    }
    if (path === "/dev/leaving") {
      const verdict = url.searchParams.get("verdict");
      if (verdict && !leavingFixture[verdict]) return sendError(res, new Refusal(400, "invalid", "There is no such verdict.", { field: "verdict" }));
      leavingForced = verdict || null;
      return sendJson(res, 200, { verdict: leavingForced });
    }
    if (path.startsWith("/api/")) {
      const changeOf = CHANGES[path.slice(5)];
      if (!changeOf) return sendError(res, new Refusal(501, "not_built", "That command is not built in this stand-in."));
      const key = req.headers["idempotency-key"];
      if (!key) return sendError(res, new Refusal(400, "key_missing", "A change needs an Idempotency-Key."));
      if (answered.has(key)) return sendJson(res, ...answered.get(key));
      let body;
      try {
        body = JSON.parse(await bodyOf(req));
      } catch {
        return sendError(res, new Refusal(400, "invalid", "The body is not JSON."));
      }
      const session = windowCaller(req);
      if (session) windowMay(session, req, path.slice(5), body.product, body.line);
      const first = [200, session && changeOf === say ? say(body, "window") : changeOf(body)];
      answered.set(key, first);
      return sendJson(res, ...first);
    }
  }

  res.writeHead(404, { "Content-Type": "text/plain", ...SECURITY });
  res.end("not found");
}

const server = createServer((req, res) => {
  handle(req, res).catch((error) => sendError(res, error));
});

const keep = setInterval(() => {
  for (const stream of streams) stream.write(": keep\n\n");
  for (const t of terminals.values()) for (const stream of t.streams) stream.write(": keep\n\n");
}, 15000);

// Lantern's made-up DEV: one product page on its own port (another origin, as a real DEV is), and the commit it serves.
const madeUpDev = (port, whose) =>
  port === null
    ? null
    : createServer((req, res) => {
        const path = new URL(req.url, "http://127.0.0.1").pathname;
        if (path === "/version") {
          res.writeHead(200, { "Content-Type": "text/plain", "Cache-Control": "no-store" });
          return res.end(productOf("lantern").devServes.serves + "\n");
        }
        if (path === "/" || path === "/shelves") {
          res.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-cache" });
          return res.end(readFileSync(join(HERE, "made-up-dev", "index.html"), "utf8").replaceAll("__PROVOST__", OWN_ORIGIN).replaceAll("__LINE__", whose));
        }
        res.writeHead(404, { "Content-Type": "text/plain" });
        res.end("not found");
      });
const devServer = madeUpDev(DEV_PORT, "the main line");
devServer?.listen(DEV_PORT, "127.0.0.1");
// The same made-up page as a variation's deployment would serve it, on another origin.
const varDevServer = madeUpDev(VAR_DEV_PORT, "a variation");
varDevServer?.listen(VAR_DEV_PORT, "127.0.0.1");

function stop() {
  devServer?.close();
  varDevServer?.close();
  clearInterval(keep);
  for (const timer of replying) clearTimeout(timer);
  for (const stream of streams) stream.end();
  for (const t of terminals.values()) for (const stream of t.streams) stream.end();
  server.close(() => process.exit(0));
}
process.on("SIGINT", stop);
process.on("SIGTERM", stop);

server.listen(PORT, "127.0.0.1", () => {
  console.log("The stand-in kernel serves the HUD on http://127.0.0.1:" + PORT + " (made-up data; always signed in).");
});
