// The Overview offers one action. Runs and the full work details show what is happening.
import type { ComponentChildren } from "preact";
import type { Column } from "./Collection";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { useContext, useState } from "preact/hooks";
import { change } from "../api";
import type { ScopeControl, Work } from "../api";
import { timeOf } from "../format";
import { pageUnder, productTab, withLine } from "../router";
import { budgetHref } from "./Budget";
import "./runs.css";

function count(n: number, one: string, many: string): string {
  return n + " " + (n === 1 ? one : many);
}

/** True when the work holds something he should not have to look for: sessions that settle nothing, a machine not heard from, landed work that would not push. */
export function workLoud(work: Work): boolean {
  return work.owed.idle_sessions >= 2 || (!work.machine.here && work.machine.state !== "heard") || work.not_pushed !== null;
}

/** One figure of the strip: a small label and what stands under it. */
interface Figure {
  key: string;
  label: string;
  value: ComponentChildren;
  loud?: boolean;
}

/** Details stay read-only here. Pause and Start belong to each scope’s heading. */
export function WorkStrip(props: { productHref: string; work: Work; zone: string }) {
  const rail = useContext(InDetailsRail);
  let review = null;
  const work = props.work;
  const figures: Figure[] = [];
  const since = work.hold_since_ms !== null ? " since " + timeOf(work.hold_since_ms, props.zone) : "";
  if (work.hold !== "none") {
    figures.push({
      key: "hold",
      label: work.hold === "halted" ? (work.hold_from_start ? "Not started" : "Stopped") : "Paused",
      loud: true,
      value: "by you" + since,
    });
  }
  const short = work.short;
  if (short !== null) {
    const own = short.what === "product_cap" ? (short.product ?? null) : null;
    const at = own ?? short.release;
    const what = short.what === "product_cap" ? "budget" : short.what === "due" ? "due date" : "your limit for this stretch";
    const href = short.what === "stretch_limit" ? pageUnder(props.productHref, "limits") : at !== null ? budgetHref(at.href) : null;
    const words = what + (short.what !== "stretch_limit" && at !== null ? " of " + at.name : "") + " reached";
    if (rail && href) review = <DetailRow href={href} label={"Review " + what} />;
    figures.push({ key: "short", label: "Paused", loud: true, value: !rail && href !== null ? <a class="tobudget" href={href}>{words}</a> : words });
  }
  figures.push({ key: "running", label: "Running", value: String(work.running) });
  if (work.waiting > 0 && work.hold === "none") figures.push({ key: "waiting", label: "Waiting", value: String(work.waiting) });
  if (work.owed.ready > 0) figures.push({ key: "ready", label: "Features ready", value: String(work.owed.ready) });
  if (work.again_at_ms !== null) figures.push({ key: "next", label: "Next session", value: timeOf(work.again_at_ms, props.zone) });
  if (work.owed.idle_sessions >= 2) figures.push({ key: "idle", label: "Settled nothing", loud: true, value: "the last " + work.owed.idle_sessions + " sessions" });
  if (work.parked_features > 0) {
    figures.push({
      key: "parked",
      label: "Parked by the agents",
      value: rail ? work.parked_features : (
        <>
          {work.parked_features}
          {work.parked.length > 0 && ": "}
          {work.parked.map((feature, i) => (
            <>
              {i > 0 && ", "}
              <a key={feature.id} href={feature.href} title={feature.name}>
                {feature.id}
              </a>
            </>
          ))}
          {work.parked_features > work.parked.length && work.parked.length > 0 && " and more"}
        </>
      ),
    });
  }
  if (work.owed.his > 0) figures.push({ key: "his", label: "Need your answer", value: count(work.owed.his, "Feature", "Features") });
  if (work.owed.stopped > 0) figures.push({ key: "due", label: "Wait on a due date", value: count(work.owed.stopped, "Feature", "Features") });
  if (work.not_pushed !== null) figures.push({ key: "notpushed", label: "Not on the remote", loud: true, value: "Provost could not push the branch " + work.not_pushed.branch + " (" + work.not_pushed.reason + ")" });
  if (!work.machine.here) figures.push({ key: "machine", label: "Machine", loud: work.machine.state !== "heard", value: work.machine.name + (work.machine.state === "heard" ? "" : ", not heard from") });
  return (
    <>
      <dl class="workstrip" id="workstrip">
        {figures.map((figure) => (
          <div key={figure.key} class={figure.loud === true ? "wf loud" : "wf"} data-figure={figure.key}>
            <dt>{figure.label}</dt>
            <dd>{figure.value}</dd>
          </div>
        ))}
      </dl>
      {rail && (review || work.parked.length > 0) && <div class="detailGroup">
        {review}
        {work.parked.map(feature => <DetailRow key={feature.id} label={feature.name} note={feature.id + " · Parked"} href={feature.href} />)}
      </div>}
    </>
  );
}

/** The one short fact of the Product's Runs section: how many agents are running, or that the work is held. */
export function workFact(work: Work): string {
  const held = work.hold === "halted" ? (work.hold_from_start ? "not started" : "stopped") : work.hold === "paused" ? "paused" : null;
  const running = work.running > 0 ? work.running + " running" : "none running";
  const parked = work.parked_features > 0 ? " \u00b7 " + work.parked_features + " parked" : "";
  return (held !== null ? held + " \u00b7 " + running : running) + parked;
}

/**
 * Whether the Runs tab carries its dot: what `workLoud` says, or a Feature the agents parked. Nothing starts a
 * parked Feature again by itself and it is no ask, so the dot is what leads him to it.
 */
export function workDot(work: Work): boolean {
  return workLoud(work) || work.parked_features > 0;
}

type Overview = NonNullable<Work["overview"]>;

/** Older kernels supplied individual facts instead of the shared Overview. */
export function overviewOf(work: Work): Overview {
  if (work.overview) return work.overview;
  if (work.hold !== "none") return { text: "Work is paused.", action: "resume" };
  if (work.short?.what === "product_cap") return { text: "The budget has been reached.", action: "budget" };
  if (work.short?.what === "due") return { text: "The Release due date has been reached.", action: "due" };
  if (work.short?.what === "stretch_limit") return { text: "The spending limit has been reached.", action: "limit" };
  if (work.running) return { text: count(work.running, "Run is active.", "Runs are active."), action: "pause" };
  if (work.subscription_wait) return { text: "Waiting for subscription usage to reset. " + work.subscription_wait, action: null };
  if (work.nothing_left) return { text: "No work is queued.", action: null };
  return { text: "Work starts automatically when ready.", action: "pause" };
}

/** The pause belongs to this scope. Starting it must never remove a parent’s pause. */
export function WorkControl({ control, product, thing, line, locked, again, compact }: {
  compact?: boolean;
  control: ScopeControl; product: string; thing?: string; line?: number | null; locked: boolean; again: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const { paused, inherited } = control;
  const command = paused ? "resume" : "pause";
  const label = paused ? (compact ? "Resume" : "Start") : "Pause";
  async function act() {
    if (busy || locked) return;
    setBusy(true);
    setFailure(null);
    try {
      await change(command, thing ? { product, thing, line: line ?? undefined } : { product });
      again();
    } catch (failed) {
      setFailure(failed instanceof Error ? failed.message : String(failed));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class="scopeControl">
      {!locked && (
        <button type="button" class={(compact ? "btn sm " : "btn ") + command} disabled={busy} onClick={() => void act()}
          aria-label={compact ? label + " " + thing : undefined}
          title={label + " work on " + (thing ?? "this Product and its variations")}>
          <svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
            <path d={paused ? "M2 1L13 7L2 13Z" : "M2 1H5.5V13H2ZM8.5 1H12V13H8.5Z"} />
          </svg>
          {label}
        </button>
      )}
      {locked && paused && <span>Paused</span>}
      {compact && locked && !paused && !inherited && <span>No pause</span>}
      {compact && inherited && <span role="status">Paused by {inherited}</span>}
      {!compact && inherited && <span role="status">{inherited} is paused.{!locked && (paused
        ? " Start clears only this pause."
        : " Pause here to keep it on hold.")}</span>}
      {failure && <p class="err" role="alert">{failure}</p>}
    </div>
  );
}

export type ListWork = { product: string; line: number | null; locked: boolean; again: () => void };
type WorkRow = { id: string; status?: string; state?: string; control?: ScopeControl };

export function workColumn(work: ListWork): Column<WorkRow> {
  return {
    title: "Paused",
    standalone: true,
    filter: true,
    filterLabel: "pause states",
    value: ({ control, status, state }) => !control || status === "dropped" || state === "dropped" ? "—" :
      control.paused ? "Paused here" : control.inherited ? "Paused by parent" : "No pause",
    display: row => <RowWork row={row} work={work} />,
  };
}

export function RowWork({ row, work }: { row: WorkRow; work: ListWork }) {
  if (!row.control || row.status === "dropped" || row.state === "dropped") return <>—</>;
  return <WorkControl compact {...work} control={row.control} thing={row.id} />;
}

export function WorkStatus(props: { base: string; work: Work; count: number }) {
  const rail = useContext(InDetailsRail);
  const { action, text } = overviewOf(props.work);
  const target = props.work.short?.release?.href ?? props.base;
  const variation = new URLSearchParams(props.base.split("?")[1]).get("v");
  const budget = budgetHref(variation ? withLine(target, { v: Number(variation) }) : target);
  if (rail) return <>
    <p role="status" class="detailContext">{text}</p>
    {(action === "budget" || action === "due") && <div class="detailGroup">
      <DetailRow href={budget} label={action === "due" ? "Review date" : "Review budget"} />
    </div>}
  </>;
  return (
    <div class="workStatus">
      <span role="status">{text}</span>
      {action === "limit" && <a class="btn sm" href={pageUnder(props.base, "limits")}>Review limit</a>}
      {(action === "budget" || action === "due") && <a class="btn sm" href={budget}>{action === "due" ? "Review date" : "Review budget"}</a>}
      {action === "needs" && <a class="btn sm" href={productTab(props.base, "needs")}>Needs you ({props.count})</a>}
    </div>
  );
}
