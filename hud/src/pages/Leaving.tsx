// The verdict comes first, followed by ongoing work, blockers, the bill, thrashing, and the
// record. His limit is said here and set on Limits.
// Every figure is the kernel's, from `leaving`.

import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { useContext } from "preact/hooks";
import { read } from "../api";
import { railHref, startAdvice } from "../frame/detailLinks";
import type { Leaving, LeavingStop, MachineRow, RunState, Work } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { money, recordWords, stampOf, timeOf, workNote } from "../format";
import { RunTable, countWords, endWords } from "../parts/runs";
import { Section } from "../parts/Section";
import { WorkStrip } from "../parts/work";
import { pageUnder, productTab, withLine } from "../router";
import { stretchWords } from "./Limits";
import { machineWords } from "./Machines";
import "./figures.css";
import "./away.css";
import "./sections-c.css";
import "./settingsPages.css";

/** The state of unattended work, in one sentence. */
export const VERDICT: Record<Leaving["verdict"], string> = {
  nothing_runs: "Nothing is running, and nothing starts without your word.",
  runs_within_limits: "The work goes on, inside the budget and your limits.",
  runs_without_limit: "No limit is set. The work goes on, and nothing stops the spending.",
  waits_on_you: "What is left needs you; nothing runs until you answer.",
};

const PAUSED_IN_FLIGHT = "Paused by you: what runs on another machine finishes, and nothing new starts until you press Start.";

/** Runs are still at work under his pause (on another machine, which a pause does not reach): they finish, and nothing follows them. */
export function pausedInFlight(data: Pick<Leaving, "verdict" | "work">): boolean {
  return data.work.hold === "paused" && (data.verdict === "runs_within_limits" || data.verdict === "runs_without_limit");
}

/** The verdict's sentence. Where nothing runs it says what holds the work: a machine not heard from. */
export function verdictWords(data: Pick<Leaving, "verdict" | "work" | "stops">, zone: string, subscription = false): string {
  // He paused it: only a run on another machine still goes, and nothing new starts, so "work goes on" would not be true.
  if (data.work.hold !== "none" && data.work.overview) return data.work.overview.text;
  if (pausedInFlight(data)) return PAUSED_IN_FLIGHT;
  if (data.work.hold === "none" && (data.verdict === "runs_within_limits" || data.verdict === "nothing_runs") && data.work.subscription_wait) return "Subscription limit · " + data.work.subscription_wait;
  if (subscription && data.verdict === "runs_within_limits") return "Work continues on your subscription and waits when usage runs out.";
  if (data.verdict !== "nothing_runs") return VERDICT[data.verdict];
  const machine = data.stops.find((stop) => stop.holds_now && (stop.what === "machine_not_heard" || stop.what === "machine_lost"));
  if (machine !== undefined) {
    const since = machine.at_ms !== null ? " since " + timeOf(machine.at_ms, zone) : "";
    return "Nothing runs: " + data.work.machine.name + " is not heard from" + since + ".";
  }
  // The agents parked what is left, with no question for him: said as that, not as nothing left to do.
  if (data.stops.some((stop) => stop.holds_now && stop.what === "paused_by_agents")) {
    const n = data.work.parked_features;
    return "Nothing is running: the agents parked " + (n === 1 ? "1 Feature" : n + " Features") + ", and nothing starts " + (n === 1 ? "it" : "them") + " again by itself.";
  }
  return VERDICT.nothing_runs;
}

function room(stop: LeavingStop): string {
  if (stop.room_cents === null) return "";
  return stop.room_cents > 0 ? " " + money(stop.room_cents) + " is left." : " Nothing is left.";
}

function by(stop: LeavingStop, zone: string, words: string): string {
  return stop.at_ms !== null ? " " + words + " " + stampOf(stop.at_ms, zone) + "." : "";
}

/** One thing that would halt the work, in words: what it is called, and what it does, with the room in dollars. */
export function stopWords(stop: LeavingStop, data: { work?: Work; frame?: Leaving["frame"] }, zone: string): { name: string; words: string } {
  switch (stop.what) {
    case "pause":
      return { name: "Paused by you", words: "The agents were stopped where they were, and nothing new starts. " + startAdvice(data.frame?.sessions) + " to continue." + by(stop, zone, "Paused since") };
    case "halt":
      return { name: "Paused by you", words: "You stopped everything of this Product. " + startAdvice(data.frame?.sessions) + " to continue." + by(stop, zone, "Paused since") };
    case "stretch_limit":
      return { name: "Your limit for this stretch", words: "When what the work has really cost reaches it, the work stops where it is." + room(stop) };
    case "product_cap":
      return { name: "The nearest budget", words: "When what the work has really cost reaches it, the work stops where it is." + room(stop) };
    case "due":
      return { name: "The nearest due date", words: "When it is reached, the work on that Release's Features stops where it is, until you move the date." + by(stop, zone, "It is due by") };
    case "paused_by_agents": {
      const parked = data.work?.parked ?? [];
      const n = data.work?.parked_features ?? parked.length;
      const left = data.work?.features_left ?? 0;
      const named = parked.map((feature) => feature.id + " " + feature.name).join("; ");
      return {
        name: "Parked by the agents",
        words:
          (n === 1 ? "1 Feature was" : n + " Features were") +
          " parked by the agents, with no question for you" +
          (named !== "" ? ": " + named + (n > parked.length ? "; and more" : "") : "") +
          "." +
          (left > 0 ? " " + (left === 1 ? "1 Feature is" : left + " Features are") + " not done." : "") +
          " The open Tasks on each Feature's page say why, and \"Set it building again\" there starts it.",
      };
    }
    case "nothing_left":
      return { name: "Nothing left to do", words: "When no Feature is left to work, the work stops by itself." };
    case "waits_on_you":
      return stop.holds_now
        ? { name: "It needs you", words: "Everything that is left needs your answer first." }
        : { name: "Some of it needs you", words: "Some of what is left needs your answer; the rest goes on." };
    case "machine_not_heard":
      return { name: "A machine is not heard from", words: "Nothing starts on it until it is heard again; after its minutes it is lost and its line needs you." + by(stop, zone, "Not heard from since") };
    case "record_full":
      return { name: "The record cannot be stored", words: "Too many changes are on this machine only; the work is paused until a push goes through." };
    case "disk":
      return { name: "The disk", words: "The work is paused while the disk is nearly full." + by(stop, zone, "Since") };
    case "machine_lost":
      return { name: "A machine is not heard from", words: "Its line is paused until it is heard again or you move the line." + by(stop, zone, "Not heard from since") };
  }
}

/** What the line's session last came to, and when the next starts. */
export function turnWords(work: Work, zone: string, now: RunState = "running"): string {
  const c = work.coordinating;
  const said: string[] = [];
  if (c.at_work !== null) said.push("The session is " + now + " (" + c.at_work + ").");
  if (c.last !== null) {
    said.push("The last session (" + c.last.run + ", " + stampOf(c.last.ended_ms, zone) + "): " + endWords(c.last.how, c.last.turn) + "." + (c.last.note !== null ? " It said: " + workNote(c.last.note) : ""));
  } else if (c.at_work === null) said.push("No session has run yet.");
  if (c.wake_at_ms !== null) said.push("The next starts at " + timeOf(c.wake_at_ms, zone) + (c.wake_reason !== null ? " (" + c.wake_reason + ")" : "") + ".");
  return said.join(" ");
}

/** The dollars an hour of the last unattended stretch, or that it is not known yet. */
export function rateWords(rate: Leaving["rate"], zone: string): { figure: string; words: string } {
  if (rate.cents_per_hour === null) {
    // The kernel gives no rate for a stretch of under five minutes: it names the stretch and its runs all the same.
    const none = rate.runs === 0 ? "No stretch of work has been costed, so there is no rate to go by." : "The last stretch of work was too short to say a rate from.";
    return { figure: "not known yet", words: none };
  }
  const span = rate.from_ms !== null && rate.to_ms !== null ? ", " + stampOf(rate.from_ms, zone) + " to " + timeOf(rate.to_ms, zone) : "";
  return {
    figure: money(Math.round(rate.cents_per_hour)) + " an hour",
    words: "while agents were running in the last stretch of work" + span + ", " + rate.runs + (rate.runs === 1 ? " session" : " sessions") + ".",
  };
}

/**
 * Whether the agents are thrashing, seen at the Feature: the answer first, then each Feature whose passes keep
 * making Tasks, in his words (growing, or converging to zero), then sessions that settled nothing.
 */
export function thrashWords(thrashing: Leaving["thrashing"], running: boolean): { figure: string; words: string } {
  const open = thrashing.open_tasks === 0 ? "No Task is open on a Feature that is not done." : thrashing.open_tasks + (thrashing.open_tasks === 1 ? " Task is" : " Tasks are") + " open on Features that are not done.";
  const said: string[] = [];
  for (const row of thrashing.features) {
    if (row.reason) {
      said.push([row.feature.id + " " + row.feature.name, row.reason, row.action].filter(Boolean).join(" · "));
      continue;
    }
    const made = row.passes.join(", then ");
    const last = row.passes[row.passes.length - 1] ?? 0;
    const before = row.passes[row.passes.length - 2] ?? 0;
    const grows = last > 0 && last >= before;
    const left = row.left ?? [];
    // Its passes keep making Tasks; or they land and leave as many open as the pass before left.
    if (grows || left.length < 2) said.push(row.feature.id + " " + row.feature.name + " is not converging: its passes made " + made + " Tasks, and " + row.open_tasks + (row.open_tasks === 1 ? " is" : " are") + " open.");
    else said.push(row.feature.id + " " + row.feature.name + " is not converging: its passes landed and left " + left.join(", then ") + " Tasks open, and " + row.open_tasks + (row.open_tasks === 1 ? " is" : " are") + " open.");
  }
  // Sessions that end having settled nothing, one after another: each is started later than the last (the brake).
  if (thrashing.idle_sessions >= 2) said.push("The last " + thrashing.idle_sessions + " sessions ended having settled nothing; Provost starts each later than the last.");
  if (thrashing.problem) return { figure: "Thrashing", words: said.join(" ") + " " + open };
  return {
    figure: "Not thrashing",
    words: (running ? "" : "Nothing is running now. ") + "No repeated work detected. " + open,
  };
}

const PAGE = "leaving";

/** The record's sentence as a Section's short fact: its first sentence, in lower case at its head, with no full stop. */
export function recordFact(text: string): string {
  const first = text.split(". ")[0]!.replace(/\.$/, "");
  // Where it is stored up to is one figure here: the change, and when. The Product breadcrumb also shows this status.
  return first.replace(/^Record stored on the remote up to /, "up to ").replace(/^Record stored/, "stored").replace(/^The record/, "the record");
}

function Where(props: { machines: MachineRow[]; zone: string }) {
  const rail = useContext(InDetailsRail);
  if (props.machines.length === 0) return null;
  if (rail) return <nav class="detailGroup" aria-label="Machines">
    {props.machines.map(machine => {
      const said = machineWords(machine, props.zone);
      return <DetailRow key={machine.id} label={machine.name} href={"/machines?machine=" + encodeURIComponent(machine.id)}
        note={said.text} attention={said.loud} />;
    })}
  </nav>;
  return (
    <p class="where">
      It works on{" "}
      {props.machines.map((machine, i) => {
        const said = machineWords(machine, props.zone);
        return (
          <span key={machine.id}>
            {i > 0 && "; "}
            <span class={said.loud ? "loud" : undefined}>
              {machine.name} ({said.text})
            </span>
          </span>
        );
      })}
      . <a href="/machines">Machines</a>
    </p>
  );
}

function View(props: PageProps<Leaving>) {
  const rail = useContext(InDetailsRail);
  const data = props.data;
  const { frame, work, limits } = data;
  const zone = frame.zone;
  const product = frame.banner?.product ?? null;
  if (product === null) return <p class="fine">There is no Product in view.</p>;
  const base = withLine(product.href, { v: props.route.line ?? undefined });
  const rate = rateWords(data.rate, zone);
  const cap = data.room.nearest_cap;
  // The Product's own budget, when it is the nearer of the two (or no open Release has one).
  const own = frame.banner?.product_cap ?? null;
  const left = own !== null && (own.nearest || cap === null) ? { cap_cents: own.cap_cents, room_cents: own.room_cents, of: product.name + "'s own" } : cap !== null ? { cap_cents: cap.cap_cents, room_cents: cap.room_cents, of: cap.release } : null;
  const record = recordWords(data.record, zone);
  const thrash = thrashWords(data.thrashing, data.goes_on.length > 0);
  const thrashing = thrash.figure === "Thrashing";
  // A session that a budget, a limit, a due date or your pause stopped is not among what goes on.
  const session = data.goes_on.find((row) => row.id === work.coordinating.at_work);
  const turnNow = session?.state ?? "paused";
  const holding = data.stops.filter((stop) => stop.holds_now).map((stop) => stopWords(stop, data, zone).name.toLowerCase());
  const stopsFact = data.stops.length === 0 ? "nothing given" : holding.length > 0 ? "paused now by: " + holding.join(", ") : data.stops.length + ", nearest first";
  const leftFact = left === null ? "no budget set" : left.room_cents < 0 ? "over the nearest budget by " + money(-left.room_cents) : money(left.room_cents) + " left";
  const spending = frame.agent?.billing !== "subscription" || data.unbounded || !!frame.banner?.spent.total_cents;
  const cost = productTab(pageUnder(base, "cost"), "comes");
  const report = pageUnder(base, "history") + "#record";
  const workView = new URLSearchParams(props.route.address.split("?")[1]).get("work");
  const section = (key: string) => !rail || workView === key;
  const to = (view: string) => pageUnder(base, "leaving?work=" + view);
  const summary = <p class={"verdict " + (pausedInFlight(data) ? "paused" : data.verdict)}>
    {verdictWords(data, zone, frame.agent?.billing === "subscription")}
  </p>;
  if (rail && !["goes", "stops", "thrashing", "record", ...(spending ? ["bill"] : [])].includes(workView ?? "")) return <>
    <h1>Work details</h1>
    {summary}
    <nav class="detailGroup" aria-label="Work details">
      <DetailRow label="Current work" note={countWords(data.goes_on)} href={to("goes")} />
      <DetailRow label="What could stop work" note={stopsFact} href={to("stops")} attention={holding.length > 0} />
      {spending && <DetailRow label="Spending" note={data.unbounded ? "No limit set" : leftFact} href={to("bill")} attention={data.unbounded} />}
      <DetailRow label="Repeated work" note={thrash.figure} href={to("thrashing")} attention={thrashing} />
      <DetailRow label="Product record" note={recordFact(record.text)} href={to("record")} attention={record.loud} />
    </nav>
    <div class="detailGroup">
      <DetailRow label="Cost and limits" href={cost} />
      <DetailRow label="Runs" href={productTab(base, "runs")} />
    </div>
  </>;
  return (
    <>
      {!rail && <>
        <div class="overviewHead">
          <h1>Work details</h1>
          <div class="tools">
            <a class="btn sm" href={cost}>Cost and limits</a>
            <a class="btn sm" href={productTab(base, "runs")}>Back to Runs</a>
          </div>
        </div>
        {summary}
      </>}
      {section("goes") && <Section page={PAGE} name="goes" title="Current work" fact={data.goes_on.length === 0 ? "nothing is running" : countWords(data.goes_on) + " across all variations"}>
        <div class="card goes">
          {/* Where the work stands, as figures: no sentence of it is said on any page (item 262). */}
          <WorkStrip productHref={base} work={work} zone={zone} />
          {data.goes_on.length === 0 ? <p class="fine first">No session or agent is running or waiting.</p> : <RunTable rows={data.goes_on} now={frame.now_ms} zone={zone} again={props.again} />}
          {rail && data.ready.length ? <>
            <h2>Ready next</h2>
            <nav class="detailGroup" aria-label="Ready next">
              {data.ready.map(feature => <DetailRow key={feature.id} label={feature.name} value={feature.id} href={feature.href} />)}
              {work.owed.ready > data.ready.length && <DetailRow label="All Features" href={productTab(base, "features")} value={work.owed.ready - data.ready.length + " more"} />}
            </nav>
          </> : <p class="next">
            <b>Ready next</b>
            {data.ready.length === 0
              ? "No Feature is ready to be worked."
              : data.ready.map((feature) => (
                  <a key={feature.id} href={feature.href}>
                    {feature.id} {feature.name}
                  </a>
                ))}
            {work.owed.ready > data.ready.length && <span class="q2">and {work.owed.ready - data.ready.length} more</span>}
          </p>}
          <p class="turn">{turnWords(work, zone, turnNow)}</p>
          <Where machines={data.machines} zone={zone} />
        </div>
      </Section>}
      {section("stops") && <Section page={PAGE} name="stops" title="What could stop work" fact={stopsFact}>
        <div class="card stops full">
          {data.stops.length === 0 ? (
            <p class="none">Nothing is given that would stop it.</p>
          ) : (
            <ol class="stops">
              {data.stops.map((stop, i) => {
                const said = stopWords(stop, data, zone);
                return (
                  <li key={i} class={"stop-" + stop.what + (stop.holds_now ? " holds" : "")}>
                    <span class="nm">
                      {said.name}
                      {stop.holds_now && <span class="tag">paused by this now</span>}
                    </span>
                    {said.words}
                  </li>
                );
              })}
            </ol>
          )}
          <p class="q">Nearest first.</p>
        </div>
      </Section>}
      {section("bill") && spending ? <Section page={PAGE} name="bill" title="Spending" fact={data.unbounded === true ? "no limit is set" : rate.figure + " \u00b7 " + leftFact} loud={data.unbounded === true}>
        <div class="card bill-card">
          <dl class="form lv">
            <dt>Rate</dt>
            <dd class="rate">
              <b>{rate.figure}</b>
              {data.rate.cents_per_hour !== null ? ": " : ". "}
              {rate.words}
            </dd>
            <dt>Left</dt>
            <dd class="room">
              {left === null ? (
                "No budget is set: " + product.name + " has none of its own, and no Release has one."
              ) : (
                <>
                  <b>{left.room_cents < 0 ? "over by " + money(-left.room_cents) : money(left.room_cents)}</b>
                  {left.room_cents < 0 ? " on" : " under"} the nearest budget, {money(left.cap_cents)} ({left.of}).
                </>
              )}
            </dd>
            <dt>Your limit</dt>
            <dd class="stretch">
              <p class="now">{stretchWords(limits.stretch, zone)}</p>
            </dd>
          </dl>
          {data.unbounded === true && (
            <p class="unbounded loud" role="alert">
              No limit is set: {product.name} has no budget of its own, no open Release has one, and you have set no limit for this stretch.
            </p>
          )}
          {(data.machines_up ?? []).length > 0 && (
            <p class="machsup">
              {data.machines_up!.length === 1 ? "Its machine " + data.machines_up![0] + " is" : "Its machines " + data.machines_up!.join(", ") + " are"} recorded as up; {data.machines_up!.length === 1 ? "it costs" : "they cost"} by the hour whether or not anything runs.{" "}
              {!rail && <a class="go" href={cost}>What they cost</a>}
            </p>
          )}
          {data.devs_up > 0 && (
            <p class="devs">
              {data.devs_up} {data.devs_up === 1 ? "DEV is" : "DEVs are"} up; their hosting goes on whether or not anything runs.
            </p>
          )}
          {rail ? <div class="detailGroup">
            <DetailRow label="Cost and limits" href={cost} />
            <DetailRow label={data.record.read_only ? "Run limits" : "Edit limits"} href={pageUnder(base, "limits")} />
          </div> : <p class="more">
            <a class="btn sm go tolimits" href={pageUnder(base, "limits")}>
              Edit limits
            </a>
          </p>}
        </div>
      </Section> : null}
      {section("thrashing") && <Section page={PAGE} name="thrashing" id="thrashing" title="Repeated work" fact={thrashing ? "the agents are thrashing" : "not thrashing"} loud={thrashing}>
        <div class={thrashing ? "card thrash loud" : "card thrash"}>
          <p class="thr">
            {/* Only trouble is said in bold: a plain "not thrashing" does not read as an alarm. */}
            {thrashing ? <b>{thrash.figure}.</b> : thrash.figure + "."} {thrash.words}
          </p>
          {data.thrashing.features.length > 0 && (
            rail ? <div class="detailGroup">
              {data.thrashing.features.map(({ feature }) => <DetailRow key={feature.id} label={feature.name} note={feature.id + " · Attempts"}
                href={railHref(feature.href, "attempts")} />)}
            </div> : <p class="thr-at">
              {data.thrashing.features.map((row) => (
                <a key={row.feature.id} class="go" href={row.feature.href}>
                  {row.feature.id}: its passes
                </a>
              ))}
            </p>
          )}
        </div>
      </Section>}
      {section("record") && <Section page={PAGE} name="record" title="Product record" fact={recordFact(record.text)} loud={record.loud}>
        {rail ? <>
          <p>{record.text}</p>
          <div class="detailGroup"><DetailRow label="View in Activity" href={report} /></div>
        </> : <p class="elsewhere">
          <a class={record.loud ? "rec loud" : "rec"} href={report} title="View the record in Activity">
            {record.text} &rsaquo;
          </a>
        </p>}
      </Section>}
    </>
  );
}

export const page: PageDef<Leaving> = {
  read: (route) => read<Leaving>("leaving", { product: route.product, line: route.line }),
  frame: (data) => data.frame,
  View,
};
