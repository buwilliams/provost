// Where a Product's unattended work stands, and the three things he can do about it: Pause, Resume and "Halt
// everything here". It is a strip of small figures (WorkStrip) at the head of the Product's Runs section and of
// Leaving's "What goes on"; it is said as a sentence nowhere (item 262 took the sentence away, on every page).
// The figures are what the kernel gave (Work).
// Where a budget is spent, its figure links to where it is raised: the Release whose budget it is, or the
// Product's page where the budget reached is the Product's own.

import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { change } from "../api";
import type { Halted, Work } from "../api";
import { timeOf } from "../format";
import { pageUnder } from "../router";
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

/**
 * Where the unattended work stands, as a strip of small figures at the head of the Product's Runs section: what the
 * one sentence under the title said (item 262 took the sentence away), each fact in a place of its own. While the
 * work is held, the first figure says so and Resume stands beside it, so the banner's mark has a place to land.
 * `productHref` is the Product's address on the line in view.
 */
export function WorkStrip(props: { product: string; productHref: string; work: Work; zone: string; again: () => void }) {
  const work = props.work;
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  async function resume(): Promise<void> {
    setBusy(true);
    setFailure(null);
    try {
      await change<object>("resume", { product: props.product });
      props.again();
    } catch (failed) {
      setFailure(failed instanceof Error ? failed.message : String(failed));
    } finally {
      setBusy(false);
    }
  }
  const figures: Figure[] = [];
  const since = work.hold_since_ms !== null ? " since " + timeOf(work.hold_since_ms, props.zone) : "";
  if (work.hold !== "none") {
    figures.push({
      key: "hold",
      label: work.hold === "halted" ? (work.hold_from_start ? "Not started" : "Halted") : "Paused",
      loud: true,
      value: (
        <>
          by you{since}{" "}
          <button class="go resume" type="button" disabled={busy} onClick={() => void resume()} title="Let the work go on">
            Resume
          </button>
        </>
      ),
    });
  }
  const short = work.short;
  if (short !== null) {
    const own = short.what === "product_cap" ? (short.product ?? null) : null;
    const at = own ?? short.release;
    const what = short.what === "product_cap" ? "budget" : short.what === "due" ? "due date" : "your limit for this stretch";
    const href = short.what === "stretch_limit" ? pageUnder(props.productHref, "limits") : at !== null ? budgetHref(at.href) : null;
    const words = what + (short.what !== "stretch_limit" && at !== null ? " of " + at.name : "") + " reached";
    figures.push({ key: "short", label: "Stopped", loud: true, value: href !== null ? <a class="tobudget" href={href}>{words}</a> : words });
  }
  figures.push({ key: "running", label: "Running", value: String(work.running) });
  if (work.waiting > 0 && work.hold === "none") figures.push({ key: "starting", label: "Starting", value: String(work.waiting) });
  if (work.owed.ready > 0) figures.push({ key: "ready", label: "Features ready", value: String(work.owed.ready) });
  if (work.again_at_ms !== null) figures.push({ key: "next", label: "Next session", value: timeOf(work.again_at_ms, props.zone) });
  if (work.owed.idle_sessions >= 2) figures.push({ key: "idle", label: "Settled nothing", loud: true, value: "the last " + work.owed.idle_sessions + " sessions" });
  if (work.parked_features > 0) {
    figures.push({
      key: "parked",
      label: "Parked by the agents",
      value: (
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
      {failure !== null && (
        <p class="err" role="alert">
          {failure}
        </p>
      )}
    </>
  );
}

/** The one short fact of the Product's Runs section: how many agents are running, or that the work is held. */
export function workFact(work: Work): string {
  const held = work.hold === "halted" ? (work.hold_from_start ? "not started" : "halted") : work.hold === "paused" ? "paused" : null;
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

/**
 * Pause, Resume and "Halt everything here", in the one Menu at the Product. One press each; the page then reads again.
 * A refusal is said under them, in the kernel's words.
 * Pause is offered whenever the work is not already held, with runs going or with none.
 * Resume lifts his pause and a halt's hold. With neither there is nothing for him to press: the work goes on by itself.
 */
export function WorkButtons(props: { product: string; work: Work; again: () => void }) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  async function act(command: "pause" | "resume" | "halt"): Promise<void> {
    setBusy(true);
    setFailure(null);
    try {
      if (command === "halt") await change<Halted>("halt", { product: props.product });
      else await change<object>(command, { product: props.product });
      props.again();
    } catch (failed) {
      setFailure(failed instanceof Error ? failed.message : String(failed));
    } finally {
      setBusy(false);
    }
  }

  const held = props.work.hold !== "none";
  // Halt is for work that is going; Resume for work he holds. Pause is offered whenever nothing holds the work,
  // going or not: with nothing running, the next session would start by itself.
  const going = props.work.running + props.work.waiting > 0;
  const pause = (
    <button class="go pause" type="button" disabled={busy} onClick={() => void act("pause")} title={going ? "Stop the agents where they are, at once; Resume goes on from there" : "Start nothing until you press Resume"}>
      Pause
    </button>
  );
  return (
    <>
      {!held && going && pause}
      {held && (
        <button class="go resume" type="button" disabled={busy} onClick={() => void act("resume")} title="Let the work go on">
          Resume
        </button>
      )}
      {!held && !going && pause}
      {props.work.hold !== "halted" && going && (
        <button class="go haltall" type="button" disabled={busy} onClick={() => void act("halt")} title="Stop every agent of this Product now; it is paused until you press Resume">
          Halt everything here
        </button>
      )}
      {failure !== null && (
        <span class="err" role="alert">
          {failure}
        </span>
      )}
    </>
  );
}

/**
 * One quiet press that halts more than one run: everything under the thing in view ("Halt what runs here"),
 * or everything of every Product, every terminal too ("Halt everything"). The page then reads again.
 */
export function HaltMany(props: { product?: string; under?: string; label: string; title: string; again: () => void }) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  async function halt(): Promise<void> {
    setBusy(true);
    setFailure(null);
    try {
      const body = props.product !== undefined && props.under !== undefined ? { product: props.product, under: props.under } : {};
      await change<Halted>("halt", body);
      props.again();
    } catch (failed) {
      setFailure(failed instanceof Error ? failed.message : String(failed));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <button class="go haltmany" type="button" disabled={busy} onClick={() => void halt()} title={props.title}>
        {props.label}
      </button>
      {failure !== null && (
        <span class="err" role="alert">
          {failure}
        </span>
      )}
    </>
  );
}
