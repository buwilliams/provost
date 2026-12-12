import { Collection } from "../parts/Collection";
import { Overview } from "./Overview";
import { withLine, productTab, pageUnder } from "../router";
import type { Configure } from "../api";
import { ApiError, read } from "../api";
import type { Cost, Measures, Needs, OutcomeRow, PlaceAt, ProductMachine, ReleaseRow } from "../api";
import { lineOf } from "../frame/page";
import type { MenuAt, NavDef, PageDef, PageProps } from "../frame/page";
import { dayOf } from "../format";
import { OneMachine, REMOTE, bringWords, remoteHref } from "../parts/bring";
import { BUDGET, Budget, budgetFact, reached } from "../parts/Budget";
import { DocSection } from "../parts/Doc";
import { OtherDocs, hasNoOtherPlace } from "../parts/Docs";
import { SeeOnDev } from "../parts/changes";
import { DeployTab, Machines } from "../parts/deploy";
import { HereLinks, tabOf } from "../parts/head";
import { VariationsTag, ThisVariation, hasThisVariation } from "../parts/lines";
import { useNew } from "../parts/NewThing";
import { compareOf, ofWords } from "../parts/rows";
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
  tasks?: Configure["tasks"];
};

/** The route's name: what its Sections are remembered by. */
const PAGE = "product";

/** The tabs of a Product, the first first. */
const TABS = ["product", "outcomes", "releases", "features", "runs", "deploy", "velocity", "pace", "estimate", "needs", "settings", "vision", "tasks"] as const;

/** What a list's "+ New" needs of the Product it is made in. */
interface Making {
  product: string;
  productName: string;
  locked: boolean;
  again: () => void;
}

function Outcomes({ rows, making }: { rows: OutcomeRow[]; making: Making }) {
  const add = useNew({ ...making, kind: "outcome" });
  return (
    <>
      <div class="overviewHead">
        <h1>Outcomes</h1>
        {add.button}
      </div>
      {add.form}
      <Collection
        name="Outcomes"
        rows={rows}
        href={(r) => r.href}
        columns={[
          { title: "Key", value: (r) => r.id },
          { title: "Outcome", value: (r) => r.name, action: (r) => <VariationsTag count={r.variations} href={compareOf(r.href, r.id)} /> },
          { title: "Features completed", value: (r) => r.features_done, display: (r) => ofWords(r.features_done, r.features_total) },
          { title: "Latest check", value: (r) => (r.test === "none" ? "No result" : r.test) },
          {
            title: "Result",
            value: (r) => (!r.features_total ? "Outside scope" : r.achieved ? "Achieved" : r.test === "failed" ? "Missed" : r.test === "none" ? "Untested" : "Work remaining"),
          },
        ]}
      />
    </>
  );
}
function Releases({ rows, making, base, estimate }: { rows: ReleaseRow[]; making: Making; base: string; estimate: string | null }) {
  const add = useNew({ ...making, kind: "release" });
  return (
    <>
      <div class="overviewHead">
        <h1>Releases</h1>
        <div class="tools">
          <a class="btn sm" href={productTab(base, "deploy")}>
            Environments
          </a>
          <a class="btn sm" href={pageUnder(base, "configure")}>
            Budget and dates
          </a>
          {add.button}
        </div>
      </div>
      {add.form}
      <Collection
        name="Releases"
        rows={rows}
        href={(r) => r.href}
        columns={[
          { title: "Key", value: (r) => r.id },
          { title: "Release", value: (r) => r.name },
          { title: "Features completed", value: (r) => r.features_done, display: (r) => ofWords(r.features_done, r.features_total) },
          { title: "Estimate", value: (r) => (r.current && estimate ? estimate : "—") },
          { title: "Due", value: (r) => r.due ?? "", display: (r) => (r.due ? dayOf(r.due) : "—") },
          { title: "State", value: (r) => r.state + (reached(r) ? " · budget reached" : "") },
        ]}
      />
    </>
  );
}
function View(props: PageProps<At>) {
  const { frame, page } = props.data;
  const tab = tabOf(props.route.address, TABS);
  const base = withLine(frame.banner?.product.href ?? "/p/" + encodeURIComponent(page.thing.id), { v: props.route.line ?? undefined });
  const configure = pageUnder(base, "configure");
  const config = (key: string) => productTab(configure, key);
  const needs = frame.banner?.needs ?? null;
  const brought = "/p/" + encodeURIComponent(page.thing.id) + "/brought";
  const making: Making = { product: page.thing.id, productName: page.thing.name, locked: frame.banner?.record.read_only ?? false, again: props.again };
  const add = useNew({ ...making, kind: "feature" });
  // Provost is still making the Product of his words, or could not finish: said first, while it lasts. Once it is
  // his to confirm, Needs you says so (the banner's "1 to confirm", and the Menu).
  const bringing = page.bring !== null && (page.bring.state === "studying" || page.bring.state === "formalizing" || page.bring.state === "could_not") ? page.bring : null;
  const variation = hasThisVariation(frame, page.lines);
  const noRemote = page.bring !== null ? page.bring.one_machine : frame.banner?.record.state === "no_remote";
  const own = { name: page.thing.name, cap: frame.banner?.product_cap ?? null, spent_cents: frame.banner?.spent.total_cents ?? null };
  const budget = budgetFact(own, page.releases);
  return (
    <>
      {tab === "product" && (
        <>
          <Overview page={page} frame={frame} line={lineOf(props.route)} measures={props.data.measures} />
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
        </>
      )}
      {tab === "vision" && (
        <DocSection
          page={PAGE}
          name="vision"
          title="Product vision"
          first
          product={page.thing.id}
          doc={page.doc}
          line={lineOf(props.route)}
          zone={frame.zone}
          edit={!making.locked}
          again={props.again}
        />
      )}
      {tab === "settings" && (
        <>
          <h1>Settings</h1>
          <div class="settingsGrid">
            <div class="prefs">
              <h2>Product</h2>
              <a href={pageUnder(base, "history") + "#record"}>Product record</a>
              <a href={config("stands")}>Standing instructions</a>
              <a href={config("documents")}>The way of working</a>
              <a href={configure}>Budget and dates</a>
            </div>
            <div class="prefs">
              <h2>Agent</h2>
              <a href={config("agent")}>Coding agent</a>
              <a href={productTab(pageUnder(base, "cost"), "comes")}>Cost and limits</a>
              <a href={pageUnder(base, "leaving")}>Unattended work</a>
            </div>
          </div>
          <div class="workActions">
            <h2>Work on {page.thing.name}</h2>
            <p>Pause prevents new Runs. Halt also stops current Runs. Other Products continue.</p>
            <WorkButtons product={page.thing.id} work={page.work} again={props.again} />
          </div>
          {frame.agent?.billing === "subscription" && !own.cap && !page.releases.some((r) => r.cap_cents !== null) && location.hash !== "#budget" ? (
            <p class="fine">Subscription · {page.work.subscription_wait ?? "Work retries automatically after a usage limit."}</p>
          ) : (
            <Section page={PAGE} name="budget" id={BUDGET} title="Budget" fact={budget.fact} loud={budget.loud} first={bringing === null && !variation}>
              <Budget bare product={page.thing.id} rows={page.releases} locked={making.locked} again={props.again} own={own} />
            </Section>
          )}
          <OtherDocs page={PAGE} product={page.thing.id} line={lineOf(props.route)} zone={frame.zone} can={!making.locked} only={hasNoOtherPlace} stamp={frame.change} />
          {noRemote && (
            <Section page={PAGE} name="remote" id={REMOTE} title="Remote" fact="none attached">
              <OneMachine href={needs?.remote ?? remoteHref(page.bring)} product={page.thing.id} again={props.again} />
            </Section>
          )}
        </>
      )}
      {tab === "outcomes" && <Outcomes rows={page.outcomes} making={making} />}
      {tab === "releases" && <Releases rows={page.releases} base={base} estimate={frame.banner?.estimate.date ?? null} making={making} />}
      {(tab === "features" || tab === "tasks") && (
        <>
          <div class="overviewHead">
            <h1>{tab === "tasks" ? "Tasks" : "Features"}</h1>
            <div class="tools">
              {tab === "features" && add.button}
              <a class="btn sm" aria-current={tab === "features" ? "page" : undefined} href={productTab(base, "features")}>
                Features
              </a>
              <a class="btn sm" aria-current={tab === "tasks" ? "page" : undefined} href={productTab(base, "tasks")}>
                Tasks
              </a>
            </div>
          </div>
          {tab === "features" ? (
            <>
              {add.form}

              <Collection
                key="features"
                name="Features"
                rows={page.features}
                href={(f) => f.href}
                columns={[
                  { title: "Key", value: (f) => f.id },
                  { title: "Feature", value: (f) => f.name, action: (f) => <VariationsTag count={f.variations} href={compareOf(f.href, f.id)} /> },
                  { title: "Outcome", filter: true, value: (f) => (f.outcome ? f.outcome + " · " + (page.outcomes.find((o) => o.id === f.outcome)?.name ?? "") : "Unassigned") },
                  { title: "Release", filter: true, value: (f) => (f.release ? f.release + " · " + (page.releases.find((r) => r.id === f.release)?.name ?? "") : "Unscheduled") },
                  { title: "Status", value: (f) => f.status },
                ]}
              />
            </>
          ) : (
            <Collection
              key="tasks"
              name="Tasks"
              rows={props.data.tasks ?? []}
              href={(t) => t.href}
              columns={[
                { title: "Key", value: (t) => t.id },
                { title: "Task", value: (t) => t.name },
                { title: "Features", filter: true, value: (t) => t.features.join(", ") },
                { title: "State", value: (t) => t.state },
              ]}
            />
          )}
        </>
      )}
      {tab === "runs" && (
        <>
          <div class="overviewHead">
            <h1>Runs</h1>
          </div>
          <RunsCard bare product={page.thing.id} line={lineOf(props.route) ?? frame.line} rows={page.runs} now={frame.now_ms} zone={frame.zone} again={props.again} />
          <Section
            page={PAGE}
            name="work"
            id={WORK}
            title="Work details"
            fact={workFact(page.work)}
            loud={workLoud(page.work)}
            first={page.work.hold !== "none" || workLoud(page.work) || page.work.owed.stopped > 0 || !!page.work.waiting || !!page.work.short}
          >
            <WorkStrip
              product={page.thing.id}
              productHref={frame.banner?.product.href ?? "/p/" + encodeURIComponent(page.thing.id)}
              work={page.work}
              zone={frame.zone}
              again={props.again}
            />
          </Section>
          {page.terminals.length > 0 && (
            <Section
              page={PAGE}
              name="sessions"
              title={"Open " + sessionsOf(frame.agent)}
              fact={<span title="Yours; their cost is not counted by run">{page.terminals.length}</span>}
            >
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

/** ProductNav owns the tabs. Keep the variation selector in the shared frame. */
function nav({ frame, page }: At): NavDef {
  return {
    tabs: [{ key: "product", label: "Overview" }],
    linesOnly: true,
    runs: { count: page.work.running, attention: workDot(page.work) },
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
  if (tab === "tasks") {
    const args = { product: route.product, line: lineOf(route) };
    const [place, configured] = await Promise.all([read<At>("place", args), read<Configure>("configure", args)]);
    return { ...place, tasks: configured.tasks };
  }
  if (tab === "product") {
    const [place, measures] = await Promise.all([read<At>("place", { product: route.product, line: lineOf(route) }), readMeasures(route).catch(() => undefined)]);
    return { ...place, measures };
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
