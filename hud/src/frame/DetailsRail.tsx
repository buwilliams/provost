import { useLayoutEffect } from "preact/hooks";
import type { ComponentChildren } from "preact";
import type { Frame, ProductPage, ProductsRow, PlaceAt } from "../api";
import { estimateWords, minutes, needsCount, velocityFigure } from "../format";
import { replace, agentRunsHref, pageUnder, productTab, withLine, type Route } from "../router";
import { DeliveryStrip } from "../pages/Delivery";
import { bringWords } from "../parts/bring";
import { overviewOf, WorkControl, WorkStatus } from "../parts/work";
import { LineMenu } from "./LineMenu";
import { DetailMenu, InDetailsRail } from "./detailContext";
import { railFragment, railHref, railTitle, railView, type RailView } from "./detailLinks";
import { Mark, markOf } from "./Mark";
import { DetailRow as Row } from "./DetailRow";
import type { NavDef } from "./page";
import { destinations } from "./ProductNav";
import "./details-rail.css";

export { railTitle, railParent } from "./detailLinks";

function Group({ children }: { children: ComponentChildren }) {
  return <div class="detailGroup">{children}</div>;
}

function WorkspaceMenu({ products, decisions }: { products: ProductsRow[]; decisions: boolean }) {
  const pending = products.map(p => ({ product: p, count: p.banner?.needs ? needsCount(p.banner.needs) : 0 })).filter(p => p.count);
  const total = pending.reduce((sum, p) => sum + p.count, 0);
  if (decisions) return <nav aria-label="Needs you">
    {!total && <p class="detailNote">No decisions pending.</p>}
    <Group>{pending.map(({ product, count }) =>
      <Row key={product.id} label={product.name} href={productTab(product.href, "needs")} value={count} attention />)}</Group>
  </nav>;
  return <nav aria-label="Provost menu">
    <Group>
      <Row label="Products" href={railHref("/", "summaries")} icon="layers" />
      <Row label="Needs you" href={railHref("/", "decisions")} icon="info" value={total || undefined} attention={!!total} />
      <Row label="New Product" href="/#new" icon="add" />
      <Row label="Bring in a Product" href="/#bring" icon="sources" />
      <Row label="Uploads" href="/uploads" icon="upload" />
    </Group>
    <Group>
      <Row label="Agent Runs" href={agentRunsHref("products")} icon="runs" />
      <Row label="Agent profiles" href="/agents" icon="sliders" />
      <Row label="Machines" href="/machines" icon="layers" />
      <Row label="Tokens" href="/tokens" icon="report" />
      <Row label="Shutdown" href="/emergency-stop" icon="power" />
    </Group>
    <Group>
      <Row label="Provost on Github" href="https://github.com/buwilliams/provost" external />
      <form method="post" action="/signout"><button class="detailRow" type="submit">Sign out</button></form>
    </Group>
  </nav>;
}

function ProductMenu({ frame, page, base, view, again, route }: {
  frame: Frame; page: ProductPage; route: Route; base: string; view: RailView | null; again?: () => void;
}) {
  const b = frame.banner!;
  const links = destinations(base);
  const count = b.needs ? needsCount(b.needs) : 0;
  const active = page.work?.running ?? b.product.running;
  const paused = page.control?.paused ?? (page.work ? page.work.overview?.action === "resume" || page.work.hold !== "none" : b.product.paused || b.product.halted);
  const needs = <Row label="Needs you" icon="info" href={links["Needs you"]} value={count || undefined} attention={!!count} />;
  const requests = frame.sessions && <Row label="Requests" icon="runs" action={() => window.dispatchEvent(new Event("provost:requests"))} />;
  if (view === "lines") return <LineMenu route={route} lines={page.lines} of={null} />;
  if (view === "manage") return <nav aria-label="Manage Product">
    <Group>
      <Row label="Work controls" icon="tasks" href={railHref(base, "controls")} note={page.work && overviewOf(page.work).text} />
      <Row label="Measures" icon="activity" href={railHref(base, "measures")} />
      <Row label="Variations" icon="layers" href={links.Variations} />
      <Row label="Delivery" icon="upload" href={railHref(base, "delivery")} />
    </Group>
    <Group>
      <Row label="Documents" icon="report" href={productTab(pageUnder(base, "configure"), "documents")} />
      <Row label="Product vision" icon="target" href={productTab(base, "vision")} />
      {requests}
      <Row label="Settings" icon="sliders" href={links.Settings} />
    </Group>
  </nav>;
  if (view === "controls") return <>
    {page.work && <WorkStatus base={base} work={page.work} count={count} />}
    <Group>
      <Row label="Work details" icon="tasks" href={pageUnder(base, "leaving")} />
      <Row label="Run limits" icon="clock" href={pageUnder(base, "limits")} />
    </Group>
    <Group>{needs}{requests}</Group>
    <div class="detailActions">
      {again && <WorkControl key={b.product.id} product={b.product.id} locked={b.record.read_only} again={again}
        control={page.control ?? { paused, inherited: null }} />}
    </div>
  </>;
  if (view === "measures") return <nav aria-label="Measures">
    <Group>
      <Row label="Velocity" href={productTab(base, "velocity")} value={b.velocity && velocityFigure(b.velocity.value, b.velocity.standing) || "—"} />
      <Row label="Pace" href={productTab(base, "pace")} value={b.pace?.last ? minutes(b.pace.last.minutes) : "—"} />
      <Row label="Estimate" href={productTab(base, "estimate")} value={b.estimate && estimateWords(b.estimate).figure || undefined}
        note={b.estimate && estimateWords(b.estimate).words} />
    </Group>
    <Group>
      <Row label="Product summary" icon="layers" href={railHref(base, "summary")} />
      <Row label="Report" icon="report" href={pageUnder(base, "report")} />
    </Group>
  </nav>;
  if (view === "delivery") return <>
    {page.delivery && <DeliveryStrip delivery={page.delivery} base={base} />}
    <Group>
      <Row label="Environments" icon="layers" href={productTab(base, "deploy")} />
      <Row label="Delivery settings" icon="sliders" href={productTab(base, "delivery")} />
    </Group>
  </>;
  const setup = page.bring && ["studying", "formalizing", "could_not"].includes(page.bring.state) ? page.bring : null;
  const discovering = !setup && !page.outcomes?.length && !page.releases?.length && !page.features?.length;
  const hint = page.bring?.state === "studied" ? "Review the repository study in Sources with the Agent."
    : page.source_count ? "Work with the Agent to develop your specification from Sources."
    : null;
  return <nav aria-label="Product">
    {count > 0 && <Group>{needs}</Group>}
    {setup && <Row label="Product setup" note={setup.halted ? "Paused" : bringWords(setup.state)}
      href={pageUnder(base, "brought")} attention={setup.state === "could_not"} />}
    {discovering && hint && <p class="detailNote">{hint}</p>}
    <Group>
      <Row label="Outcomes" icon="target" href={links.Outcomes} />
      <Row label="Releases" icon="layers" href={links.Releases} />
      <Row label="Features" icon="features" href={links.Features} />
      <Row label="Tasks" icon="tasks" href={links.Tasks} />
    </Group>
    <Group>
      <Row label="Sources" icon="sources" href={links.Sources} />
      <Row label="Activity" icon="activity" href={links.Activity} />
      <Row label="Runs" icon="runs" href={links.Runs} value={active || undefined} />
      <LineMenu route={route} lines={page.lines} of={null} />
    </Group>
    <Group><Row label="Manage Product" icon="sliders" href={railHref(base, "manage")} note={paused ? "Work is paused." : undefined} /></Group>
  </nav>;
}

export function DetailsRail(props: {
  frame: Frame; route: Route; nav?: { def: NavDef; route: Route } | null;
  data?: unknown; again?: () => void; children: ComponentChildren;
}) {
  const { frame, route, again } = props;
  const view = railView(route);
  const hash = location.hash;
  useLayoutEffect(() => {
    if (route.address !== location.pathname + location.search) return;
    const target = railFragment(route, hash);
    if (target) replace(target);
  }, [route.address, hash]);
  let menu: ComponentChildren = null;
  if (route.name === "products" && view !== "summaries" && !["#new", "#plan", "#plan-spec", "#plan-repo", "#bring"].includes(location.hash) && !route.address.includes("sources=")) {
    const page = (props.data as PlaceAt<"products"> | undefined)?.page;
    menu = <WorkspaceMenu decisions={view === "decisions"} products={page?.products ?? []} />;
  }
  if (route.name === "product" && frame.banner && (!view || !["summary", "work", "remote", "deletion"].includes(view))) {
    const page = (props.data as PlaceAt<"product"> | undefined)?.page;
    const base = withLine(frame.banner.product.href, { v: route.line });
    if (page) menu = <ProductMenu route={route} frame={frame} page={page} base={base} view={view} again={again} />;
  }
  const warning = frame.banner?.record && frame.banner.needs && markOf(frame.banner, frame.zone);
  const pause = warning && ["halted", "paused", "not_started"].includes(warning.what);
  const heading = menu && view && !["workspace", "lines"].includes(view) && railTitle(route);
  return <div class="detailRail">
    <InDetailsRail.Provider value>
      <DetailMenu.Provider value={menu}>
        {warning && frame.banner && !pause && <div class="detailWarning"><Mark banner={frame.banner} zone={frame.zone} /></div>}
        {heading && <h1>{view === "manage" ? "Manage " + frame.banner?.product.name : heading}</h1>}
        {props.children}
      </DetailMenu.Provider>
    </InDetailsRail.Provider>
  </div>;
}
