import { Sources } from "../parts/Sources";
import { useAttempts } from "../parts/Attempts";
import { Collection } from "../parts/Collection";
import { Overview } from "./Overview";
import { DeliveryDetail, deliveryTabs, isDelivery } from "./Delivery";
import { DeliverySettings } from "./DeliverySettings";
import { useContext, useEffect } from "preact/hooks";
import { DetailRow } from "../frame/DetailRow";
import { railHref, railView } from "../frame/detailLinks";
import { DetailMenu, InDetailsRail } from "../frame/detailContext";
import { ConversationFilter } from "../frame/SessionDock";
import { withLine, productTab, pageUnder, runsSession } from "../router";
import { ApiError, read } from "../api";
import type { Cost, Measures, Needs, OutcomeRow, PlaceAt, ProductMachine, ReleaseRow } from "../api";
import { lineOf } from "../frame/page";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { dayOf } from "../format";
import { OneMachine, REMOTE, bringWords, remoteHref } from "../parts/bring";
import { reached } from "../parts/Budget";
import { DocSection } from "../parts/Doc";
import { DeployTab, Machines } from "../parts/deploy";
import { tabOf } from "../parts/head";
import { VariationsTag } from "../parts/lines";
import { DeleteProduct } from "../parts/Delete";
import { NewAction, useNew } from "../parts/NewThing";
import { compareOf, ofWords } from "../parts/rows";
import { RunsCard } from "../parts/runs";
import { Section } from "../parts/Section";
import { WORK } from "../frame/Mark";
import { workColumn, WorkStrip, workDot, workFact, workLoud } from "../parts/work";
import type { Route } from "../router";
import { MeasureTab, readMeasures } from "./Measures";
import { NeedsTab, readNeeds, Assignments } from "./Needs";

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

const PAGE = "product";

/** The tabs of a Product, the first first. */
const TABS = ["product", "sources", "outcomes", "releases", "features", "runs", "deploy", "velocity", "pace", "estimate", "needs", "settings", "vision", "tasks", "delivery", "committed", ...deliveryTabs] as const;

/** What a list's "+ New" needs of the Product it is made in. */
interface Making {
  line: number | null;
  product: string;
  productName: string;
  locked: boolean;
  again: () => void;
}

function Outcomes({ rows, making }: { rows: OutcomeRow[]; making: Making }) {
  const rail = useContext(InDetailsRail);
  const add = useNew({ ...making, kind: "outcome" });
  return (
    <>
      <div class="overviewHead">
        <h1>Outcomes</h1>
        {!rail && add.button}
      </div>
      {!rail && add.form}
      <Collection
        name="Outcomes"
        rows={rows}
        href={(r) => r.href}
        columns={[
          { title: "Key", preview: "note", value: (r) => r.id },
          { title: "Outcome", preview: "title", value: (r) => r.name, action: (r) => <VariationsTag count={r.variations} href={compareOf(r.href, r.id)} /> },
          workColumn(making),
          { title: "Features completed", value: (r) => r.features_done, display: (r) => r.features_total ? ofWords(r.features_done, r.features_total) : "—" },
          { title: "Acceptance test", value: (r) => (r.test === "none" ? "No result" : r.test) },
          {
            title: "Result", preview: "note",
            value: (r) => (r.achieved ? "Achieved" : r.test === "passed" ? "Features incomplete" : r.test === "failed" ? "Missed" : "Unverified"),
          },
        ]}
      />
      {rail && <NewAction {...add} />}
    </>
  );
}
function Releases({ rows, making, base, estimate }: { rows: ReleaseRow[]; making: Making; base: string; estimate: string | null }) {
  const rail = useContext(InDetailsRail);
  const add = useNew({ ...making, kind: "release" });
  return (
    <>
      <div class="overviewHead">
        <h1>Releases</h1>
        {!rail && <div class="tools">
          <a class="btn sm" href={productTab(base, "deploy")}>
            Environments
          </a>
          <a class="btn sm" href={productTab(pageUnder(base, "configure"), "budget")}>
            Budget and dates
          </a>
          {add.button}
        </div>}
      </div>
      {!rail && add.form}
      <Collection
        name="Releases"
        rows={rows}
        href={(r) => r.href}
        columns={[
          { title: "Key", preview: "note", value: (r) => r.id },
          { title: "Release", preview: "title", value: (r) => r.name },
          workColumn(making),
          { title: "Features completed", value: (r) => r.features_done, display: (r) => ofWords(r.features_done, r.features_total) },
          { title: "Estimate", value: (r) => (r.current && estimate ? estimate : "—") },
          { title: "Due", value: (r) => r.due ?? "", display: (r) => (r.due ? dayOf(r.due) : "—") },
          { title: "State", preview: "note", value: (r) => r.state + (reached(r) ? " · budget reached" : "") },
        ]}
      />
      {rail && <>
        <div class="detailGroup">
          <DetailRow href={productTab(base, "deploy")} label="Environments" />
          <DetailRow href={productTab(pageUnder(base, "configure"), "budget")} label="Budget and dates" />
        </div>
        <NewAction {...add} />
      </>}
    </>
  );
}
function View(props: PageProps<At>) {
  const { frame, page } = props.data;
  const attempts = useAttempts();
  const session = runsSession(props.route);
  const requested = tabOf(props.route.address, TABS);
  const tab = requested === "committed" ? "main" : requested;
  // External pushes and local edits can happen without a Provost event.
  useEffect(() => {
    if (!page.delivery || (tab !== "product" && !isDelivery(tab))) return;
    const refresh = () => { if (!document.hidden) props.again(); };
    const timer = setInterval(refresh, 30_000);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [tab, props.again, !!page.delivery]);
  const base = withLine(frame.banner?.product.href ?? "/p/" + encodeURIComponent(page.thing.id), { v: props.route.line ?? undefined });
  const configure = pageUnder(base, "configure");
  const config = (key: string) => productTab(configure, key);
  const needs = frame.banner?.needs ?? null;
  const brought = "/p/" + encodeURIComponent(page.thing.id) + "/brought";
  const making: Making = { line: lineOf(props.route), product: page.thing.id, productName: page.thing.name, locked: frame.banner?.record.read_only ?? false, again: props.again };
  const add = useNew({ ...making, kind: "feature" });
  const task = useNew({
    ...making,
    kind: "task",
    features: tab === "tasks" ? [...page.outcomes, ...page.releases.filter(r => r.state !== "dropped"), ...page.features.filter(f => f.status !== "dropped")].map(({ id, name }) => ({ id, name })) : undefined,
  });
  const menu = useContext(DetailMenu);
  const rail = useContext(InDetailsRail);
  const view = rail && railView(props.route);
  if (tab === "product" && menu) return menu;
  // Show planning progress until the interpretation is ready to confirm in Needs you.
  const bringing = page.bring !== null && (page.bring.state === "studying" || page.bring.state === "formalizing" || page.bring.state === "could_not") ? page.bring : null;
  const noRemote = page.bring !== null ? page.bring.one_machine : frame.banner?.record.state === "no_remote";
  const mayDelete = !making.locked && props.route.line === null && frame.in_view?.main !== false;
  const remote = noRemote && <Section page={PAGE} name="remote" id={REMOTE} title="Remote" fact="none attached">
    <OneMachine href={needs?.remote ?? remoteHref(page.bring)} product={page.thing.id} again={props.again} />
  </Section>;
  const deletion = mayDelete && <Section page={PAGE} name="delete" title="Delete this Product" fact="Cannot be undone">
    <DeleteProduct product={page.thing.id} name={page.thing.name} remote={page.thing.remote !== null} running={frame.banner?.product.running ?? 0} />
  </Section>;
  const work = <Section page={PAGE} name="work" id={WORK} title="Current work" fact={workFact(page.work)} loud={workLoud(page.work)}>
    <WorkStrip productHref={base} work={page.work} zone={frame.zone} />
  </Section>;
  if (view === "work") return work;
  if (view === "remote") return remote || <p class="fine">A remote is attached.</p>;
  if (view === "deletion") return deletion || <p class="fine">Deletion is unavailable on this line.</p>;
  if (rail && tab === "settings") return <nav aria-label="Settings">
    <h1>Settings</h1>
    <div class="detailGroup">
      <DetailRow label="Product record" href={pageUnder(base, "history") + "#record"} />
      <DetailRow label="Standing instructions" href={config("stands")} />
      <DetailRow label="Documents" href={config("documents")} />
      <DetailRow label="Budget and dates" href={config("budget")} />
      <DetailRow label="Delivery" href={productTab(base, "delivery")} />
      {noRemote && <DetailRow label="Remote" note="None attached" href={railHref(base, "remote")} />}
    </div>
    <div class="detailGroup">
      <DetailRow label="Agent profiles" href={config("agent")} />
      <DetailRow label="Cost and limits" href={productTab(pageUnder(base, "cost"), "comes")} />
    </div>
    {mayDelete && <div class="detailGroup"><DetailRow label="Delete Product…" href={railHref(base, "deletion")} /></div>}
  </nav>;
  return (
    <>
      {isDelivery(tab) && <DeliveryDetail key={page.thing.id + tab} tab={tab} base={base} page={page} frame={frame} line={lineOf(props.route)} again={props.again} address={props.route.address} />}
      {tab === "delivery" && <DeliverySettings key={page.thing.id} address={props.route.address} page={page} base={base} again={props.again} locked={making.locked} />}
      {tab === "sources" && <Sources {...props} />}
      {tab === "product" && (
        <>
          <Overview again={props.again} page={page} frame={frame} line={lineOf(props.route)} measures={props.data.measures} />
          {!rail && bringing !== null && (!page.control?.paused || page.work.hold_from_start || bringing.state === "could_not") && (
            <Section page={PAGE} name="bringing" title={bringing.from === "spec" ? "Product setup" : "Bringing it in"} fact={bringing.halted ? "Paused" : bringWords(bringing.state)} loud={bringing.state === "could_not"}>
              <p class="bringing">
                {bringing.halted ? "Setup is paused" : bringWords(bringing.state)}.{" "}
                <a class="go" href={brought}>
                  See where it stands &rsaquo;
                </a>
              </p>
            </Section>
          )}
        </>
      )}
      {tab === "vision" && (
        <>
        <div class="overviewHead">
          <h1>Product vision</h1>
          {!rail && <div class="tools"><a class="btn sm" href={base}>Back to Overview</a></div>}
        </div>
        <DocSection
          page={PAGE}
          name="vision"
          title="Vision document"
          product={page.thing.id}
          doc={page.doc}
          line={lineOf(props.route)}
          zone={frame.zone}
          edit={!making.locked}
          again={props.again}
        />
        </>
      )}
      {tab === "settings" && (
        <>
          <div class="overviewHead"><h1>Settings</h1></div>
          <div class="settingsGrid">
            <div class="prefs">
              <h2>Product</h2>
              <a href={pageUnder(base, "history") + "#record"}>Product record</a>
              <a href={config("stands")}>Standing instructions</a>
              <a href={config("documents")}>Documents</a>
              <a href={config("budget")}>Budget and dates</a>
              <a href={productTab(base, "delivery")}>Delivery</a>
            </div>
            <div class="prefs">
              <h2>Agent</h2>
              <a href={config("agent")}>Agent profiles</a>
              <a href={productTab(pageUnder(base, "cost"), "comes")}>Cost and limits</a>
            </div>
          </div>
          {remote}
          {deletion}
        </>
      )}
      {tab === "outcomes" && <Outcomes rows={page.outcomes} making={making} />}
      {tab === "releases" && <Releases rows={page.releases} base={base} estimate={frame.banner?.estimate.date ?? null} making={making} />}
      {(tab === "features" || tab === "tasks") && (
        <>
          <div class="overviewHead">
            <h1>{tab === "tasks" ? "Tasks" : "Features"}</h1>
            {!rail && <div class="tools">{tab === "features" ? add.button : task.button}</div>}
          </div>
          {!rail && tab === "tasks" && task.form}
          {tab === "features" ? (
            <>
              {!rail && add.form}
              {page.recovery && page.recovery.investigated > 0 && <p class="fine">
                Recovered · {page.recovery.recovered} of {page.recovery.investigated} investigated Features
                {page.recovery.rate != null && " (" + Math.round(page.recovery.rate * 100) + "%)"}
              </p>}
              <Collection
                key="features"
                name="Features"
                rows={page.features}
                href={(f) => f.href}
                columns={[
                  { title: "Key", preview: "note", value: (f) => f.id },
                  { title: "Feature", preview: "title", value: (f) => f.name, action: (f) => <VariationsTag count={f.variations} href={compareOf(f.href, f.id)} /> },
                  workColumn(making),
                  { title: "Outcome", filter: true, value: (f) => (f.outcome ? f.outcome + " · " + (page.outcomes.find((o) => o.id === f.outcome)?.name ?? "") : "Unassigned") },
                  { title: "Release", filter: true, value: (f) => (f.release ? f.release + " · " + (page.releases.find((r) => r.id === f.release)?.name ?? "") : "Unscheduled") },
                  { title: "Status", preview: "note", value: (f) => f.status },
                  attempts.column,
                ]}
              />
            </>
          ) : (
            props.data.needs && <Assignments data={props.data.needs} />
          )}
          {rail && <NewAction {...(tab === "features" ? add : task)} />}
        </>
      )}
      {tab === "runs" && (
        <>
          <div class="overviewHead">
            <h1>Runs</h1>
            {!session && !rail && <div class="tools">
              {needs?.thrashing && <a class="btn sm" href={needs.thrashing}>Repeated work</a>}
              <a class="btn sm" href={pageUnder(base, "leaving")}>Work details</a>
            </div>}
          </div>
          {session && <ConversationFilter clear={productTab(base, "runs")} />}
          <RunsCard key={session} bare session={session} product={page.thing.id} line={lineOf(props.route) ?? frame.line} rows={page.runs} now={frame.now_ms} zone={frame.zone} again={props.again} />
          {!session && (rail ? <div class="detailGroup">
            <DetailRow label="Current work" href={railHref(base, "work")} note={workFact(page.work)} />
            {needs?.thrashing && <DetailRow label="Repeated work" href={needs.thrashing} />}
            <DetailRow label="Work details" href={pageUnder(base, "leaving")} />
          </div> : work)}
        </>
      )}
      {(tab === "velocity" || tab === "pace" || tab === "estimate") && props.data.measures !== undefined && (
        <>
          <div class="overviewHead">
            <h1>{rail ? tab[0]!.toUpperCase() + tab.slice(1) : "Measures"}</h1>
            {!rail && <div class="tools">
              <a class="btn sm" href={base}>Back to Overview</a>
              {["velocity", "pace", "estimate"].map(key => (
                <a key={key} class="btn sm" href={productTab(base, key)} aria-current={key === tab ? "page" : undefined}>{key[0]!.toUpperCase() + key.slice(1)}</a>
              ))}
            </div>}
          </div>
          <MeasureTab route={props.route} data={props.data.measures} tab={tab} />
        </>
      )}
      {tab === "needs" && props.data.needs !== undefined && <NeedsTab data={props.data.needs} route={props.route} again={props.again} />}
      {tab === "deploy" && (
        <div class="overviewHead">
          <h1>{rail ? "Environments" : "Deployment"}</h1>
          {!rail && <div class="tools"><a class="btn sm" href={productTab(base, "releases")}>Back to Releases</a></div>}
        </div>
      )}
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
            <Section page={PAGE} name="bars" title="Bars" fact="not given by this Provost">
              <p class="fine">This Provost is older than these pages and does not say where the bars stand. They show once it is updated and started again.</p>
            </Section>
            <Machines page={PAGE} machines={props.data.machines ?? []} frame={frame} />
          </>
        ))}
    </>
  );
}

/** ProductNav owns the tabs. Keep the variation selector in the shared frame. */
function nav({ page }: At): NavDef {
  return {
    tabs: [{ key: "product", label: "Overview" }],
    runs: { count: page.work.running, attention: workDot(page.work) },
    lines: { lines: page.lines, of: null },
  };
}

/** Where Zoom in goes: the first row of the tab on view. The Product tab lists no thing, so it is as it was. */
function first(data: At, route?: Route): string | null {
  const page = data.page;
  const tab = route ? tabOf(route.address, TABS) : "product";
  if (tab === "outcomes") return page.outcomes[0]?.href ?? null;
  if (tab === "releases") return page.releases[0]?.href ?? null;
  if (tab === "features") return page.features[0]?.href ?? null;
  if (tab === "runs") return route && runsSession(route) ? null : page.runs[0]?.href ?? null;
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
    const [place, needs] = await Promise.all([read<At>("place", args), read<Needs>("needs", { ...args, tasks: "true" })]);
    return { ...place, needs };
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
  nav,
  View,
};
