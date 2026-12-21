import type { ComponentChildren } from "preact";
import type { Frame, ProductPage, ProductsRow, PlaceAt } from "../api";
import { estimateWords, minutes, needsCount, velocityFigure } from "../format";
import { agentRunsHref, compareHref, pageUnder, productTab, withLine, type Route } from "../router";
import { DeliveryStrip } from "../pages/Delivery";
import { bringWords } from "../parts/bring";
import { overviewOf, WorkControl, WorkStatus } from "../parts/work";
import { keepTab, lineHref, variationName } from "./crumbs";
import { DetailMenu, InDetailsRail } from "./detailContext";
import { railHref, railTitle, railView, type RailView } from "./detailLinks";
import { Mark, markOf } from "./Mark";
import { NavBar } from "./NavBar";
import { triesWords, type NavDef } from "./page";
import { destinations } from "./ProductNav";
import "./details-rail.css";

export { railTitle, railParent } from "./detailLinks";

const shapes = {
  info: "M12 3a9 9 0 1 0 .01 0 M12 7v6m0 3v.4",
  target: "M12 3a9 9 0 1 0 .01 0 M12 7a5 5 0 1 0 .01 0 M12 12h.01",
  features: "M3 4h7v7H3z M14 4h7v7h-7z M3 15h7v6H3z M14 15h7v6h-7z",
  tasks: "M3 7l2 2 4-5m3 3h9 M3 17l2 2 4-5m3 3h9",
  activity: "M2 12h5l3-8 4 16 3-8h5",
  sources: "M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z M3 10h18",
  runs: "M4 5h16v14H4z M8 9l3 3-3 3m5 0h3",
  report: "M6 3h8l4 4v14H6z M14 3v5h4 M9 12h6m-6 4h4",
  upload: "M12 16V3M7 8l5-5 5 5 M4 15v5h16v-5",
  clock: "M12 3a9 9 0 1 0 .01 0 M12 7v5l3 2",
  add: "M5 12h14M12 5v14",
  sliders: "M3 6h6m4 0h8 M3 12h11m4 0h3 M3 18h3m4 0h11 M9 4v4h4V4z M14 10v4h4v-4z M6 16v4h4v-4z",
  layers: "M3 8l9-5 9 5-9 5zM3 12l9 5 9-5M3 16l9 5 9-5",
  power: "M12 3v9 M6.3 5.8a9 9 0 1 0 11.4 0",
  next: "M9 6l6 6-6 6",
};

function Icon({ name }: { name: keyof typeof shapes }) {
  return <svg viewBox="0 0 24 24" aria-hidden="true"><path d={shapes[name]} /></svg>;
}

function Row(props: {
  label: string;
  icon?: keyof typeof shapes;
  value?: string | number;
  note?: string;
  attention?: boolean;
} & ({ href: string; external?: boolean } | { action: () => void })) {
  const content = <>
    {props.icon && <Icon name={props.icon} />}
    <span>{props.label}{props.note && <small>{props.note}</small>}</span>
    {props.value != null && <em>{props.value}</em>}
    <Icon name="next" />
  </>;
  const cls = props.attention ? "detailRow attention" : "detailRow";
  return "action" in props
    ? <button class={cls} type="button" onClick={props.action}>{content}</button>
    : <a class={cls} href={props.href} {...(props.external ? { target: "_blank", rel: "noopener" } : {})}>{content}</a>;
}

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
      <Row label="Products" href="/" icon="layers" />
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
      <Row label="Provost guide ↗" href="https://github.com/buwilliams/provost#readme" external />
      <form method="post" action="/signout"><button class="detailRow" type="submit">Sign out</button></form>
    </Group>
  </nav>;
}

function ProductMenu({ frame, page, base, view, again }: {
  frame: Frame; page: ProductPage; base: string; view: RailView | null; again?: () => void;
}) {
  const b = frame.banner!;
  const links = destinations(base);
  const count = b.needs ? needsCount(b.needs) : 0;
  const active = page.work?.running ?? b.product.running;
  const paused = page.control?.paused ?? (page.work ? page.work.overview?.action === "resume" || page.work.hold !== "none" : b.product.paused || b.product.halted);
  const needs = <Row label="Needs you" icon="info" href={links["Needs you"]} value={count || undefined} attention={!!count} />;
  const requests = frame.sessions && <Row label="Requests" icon="runs" action={() => window.dispatchEvent(new Event("provost:requests"))} />;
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
    <div class="detailWork">
      {page.work && <WorkStatus base={base} work={page.work} count={count} />}
      {again && <WorkControl key={b.product.id} product={b.product.id} locked={b.record.read_only} again={again}
        control={page.control ?? { paused, inherited: null }} />}
    </div>
    <Group>
      <Row label="Work details" icon="tasks" href={pageUnder(base, "leaving")} />
      <Row label="Run limits" icon="clock" href={pageUnder(base, "limits")} />
    </Group>
    <Group>{needs}{requests}</Group>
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
    : "Describe the Product to the Agent or add files to Sources.";
  return <nav aria-label="Product">
    {count > 0 && <Group>{needs}</Group>}
    {setup && <Row label="Product setup" note={setup.halted ? "Paused" : bringWords(setup.state)}
      href={pageUnder(base, "brought")} attention={setup.state === "could_not"} />}
    {discovering && <p class="detailNote">{hint}</p>}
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
    </Group>
    <Group><Row label="Manage Product" icon="sliders" href={railHref(base, "manage")} note={paused ? "Work is paused." : undefined} /></Group>
  </nav>;
}

function Lines({ nav }: { nav: { def: NavDef; route: Route } }) {
  const choices = nav.def.lines;
  if (!choices || !nav.route.product) return null;
  const { of } = choices;
  const rows = choices.lines?.filter((row, i) => !i || row.state === "live" || row.in_view);
  if (!rows?.length || (rows.length === 1 && !of)) return null;
  const compare = <Row label="Variations" href={compareHref(nav.route.product, of, nav.route.line)} />;
  if (rows.length === 1) return compare;
  const selected = rows.find(row => row.in_view) ?? rows[0]!;
  const view = railView(nav.route);
  return <details class="detailLines" key={nav.route.address}>
    <summary>{variationName(selected, of)}</summary>
    {rows.map(row => <a key={row.n} class="detailRow" href={view ? railHref(lineHref(row, of), view) : keepTab(lineHref(row, of), nav.route.address)}
      aria-current={row.n === selected.n ? "true" : undefined} title={row.words ? triesWords(row.words) : undefined}>
      {variationName(row, of)}{row.state === "set_aside" ? ", set aside" : row.state === "landed" ? ", landed" : ""}
    </a>)}
    {compare}
  </details>;
}

export function DetailsRail(props: {
  frame: Frame; route: Route; nav?: { def: NavDef; route: Route } | null;
  data?: unknown; again?: () => void; children: ComponentChildren;
}) {
  const { frame, route, nav, again } = props;
  const view = railView(route);
  let menu: ComponentChildren = null;
  if (route.name === "products" && view) {
    const page = (props.data as PlaceAt<"products"> | undefined)?.page;
    menu = <WorkspaceMenu decisions={view === "decisions"} products={page?.products ?? []} />;
  }
  if (route.name === "product" && frame.banner && view !== "summary") {
    const page = (props.data as PlaceAt<"product"> | undefined)?.page;
    const base = withLine(frame.banner.product.href, { v: route.line });
    if (page) menu = <ProductMenu frame={frame} page={page} base={base} view={view} again={again} />;
  }
  const warning = frame.banner?.record && frame.banner.needs && markOf(frame.banner, frame.zone);
  const pause = warning && ["halted", "paused", "not_started"].includes(warning.what);
  const heading = view && view !== "summary" && railTitle(route);
  return <div class="detailRail">
    <InDetailsRail.Provider value>
      <DetailMenu.Provider value={menu}>
        {warning && frame.banner && !pause && <div class="detailWarning"><Mark banner={frame.banner} zone={frame.zone} /></div>}
        {heading && <h1>{view === "manage" ? "Manage " + frame.banner?.product.name : heading}</h1>}
        {nav && <Lines nav={nav} />}
        {nav && nav.def.tabs.length > 1 && <NavBar {...nav} />}
        {props.children}
      </DetailMenu.Provider>
    </InDetailsRail.Provider>
  </div>;
}
