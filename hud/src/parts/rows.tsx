// The rows the pages down the rail share: Features, Tasks, checks.
// A row is a real link to the address the kernel gave it. Nothing is worked out here.

import { RowWork, type ListWork } from "./work";
import { useContext } from "preact/hooks";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { useAttempts } from "./Attempts";
import type { CheckRow, FeatureRow, Id, TaskRow } from "../api";
import { stampOf, workNote } from "../format";
import { compareHref, parse } from "../router";
import { VariationsTag } from "./lines";
import "./parts.css";

/** The first letter made a capital, for a state at the head of a sentence. */
export function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** The day of a moment in the kernel's zone: 03-19. */
export function dateOf(ms: number, zone: string): string {
  return stampOf(ms, zone).slice(0, 5);
}

/** "3 of 6": a count against its whole. */
export function ofWords(done: number, total: number): string {
  return done + " of " + total;
}

const DOT: Record<FeatureRow["status"], string> = {
  done: "st done",
  planned: "st plan",
  building: "st",
  parked: "st",
  dropped: "st",
};

/** What is said under a Feature's state: its full check where that bears on it, and the Tasks open on it. */
function besideState(row: FeatureRow): string {
  const said: string[] = [];
  if (row.check === "failed") said.push("its full check failed");
  else if (row.status === "done" && row.check === "none") said.push("no full check yet");
  if (row.tasks_open === 1) said.push("1 Task open");
  else if (row.tasks_open > 1) said.push(row.tasks_open + " Tasks open");
  return said.join(" · ");
}

export interface FeatureColumns {
  work?: ListWork;
  outcome?: boolean;
  release?: boolean;
}

export function FeatureHead(props: { show: FeatureColumns; attempts: ReturnType<typeof useAttempts> }) {
  return (
    <thead>
      <tr>
        <th>Feature</th>
        <th></th>
        {props.show.outcome && <th>Outcome</th>}
        {props.show.release && <th>Release</th>}
        <th>State</th>
        {props.attempts.heading}
        <th>Since</th>
        {props.show.work && <th>Paused</th>}
        <th class="ch"></th>
      </tr>
    </thead>
  );
}

/**
 * The side-by-side view of a row's thing, from the row's own address: its Product, and the line in view it carries.
 */
export function compareOf(href: string, id: Id): string {
  const queryAt = href.indexOf("?");
  const at = parse(queryAt >= 0 ? href.slice(0, queryAt) : href, queryAt >= 0 ? href.slice(queryAt) : "");
  return at.product !== null ? compareHref(at.product, id, at.line) : href;
}

/** One Feature: the whole row goes to it. */
export function FeatureLine(props: { row: FeatureRow; attempts: ReturnType<typeof useAttempts>; show: FeatureColumns; zone: string; needsHref: string | null }) {
  const row = props.row;
  const beside = besideState(row);
  return (
    <tr class="lk">
      <td data-name="Key" class="id">
        <a href={row.href}>{row.id}</a>
      </td>
      <td data-name="Feature">
        {row.name} <VariationsTag count={row.variations} href={compareOf(row.href, row.id)} />
        {row.needs > 0 && props.needsHref !== null && (
          <>
            {" "}
            <a class="wy" href={props.needsHref}>
              needs you &rsaquo;
            </a>
          </>
        )}
      </td>
      {props.show.outcome && <td data-name="Outcome" class="q">{row.outcome ?? "none"}</td>}
      {props.show.release && <td data-name="Release" class="q">{row.release ?? "none"}</td>}
      <td data-name="State" class="stt">
        <span class={DOT[row.status]}>{row.status}</span>
        {beside !== "" && <small>{beside}</small>}
      </td>
      <td data-name="Attempts">{props.attempts.value(row)}</td>
      <td data-name="Since" class="q">{dateOf(row.since_ms, props.zone)}</td>
      {props.show.work && <td data-name="Paused"><RowWork row={row} work={props.show.work} /></td>}
      <td class="ch">&rsaquo;</td>
    </tr>
  );
}

/** One ordering for all of an Outcome's Release groups. */
export function AttemptFilters({ attempts }: { attempts: ReturnType<typeof useAttempts> }) {
  return <details class="detailFilters">
    <summary>Sort Features</summary>
    <div class="detailSort">
      <label>Sort by <select value={attempts.order} onChange={e => attempts.setOrder(e.currentTarget.value as typeof attempts.order)}>
        <option value="none">Default</option>
        <option value="descending">Most attempts</option>
        <option value="ascending">Fewest attempts</option>
      </select></label>
      {attempts.order !== "none" && attempts.column.control}
    </div>
  </details>;
}

export function FeatureList({ rows, attempts }: { rows: FeatureRow[]; attempts: ReturnType<typeof useAttempts> }) {
  return <div class="detailItems detailGroup" role="group" aria-label="Features">
    {attempts.sorted(rows).map(row => <DetailRow key={row.id} label={row.name} href={row.href}
      note={[row.id, row.status, attempts.order !== "none" ? attempts.column.sortNote(row) : besideState(row)].filter(Boolean).join(" · ")} />)}
  </div>;
}

/** A table of Features, as they were given. */
export function FeatureTable(props: { rows: FeatureRow[]; show: FeatureColumns; zone: string; needsHref: string | null }) {
  const attempts = useAttempts();
  if (useContext(InDetailsRail)) return <>
    {props.rows.length > 1 && <AttemptFilters attempts={attempts} />}
    <FeatureList rows={props.rows} attempts={attempts} />
  </>;
  return (
    <table class="feas">
      <FeatureHead attempts={attempts} show={props.show} />
      <tbody>
        {attempts.sorted(props.rows).map((row) => (
          <FeatureLine attempts={attempts} key={row.id} row={row} show={props.show} zone={props.zone} needsHref={props.needsHref} />
        ))}
      </tbody>
    </table>
  );
}

/** A Task's address, carrying the Feature he comes by so the path above it holds. */
export function taskHref(href: string, by: Id | null): string {
  if (by === null) return href;
  return href + (href.includes("?") ? "&" : "?") + "f=" + encodeURIComponent(by);
}

/** One of Provost's own jobs at his press (a landing, its undoing, a DEV put up or taken down): not a note on a Feature. */
export function isJob(row: TaskRow): boolean {
  return row.role === "land" || row.role === "unland" || row.role === "dev_up" || row.role === "dev_down";
}

/**
 * How a Task stands, in his three words: open, finished or dropped. A Task kept as ready, running or parked
 * before agents worked Features is still owed, so it is open. One of Provost's own jobs keeps its own words.
 */
export function taskState(row: TaskRow): string {
  if (row.state === "finished" || row.state === "dropped") return row.state;
  if (isJob(row)) return row.state === "parked" ? "could not be done" : row.state;
  return "open";
}

/**
 * The Tasks of a Feature: open first, then finished and dropped, each tagged with the pass that made it.
 * `label` is the Product's word for a loop; `by` the Feature in view; `marked` the Task he is at, which is
 * drawn marked and is not a link. `began`: with a variation in view, the Tasks it began with, drawn after its
 * own under one dividing row.
 */
export function TaskTable(props: { rows: TaskRow[]; label: string; by: Id | null; marked?: Id; began?: { rows: TaskRow[]; words: string } }) {
  const ordered = (rows: TaskRow[]) => [...rows.filter((row) => row.open), ...rows.filter((row) => !row.open)];
  if (useContext(InDetailsRail)) {
    const item = (row: TaskRow) => <DetailRow key={row.id} label={row.name} href={taskHref(row.href, props.by)}
      current={row.id === props.marked} note={[row.id, taskState(row), row.loop].filter(Boolean).join(" · ")} />;
    return <div class="detailItems detailGroup" role="group" aria-label="Tasks">
      {ordered(props.rows).map(item)}
      {props.began && props.began.rows.length > 0 && <>
        <p class="began">{props.began.words}</p>
        {ordered(props.began.rows).map(item)}
      </>}
    </div>;
  }
  const row = (row: TaskRow) => {
    const here = row.id === props.marked;
    const state = taskState(row);
    return (
      <tr key={row.id} class={(here ? "cur" : "lk") + (row.open ? " open" : "")} aria-current={here ? "true" : undefined}>
        <td data-name="Key" class="id">{here ? row.id : <a href={taskHref(row.href, props.by)}>{row.id}</a>}</td>
        <td data-name="State" class="stt">
          <span class={row.open ? "st" : state === "finished" ? "st done" : "st plan"}>{state}</span>
        </td>
        <td data-name="Task">{row.name}</td>
        <td data-name="Loop" class="q">{row.loop ?? ""}</td>
        <td data-name="Result">{workNote(row.result ?? "")}</td>
        <td class="ch">{here ? "" : "›"}</td>
      </tr>
    );
  };
  return (
    <table class="tasks">
      <thead>
        <tr>
          <th>Task</th>
          <th>State</th>
          <th>What</th>
          <th>Made in {props.label}</th>
          <th>How it closed</th>
          <th class="ch"></th>
        </tr>
      </thead>
      <tbody>
        {ordered(props.rows).map(row)}
        {props.began !== undefined && props.began.rows.length > 0 && (
          <tr class="began">
            <td colSpan={6}>{props.began.words}</td>
          </tr>
        )}
        {props.began !== undefined && ordered(props.began.rows).map(row)}
      </tbody>
    </table>
  );
}

/** Checks, plainly: number, kind, name, whether it passed, by whom and when. */
export function CheckList(props: { rows: CheckRow[]; zone: string }) {
  if (useContext(InDetailsRail)) return <dl class="recordFacts">
    {props.rows.map(row => <div key={row.id}>
      <dt>{row.name} · <strong class={row.passed ? undefined : "failed"}>{row.passed ? "Passed" : "Failed"}</strong></dt>
      <dd>{[row.id, row.kind, row.bar?.toUpperCase(), row.by, stampOf(row.at_ms, props.zone),
        row.minutes !== null && Math.round(row.minutes) + " min"].filter(Boolean).join(" · ")}</dd>
    </div>)}
  </dl>;
  return (
    <ul class="pl2 checks">
      {props.rows.map((row) => (
        <li key={row.id}>
          <b>{row.id}</b>
          <span class="q">{row.kind}</span>
          <span>
            {row.bar !== undefined && (
              <>
                <span class="tag q ofbar" title={"Recorded against the " + row.bar.toUpperCase() + " bar"}>
                  {row.bar.toUpperCase()}
                </span>{" "}
              </>
            )}
            {row.name}: {row.passed ? "passed" : "failed"}
          </span>
          <span class="w">
            by {row.by} &middot; {stampOf(row.at_ms, props.zone)}
            {row.minutes !== null && " · " + Math.round(row.minutes) + " min"}
          </span>
        </li>
      ))}
    </ul>
  );
}
