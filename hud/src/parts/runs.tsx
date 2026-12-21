import { oneLine } from "./question";
import { Collection } from "./Collection";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { withSession } from "../router";
// A run in a row: what it is, what it works on, where it stands in plain words, what it has cost,
// and the latest update. The only figure worked out here is the minutes since a time the kernel gave.
// A command in flight, a note and a role are an agent's words: they are drawn as text.

import { useContext, useEffect, useRef, useState } from "preact/hooks";
import { change, read } from "../api";
import type { Halted, Ms, RunHow, RunRow, Runs, TurnState, WaitingFor } from "../api";
import { money, stampOf, timeOf, workNote } from "../format";
import "./runs.css";
import { tilded } from "./Approx";

/** Whole minutes from a time the kernel gave to the kernel's own now. */
export function minutesSince(from: Ms, now: Ms): number {
  return Math.max(0, Math.floor((now - from) / 60000));
}

/** Display the state the kernel sent. Reasons never change the label or filter. */
export function stateLabel(row: Pick<RunRow, "state">): string {
  return row.state.charAt(0).toUpperCase() + row.state.slice(1);
}

export function hasEnded(row: RunRow): boolean {
  return row.state === "finished" || row.state === "stopped" || row.state === "failed";
}

const WAITING: Record<WaitingFor, string> = {
  room: "machine is full",
  spacing: "starting shortly",
  pause: "by you",
  halt: "you stopped work on this Product",
  stretch_limit: "unattended spending limit reached",
  product_cap: "budget reached",
  due: "Release due date reached",
  record: "cannot write to the record",
  disk: "disk nearly full",
  machine: "machine unreachable",
  subscription: "subscription usage reset pending",
  first_build: "first build in progress",
};

function waitingWords(row: RunRow): string {
  const why = row.waiting_for;
  if (!why) return "";
  const limit = row.waiting_limit;
  if (limit) {
    if (why === "room" || why === "spacing") return limit;
    if (why === "subscription") return "subscription limit · " + limit;
    if (why === "disk") return WAITING.disk + " · " + limit;
  }
  return WAITING[why];
}

/** These describe why a Run ended, even on records that predate the current limits. */
const ENDED: Record<RunHow, string> = {
  finished: "work completed",
  parked: "agent parked the Task",
  said_nothing: "no result reported",
  turn: "coordination complete",
  crashed: "agent crashed",
  would_not_start: "agent could not start",
  halted: "stopped by you",
  dollar_cap: "spending limit reached",
  time_cap: "time limit reached",
  stalled: "interrupted after no updates",
  machine_lost: "machine lost",
  not_signed_in: "agent tool is not signed in on this machine",
};

const TURN: Record<TurnState, string> = {
  waiting: "its agents were still at work",
  nothing_ready: "nothing was ready",
  needs_him: "what is left needs you",
  held: "it settled nothing",
};

export function endWords(how: RunHow, turn: TurnState | null, row?: Pick<RunRow, "agent" | "end">): string {
  if (how === "turn" && turn !== null) return TURN[turn];
  if (how === "not_signed_in" && row) {
    const tool = row.agent?.shown ?? "the agent tool";
    return row.end?.at_its_limit ? tool + " reached your plan's usage limit" : tool + " is not signed in on this machine";
  }
  return ENDED[how];
}

function warningWords(row: RunRow, now: Ms, zone: string): string {
  if (row.warning === "not_heard") return "machine unreachable" + (row.last_heard_ms !== null ? " since " + timeOf(row.last_heard_ms, zone) : "");
  if (row.warning === "stalled") return row.last_heard_ms !== null ? "no update for " + minutesSince(row.last_heard_ms, now) + " min" : "no updates received";
  return "";
}

export function stateWords(row: RunRow, now: Ms, zone: string): string {
  const label = stateLabel(row);
  if (row.state === "running") {
    const since = row.started_ms !== null ? minutesSince(row.started_ms, now) + " min" : "";
    const warning = warningWords(row, now, zone);
    return warning ? label + " · " + warning : [label, since, row.in_flight].filter(Boolean).join(" · ");
  }
  if (row.end?.how === "finished") return label;
  if (row.end?.how === "halted") return label + " · by you";
  const reason = row.end ? endWords(row.end.how, row.end.turn, row) : waitingWords(row);
  return reason ? label + " · " + reason : label;
}

export function loud(row: RunRow): boolean {
  return row.warning != null || row.state === "failed" || row.end?.how === "dollar_cap" || row.end?.how === "time_cap" || row.end?.at_its_limit === true;
}

/**
 * What a run has cost, as the agent tool said it: "$0.42". No run is given a sum of its own.
 * A tool whose cost Provost estimates from the tokens it reports (`agent.cost_about`): "about $0.42", and "not known"
 * where it ended having told nothing.
 */
export function costWords(row: RunRow): string {
  if (row.paid_by === "subscription") return "";
  const about = row.agent?.cost_about === true;
  if (row.cost_cents === null) return hasEnded(row) ? (about ? "not known" : "no cost counted") : "";
  return (about ? "about " : "") + money(row.cost_cents) + (row.cost_counted ? "" : " ~") + madeUp(row);
}

/** The model a stand-in for the agent tool names itself by. */
export const STAND_IN = "stand-in";

/** " (made up)" after the cost of a run a stand-in agent worked: it reached no model and nothing was spent. */
export function madeUp(row: Pick<RunRow, "model">): string {
  return row.model === STAND_IN ? " (made up)" : "";
}

/** What kind of run it is: "worker · builder", "coordinating turn". */
export function kindWords(row: RunRow): string {
  if (row.kind === "coordinating") return "session";
  if (row.kind === "conversation") return "Provost's turn on your words";
  if (row.kind === "study") return "study";
  if (row.kind === "formalize") return "formalizing";
  return row.role !== null ? "worker · " + row.role : "worker";
}

/** Surface a current block, warning or failure before an earlier report. */
function updatePreview(row: RunRow, now: Ms, zone: string): string {
  let reason = "";
  if (row.warning) reason = warningWords(row, now, zone);
  else if (row.waiting_for) reason = row.waiting_for === "pause" ? "you paused work" : waitingWords(row);
  else if (row.end && (row.state === "failed" || row.state === "stopped")) reason = endWords(row.end.how, row.end.turn, row);
  const words = reason || row.report?.trim() || row.in_flight?.trim() || workNote(row.end?.note?.trim() ?? "");
  if (words) return oneLine(words.split(/\r?\n/, 1)[0]!, 96);
  if (row.end?.turn) return TURN[row.end.turn];
  return row.ended_ms !== null ? stampOf(row.ended_ms, zone) : "—";
}

/** Only the Run detail page offers this action. It always names the Product and one Run. */
export function StopRun(props: { row: RunRow; again: () => void; failed: (message: string | null) => void }) {
  const [busy, setBusy] = useState(false);
  async function stop(): Promise<void> {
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
    <button class="btn sm stopRun" type="button" disabled={busy} onClick={() => void stop()} title={"Stop " + props.row.id + " now"}>
      Stop Run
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

function runLabel(row: RunRow) {
  if (row.kind === "study") return "Studies " + row.product.name;
  if (row.kind === "formalize") return "Formalizes " + row.product.name;
  return row.task?.name ?? row.at?.name ?? (row.kind === "coordinating" ? "Coordination" : kindWords(row));
}

/** A table of runs, as they were given. Each row goes to the run's page. `named` adds the Product's name (a list over every Product). */
export function RunTable(props: { rows: RunRow[]; now: Ms; zone: string; again: () => void; named?: boolean }) {
  return (
      <Collection
        name="Runs"
        tableClass="runs"
        initial={-1}
        rows={props.rows}
        href={(r) => r.href}
        railRow={row => <DetailRow href={row.href} label={runLabel(row)} attention={loud(row)}
          note={[row.id, props.named && row.product.name, stateLabel(row)].filter(Boolean).join(" · ")} />}
        columns={[
          { title: "Key", preview: "note", value: (r) => r.id },
          { title: "Run", preview: "title", value: (r) => r.task?.name ?? r.at?.name ?? kindWords(r) },
          { title: "Features", filterLabel: "Features", value: featureKeys, filter: true },
          { title: "Latest update", value: (r) => updatePreview(r, props.now, props.zone) },
          { title: "State", preview: "note", filterLabel: "states", value: stateLabel, filter: true },
        ]}
        renderRow={(row) => {
          const subject = row.task ?? row.at;
          const features = featuresOf(row);
          return (
            <tr key={row.id} class={"lk" + (hasEnded(row) ? " end" : "") + (loud(row) ? " loud" : "")}>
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
                <div>{updatePreview(row, props.now, props.zone)}</div>
              </td>
              <td class="st2" data-name="State">
                <span class="badge" data-value={row.state}>
                  {stateLabel(row)}
                </span>
                <small class="amount">{tilded(costWords(row), "not counted yet")}</small>
              </td>
            </tr>
          );
        }}
      />
  );
}

export function countWords(rows: RunRow[]): string {
  const parts = (["running", "waiting", "paused"] as const).flatMap((state) => {
    const count = rows.filter((row) => row.state === state).length;
    return count ? [count + " " + state] : [];
  });
  return parts.join(" · ") || (rows.length ? "No active Runs" : "None yet.");
}

/**
 * The card "Runs". Of a Product: the live ones first, then the last that ended, as the page's own read gave them
 * (`rows`); "All runs" reads the whole list by `runs`, a page at a time, and is read again whenever the page is.
 * Of one thing (`thing`: an Outcome, a Release, a Feature or a Task): the page's read carries no such list, so the
 * card reads `runs?thing=` itself, newest first, a page at a time; it reads again whenever `stamp` is another value
 * (give it the page's `data`, which is new at every read of the page).
 * The Product Runs tab (`bare`) always opens the full list. Its preview can be empty
 * even when the Product has conversation Runs.
 */
export function RunsCard(
  props: { product: string; line: number | null; now: Ms; zone: string; again: () => void; bare?: boolean } & (
    { thing?: undefined; rows: RunRow[]; session?: string } | { thing: string; stamp: unknown }
  ),
) {
  const thing = props.thing ?? null;
  const rail = useContext(InDetailsRail);
  const session = props.thing === undefined ? props.session : undefined;
  // The Product preview contains unrelated work. Never show it, even
  // for one paint while a conversation's history is being fetched.
  const given = props.thing === undefined && !session ? props.rows : null;
  const [all, setAll] = useState<{ source: RunRow[] | null; of: string | null; rows: RunRow[]; more: boolean } | null>(null);
  const hasOlder = (given?.filter(hasEnded).length ?? 0) >= 5;
  const [open, setOpen] = useState(props.bare === true);
  const [failure, setFailure] = useState<string | null>(null);
  const asked = useRef(0);

  async function readAll(before: string | null, had: RunRow[]): Promise<void> {
    const turn = ++asked.current;
    try {
      const answer = await read<Runs>("runs", { product: props.product, line: props.line, thing, session, before });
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
  const whole = thing !== null || !!session || open || rail;
  useEffect(() => {
    if (whole) void readAll(null, []);
  }, [whole, thing, session, props.product, props.line, props.thing === undefined ? props.rows : props.stamp]);

  // A thing's list is its own read: until it has answered for this thing, nothing is listed.
  const mine = all !== null && all.of === thing && all.source === given ? all : null;
  const rows = whole && mine ? mine.rows : (given ?? []);
  const last = rows[rows.length - 1];
  const reading = whole && mine === null && rows.length === 0 && failure === null;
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
          {thing === null && !rail && <span class="r">{allRuns}</span>}
        </div>
      )}
      {reading ? (
        <p class="fine">Reading&hellip;</p>
      ) : rows.length === 0 ? (
        failure === null && <p class="fine">{session ? "No Runs in this conversation yet." : thing !== null ? "Nothing has run for " + thing + " yet." : "Nothing has run for this Product yet."}</p>
      ) : session ? (
        <Collection name="Runs" rows={rows} initial={-1} href={r => withSession(r.href, session)}
          railRow={row => <DetailRow href={withSession(row.href, session)}
            label={oneLine(row.prompt?.trim() || runLabel(row), 120)}
            note={row.id + " · " + stateLabel(row)} attention={loud(row)} />}
          columns={[
            { title: "Run", preview: "note", value: r => r.id },
            { title: "Message", preview: "title", value: r => r.prompt ?? r.at?.name ?? kindWords(r) },
            { title: "State", preview: "note", value: stateLabel, filter: "select", filterLabel: "states" },
            { title: "Latest update", value: r => updatePreview(r, props.now, props.zone) },
            { title: "Cost", value: costWords, sortValue: r => r.cost_cents ?? -1 },
            { title: "Conversation", filterOnly: true, filter: "search", filterLabel: "Runs",
              value: r => [r.id, r.prompt, r.report].join(" ") },
          ]} />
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
      {!rail && props.bare === true && !session && thing === null && (hasOlder || !open) && <p class="more all">{allRuns}</p>}
      {failure !== null && (
        <p class="err" role="alert">
          {failure}
        </p>
      )}
    </div>
  );
}
