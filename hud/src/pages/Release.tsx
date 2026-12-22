import { RecordMenu, useRecordRail } from "../frame/RecordRail";
import { DetailRow as Row } from "../frame/DetailRow";
import { readMeasures } from "./Measures";
import { railHref, railView } from "../frame/detailLinks";
import { Sources } from "../parts/Sources";
import { WorkControl } from "../parts/work";
import { read } from "../api";
import type { PlaceAt, ReleaseRow, Velocity } from "../api";
import { lineOf } from "../frame/page";
import type { MenuAt, NavDef, PageDef, PageProps } from "../frame/page";
import { approx, dayOf, money, stampOf, standingWords, term, velocityFigure } from "../format";
import { Approx, tilded } from "../parts/Approx";
import { BUDGET, BudgetAndDates, budgetHref, budgetWords, datesWords, reached } from "../parts/Budget";
import { DocSection } from "../parts/Doc";
import { Head, HereLinks, tabOf } from "../parts/head";
import { Section } from "../parts/Section";
import { NewAction, useNew } from "../parts/NewThing";
import { FeatureTable, ofWords } from "../parts/rows";
import { RunsCard } from "../parts/runs";
import { productTab, type Route } from "../router";

// The form "Budget and dates" and its reading of an amount are a shared part now; Configure still asks for it here.

type At = PlaceAt<"release">;

/** The tabs of a Release, the first first. */
const TABS = ["release", "features", "runs"] as const;

/** A count of days, to two places at most: "11.05", "20". */
function days(value: number): string {
  return String(Number(value.toFixed(2)));
}

function kindOf(row: ReleaseRow, zone: string): string {
  if (row.current) return "Release · current";
  if (row.state === "met") return "Release · met" + (row.met_ms !== null ? " " + stampOf(row.met_ms, zone).slice(0, 5) : "");
  if (row.state === "dropped") return "Release · dropped";
  if (row.starts === null || row.due === null) return "Release · undated";
  return "Release";
}

/** Where it stands, as small figures: how much is done, what it has spent, and whether it is met. */
function Stands(props: { row: ReleaseRow; zone: string }) {
  const row = props.row;
  return (
    <dl class="figs stands">
      <div>
        <dt>Features done</dt>
        <dd>{ofWords(row.features_done, row.features_total)}</dd>
      </div>
      {row.spent_cents !== null && (
        <div>
          <dt>{row.state === "met" ? "Spent when it was met" : "Spent since it began"}</dt>
          <dd>{money(row.spent_cents)}</dd>
        </div>
      )}
      <div>
        <dt>It is</dt>
        <dd>{row.state === "met" ? (row.met_ms !== null ? "met " + stampOf(row.met_ms, props.zone) : "met") : row.state === "dropped" ? "dropped" : "open"}</dd>
      </div>
    </dl>
  );
}

/** The cost term's own figures, as given: what is spent, the cap, and what was already spent when it began. */
function costWords(cost: NonNullable<Velocity["cost"]>): string {
  const start = cost.spent_at_start_cents > 0 ? ", " + money(cost.spent_at_start_cents) + " of it before it began" : "";
  return money(cost.spent_cents) + " spent, budget " + money(cost.cap_cents) + start;
}

/** The one short fact of "Velocity": the figure, "~" where part of it is an estimate, and where that stands. */
function velocityFact(v: Velocity, why: string | null | undefined) {
  const figure = velocityFigure(v.value, v.standing);
  if (figure === null) return "no figures yet";
  return (
    <>
      {figure}
      {v.approx && <Approx why={why} />} &middot; {v.standing === "completion" ? "Features complete" : standingWords(v.standing)}
      {v.frozen ? ", as it stood when met" : ""}
    </>
  );
}

/** The one short fact of the Features tab: how many, how many done, and when they are due. */
function featuresFact(row: ReleaseRow, count: number): string {
  const said = [String(count), row.features_done + " done"];
  if (row.state === "open" && row.due !== null) said.push("due " + dayOf(row.due));
  return said.join(" \u00b7 ");
}

/** The Release's own Velocity, term by term. */
function Terms(props: { velocity: Velocity }) {
  const v = props.velocity;
  const figure = velocityFigure(v.value, v.standing);
  const q = v.quality;
  const metric = v.standing === "completion" ? "Features complete" : "Velocity: " + standingWords(v.standing);
  return (
    <div class="facts">
      <div class="cap2">
        <b>{v.of.id}</b>its Velocity
      </div>
      <div>
        <b>{figure === null ? "no figures yet" : tilded(approx(figure, v.approx))}</b>
        {figure === null ? "Velocity" : metric + (v.frozen ? ", as it stood when met" : "")}
      </div>
      <div>
        <b>{v.time === null ? "none" : term(v.time.value)}</b>
        {v.time === null ? "time used: it has no dates" : "time used: " + days(v.time.days_gone) + " of " + days(v.time.days_total) + " days"}
      </div>
      <div>
        <b>{v.cost === null ? "none" : tilded(approx(term(v.cost.value), v.cost.approx))}</b>
        {v.cost === null ? "cost used: it has no budget" : "cost used: " + costWords(v.cost)}
      </div>
      <div>
        <b>{term(v.scope.value)}</b>scope done: {ofWords(v.scope.done, v.scope.of)}
      </div>
      <div>
        <b>{q.measured ? term(q.value) : "not measured"}</b>
        {q.measured
          ? "quality: correctness " + term(q.correctness.value) + " × speed " + (q.speed.measured ? term(q.speed.value) : "not measured")
          : "quality: counted as 1"}
      </div>
    </div>
  );
}

function View(props: PageProps<At>) {
  const { frame, page } = props.data;
  const tab = tabOf(props.route.address, TABS);
  const product = frame.banner?.product ?? null;
  const locked = frame.banner?.record.read_only ?? false;
  // The Release's own Velocity is the page's; the banner carries the Product's on every page.
  const own = page.velocity ?? null;
  const reason = tab === "release" && page.thing.state === "open" ? page.open_reason?.trim() : undefined;
  // A Feature is made in a Release that is still open; one that is met or dropped takes no more.
  const add = useNew({ line: lineOf(props.route), product: product?.id ?? null, productName: product?.name ?? "", kind: "feature", parent: { release: page.thing.id }, locked: locked || page.thing.state !== "open", again: props.again });
  const { rail, view, panel, root, spec } = useRecordRail(props);
  if (panel) return panel;
  if (view === "velocity" && !own) return <>
    <h1>Velocity</h1>
    <p class="detailContext">No velocity recorded for {page.thing.name} on this line.</p>
  </>;
  if (rail && !spec && tab === "release" && !view) {
    return <RecordMenu {...props} status={kindOf(page.thing, frame.zone)}>
      {reason && <p class="detailContext">{reason}</p>}
      <div class="detailGroup">
        <Row label="Features" icon="features" href={productTab(root, "features")} value={page.thing.features_done + "/" + page.thing.features_total} />
        <Row label="Budget and dates" icon="clock" href={railHref(root,"budget")} />
        {own && <Row label="Velocity" icon="activity" href={railHref(root,"velocity")} />}
      </div>
    </RecordMenu>;
  }
  return (
    <>
      {!rail && <Head
        right={page.control && product ? <WorkControl key={page.thing.id} control={page.control} product={product.id} thing={page.thing.id} line={lineOf(props.route)} locked={locked} again={props.again} /> : undefined}
        kind={kindOf(page.thing, frame.zone)} id={page.thing.id} name={page.thing.name} one={reason || undefined}
      >
        <Sources {...props} />
      </Head>}
      {tab === "release" && (
        <>
          {(spec || !rail || view === "budget") && product !== null && (
            <Section page="release" name="budget" id={BUDGET} title="Budget and dates" fact={<>{/* only the budget is trouble when it is reached: the dates beside it stay quiet */}<span class={reached(page.thing) ? "loudpart" : undefined}>{budgetWords(page.thing)}{reached(page.thing) && ", reached"}</span> &middot; {datesWords(page.thing)}{page.thing.starts === null && page.thing.due === null && <span title="With no dates it stands outside the Product's figures">, outside the figures</span>}</>}>
              <Stands row={page.thing} zone={frame.zone} />
              <BudgetAndDates bare route={props.route} product={product.id} row={page.thing} locked={locked} again={props.again} />
            </Section>
          )}
          {(spec || !rail || view === "velocity") && own !== null && (
            <Section page="release" name="velocity" title="Velocity" fact={velocityFact(own, frame.banner?.approx_why)}>
              <Terms velocity={own} />
            </Section>
          )}
          {(!rail || view === "document") && product !== null && <DocSection page="release" name="document" title={rail ? "Specification" : "Its document"} product={product.id} doc={page.doc} line={lineOf(props.route)} zone={frame.zone} edit={!locked} again={props.again} />}
        </>
      )}
      {(spec || tab === "features") && (
        <Section page="release" name="features" title="Features" fact={featuresFact(page.thing, page.features.length)} right={rail ? undefined : add.button}>
          {!rail && add.form}
          {page.features.length === 0 ? (
            <p class="fine">This Release has no Feature yet.</p>
          ) : (
            <FeatureTable rows={page.features} show={{ outcome: true, work: product ? { product: product.id, line: lineOf(props.route), locked, again: props.again } : undefined }} zone={frame.zone} needsHref={frame.banner?.needs.href ?? null} />
          )}
          {rail && <NewAction {...add} />}
        </Section>
      )}
      {tab === "runs" && product !== null && (
        <Section page="release" name="runs" title="Runs" fact={"of " + page.thing.id + ", newest first"}>
          <RunsCard bare product={product.id} line={lineOf(props.route)} thing={page.thing.id} stamp={props.data} now={frame.now_ms} zone={frame.zone} again={props.again} />
        </Section>
      )}
    </>
  );
}

/** Actions for this Release and its related records. */
function menu(data: At, route: Route, at: MenuAt) {
  const { frame, page } = data;
  const banner = frame.banner;
  return (
    <>
      <HereLinks frame={frame} needs={page.thing.needs} thing={page.thing.id} close={at.close} />
      {banner !== null && page.thing.state === "open" && !banner.record.read_only && (
        <a class="budget-here" href={budgetHref(route.address)} title="When this Release starts, when it is due and what it may cost: yours to give" onClick={at.close}>
          <b>Budget and dates</b>
        </a>
      )}
    </>
  );
}

export const page: PageDef<At> = {
  read: async (route) => {
    const place = await read<At>("place", { product: route.product, thing: route.thing, line: lineOf(route) });
    if (railView(route) !== "velocity" || place.page.velocity) return place;
    // Some versions only include the Release figure in Product measures.
    const measures = await readMeasures(route);
    const velocity = measures.velocities.find(v => v.of.kind === "release" && v.of.id === place.page.thing.id);
    return velocity ? { ...place, page: { ...place.page, velocity } } : place;
  },
  frame: (data) => data.frame,
  // The Runs tab lists no thing one stop down: its rows are runs, read by the card itself.
  first: (data, route) => (route && tabOf(route.address, TABS) === "runs" ? null : (data.page.features[0]?.href ?? null)),
  menu,
  nav: (): NavDef => ({
    tabs: [
      { key: "release", label: "Release" },
      { key: "features", label: "Features" },
      { key: "runs", label: "Runs" },
    ],
  }),
  View,
};
