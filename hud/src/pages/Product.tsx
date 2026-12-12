// The Product, one focus at a time, by its ten tabs: the Product itself (the variation in view, its budget, its
// vision, its other documents), its Outcomes, its Releases, all its Features, what runs for it, Deploy (where
// each of its three bars stands, what is on DEV, its variations' DEVs and its machines: parts/deploy.tsx), and the
// four the banner's cells open (item 273): Velocity, Pace, Estimate (pages/Measures.tsx) and Needs you (pages/Needs.tsx).
// The tabs and the variations are in the frame's navigation bar (`nav`); every part of a tab is a Section, the
// first open on arriving. What he can do at the place (See it on DEV, Open Claude Code here, Pause, Resume, Halt)
// is in the one Menu; where the work is stopped is the banner's mark, and in figures on the Runs tab.

import { ApiError, read } from "../api";
import type { Cost, Measures, Needs, OutcomeRow, PlaceAt, ProductMachine, ReleaseRow } from "../api";
import { lineOf } from "../frame/page";
import type { MenuAt, NavDef, PageDef, PageProps } from "../frame/page";
import { dayOf, money } from "../format";
import { OneMachine, REMOTE, bringWords, remoteHref } from "../parts/bring";
import { BUDGET, Budget, budgetFact } from "../parts/Budget";
import { DocSection } from "../parts/Doc";
import { OtherDocs, hasNoOtherPlace } from "../parts/Docs";
import { SeeOnDev } from "../parts/changes";
import { DeployTab, Machines } from "../parts/deploy";
import { Head, HereLinks, tabOf } from "../parts/head";
import { LineTag, ThisVariation, VariationsTag, hasThisVariation, ownInView } from "../parts/lines";
import { useNew } from "../parts/NewThing";
import { FeatureTable, compareOf, dateOf, ofWords } from "../parts/rows";
import { OpenClaude, SessionsCard, sessionsOf } from "../parts/OpenClaude";
import { RunsCard } from "../parts/runs";
import { Section } from "../parts/Section";
import { WORK } from "../frame/Mark";
import { WorkButtons, WorkStrip, workDot, workFact, workLoud } from "../parts/work";
import type { Route } from "../router";
import { MeasureTab, readMeasures } from "./Measures";
import { NeedsTab, readNeeds } from "./Needs";

/** The Product's page; on the Deploy tab, with the variations that are ready for him to check (by line). */
type At = PlaceAt<"product"> & {
  ready?: number[];
  /** Where an older Provost refused to say where the bars stand: its machines, as its cost figure gives them. */
  machines?: ProductMachine[];
  /** On the Velocity, Pace and Estimate tabs: the measures. */
  measures?: Measures;
  /** On the Needs you tab: the list. */
  needs?: Needs;
};

/** The route's name: what its Sections are remembered by. */
const PAGE = "product";

/** The tabs of a Product, the first first. */
const TABS = ["product", "outcomes", "releases", "features", "runs", "deploy", "velocity", "pace", "estimate", "needs"] as const;

const TEST: Record<OutcomeRow["test"], string> = { passed: "passed", failed: "failed", none: "none yet" };

/** What a list's "+ New" needs of the Product it is made in. */
interface Making {
  product: string;
  productName: string;
  locked: boolean;
  again: () => void;
}

function Outcomes(props: { rows: OutcomeRow[]; making: Making }) {
  // An Outcome with no Feature holds rules only: it is listed, and is not one of those to achieve.
  const counted = props.rows.filter((row) => row.features_total > 0);
  const achieved = counted.filter((row) => row.achieved).length;
  const add = useNew({ ...props.making, kind: "outcome" });
  return (
    <Section page={PAGE} name="outcomes" title="Outcomes" fact={ofWords(achieved, counted.length) + " achieved"} right={add.button} first>
      {add.form}
      {props.rows.length === 0 ? (
        <p class="fine">This Product has no Outcome yet.</p>
      ) : (
        <>
          <table id="outs">
            <thead>
              <tr>
                <th>Outcome</th>
                <th></th>
                <th class="n">Features done</th>
                <th class="xl">Test</th>
                <th class="ch"></th>
              </tr>
            </thead>
            <tbody>
              {props.rows.map((row) => (
                <tr key={row.id} class="lk">
                  <td class="id">
                    <span class={row.achieved ? "st done" : "st"} title={row.achieved ? "achieved" : "not achieved yet"}></span>
                    <a href={row.href}>{row.id}</a>
                  </td>
                  <td>
                    {row.name} <VariationsTag count={row.variations} href={compareOf(row.href, row.id)} />
                  </td>
                  <td class="n">{ofWords(row.features_done, row.features_total)}</td>
                  <td class="q xl">{TEST[row.test]}</td>
                  <td class="ch">&rsaquo;</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p class="fine">
            <span class="st done"></span>achieved: every Feature done and each acceptance test passed. One with no acceptance test is not achieved; one with no Feature is not counted.
          </p>
        </>
      )}
    </Section>
  );
}

/** What stands to the right of a Release's name: that it is the current one, when it was met, when it is due. */
function standing(row: ReleaseRow, zone: string) {
  if (row.current) return <span class="tag">current</span>;
  if (row.state === "met") return row.met_ms !== null ? "met " + dateOf(row.met_ms, zone) : "met";
  if (row.state === "dropped") return "dropped";
  if (row.due !== null) return "due " + dayOf(row.due);
  return row.starts !== null ? "no due date" : "undated";
}

/** The second line of a Release: its dates, how much of it is done, and what it has spent of its cap. */
function detail(row: ReleaseRow): string {
  const said: string[] = [];
  if (row.starts !== null && row.due !== null) said.push(row.starts + " to " + dayOf(row.due));
  else if (row.starts !== null) said.push("from " + row.starts);
  else if (row.due !== null) said.push("due " + row.due);
  said.push(ofWords(row.features_done, row.features_total) + " done");
  // A cap is on the Product's whole spend, so that is what stands beside it: the same pair the measures and the cost page show.
  if (row.spent_whole_cents !== null && row.cap_cents !== null) said.push(money(row.spent_whole_cents) + " of " + money(row.cap_cents));
  else if (row.cap_cents !== null) said.push("budget " + money(row.cap_cents));
  else if (row.spent_cents !== null) said.push(money(row.spent_cents) + " spent, no budget");
  else said.push("no budget");
  if (row.state === "met") said.push("as it stood when met");
  // Its dates and its cap are his alone to give: until then it stands outside the Product's figures.
  if (row.state === "open" && row.starts === null && row.due === null && row.cap_cents === null) said.push("yours to give: its dates and budget");
  return said.join(" · ");
}

function Releases(props: { rows: ReleaseRow[]; zone: string; making: Making }) {
  const dated = props.rows.filter((row) => row.starts !== null && row.due !== null).length;
  const add = useNew({ ...props.making, kind: "release" });
  return (
    <Section page={PAGE} name="releases" title="Releases" fact={dated + " with both dates, " + (props.rows.length - dated) + " without"} right={add.button} first>
      {add.form}
      {props.rows.length === 0 && <p class="fine">This Product has no Release yet.</p>}
      {props.rows.map((row) => (
        <a key={row.id} class={row.current ? "rel lk cur" : "rel lk"} href={row.href}>
          <b>{row.id}</b>
          <span>{row.name}</span>
          <span class="s">{standing(row, props.zone)}</span>
          <span class="ch">&rsaquo;</span>
          <span class="d">
            {detail(row)}
            {row.needs > 0 && <span class="wy"> &middot; needs you</span>}
          </span>
        </a>
      ))}
    </Section>
  );
}

/** The one short fact of "All Features": how many, and of those still to do how many are ready, parked, or wait on a due date that is reached. */
function featuresFact(page: At["page"]): string {
  const work = page.work;
  const said = [String(page.features.length)];
  if (work.owed.ready > 0) said.push(work.owed.ready + " ready");
  if (work.parked_features > 0) said.push(work.parked_features + " parked");
  if (work.owed.his > 0) said.push(work.owed.his + " need your answer");
  if (work.owed.stopped > 0) said.push(work.owed.stopped + (work.owed.stopped === 1 ? " waits" : " wait") + " on a due date");
  return said.join(" \u00b7 ");
}

function View(props: PageProps<At>) {
  const { frame, page } = props.data;
  const tab = tabOf(props.route.address, TABS);
  const needs = frame.banner?.needs ?? null;
  const brought = "/p/" + encodeURIComponent(page.thing.id) + "/brought";
  const making: Making = { product: page.thing.id, productName: page.thing.name, locked: frame.banner?.record.read_only ?? false, again: props.again };
  // Provost is still making the Product of his words, or could not finish: said first, while it lasts. Once it is
  // his to confirm, Needs you says so (the banner's "1 to confirm", and the Menu).
  const bringing = page.bring !== null && (page.bring.state === "studying" || page.bring.state === "formalizing" || page.bring.state === "could_not") ? page.bring : null;
  const variation = hasThisVariation(frame, page.lines);
  const noRemote = page.bring !== null ? page.bring.one_machine : frame.banner?.record.state === "no_remote";
  const own = { name: page.thing.name, cap: frame.banner?.product_cap ?? null, spent_cents: frame.banner?.spent.total_cents ?? null };
  const budget = budgetFact(own, page.releases);
  return (
    <>
      <Head kind="Product" name={page.thing.name} tag={<LineTag line={ownInView(page.lines)} />} one={page.thing.text} />
      {tab === "product" && (
        <>
          {bringing !== null && (
            <Section page={PAGE} name="bringing" title="Bringing it in" fact={bringWords(bringing.state)} loud={bringing.state === "could_not"} first>
              <p class="bringing">
                {bringWords(bringing.state)}.{" "}
                <a class="go" href={brought}>
                  See where it stands &rsaquo;
                </a>
              </p>
            </Section>
          )}
          <ThisVariation page={PAGE} frame={frame} lines={page.lines} locked={making.locked} again={props.again} first={bringing === null} />
          {frame.agent?.billing === "subscription" && !own.cap && !page.releases.some(r => r.cap_cents !== null) && location.hash !== "#budget" ? (
            <p class="fine">Subscription · {page.work.subscription_wait ?? "Work retries automatically after a usage limit."}</p>
          ) : <Section page={PAGE} name="budget" id={BUDGET} title="Budget" fact={budget.fact} loud={budget.loud} first={bringing === null && !variation}>
            <Budget bare product={page.thing.id} rows={page.releases} locked={making.locked} again={props.again} own={own} />
          </Section>}
          <DocSection page={PAGE} name="vision" title="Vision" product={page.thing.id} doc={page.doc} line={lineOf(props.route)} zone={frame.zone} edit={!making.locked} again={props.again} />
          {/* The way of working, his spec and the study have no thing of their own: they are read, and edited, here. */}
          <OtherDocs page={PAGE} product={page.thing.id} line={lineOf(props.route)} zone={frame.zone} can={!making.locked} only={hasNoOtherPlace} stamp={frame.change} />
          {noRemote && (
            <Section page={PAGE} name="remote" id={REMOTE} title="Remote" fact="none attached">
              <OneMachine href={needs?.remote ?? remoteHref(page.bring)} product={page.thing.id} again={props.again} />
            </Section>
          )}
        </>
      )}
      {tab === "outcomes" && <Outcomes rows={page.outcomes} making={making} />}
      {tab === "releases" && <Releases rows={page.releases} zone={frame.zone} making={making} />}
      {tab === "features" && (
        <Section page={PAGE} name="features" title="All Features" fact={featuresFact(page)} first>
          {page.features.length === 0 ? (
            <p class="fine">This Product has no Feature yet.</p>
          ) : (
            <FeatureTable rows={page.features} show={{ outcome: true, release: true }} zone={frame.zone} needsHref={needs?.href ?? null} />
          )}
        </Section>
      )}
      {tab === "runs" && (
        <>
          <Section page={PAGE} name="runs" id={WORK} title="Runs" fact={workFact(page.work)} loud={workLoud(page.work)} first>
            <WorkStrip product={page.thing.id} productHref={frame.banner?.product.href ?? "/p/" + encodeURIComponent(page.thing.id)} work={page.work} zone={frame.zone} again={props.again} />
            <RunsCard bare product={page.thing.id} line={lineOf(props.route)} rows={page.runs} now={frame.now_ms} zone={frame.zone} again={props.again} />
          </Section>
          {page.terminals.length > 0 && (
            <Section page={PAGE} name="sessions" title={"Open " + sessionsOf(frame.agent)} fact={<span title="Yours; their cost is not counted by run">{page.terminals.length}</span>}>
              <SessionsCard bare rows={page.terminals} now={frame.now_ms} zone={frame.zone} again={props.again} />
            </Section>
          )}
        </>
      )}
      {(tab === "velocity" || tab === "pace" || tab === "estimate") && props.data.measures !== undefined && <MeasureTab data={props.data.measures} tab={tab} />}
      {tab === "needs" && props.data.needs !== undefined && <NeedsTab data={props.data.needs} route={props.route} again={props.again} />}
      {tab === "deploy" &&
        (page.deploy !== undefined ? (
          <DeployTab
            page={PAGE}
            product={{ id: page.thing.id, name: page.thing.name, href: frame.banner?.product.href ?? "/p/" + encodeURIComponent(page.thing.id) }}
            frame={frame}
            deploy={page.deploy}
            lines={page.lines}
            releases={page.releases}
            featureHref={(id) => page.features.find((row) => row.id === id)?.href ?? null}
            ready={props.data.ready ?? []}
            address={props.route.address}
            put={props.route.put}
            locked={making.locked}
            again={props.again}
          />
        ) : (
          // An older Provost, still running under newer pages: the tab says so, and still lists the machines it gives.
          <>
            <Section page={PAGE} name="bars" title="Bars" fact="not given by this Provost" first>
              <p class="fine">This Provost is older than these pages and does not say where the bars stand. They show once it is updated and started again.</p>
            </Section>
            <Machines page={PAGE} machines={props.data.machines ?? []} frame={frame} />
          </>
        ))}
    </>
  );
}

/** What the navigation bar holds: the six tabs (Runs with how many agents run, and a dot where something there needs a look), and the Product's variations. */
function nav(data: At): NavDef {
  const { frame, page } = data;
  return {
    tabs: [
      { key: "product", label: "Product" },
      { key: "outcomes", label: "Outcomes" },
      { key: "releases", label: "Releases" },
      { key: "features", label: "Features" },
      { key: "runs", label: "Runs", count: page.work.running, loud: workDot(page.work) },
      { key: "deploy", label: "Deploy" },
      // What the banner's cells open (item 273): the banner is no second way around.
      { key: "velocity", label: "Velocity" },
      { key: "pace", label: "Pace" },
      { key: "estimate", label: "Estimate" },
      { key: "needs", label: "Needs you" },
    ],
    lines: { lines: page.lines, of: null, locked: frame.banner?.record.read_only ?? false },
  };
}

/**
 * The Menu's entries about the Product, under "Here": what needs him, what changed and its history, then what he
 * can do here. Each stands under the condition its button stood under on the page. An act that went through reads
 * the page again and closes the Menu; a refusal leaves it open, with the kernel's words.
 */
function menu(data: At, route: Route, at: MenuAt) {
  const { frame, page } = data;
  const done = (): void => {
    at.again();
    at.close();
  };
  return (
    <>
      <HereLinks frame={frame} needs={frame.banner?.needs.open ?? 0} thing={null} close={at.close} />
      <SeeOnDev product={page.thing.id} line={lineOf(route)} dev={frame.dev} view={frame.in_view} quiet done={at.close} />
      <OpenClaude product={page.thing.id} line={lineOf(route)} />
      <WorkButtons product={page.thing.id} work={page.work} again={done} />
    </>
  );
}

/** Where Zoom in goes: the first row of the tab on view. The Product tab lists no thing, so it is as it was. */
function first(data: At, route?: Route): string | null {
  const page = data.page;
  const tab = route ? tabOf(route.address, TABS) : "product";
  if (tab === "outcomes") return page.outcomes[0]?.href ?? null;
  if (tab === "releases") return page.releases[0]?.href ?? null;
  if (tab === "features") return page.features[0]?.href ?? null;
  if (tab === "runs") return page.runs[0]?.href ?? page.terminals[0]?.href ?? null;
  return page.outcomes[0]?.href ?? page.releases[0]?.href ?? page.features[0]?.href ?? null;
}

/**
 * The page's read. The Deploy tab alone asks for where the bars stand (`deploy=true`, so only it pays for that),
 * and for which variations are ready for him to check; a kernel that cannot say which leaves none marked.
 */
async function readPage(route: Route): Promise<At> {
  const tab = tabOf(route.address, TABS);
  if (tab === "velocity" || tab === "pace" || tab === "estimate") {
    const [place, measures] = await Promise.all([read<At>("place", { product: route.product, line: lineOf(route) }), readMeasures(route)]);
    return { ...place, measures };
  }
  if (tab === "needs") {
    const [place, needs] = await Promise.all([read<At>("place", { product: route.product, line: lineOf(route) }), readNeeds(route)]);
    return { ...place, needs };
  }
  if (tab !== "deploy") return read<At>("place", { product: route.product, line: lineOf(route) });
  const ready = read<Needs>("needs", { product: route.product }).then(
    (needs) => needs.vet.variations.map((row) => row.line.n),
    () => [],
  );
  try {
    const place = await read<At>("place", { product: route.product, line: lineOf(route), deploy: "true" });
    return { ...place, ready: await ready };
  } catch (refused) {
    // An older Provost refuses a word it does not know ("place" takes no "deploy"). The page is then read as that
    // Provost gives it, so the tab and the navigation bar stand, with the machines from its cost figure.
    if (!(refused instanceof ApiError) || refused.status !== 400) throw refused;
    const [place, machines] = await Promise.all([
      read<At>("place", { product: route.product, line: lineOf(route) }),
      read<Cost>("cost", { product: route.product }).then(
        (cost) => cost.machines ?? [],
        () => [],
      ),
    ]);
    return { ...place, ready: await ready, machines };
  }
}

export const page: PageDef<At> = {
  read: readPage,
  frame: (data) => data.frame,
  first,
  menu,
  nav,
  View,
};
