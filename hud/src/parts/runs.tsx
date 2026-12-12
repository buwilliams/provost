import { oneLine } from "./question";
import { Collection } from "./Collection";
// A run in a row: what it is, what it works on, where it stands in plain words, what it has cost,
// and Halt where it can be halted. The only figure worked out here is the minutes since a time the kernel gave.
// A command in flight, a note and a role are an agent's words: they are drawn as text.

import { useEffect, useRef, useState } from "preact/hooks";
import { change, read } from "../api";
import type { Halted, Ms, RunHow, RunRow, Runs, TurnState, WaitingFor } from "../api";
import { money, stampOf, timeOf } from "../format";
import "./runs.css";
import { tilded } from "./Approx";

/** Whole minutes from a time the kernel gave to the kernel's own now. */
export function minutesSince(from: Ms, now: Ms): number {
  return Math.max(0, Math.floor((now - from) / 60000));
}

const WAITING: Record<WaitingFor, string> = {
  room: "not started: the machine is full",
  spacing: "starting",
  pause: "paused by you",
  halt: "paused by you: you stopped everything",
  stretch_limit: "stopped: your limit for this stretch is reached",
  product_cap: "stopped: the budget is reached",
  due: "stopped: the Release's due date is reached",
  record: "paused: the record cannot be written",
  disk: "paused: the disk is nearly full",
  machine: "paused: its machine is not heard from",
  subscription: "waiting for subscription usage to reset",
  first_build: "starting: the first build",
};

/** One not started for a limit with a number says the limit: "not started: 2 runs at once". */
const WAITING_ON: Partial<Record<WaitingFor, string>> = {
  room: "not started",
  subscription: "subscription limit",
  spacing: "starting",
  disk: "paused: the disk is nearly full",
};

function waitingWords(waitingFor: WaitingFor, limit: string | null | undefined): string {
  const on = WAITING_ON[waitingFor];
  // The memory floor is no "place": it is said as the limit it is.
  if (limit == null || limit === "" || on === undefined) return WAITING[waitingFor];
  return on + ": " + limit;
}

const ENDED: Record<RunHow, string> = {
  finished: "ended, finished",
  parked: "ended: it could not do its job",
  said_nothing: "ended, said nothing",
  turn: "ended",
  crashed: "ended: it crashed",
  would_not_start: "would not start",
  halted: "halted by you",
  dollar_cap: "ended at its dollar limit",
  time_cap: "ended at its time limit",
  stalled: "ended: stalled, and interrupted",
  machine_lost: "ended: its machine was lost",
  not_signed_in: "ended: the agent tool is not signed in on this machine",
  idle: "closed after sitting idle",
  closed: "closed",
};

const TURN: Record<TurnState, string> = {
  waiting: "its agents were still at work",
  nothing_ready: "nothing was ready",
  needs_him: "what is left needs you",
  held: "it settled nothing",
};

/**
 * How a run ended, in plain words; a coordinating turn's says what it came to. `row` names its tool where the end is
 * the tool's own (not signed in, or at the limit of his plan's use, which is stored as not signed in with `at_its_limit`).
 */
export function endWords(how: RunHow, turn: TurnState | null, row?: Pick<RunRow, "agent" | "end">): string {
  if (how === "turn" && turn !== null) return "ended: " + TURN[turn];
  if (how === "not_signed_in") {
    const tool = row?.agent?.shown ?? "the agent tool";
    return row?.end?.at_its_limit === true ? "ended: " + tool + " is at the limit of your plan's use" : "ended: " + tool + " is not signed in on this machine";
  }
  return ENDED[how];
}

/** Where a run stands, in plain words: "at work, 4 min, running: cargo test". */
export function stateWords(row: RunRow, now: Ms, zone: string): string {
  switch (row.state) {
    case "waiting":
      return row.waiting_for !== null ? waitingWords(row.waiting_for, row.waiting_limit) : "starting";
    case "working": {
      const since = row.started_ms !== null ? ", " + minutesSince(row.started_ms, now) + " min" : "";
      if (row.kind === "terminal") return "open" + since;
      return "at work" + since + (row.in_flight !== null ? ", running: " + row.in_flight : "");
    }
    case "stalled":
      return row.last_heard_ms !== null ? "stalled: nothing heard for " + minutesSince(row.last_heard_ms, now) + " min" : "stalled: nothing heard from it";
    case "not_heard":
      return "its machine is not heard from" + (row.last_heard_ms !== null ? " since " + timeOf(row.last_heard_ms, zone) : "");
    case "ended":
      return row.end !== null ? endWords(row.end.how, row.end.turn, row) : "ended";
  }
}

/** True for a state he should not have to look for: stalled, a machine not heard, an end that was not a plain one. */
export function loud(row: RunRow): boolean {
  if (row.state === "stalled" || row.state === "not_heard") return true;
  const how = row.end?.how;
  return (
    how === "crashed" ||
    how === "would_not_start" ||
    how === "dollar_cap" ||
    how === "time_cap" ||
    how === "stalled" ||
    how === "machine_lost" ||
    how === "not_signed_in" ||
    how === "said_nothing"
  );
}

/**
 * What a run has cost, as the agent tool said it: "$0.42". No run is given a sum of its own. A terminal's is not counted by run.
 * A tool whose cost Provost estimates from the tokens it reports (`agent.cost_about`): "about $0.42", and "not known"
 * where it ended having told nothing.
 */
export function costWords(row: RunRow): string {
  if (row.paid_by === "subscription") return "";
  if (row.kind === "terminal") return "not counted by run";
  const about = row.agent?.cost_about === true;
  if (row.cost_cents === null) return row.state === "ended" ? (about ? "not known" : "no cost counted") : "";
  return (about ? "about " : "") + money(row.cost_cents) + (row.cost_counted ? "" : " ~") + madeUp(row);
}

/** The model a stand-in for the agent tool names itself by. */
export const STAND_IN = "stand-in";

/** " (made up)" after the cost of a run a stand-in agent worked: it reached no model and nothing was spent. */
export function madeUp(row: Pick<RunRow, "model">): string {
  return row.model === STAND_IN ? " (made up)" : "";
}

/** What kind of run it is: "worker · builder", "coordinating turn", "your terminal". */
export function kindWords(row: RunRow): string {
  if (row.kind === "coordinating") return "session";
  if (row.kind === "terminal") return "your terminal";
  if (row.kind === "conversation") return "Provost's turn on your words";
  if (row.kind === "study") return "study";
  if (row.kind === "formalize") return "formalizing";
  return row.role !== null ? "worker · " + row.role : "worker";
}

/** The list reports status. The Run page explains the cause, timing and attempts. */
function stateLabel(row: RunRow): string {
  switch (row.state) {
    case "working":
      return row.kind === "terminal" ? "Open" : "Running";
    case "not_heard":
      return "Unreachable";
    case "stalled":
      return "Stalled";
    case "waiting":
      if (row.waiting_for === "subscription") return "Usage limit";
      if (row.waiting_for === null || row.waiting_for === "spacing") return "Starting";
      return STOPS.includes(row.waiting_for) ? "Paused" : "Waiting";
    case "ended":
      switch (row.end?.how) {
        case "finished":
          return "Finished";
        case "halted":
          return "Halted";
        case "crashed":
        case "would_not_start":
          return "Failed";
        case "dollar_cap":
        case "time_cap":
          return "Limit reached";
        case "not_signed_in":
          return row.end.at_its_limit ? "Usage limit" : "Sign-in needed";
        case "stalled":
        case "machine_lost":
          return "Interrupted";
        case "parked":
          return "Parked";
        case "said_nothing":
          return "No response";
        default:
          return "Ended";
      }
  }
}

function updatePreview(row: RunRow, zone: string): string {
  const words = row.report?.trim() || row.in_flight?.trim() || row.end?.note?.trim();
  if (words) return oneLine(words.split(/\r?\n/, 1)[0]!, 96);
  if (row.state === "waiting" && row.waiting_for && row.waiting_for !== "spacing") return oneLine(waitingWords(row.waiting_for, row.waiting_limit), 96);
  if (row.end?.turn) return TURN[row.end.turn];
  return row.ended_ms !== null ? stampOf(row.ended_ms, zone) : "—";
}

/** One press halts a run; the page then reads again. Used on a row and at the head of a run's page. */
export function HaltButton(props: { row: RunRow; again: () => void; failed: (message: string | null) => void }) {
  const [busy, setBusy] = useState(false);
  async function halt(): Promise<void> {
    setBusy(true);
    props.failed(null);
    try {
      await change<Halted>("halt", { product: props.row.product.id, run: props.row.id });
      props.again();
    } catch (failure) {
      props.failed(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }
  return (
    <button class="btn sm halt" type="button" disabled={busy} onClick={() => void halt()} title={"Halt " + props.row.id + " now"}>
      Halt
    </button>
  );
}

function featuresOf(row: RunRow) {
  return row.features?.length ? row.features : row.at?.id.startsWith("FEA-") ? [row.at] : [];
}
function featureKeys(row: RunRow) {
  return featuresOf(row)
    .map((f) => f.id)
    .join(", ");
}

/** A table of runs, as they were given. Each row goes to the run's page. `named` adds the Product's name (a list over every Product). */
export function RunTable(props: { rows: RunRow[]; now: Ms; zone: string; again: () => void; named?: boolean }) {
  const [failure, setFailure] = useState<string | null>(null);
  return (
    <>
      <Collection
        name="Runs"
        tableClass="runs"
        initial={-1}
        rows={props.rows}
        href={(r) => r.href}
        columns={[
          { title: "Key", value: (r) => r.id },
          { title: "Run", value: (r) => r.task?.name ?? r.at?.name ?? kindWords(r) },
          { title: "Features", filterLabel: "Features", value: featureKeys, filter: true },
          { title: "Latest update", value: (r) => updatePreview(r, props.zone) },
          { title: "State", filterLabel: "states", value: stateLabel, filter: true },
        ]}
        renderRow={(row) => {
          const subject = row.task ?? row.at;
          const features = featuresOf(row);
          return (
            <tr key={row.id} class={"lk" + (row.state === "ended" ? " end" : "") + (loud(row) ? " loud" : "")}>
              <td class="id" data-name="Key">
                <a href={row.href}>{row.id}</a>
              </td>
              <td class="wh" data-name="Run">
                {row.kind === "study" ? (
                  "Studies " + row.product.name
                ) : row.kind === "formalize" ? (
                  "Formalizes and configures " + row.product.name
                ) : subject !== null ? (
                  <>
                    <b>{subject.id}</b> {subject.name}
                  </>
                ) : row.kind === "coordinating" ? (
                  "Coordination"
                ) : (
                  row.product.name
                )}
                <small>
                  {kindWords(row)}
                  {props.named === true && " · " + row.product.name}
                  {!row.machine.here && " · on " + row.machine.name}
                </small>
              </td>
              <td class="features" data-name="Features">
                {features.slice(0, features.length > 2 ? 1 : 2).map((f) => (
                  <a key={f.id} href={f.href} title={f.name}>
                    {f.id}
                  </a>
                ))}
                {features.length > 2 && (
                  <a href={row.href} aria-label={`View all ${features.length} Features on ${row.id}`}>
                    +{features.length - 1}
                  </a>
                )}
              </td>
              <td class="update" data-name="Latest update">
                <div>{updatePreview(row, props.zone)}</div>
              </td>
              <td class="st2" data-name="State">
                <span class="badge" data-value={row.state}>
                  {stateLabel(row)}
                </span>
                {row.can.halt && <HaltButton row={row} again={props.again} failed={setFailure} />}
                <small class="amount">{tilded(costWords(row), "not counted yet")}</small>
              </td>
            </tr>
          );
        }}
      />
      {failure !== null && (
        <p class="err" role="alert">
          {failure}
        </p>
      )}
    </>
  );
}

/** What stops a run where it is, or holds it from starting, until he acts: such a run is not live. */
const STOPS: WaitingFor[] = ["pause", "halt", "stretch_limit", "product_cap", "due"];

export function countWords(rows: RunRow[]): string {
  const open = rows.filter((row) => row.state !== "ended");
  const stopped = open.filter((row) => row.state === "waiting" && row.waiting_for !== null && STOPS.includes(row.waiting_for)).length;
  const live = open.length - stopped;
  if (rows.length === 0) return "None yet.";
  const first = (live === 0 ? "none live" : live + " live") + (stopped > 0 ? ", " + stopped + " stopped" : "");
  return live === 0 && stopped === 0 ? "none live; the last that ended" : first + ", then the last that ended";
}

/**
 * The card "Runs". Of a Product: the live ones first, then the last that ended, as the page's own read gave them
 * (`rows`); "All runs" reads the whole list by `runs`, a page at a time, and is read again whenever the page is.
 * Of one thing (`thing`: an Outcome, a Release, a Feature or a Task): the page's read carries no such list, so the
 * card reads `runs?thing=` itself, newest first, a page at a time; it reads again whenever `stamp` is another value
 * (give it the page's `data`, which is new at every read of the page).
 * `bare`: the rows only, with no card and no heading, for a Section (its fact: `countWords`); "All runs" is then under them.
 */
export function RunsCard(
  props: { product: string; line: number | null; now: Ms; zone: string; again: () => void; bare?: boolean } & (
    { thing?: undefined; rows: RunRow[] } | { thing: string; stamp: unknown }
  ),
) {
  const thing = props.thing ?? null;
  const given = props.thing === undefined ? props.rows : null;
  const [all, setAll] = useState<{ source: RunRow[] | null; of: string | null; rows: RunRow[]; more: boolean } | null>(null);
  const hasOlder = (given?.filter((row) => row.state === "ended").length ?? 0) >= 5;
  const [open, setOpen] = useState(props.bare === true && hasOlder);
  const [failure, setFailure] = useState<string | null>(null);
  const asked = useRef(0);

  async function readAll(before: string | null, had: RunRow[]): Promise<void> {
    const turn = ++asked.current;
    try {
      const answer = await read<Runs>("runs", thing !== null ? { product: props.product, line: props.line, thing, before } : { product: props.product, line: props.line, before });
      // An answer that comes late, for a thing he has left or behind a newer read, is dropped.
      if (turn !== asked.current) return;
      setAll({ source: given, of: thing, rows: [...had, ...answer.runs], more: answer.more });
      setFailure(null);
    } catch (failed) {
      if (turn !== asked.current) return;
      setFailure(failed instanceof Error ? failed.message : String(failed));
    }
  }

  // The whole list belongs to the page's read: when the page was read again, so is the list.
  const whole = thing !== null || open;
  useEffect(() => {
    if (whole) void readAll(null, []);
  }, [whole, thing, props.product, props.line, props.thing === undefined ? props.rows : props.stamp]);

  // A thing's list is its own read: until it has answered for this thing, nothing is listed.
  const mine = all !== null && all.of === thing && all.source === given ? all : null;
  const loaded = whole && mine ? mine.rows : (given ?? []);
  // The Product view lists unattended Runs. Its separate coding sessions remain accessible below.
  const rows = thing === null ? loaded.filter((row) => row.kind !== "terminal") : loaded;
  const last = loaded[loaded.length - 1];
  const reading = thing !== null && mine === null && failure === null;
  const allRuns = (
    <button class="btn sm allruns" type="button" onClick={() => setOpen(!open)}>
      {open ? "Only the live and the last" : "All runs"}
    </button>
  );
  return (
    <div class={props.bare === true ? "runs bare" : "card runs"}>
      {props.bare !== true && (
        <div class="h2r">
          <h2>Runs</h2>
          <span>{thing !== null ? "of " + thing + ", newest first" : open ? "all of them, newest first" : countWords(given ?? [])}</span>
          {thing === null && <span class="r">{allRuns}</span>}
        </div>
      )}
      {reading ? (
        <p class="fine">Reading&hellip;</p>
      ) : rows.length === 0 ? (
        (thing === null || failure === null) && <p class="fine">{thing !== null ? "Nothing has run for " + thing + " yet." : "Nothing has run for this Product yet."}</p>
      ) : (
        <RunTable rows={rows} now={props.now} zone={props.zone} again={props.again} />
      )}
      {whole && mine !== null && mine.more && last !== undefined && (
        <p class="more">
          <button class="btn sm older" type="button" onClick={() => void readAll(last.id, mine.rows)}>
            Older runs
          </button>
        </p>
      )}
      {props.bare === true && thing === null && hasOlder && <p class="more all">{allRuns}</p>}
      {failure !== null && (
        <p class="err" role="alert">
          {failure}
        </p>
      )}
    </div>
  );
}
