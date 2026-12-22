// The measures, closer: Velocity term by term, Pace loop by loop, the estimate and what it rests on.
// Every figure is the kernel's; this page only puts them into words and drawings.

import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { useContext } from "preact/hooks";
import { read } from "../api";
import { pageUnder, productTab, withLine } from "../router";
import { railHref } from "../frame/detailLinks";
import type { Estimate, LoopFigure, Measures, Pace, Velocity } from "../api";
import { lineName, lineOf } from "../frame/page";
import { approx, countWord, dayOf, estimateWords, money, releaseBudgetWords, signed, stampOf, standingWords, term, velocityFigure } from "../format";
import { Bars, Sparkline } from "../parts/charts";
import { Approx, tilded } from "../parts/Approx";
import { Section } from "../parts/Section";
import type { Route } from "../router";
import { FeatureTable } from "../parts/rows";
import "./figures.css";
import "../parts/docs.css";
import "./sections-c.css";

/** A count that may carry a part of a day or of a Feature: at most two decimals, none where there are none. */
export function plain(value: number): string {
  return String(Number(value.toFixed(2)));
}

function qualityWords(q: Velocity["quality"]): string {
  const correctness = q.correctness.measured ? term(q.correctness.value) : "not measured";
  const speed = q.speed.measured ? term(q.speed.value) : "not measured";
  return "correctness " + correctness + " × speed " + speed;
}

/** One row of the table: the Product's Velocity, or a Release's, term by term. */
function VelocityRow(props: { velocity: Velocity; href: string | null; whose?: string | null }) {
  const v = props.velocity;
  const figure = velocityFigure(v.value, v.standing);
  const name = v.of.kind === "product" ? v.of.name : v.of.id + " " + v.of.name;
  return (
    <tr>
      <td data-name="Name" class="id">
        {props.href !== null ? <a href={props.href}>{name}</a> : name}
        {v.frozen && <small>as it stood when met</small>}
      </td>
      <td data-name="Time used" class="time">
        {v.time === null ? (
          <b class="no">no dates</b>
        ) : (
          <>
            <b>{term(v.time.value)}</b>
            <small>
              {plain(v.time.days_gone)} of {plain(v.time.days_total)} days
            </small>
          </>
        )}
      </td>
      <td data-name="Cost used" class="cost">
        {v.cost === null ? (
          <b class="no">no cap</b>
        ) : (
          <>
            <b>{tilded(approx(term(v.cost.value), v.cost.approx))}</b>
            <small>
              {money(v.cost.spent_cents)} of {money(v.cost.cap_cents)}
              {props.whose != null && " (" + props.whose + ")"}
            </small>
            {v.cost.spent_at_start_cents > 0 && <small>{money(v.cost.spent_at_start_cents)} spent before it began</small>}
          </>
        )}
      </td>
      <td data-name="Scope done" class="scope">
        <b>{term(v.scope.value)}</b>
        <small>
          {v.scope.done} of {v.scope.of}
        </small>
      </td>
      <td data-name="Quality" class="quality">
        {v.quality.measured ? (
          <>
            <b>{term(v.quality.value)}</b>
            <small>{qualityWords(v.quality)}</small>
          </>
        ) : (
          <>
            <b class="no">not measured</b>
            <small>counted as 1</small>
          </>
        )}
      </td>
      <td data-name="Velocity" class="velocity">
        {figure === null ? (
          <b class="no">no figures yet</b>
        ) : (
          <>
            <b>{tilded(approx(figure, v.approx))}</b>
            <small>{standingWords(v.standing)}</small>
          </>
        )}
      </td>
    </tr>
  );
}

/** How fast it runs, kind by kind, as the kernel counted it for one Velocity. */
function SpeedRows(props: { velocity: Velocity }) {
  const kinds = props.velocity.quality.speed.kinds;
  if (kinds.length === 0) return null;
  return (
    <table class="mt num speed">
      <thead>
        <tr>
          <th>Speed check</th>
          <th class="n">Passed</th>
          <th class="n">Of</th>
          <th class="n">Value</th>
        </tr>
      </thead>
      <tbody>
        {kinds.map((kind) => (
          <tr key={kind.kind}>
            <td>{kind.kind}</td>
            <td class="n">{kind.passed}</td>
            <td class="n">{kind.of}</td>
            <td class="n">{kind.counted === false ? "not counted" : term(kind.value)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** The one plain line under the bars. */
export function paceLine(pace: Pace): string {
  const last = pace.last;
  if (last === null) return "No " + pace.label + " has landed yet.";
  // Whether an earlier pass over the same Feature is among those shown: only then is "fewer" or "more" said.
  const before = last.feature != null && pace.loops.some((loop) => loop.id !== last.id && loop.line === last.line && loop.feature === last.feature && loop.landed_ms <= last.landed_ms);
  const within = pace.loops.filter((loop) => loop.within).length;
  const shown = pace.loops.length;
  const withinWords =
    shown === 1
      ? within === 1
        ? "It was within " + Math.round(pace.standard_minutes) + "."
        : "It was over " + Math.round(pace.standard_minutes) + "."
      : countWord(within) + " of the " + (countWord(shown).toLowerCase()) + " " + (within === 1 ? "was" : "were") + " within " + Math.round(pace.standard_minutes) + ".";
  return (
    "The last " + pace.label + ", " + last.id + ", took " + Math.round(last.minutes) + " minutes" +
    (last.gap_minutes ? " (" + (last.gap_estimated ? "about " : "") + Math.round(last.gap_minutes) + " minutes of system downtime excluded)" : "") +
    (last.waited_minutes > 0 ? " (" + Math.round(last.waited_minutes) + " more were spent waiting on you)" : "") +
    (last.claimed ? ", its landing claimed and not yet seen" : "") +
    ". " + withinWords +
    " It made " + (last.tasks_made === 1 ? "1 Task" : last.tasks_made + " Tasks") + (last.feature != null ? " on " + last.feature : "") +
    (before ? ", " + (last.convergence < 0 ? -last.convergence + " fewer than" : last.convergence > 0 ? last.convergence + " more than" : "as many as") + " the " + pace.label + " before it there." : ".")
  );
}

function LoopRows(props: { loops: LoopFigure[]; label: string; zone: string }) {
  const lastAt = props.loops.length - 1;
  const gaps = props.loops.some(loop => loop.gap_minutes);
  return (
    <table class="mt num loops">
      <thead>
        <tr>
          <th>{props.label}</th>
          <th>Launched</th>
          <th>Landed</th>
          <th class="n">Minutes</th>
          {gaps && <th class="n">System downtime</th>}
          <th class="n">Waiting on you</th>
          <th>Feature</th>
          <th class="n">Tasks it made</th>
          <th class="n">Against the one before</th>
        </tr>
      </thead>
      <tbody>
        {props.loops.map((loop, i) => (
          <tr key={loop.id} class={i === lastAt ? "cur" : undefined}>
            <td data-name="Loop" class="id">{loop.id}</td>
            <td data-name="Launched" class="q">{stampOf(loop.launched_ms, props.zone)}</td>
            <td data-name="Landed" class="q">
              {stampOf(loop.landed_ms, props.zone)}
              {loop.claimed && " ~ claimed"}
            </td>
            <td data-name="Minutes" class="n">{loop.within ? Math.round(loop.minutes) : <b>{Math.round(loop.minutes)}</b>}</td>
            {gaps && <td data-name="System downtime" class="n q">{loop.gap_estimated && "~"}{Math.round(loop.gap_minutes ?? 0)}</td>}
            <td data-name="Waiting on you" class="n q">{Math.round(loop.waited_minutes)}</td>
            <td data-name="Feature" class="q">{loop.feature ?? ""}</td>
            <td data-name="Tasks made" class="n">{loop.tasks_made}</td>
            <td data-name="Change" class="n">{signed(loop.convergence)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function features(count: number): string {
  return count === 1 ? "1 Feature" : plain(count) + " Features";
}

/** The date, or why there is none, in the words the banner uses. */
function DateLine(props: { estimate: Estimate }) {
  const e = props.estimate;
  const words = estimateWords(e);
  if (words.figure !== null) {
    return (
      <>
        <b>{tilded(approx(words.figure, words.approx))}</b>: a rate, not a date.
      </>
    );
  }
  if (e.reason === "no_dated_release") return <>no figures yet: no Release has both its dates.</>;
  return <>{words.words}</>;
}

function EstimateCard(props: { data: Measures; base: string }) {
  const rail = useContext(InDetailsRail);
  const e = props.data.estimate;
  const outside = props.data.outside;
  return (
    <div class={rail ? "msr est" : "card msr est"}>
      <dl class="form est">
        <dt>The date</dt>
        <dd class="date">
          <DateLine estimate={e} />
        </dd>
        <dt>Left</dt>
        <dd class="left">{e.left === 0 ? "All counted Features are complete." : features(e.left) + (e.left === 1 ? " is" : " are") + " not done."}</dd>
        <dt>Last three days</dt>
        <dd class="rate">
          {features(e.done_3d)} reached done and {e.regressed_3d} regressed: {plain(e.rate_per_day)} a day, net.
        </dd>
        <dt>Needed</dt>
        <dd class="needed">
          {e.due === null ? "There is no due date to finish by." : e.needed_per_day === null ? "Due " + dayOf(e.due) + "." : plain(e.needed_per_day) + " a day to finish by the due date, " + dayOf(e.due) + "."}
        </dd>
        {(!rail || !outside.length) && <>
          <dt>Outside it</dt>
          <dd class="outside">
            {outside.length === 0
              ? "Nothing: every Release has its dates."
              : outside.map((release) => (
                  <div key={release.id}>
                    <a href={release.href}>{release.id}</a> {release.name}: {features(release.features)} with no dates.
                  </div>
                ))}
          </dd>
        </>}
      </dl>
      {rail && outside.length > 0 && <>
        <h2>Releases without dates</h2>
        <nav class="detailGroup" aria-label="Releases without dates">
          {outside.map(release => <DetailRow key={release.id} label={release.name} note={release.id + " · " + features(release.features)}
            href={railHref(pageUnder(props.base, "r/" + release.id), "budget")} />)}
        </nav>
      </>}
    </div>
  );
}

/**
 * The kernel's one rule for a Product's variation that has landed no loop of its own: it has no figures yet, and the
 * banner of this same answer says so. This page then says it too. Where the read still carries figures, they are
 * those of the line it was made from, and are headed as that line's, never shown as the variation's own.
 */
export function noFiguresYet(data: Measures): { line: string; others: boolean } | null {
  const banner = data.frame.banner;
  if (banner === null || banner.of_line.main) return null;
  // The kernel's own word where it gives one.
  if (!(data.no_figures_yet ?? banner.no_figures_yet ?? (banner.velocity.value === null && banner.pace.last === null))) return null;
  const others = data.velocities.some((v) => v.value !== null) || data.pace.loops.length > 0 || data.estimate.date !== null;
  return { line: lineName(banner.of_line), others };
}

/** The measures, one to a tab of the Product: the banner's Velocity, Pace and estimate each open their own (item 273). */
export type Measure = "velocity" | "pace" | "estimate";

function VelocityCard(props: { data: Measures; base: string }) {
  const rail = useContext(InDetailsRail);
  const data = props.data;
  const rows = rail ? data.velocities.filter(v => v.of.kind === "product") : data.velocities;
  const releases = rail ? data.velocities.filter(v => v.of.kind === "release") : [];
  const frame = data.frame;
  const product = frame.banner?.product ?? null;
  const releaseHref = (v: Velocity) => (v.of.kind === "release" && product !== null ? pageUnder(product.href, "r/" + encodeURIComponent(v.of.id)) : null);
  // The Product's cost is counted against a Release's budget. Where the Product has one of its own too, the row
  // says whose it is: the one Release of this table that holds that budget.
  const own = frame.banner?.product_cap ?? null;
  const held = data.velocities.filter((v) => v.of.kind === "release" && v.cost !== null);
  const whose = (cap_cents: number) => (own !== null ? releaseBudgetWords(cap_cents, [...held.map((v) => ({ release: v.of.id, cap_cents: v.cost!.cap_cents })), frame.banner?.spent.nearest_cap ?? null]) : null);
  return (
    <div class={rail ? "msr velocity" : "card msr velocity"}>
      <p class="fine first formula">{data.velocities[0]?.standing==="completion"?"Completed Features divided by all active Features.":"max(time used, cost used) − scope done × quality. 0 is on plan. Below 0 is ahead."}</p>
      <div class="vg">
        {data.trend.length > 0 && (
          <span class="big">
            <Sparkline points={data.trend} width={400} height={110} />
          </span>
        )}
        {rows.length > 0 && <table class="tm num">
          <thead>
            <tr>
              <th></th>
              <th>Time used</th>
              <th>Cost used</th>
              <th>Scope done</th>
              <th>Quality</th>
              <th>Velocity</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((v) => (
              <VelocityRow key={v.of.kind + v.of.id} velocity={v} href={releaseHref(v)} whose={v.of.kind === "product" && v.cost !== null ? whose(v.cost.cap_cents) : null} />
            ))}
          </tbody>
        </table>}
      </div>
      {releases.length > 0 && <nav class="detailGroup" aria-label="Release velocity">
        {releases.map(v => {
          const figure = velocityFigure(v.value, v.standing);
          return <DetailRow key={v.of.id} label={v.of.name} value={figure ? approx(figure, v.approx) : "—"}
            note={v.of.id + " · " + (v.frozen ? "When met" : standingWords(v.standing))}
            href={railHref(pageUnder(props.base, "r/" + v.of.id), "velocity")} />;
        })}
      </nav>}
      <div class="rw">
        <p class="rh">Features counted toward scope and correctness.</p>
        {data.features.length === 0 ? (
          <p class="fine">No Feature is in a dated Release.</p>
        ) : (
          <FeatureTable rows={data.features} show={{ outcome: true, release: true }} zone={frame.zone} needsHref={frame.banner?.needs.href ?? null} />
        )}
        {data.velocities[0] !== undefined && data.velocities[0].quality.speed.kinds.length > 0 && (
          <>
            <p class="rh">The newest complete speed check of each kind: the rows behind speed. A kind marked "not counted" is not in it: the Product names the kinds that count.</p>
            <SpeedRows velocity={data.velocities[0]} />
          </>
        )}
      </div>
    </div>
  );
}

function PaceCard(props: { data: Measures; base: string; route?: Route }) {
  const rail = useContext(InDetailsRail);
  const { frame, pace } = props.data;
  const selected = new URLSearchParams(props.route?.address.split("?")[1]).get("loop");
  const loop = rail && pace.loops.find(row => row.id === selected);
  if (loop) return <>
    <h2>{loop.id}</h2>
    {loop.line && <p>Variation {loop.line}</p>}
    <dl class="form">
      <dt>Launched</dt><dd>{stampOf(loop.launched_ms, frame.zone)}</dd>
      <dt>Landed</dt><dd>{stampOf(loop.landed_ms, frame.zone)}{loop.claimed && " · Claimed"}</dd>
      <dt>Duration</dt><dd>{Math.round(loop.minutes)} min</dd>
      {!!loop.gap_minutes && <><dt>System downtime</dt><dd>{loop.gap_estimated && "About "}{Math.round(loop.gap_minutes)} min</dd></>}
      <dt>Waiting on you</dt><dd>{Math.round(loop.waited_minutes)} min</dd>
      <dt>Tasks made</dt><dd>{loop.tasks_made}</dd>
      <dt>Change</dt><dd>{signed(loop.convergence)}</dd>
    </dl>
    {loop.feature && <div class="detailGroup">
      <DetailRow label="Feature" value={loop.feature} href={pageUnder(withLine(props.base,{v:loop.line}), "f/" + loop.feature)} />
    </div>}
  </>;
  return (
    <div class={rail ? "msr pace" : "card msr pace"}>
      {rail && <p class="detailContext">{pace.loops.length} landed · {Math.round(pace.standard_minutes)} min standard</p>}
      {pace.loops.length > 0 && (
        <span class="big">
          <Bars loops={pace.loops} standard={pace.standard_minutes} width={400} height={110} />
        </span>
      )}
      <p class="fine">{paceLine(pace)}</p>
      {rail && pace.loops.length > 0 && <nav class="detailGroup" aria-label="Pace history">
        {[...pace.loops].reverse().map(row => <DetailRow key={row.id} label={row.id} value={Math.round(row.minutes) + " min"}
          note={[row.feature, row.line && "Variation " + row.line, stampOf(row.landed_ms, frame.zone)].filter(Boolean).join(" · ")}
          href={productTab(props.base, "pace") + "&loop=" + encodeURIComponent(row.id)} />)}
      </nav>}
      {!rail && pace.loops.length > 0 && (
        <div class="rw">
          <LoopRows loops={pace.loops} label={pace.label} zone={frame.zone} />
        </div>
      )}
    </div>
  );
}

/** One measure, as the Product's tab of that name draws it. */
export function MeasureTab(props: { data: Measures; tab: Measure; route?: Route }) {
  const rail = useContext(InDetailsRail);
  const data = props.data;
  const base = withLine(data.frame.banner?.product.href ?? "/p/" + encodeURIComponent(props.route?.product ?? ""), { v: props.route?.line });
  const none = noFiguresYet(data);
  const tab = props.tab;
  const pace = data.pace;
  const others = none !== null && none.others;
  // A line with no figures of its own yet: said first in the Section on view.
  const note = none !== null && (
    <p class="fine nofigures" role="status">
      <b>No figures yet for {none.line}:</b> it has landed no loop of its own since it began.
      {none.others && " What is below is the line it was made from, not " + none.line + "."}
    </p>
  );
  const content = <>
    {note}
    {tab === "velocity" && <VelocityCard data={data} base={base} />}
    {tab === "pace" && <PaceCard data={data} base={base} route={props.route} />}
    {tab === "estimate" && <EstimateCard data={data} base={base} />}
  </>;
  if (rail) return <>
    {tab === "velocity" && <p class="detailContext">{velocityFact(data)}</p>}
    {content}
  </>;
  const title = tab === "pace" ? "Pace" : tab === "estimate" ? "Estimate for completion"
    : others ? "Velocity · of the line it was made from" : "Velocity";
  const fact = tab === "velocity" ? velocityFact(data) : tab === "estimate" ? estimateFact(data)
    : (pace.loops.length === 0 ? "none landed yet" : "the last " + (pace.loops.length === 1 ? "one" : countWord(pace.loops.length).toLowerCase()) + " landed, in minutes") + "; your standard is " + Math.round(pace.standard_minutes);
  return <Section page="measures" name={tab} title={title} fact={fact}>{content}</Section>;
}

/** The one short fact of Velocity: the Product's figure and where it stands, of the Releases that have their dates. */
function velocityFact(data: Measures) {
  const v = data.velocities[0];
  const figure = v !== undefined ? velocityFigure(v.value, v.standing) : null;
  if (v === undefined || figure === null) return "no figures yet";
  return (
    <>
      {figure}
      {v.approx && <Approx why={data.frame.banner?.approx_why} />} &middot; {standingWords(v.standing)}
    </>
  );
}

/** The one short fact of the estimate: its date, or why there is none. */
function estimateFact(data: Measures) {
  const words = estimateWords(data.estimate);
  if (words.figure === null) return words.words;
  return (
    <>
      {words.figure}
      {words.approx && <Approx why="a rate, not a date" />}
      {words.words !== "" && <> &middot; {words.words}</>}
    </>
  );
}

/** The read behind the three tabs. */
export function readMeasures(route: Route): Promise<Measures> {
  return read<Measures>("measures", { product: route.product, line: lineOf(route) });
}
