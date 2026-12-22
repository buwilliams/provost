import { RecordMenu, useRecordRail } from "../frame/RecordRail";
import { DetailRow as Row } from "../frame/DetailRow";
import { railHref } from "../frame/detailLinks";
import { Sources } from "../parts/Sources";
import { WorkControl } from "../parts/work";
import { InDetailsRail } from "../frame/detailContext";
import { useContext, useState } from "preact/hooks";
import { change, read } from "../api";
import type { CheckRow, FeaturePage, FeatureProgress, PassFigure, PassProgress, PlaceAt } from "../api";
import { lineOf } from "../frame/page";
import type { MenuAt, NavDef, PageDef, PageProps } from "../frame/page";
import { minutes, money, stampOf, timeOf } from "../format";
import { DocSection } from "../parts/Doc";
import { SeeOnDev } from "../parts/changes";
import { Head, HereLinks, tabHref, tabOf } from "../parts/head";
import { Section } from "../parts/Section";
import { PARKED } from "../frame/Mark";
import { LineTag, ownInView } from "../parts/lines";
import { NewAction, useNew } from "../parts/NewThing";
import { CheckList, TaskTable, capital, taskHref } from "../parts/rows";
import { RunsCard } from "../parts/runs";
import { productTab, type Route } from "../router";

type At = PlaceAt<"feature">;

/** The tabs of a Feature, the first first. */
const TABS = ["feature", "tasks", "runs"] as const;

const CHECK: Record<FeaturePage["thing"]["check"], string> = {
  passed: "its full check passed",
  failed: "its full check failed",
  none: "no full check yet",
};

/** The pass that is open now: the newest one not landed, while an agent is at work on the Feature. */
function openPass(page: FeaturePage): PassFigure | null {
  const newest = page.passes[page.passes.length - 1];
  if (newest?.result) return newest.result === "active" ? newest : null;
  return page.runs.length > 0 && newest !== undefined && newest.landed_ms === null ? newest : null;
}

/** The section of the Feature tab that an address ending "#checks" opens. */
export const CHECKS = "checks";

/**
 * Who is at work on the Feature, as the one short fact of its Runs section: "pass LOOP-9, since 14:02 · RUN-12, at
 * work, 4 min"; "no agent at work" where one could be and none is; else how many ran is the list's own to say.
 */
export function atWorkFact(page: FeaturePage, label: string, zone: string): string {
  const status = page.thing.status;
  if (page.runs.length === 0) return status === "planned" || status === "building" ? "no agent at work now" : "none at work";
  // One short fact: how many, and in which pass. What each is doing is its row's to say.
  const pass = openPass(page);
  return page.runs.length + " at work" + (pass !== null ? " \u00b7 " + label + " " + pass.id + ", since " + timeOf(pass.launched_ms, zone) : "");
}

/** The one short fact of "Latest checks": "3 passed, 1 failed", or that none has run. */
export function checksFact(rows: CheckRow[]): string {
  if (rows.length === 0) return "none has run";
  const passed = rows.filter((row) => row.passed).length;
  const failed = rows.length - passed;
  return failed === 0 ? passed + " passed" : passed === 0 ? failed + " failed" : passed + " passed, " + failed + " failed";
}

/** The one short fact of "Passes": which way they go, and the Tasks each landed pass made, oldest first. */
export function passesFact(passes: PassFigure[]): string {
  if (passes.length === 0) return "none yet";
  const made = passes.filter((pass) => pass.landed_ms !== null).map((pass) => pass.tasks_made);
  if (made.length === 0) return "none has landed";
  const last = made[made.length - 1]!;
  const before = made[made.length - 2];
  const way = last === 0 ? "converged" : before === undefined ? "one landed" : last < before ? "converging" : last === before ? "not converging" : "growing";
  return way + ": " + made.slice(-6).join(", ");
}

function count(n: number, one: string, many: string): string {
  return n + " " + (n === 1 ? one : many);
}

function progressTitle(p: FeatureProgress): string {
  switch (p.stage) {
    case "investigate": return "Investigation needed";
    case "change": return "Change of approach needed";
    case "alternatives": return "Alternatives needed";
    case "done": return p.recovered ? "Done after investigation" : "Done";
    case "dropped": return "Dropped";
    case "tracking": return p.latest?.claimed ? "Landing unconfirmed" : p.latest ? capital(p.latest.progress) : "No report yet";
  }
}

function passReference(result: PassProgress): string {
  return [result.id, result.claimed && "landing unconfirmed", result.commit].filter(Boolean).join(" · ");
}

function duration(ms: number): string {
  if (ms < 3600000) return minutes(ms / 60000);
  const whole = Math.round(ms / 60000);
  return Math.floor(whole / 60) + "h" + (whole % 60 ? " " + (whole % 60) + "m" : "");
}

function Progress({ progress: p, href, zone, now, needs }: { progress: FeatureProgress; href: string; zone: string; now: number; needs: number }) {
  const rail = useContext(InDetailsRail);
  const { latest, best } = p;
  const closed = p.stage === "done" || p.stage === "dropped";
  const stalled = !closed && p.stage !== "tracking";
  return (
    <Section page="feature" name="progress" title="Progress" fact={progressTitle(p)} loud={stalled}>
      <dl class="workstrip">
        {!rail && <div class="wf"><dt>Attempts</dt><dd><a href={href}>{p.attempts} · {p.landed} landed</a></dd></div>}
        {p.elapsed_ms != null && <div class="wf"><dt>Elapsed</dt><dd>{duration(p.elapsed_ms)}</dd></div>}
        <div class="wf"><dt>Run cost</dt><dd>{p.cost_cents == null ? "Unknown" : money(p.cost_cents)}</dd></div>
        <div class="wf"><dt>Decisions</dt><dd>{p.decisions}</dd></div>
        <div class="wf"><dt>Last improvement</dt><dd>{p.last_improved_ms == null ? "None recorded" :
          closed || now < p.last_improved_ms ? stampOf(p.last_improved_ms, zone) :
          <span title={stampOf(p.last_improved_ms, zone)}>{duration(now - p.last_improved_ms)} ago</span>}</dd></div>
        <div class="wf"><dt>Needs you here</dt><dd>{needs || "Nothing"}</dd></div>
      </dl>
      <dl class="form runfacts">
        {p.reason && <><dt>Assessment</dt><dd>{p.reason}</dd></>}
        {stalled && p.action && <><dt>Coordinator</dt><dd>{p.action}</dd></>}
        {latest && <><dt>Last report</dt><dd>{latest.id} · {capital(latest.progress)}{latest.claimed && " (landing unconfirmed)"} · {latest.text}</dd></>}
        {!closed && latest?.remaining && <><dt>Remaining</dt><dd>{latest.remaining}</dd></>}
        {!closed && latest?.next && <><dt>Proposed next</dt><dd>{latest.next}</dd></>}
        {best && <><dt>Best result</dt><dd>{best.id}{best.commit && <> · <code title={best.commit}>{best.commit.slice(0, 10)}</code></>}{latest?.id !== best.id && " · " + best.text}</dd></>}
      </dl>
      {rail && <div class="detailGroup"><Row label="Attempts" value={p.attempts + " · " + p.landed + " landed"} href={href} /></div>}
    </Section>
  );
}

/**
 * Whether the Feature's passes keep making Tasks or come to none, in his words: growing, or converging to zero.
 * Read from the Tasks each landed pass made, oldest first.
 */
export function convergenceWords(passes: PassFigure[], open: number): string {
  const made = passes.filter((pass) => pass.landed_ms !== null).map((pass) => pass.tasks_made);
  const last = made[made.length - 1];
  if (last === undefined) return "No pass has landed yet.";
  const before = made[made.length - 2];
  const still = open > 0 ? " " + count(open, "Task is", "Tasks are") + " still open." : "";
  // Passes that land and leave as many Tasks open as the pass before left hold where they were.
  const left = passes.filter((pass) => pass.landed_ms !== null).map((pass) => pass.tasks_left ?? null);
  const [leftBefore, leftLast] = [left[left.length - 2] ?? null, left[left.length - 1] ?? null];
  const grows = before !== undefined && last > 0 && last >= before;
  if (!grows && open > 0 && leftBefore !== null && leftLast !== null && leftLast > 0 && leftLast >= leftBefore) return "Not converging: the last two passes left " + leftBefore + ", then " + leftLast + " open." + still;
  if (before === undefined) return (last === 0 ? "One pass has landed, and it made no Task." : "One pass has landed: it made " + count(last, "Task", "Tasks") + ".") + still;
  if (last === 0) return "Converged to zero: the last pass made no Task." + still;
  if (last < before) return "Converging: the last pass made " + last + ", down from " + before + "." + still;
  if (last === before) return "Not converging: the last two passes each made " + last + "." + still;
  return "Growing: the last pass made " + last + ", up from " + before + "." + still;
}

function AttemptList({ page, zone, route }: { page: FeaturePage; zone: string; route: Route }) {
  const open = openPass(page);
  const id = new URLSearchParams(route.address.split("?")[1]).get("attempt");
  const selected = page.passes.find(pass => pass.id === id);
  const result = (pass: PassFigure) => pass.result ?? (pass.landed_ms !== null ? "landed" : open?.id === pass.id ? "active" : "unlanded");
  if (!selected) return <div class="detailGroup">
    {page.passes.map(pass => <Row key={pass.id} label={pass.id + " · " + result(pass)}
      note={stampOf(pass.launched_ms, zone)} href={railHref(route.address, "attempts") + "&attempt=" + encodeURIComponent(pass.id)} />)}
  </div>;
  const { progress, review } = selected;
  return <>
    <h1>{selected.id} · {result(selected)}</h1>
    <dl class="form runfacts">
      <dt>Started</dt><dd>{stampOf(selected.launched_ms, zone)}</dd>
      {selected.landed_ms !== null && <><dt>Landed</dt><dd>{stampOf(selected.landed_ms, zone)}</dd></>}
      <dt>Tasks remaining</dt><dd>{selected.tasks_left ?? (open?.id === id ? page.thing.tasks_open : "—")}</dd>
      <dt>Tasks made</dt><dd>{selected.tasks_made} · {selected.tasks_open} open</dd>
      {progress && <>
        <dt>Progress · {capital(progress.progress)}</dt><dd>{progress.text}</dd>
        {progress.remaining && <><dt>Remaining</dt><dd>{progress.remaining}</dd></>}
        {progress.approach && <><dt>Approach</dt><dd>{progress.approach}</dd></>}
        {progress.next && <><dt>Proposed next</dt><dd>{progress.next}</dd></>}
        <dt>Reference</dt><dd>{passReference(progress)}</dd>
      </>}
      {review && <><dt>Review · {review.judgment} {review.ask}</dt><dd>{review.text}</dd></>}
      {!selected.run_href && selected.run && <><dt>Run</dt><dd>{selected.run}</dd></>}
    </dl>
    {selected.run_href && <div class="detailGroup"><Row label={selected.run ?? "Run"} icon="runs" href={selected.run_href} /></div>}
  </>;
}

/** The passes over the Feature, oldest first: when each was, how it ended, and the Tasks it made. */
function Passes(props: { page: FeaturePage; zone: string }) {
  const open = openPass(props.page);
  return (
    <table class="passes">
      <thead>
        <tr>
          <th>Attempt</th>
          <th>Run</th>
          <th>Started</th>
          <th>Result</th>
          <th class="n">Tasks remaining</th>
          <th class="n">Tasks it made</th>
          <th class="n">Of those, still open</th>
        </tr>
      </thead>
      <tbody>
        {props.page.passes.map((pass) => (
          <tr key={pass.id}>
            <td data-name="Attempt" class="id">{pass.id}</td>
            <td data-name="Run">{pass.run_href ? <a href={pass.run_href}>{pass.run}</a> : pass.run ?? "—"}</td>
            <td data-name="Started" class="q">{stampOf(pass.launched_ms, props.zone)}</td>
            <td data-name="Result">
              {pass.result ?? (pass.landed_ms !== null ? "landed" : open?.id === pass.id ? "active" : "unlanded")}
              {pass.landed_ms !== null && " · " + stampOf(pass.landed_ms, props.zone)}
              {pass.progress && <details>
                <summary>Progress · {capital(pass.progress.progress)}</summary>
                <p>{pass.progress.text}</p>
                {pass.progress.remaining && <p>Remaining · {pass.progress.remaining}</p>}
                {pass.progress.approach && <p>Approach · {pass.progress.approach}</p>}
                {pass.progress.next && <p>Proposed next · {pass.progress.next}</p>}
                <p class="fine">{passReference(pass.progress)}</p>
              </details>}
              {pass.review && <details>
                <summary>Review · {pass.review.judgment} {pass.review.ask}</summary>
                {pass.review.text}
              </details>}
            </td>
            <td data-name="Tasks remaining" class="n">{pass.tasks_left ?? (open?.id === pass.id ? props.page.thing.tasks_open : "—")}</td>
            <td data-name="Tasks made" class="n">{pass.tasks_made}</td>
            <td data-name="Open" class="n">{pass.tasks_open}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/**
 * A Feature the agents parked is set building again at one press: Provost then starts a session for it by itself.
 * The kernel's refusal is said beside the button.
 */
export function BuildAgain(props: { product: string; feature: string; line: number | null; again: () => void }) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  async function press(): Promise<void> {
    setBusy(true);
    setFailure(null);
    try {
      const body: Record<string, unknown> = { product: props.product, thing: props.feature, state: "building" };
      if (props.line !== null) body.line = props.line;
      await change<object>("change", body);
      props.again();
    } catch (failed) {
      setFailure(failed instanceof Error ? failed.message : String(failed));
    } finally {
      setBusy(false);
    }
  }
  return (
    <p class="atwork parked">
      <b>Parked</b>
      <span>Work on this Feature has stopped. Check its open Tasks for details.</span>
      <button class="go ready" type="button" disabled={busy} onClick={() => void press()} title="Set this Feature building again; Provost starts a session for it">
        Set it building again
      </button>
      {failure !== null && (
        <span class="err" role="alert">
          {failure}
        </span>
      )}
    </p>
  );
}

function View(props: PageProps<At>) {
  const { frame, page } = props.data;
  const tab = tabOf(props.route.address, TABS);
  const thing = page.thing;
  const product = frame.banner?.product ?? null;
  const locked = frame.banner?.record.read_only ?? false;
  const label = frame.banner?.pace.label ?? "loop";
  const open = thing.tasks_open;
  const closed = page.tasks.length - page.tasks.filter((row) => row.open).length;
  // With a variation of this Feature in view: what the variation itself did comes first.
  const variation = ownInView(page.lines);
  const own = page.tasks.filter((row) => row.own === true);
  const began = page.tasks.filter((row) => row.own !== true);
  const fromWords = variation === null || variation.made_from === null || variation.made_from.main ? "the main line" : "the line it was made from";
  const add = useNew({ line: lineOf(props.route), product: product?.id ?? null, productName: product?.name ?? "", kind: "task", parent: { features: [thing.id] }, locked: locked || thing.status === "dropped", again: props.again });
  // Parked, and his to set building again: that is said on the Feature tab, in place of who is at work on it.
  const parked = thing.status === "parked" && product !== null && !locked;
  const { rail, view, panel, root, spec } = useRecordRail(props);
  if (panel) return view === "actions" && parked && product
    ? <>{panel}<div class="detailActions"><BuildAgain product={product.id} feature={thing.id} line={lineOf(props.route)} again={props.again} /></div></>
    : panel;
  if (view === "progress" && !page.progress?.attempts) return <>
    <h1>Progress</h1>
    <p class="detailContext">No progress reported for {thing.name} on this line.</p>
  </>;
  if (view === "attempts" && new URLSearchParams(props.route.address.split("?")[1]).has("attempt"))
    return <AttemptList page={page} zone={frame.zone} route={props.route} />;
  if (rail && !spec && tab === "feature" && !view) {
    return <RecordMenu {...props} status={capital(thing.status) + " · " + CHECK[thing.check]}>
      <div class="detailGroup">
        {page.progress && page.progress.attempts > 0 && <Row label="Progress" icon="activity" href={railHref(root,"progress")} />}
        <Row label="Verification" icon="target" href={railHref(root,"checks")} value={page.checks.length} />
        <Row label="Tasks" icon="tasks" href={productTab(root,"tasks")} value={open ? open + " open" : page.tasks.length} />
        <Row label="Attempts" icon="clock" href={railHref(root,"attempts")} value={page.passes.length} />
      </div>
      {(page.outcome || page.release) && <div class="detailGroup">
        {page.outcome && <Row label={page.outcome.name} note="Outcome" value={page.outcome.id} href={page.outcome.href} />}
        {page.release && <Row label={page.release.name} note="Release" value={page.release.id} href={page.release.href} />}
      </div>}
    </RecordMenu>;
  }
  return (
    <>
      {!rail && <Head
        right={page.control && product ? <WorkControl key={page.thing.id} control={page.control} product={product.id} thing={page.thing.id} line={lineOf(props.route)} locked={locked} again={props.again} /> : undefined}
        name={thing.name} tag={<LineTag line={ownInView(page.lines)} />} one={<>{capital(thing.status) + ", since " + stampOf(thing.since_ms, frame.zone) + " · " + CHECK[thing.check] + "."}
          {thing.attempts && <> · <a href={tabHref(thing.href, "runs", "feature") + "#attempts"}>
            Attempts · {thing.attempts.day} in 24h · {thing.attempts.week} in 7d · {thing.attempts.month} in 30d
          </a></>}
        </>}
      >
        <Sources {...props} />
      </Head>}
      {tab === "feature" && (
        <>
          {(!rail || spec) && parked && product !== null && (
            <Section page="feature" name="parked" id={PARKED} title="Parked" fact="nothing starts it again by itself" loud>
              <BuildAgain product={product.id} feature={thing.id} line={lineOf(props.route)} again={props.again} />
            </Section>
          )}
          {(spec || !rail || view === "progress") && page.progress && page.progress.attempts > 0 && <Progress progress={page.progress} href={rail ? railHref(root, "attempts") : tabHref(thing.href, "runs", "feature") + "#attempts"} zone={frame.zone} now={frame.now_ms} needs={thing.needs} />}
          {(spec || !rail || view === "checks") && <Section page="feature" name="checks" id={CHECKS} title="Verification" fact={checksFact(page.checks)} loud={page.checks.some((row) => !row.passed)}>
            {page.checks.length === 0 ? <p class="fine">No check has run on it yet.</p> : <CheckList rows={page.checks} zone={frame.zone} />}
          </Section>}
          {(!rail || view === "document") && product !== null && <DocSection page="feature" name="document" title="Specification" product={product.id} doc={page.doc} line={lineOf(props.route)} zone={frame.zone} edit={!locked} again={props.again} />}
        </>
      )}
      {(spec || tab === "tasks") && (
        <Section
          page="feature"
          name="tasks"
          title="Tasks"
          fact={page.tasks.length === 0 ? "none yet" : (variation !== null ? own.length + " of its own, and the " + began.length + " it began with \u00b7 " : "") + open + " open, " + closed + " finished or dropped"}
          right={rail ? undefined : add.button}
        >
          {!rail && add.form}
          {open > 0 && thing.status !== "done" && <p class="fine stands doneonly">It is done only when none is open.</p>}
          {page.tasks.length > 0 &&
            (variation !== null ? (
              <TaskTable rows={own} began={{ rows: began, words: "And the " + began.length + " it began with, from " + fromWords + ":" }} label={label} by={thing.id} />
            ) : (
              <TaskTable rows={page.tasks} label={label} by={thing.id} />
            ))}
          {rail && <NewAction {...add} />}
        </Section>
      )}
      {(spec || tab === "runs" || view === "attempts") && (
        <>
          {!spec && view !== "attempts" && product !== null && (
            <Section page="feature" name="runs" title="Runs" fact={atWorkFact(page, label, frame.zone)}>
              <RunsCard bare product={product.id} line={lineOf(props.route)} thing={thing.id} stamp={props.data} now={frame.now_ms} zone={frame.zone} again={props.again} />
            </Section>
          )}
          {(spec || !rail || view === "attempts") && <Section page="feature" name="passes" id="attempts" title="Attempts" fact={page.progress ? progressTitle(page.progress) : passesFact(page.passes)}>
            {(!page.progress || page.passes.length === 0 || page.progress.reason) && <p class="fine stands converge">
              {page.passes.length === 0 ? "No agent has taken it yet." : page.progress?.reason ?? convergenceWords(page.passes, open)}
            </p>}
            {page.passes.length > 0 && (rail ? <AttemptList page={page} zone={frame.zone} route={props.route} /> : <Passes page={page} zone={frame.zone} />)}
          </Section>}
        </>
      )}
    </>
  );
}

/** Actions for this Feature and its related records. */
function menu(data: At, route: Route, at: MenuAt) {
  const { frame, page } = data;
  const thing = page.thing;
  const product = frame.banner?.product ?? null;
  return (
    <>
      <HereLinks frame={frame} needs={thing.needs} thing={thing.id} close={at.close} />
      {product !== null && (
          <SeeOnDev product={product.id} line={lineOf(route)} dev={frame.dev} view={frame.in_view} quiet done={at.close} />
      )}
    </>
  );
}

/** Where Zoom in goes: the first Task, as it was; on the Runs tab, the run at work on it, if one is. */
function first(data: At, route?: Route): string | null {
  if (route && tabOf(route.address, TABS) === "runs") return data.page.runs[0]?.href ?? null;
  const task = data.page.tasks[0];
  return task ? taskHref(task.href, data.page.thing.id) : null;
}

export const page: PageDef<At> = {
  read: (route) => read<At>("place", { product: route.product, thing: route.thing, line: lineOf(route) }),
  frame: (data) => data.frame,
  first,
  menu,
  nav: (data): NavDef => ({
    tabs: [
      { key: "feature", label: "Feature" },
      { key: "tasks", label: "Tasks" },
      // How many agents are at work on it now: who is at work is said on that tab.
      { key: "runs", label: "Runs", count: data.page.runs.length > 0 ? data.page.runs.length : null },
    ],
    lines: { lines: data.page.lines, of: data.page.thing.id },
  }),
  View,
};
