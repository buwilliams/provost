import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { read, type Frame, type PlaceAt, type ProductsPage } from "../api";
import { minutes, standingWords, velocityFigure } from "../format";
import { hearChanges, hearProducts, hearRuns } from "../live";
import { compareHref, productTab, type Route } from "../router";
import { Commands, openCommands } from "./Commands";
import type { Choice } from "./commandSearch";
import { WorkspaceMenu } from "./DetailsRail";
import { provostMenu } from "./detailLinks";
import { InterfaceUpdate } from "./TopBar";
import { conversationName, ready, sessionDescription, sessionLocation, sessionState, SessionMenu } from "./SessionMenu";
import { installationViews, sessionHref, type Dock } from "./SessionDock";
import { RailFiles } from "./RailFiles";
import type { NavDef } from "./page";
import type { Part } from "./crumbs";
import type { Edge } from "./TalkEdge";
import { sourceHref } from "../parts/sourceData";
import { sourceAddress } from "./Talk";
import { Icon } from "./WorkspaceIcon";
import { InDetailsRail } from "./detailContext";
import { WorkspacePane } from "./WorkspacePane";
import { activityHref, addressOf, capital, collections, destination, lineLabel, recordOf } from "./workspaceTabs";
import { useWorkspace } from "./useWorkspace";
import { TabEdits } from "./Drafts";
import { PendingWork } from "./PendingWork";
import { useRailWidth } from "./useRailWidth";
import "./workspace.css";

const themeNames = {
  Walnut: "walnut",
  Paper: "paper",
  Pine: "pine",
  Dusk: "dusk",
  "Catppuccin Mocha": "mocha",
  "Tokyo Night": "tokyo",
  Nord: "nord",
  Dracula: "dracula",
  Gruvbox: "gruvbox",
  "Rosé Pine": "rose",
  "Solarized Light": "solarized",
  "Catppuccin Latte": "latte",
} as const;
type Theme = keyof typeof themeNames;
const themes = Object.keys(themeNames) as Theme[];
function savedTheme(): Theme {
  try {
    const saved = localStorage.getItem("provost.workspace.theme");
    return themes.find(theme => theme === saved) ?? "Walnut";
  } catch {
    return "Walnut";
  }
}

function usePortfolio(given?: ProductsPage) {
  const [portfolio, set] = useState(given);
  const [failure, warn] = useState("");
  useEffect(() => {
    if (given) {
      set(given);
      warn("");
      return;
    }
    let ticket = 0;
    let timer: number | undefined;
    async function refresh() {
      timer = undefined;
      const turn = ++ticket;
      try {
        const { page } = await read<PlaceAt<"products">>("place");
        if (turn === ticket) {
          set(page);
          warn("");
        }
      } catch (error) {
        if (turn === ticket) warn(String(error));
      }
    }
    const soon = () => {
      timer ??= window.setTimeout(refresh, 500);
    };
    const stop = [
      hearChanges(soon),
      hearProducts(soon),
      hearRuns(event => {
        if (event.moved) soon();
      }),
    ];
    window.addEventListener("focus", soon);
    void refresh();
    return () => {
      ticket++;
      stop.forEach(end => end());
      window.removeEventListener("focus", soon);
      clearTimeout(timer);
    };
  }, [given]);
  return { portfolio: given ?? portfolio, failure };
}

type Pane = "workspace" | "session";
interface Props {
  frame: Frame;
  route: Route;
  portfolio?: ProductsPage;
  data?: unknown;
  nav?: { def: NavDef; route: Route } | null;
  crumbs?: Part[] | null;
  pageError?: ComponentChildren;
  children: ComponentChildren;
  again?: () => void;
  requests(edge: Edge, requestsOnly: boolean): ComponentChildren;
  edge: Edge;
  live: boolean;
  fresh: number;
  dock: Dock;
}

function SearchButton({ compact = false }: { compact?: boolean }) {
  return (
    <button
      type="button"
      class="wsSearch"
      aria-label="Search sessions, pages and actions"
      title="Search sessions, pages and actions"
      aria-haspopup="dialog"
      aria-controls="commands"
      aria-keyshortcuts="Control+k Meta+k"
      onClick={openCommands}
    >
      <Icon name="search" />
      {!compact && <kbd>{/Mac/.test(navigator.platform) ? "⌘ K" : "Ctrl K"}</kbd>}
    </button>
  );
}

function metrics(b: NonNullable<Frame["banner"]>, compact = false) {
  const missing = compact ? "—" : "Not yet measured";
  const velocity = velocityFigure(b.velocity.value, b.velocity.standing, 2);
  const standing = compact ? "" : standingWords(b.velocity.standing);
  return {
    velocity: velocity === null ? missing : [velocity, standing].filter(Boolean).join(" "),
    pace: b.pace.last ? minutes(b.pace.last.minutes) : missing,
  };
}

export function Workspace(props: Props) {
  const { frame, route, dock, edge } = props;
  const { portfolio, failure } = usePortfolio(props.portfolio);
  const [theme, setTheme] = useState(savedTheme);
  const [palette, showPalette] = useState(false);
  const [left, showLeft] = useState(true);
  const [navOpen, showNav] = useState(true);
  const [sessionsOpen, showSessions] = useState(false);
  const [needsOpen, showNeeds] = useState(false);
  const [mobile, switchTo] = useState<Pane>("workspace");
  const rail = useRailWidth(edge.window);
  const small = edge.window <= 680;
  const themeMenu = useRef<HTMLDivElement>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const details = useRef<HTMLDivElement>(null);
  const navigation = useRef<HTMLDivElement>(null);
  const selectedRow = useRef<HTMLDivElement>(null);
  const state = useWorkspace(props, dock, portfolio, () => switchTo("session"));
  const { layout, navigate, visit, selected, active } = state;
  const { collection, menu, home, settings, page, tab } = destination(route, location.hash);
  const product = frame.banner?.product;
  const record = recordOf(route);
  const heading = state.heading;
  const base = product ? addressOf(product.id, frame.line) : "/";
  const root = product ? addressOf(product.id, frame.line, record, route.f) : "/";
  const variation = lineLabel(frame.in_view);
  const name = [product?.name ?? "Provost", variation, record && heading, record].filter(Boolean).join(" · ");
  const target = product ? { product: product.id, line: frame.line, thing: record } : {};
  const view = product
    ? route.name === "need"
      ? route.thing
      : route.name === "variations"
        ? "Variations"
        : tab === "deploy" || tab === "delivery"
          ? "Delivery"
          : tab === "velocity" || tab === "pace"
            ? page
            : undefined
    : Object.hasOwn(installationViews, page)
      ? page
      : undefined;
  const intake = sourceAddress({ ...route, line: frame.line }, product, record);
  const current = selected ?? state.inline;
  const picker = dock.form === "Sessions";
  const requests = dock.form === "Requests";
  const previous = useRef(route.address);
  const isEmpty = !active && !current && !requests && !layout.groups[layout.focus]!.tabs.length;
  useLayoutEffect(() => {
    document.documentElement.dataset.workspaceTheme = themeNames[theme];
    try {
      localStorage.setItem("provost.workspace.theme", theme);
    } catch {
      /* Private browsing */
    }
    return () => {
      delete document.documentElement.dataset.workspaceTheme;
    };
  }, [theme]);
  useLayoutEffect(() => {
    if (route.address !== previous.current && navigation.current) navigation.current.scrollTop = 0;
    previous.current = route.address;
    if (menu) switchTo("workspace");
  }, [route.address, location.hash]);
  useLayoutEffect(() => {
    if (sessionsOpen) selectedRow.current?.scrollIntoView?.({ block: "nearest" });
  }, [sessionsOpen, current?.id]);
  useLayoutEffect(() => {
    if (dock.form) {
      showLeft(true);
      showNav(true);
      switchTo("workspace");
    }
  }, [dock.form]);
  useEffect(() => {
    const outside = (e: Event) => {
      if (!themeMenu.current?.contains(e.target as Node)) showPalette(false);
    };
    const escape = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || document.querySelector("dialog[open]")) return;
      if (palette) showPalette(false);
      else if (dock.form) dock.close();
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      document.removeEventListener("keydown", escape);
    };
  }, [palette, dock.form]);

  function reveal() {
    showLeft(true);
    showNav(true);
    switchTo("workspace");
  }
  function products() {
    reveal();
    navigate("/");
  }
  const level = record && {
    OUT: { kind: "Outcome", list: "outcomes" },
    REL: { kind: "Release", list: "releases" },
    FEA: { kind: "Feature", list: "features" },
  }[record.slice(0, 3)];
  function parentLink() {
    if (!product || (!record && !collection)) return { label: "All Products", href: "/" };
    if (level) return { label: capital(level.list) + " in " + product.name, href: productTab(base, level.list) };
    if (record) {
      const feature = route.f || frame.path.find(c => c.stop === "feature")?.id;
      if (feature) return { label: feature + " in " + product.name, href: addressOf(product.id, frame.line, feature) };
    }
    return { label: product.name, href: base };
  }
  const backTarget = parentLink();
  const scopeTitle = settings ? "Settings" : collection ? capital(collection) : heading || product?.name || "Products";
  const navTitle = dock.form ?? scopeTitle;
  const backLabel = dock.form ? scopeTitle : backTarget.label;
  const atRoot = home && !dock.form;
  function back() {
    reveal();
    if (dock.form) dock.close();
    else navigate(backTarget.href);
  }
  function launch(forView = false) {
    if (!dock.canCreate) return;
    dock.create(
      forView && route.name === "run"
        ? { ...target, view_run: route.thing ?? undefined }
        : forView && view
          ? { ...target, thing: undefined, view }
          : target,
    );
    switchTo("session");
  }
  const start = (
    <button
      class="wsStart"
      type="button"
      title={"Start agent session for " + name}
      aria-label={"Start agent session for " + name}
      disabled={!dock.canCreate}
      onClick={() => launch()}
    >
      <Icon name="agent" />
      Start agent session
    </button>
  );
  const contextual = !menu && active && !active.session && !!(view || route.name === "run");
  const startView = contextual && (
    <button
      type="button"
      disabled={!dock.canCreate}
      title={"Start agent session for " + (view ?? route.thing)}
      onClick={() => launch(true)}
    >
      <Icon name="agent" />
      Start agent session for this view
    </button>
  );
  const empty = (
    <div class="sessionStart">
      <strong>Provost Agent</strong>
      {product && <span>{name}</span>}
      {!dock.busy && !dock.warning && (
        <button type="button" disabled={!dock.canCreate} onClick={() => launch()}>
          Start agent session
        </button>
      )}
    </div>
  );
  const toggle = (title: string, open: boolean, set: (b: boolean) => void) => ({
    title: (open ? "Collapse " : "Expand ") + title,
    run() {
      showLeft(true);
      switchTo("workspace");
      set(!open);
    },
  });
  const navToggle = toggle(navTitle, navOpen, showNav);
  const sessionsToggle = toggle("Open sessions", sessionsOpen, showSessions);
  const needsToggle = toggle("Needs You", needsOpen, showNeeds);
  const linkText = dock.linked ? "Unlink session" : "Link session";
  const leftText = left ? "Hide rail" : "Show rail";
  const actions: Choice[] = [
    { title: "Product list", keywords: "home", run: products },
    { title: "Start agent session", keywords: "new conversation", detail: name, quick: true, run: () => launch() },
    { title: "Open sessions", detail: "All Products", keywords: "saved conversations detached history", run: dock.openMenu },
    { title: "Requests", detail: name, quick: true, run: dock.openRequests },
    { title: linkText, quick: true, run: dock.toggleLink },
    { ...navToggle, keywords: "Products navigation" },
    needsToggle,
    sessionsToggle,
    ...themes.map(value => ({
      title: value,
      detail: "Theme",
      keywords: "colors appearance theme",
      run: () => setTheme(value),
    })),
  ];
  if (contextual) actions.push({ title: "Start agent session for this view", detail: view ?? page, run: () => launch(true) });
  if (!atRoot) actions.push({ title: "Back", detail: backLabel, run: back });
  if (!small)
    actions.push(
      { title: leftText, keywords: "navigation", run: () => showLeft(!left) },
      { title: "Reset rail width", run: rail.reset },
    );
  if (!dock.linked && current) actions.push({ title: "Go to session record", run: () => navigate(sessionHref(current)) });
  if (intake && !frame.banner?.record.read_only)
    actions.push(
      {
        title: "Add files",
        detail: name,
        run: () => {
          reveal();
          fileInput.current?.click();
        },
      },
      { title: "Add Sources", detail: name, href: intake, run: () => navigate(intake) },
    );
  if (active) {
    actions.push(
      { title: "Split right", keywords: "vertical", run: () => state.split("right") },
      { title: "Split below", keywords: "horizontal", run: () => state.split("below") },
      { title: "Close tab", detail: state.breadcrumb(active), run: () => state.close(layout.focus, active) },
    );
    if (layout.groups.length > 1)
      actions.push(
        { title: "Merge panes", run: state.merge },
        { title: "Focus other pane", run: () => state.focus(1 - layout.focus) },
        { title: "Move tab to other pane", run: () => state.move(layout.focus, active.key, 1 - layout.focus) },
      );
  }
  for (const [i, g] of layout.groups.entries())
    for (const item of g.tabs) {
      actions.push({ title: "Focus " + item.label, detail: state.breadcrumb(item), run: () => state.focus(i, item.key) });
    }
  function row(text: string, href: string, icon: Parameters<typeof Icon>[0]["name"], extra?: string) {
    // A bookmark can omit the default Variation or put its parameters in a different order.
    const deeper = collections.some(key => capital(key) === text);
    const here = !deeper && page === text && (text !== "Velocity" || route.name === "product");
    return (
      <a key={text} class="wsRow" href={href} aria-current={here ? "page" : undefined}>
        <Icon name={icon} />
        <span>{text}</span>
        {extra && <small>{extra}</small>}
        {deeper && <Icon name="more" />}
      </a>
    );
  }
  function nav() {
    if (picker)
      return (
        <SessionMenu
          rows={dock.sessions}
          product={product?.id}
          products={state.names}
          active={current}
          detached={dock.detached}
          busy={dock.busy}
          choose={visit}
          detach={state.detach}
          onNavigate={dock.revealPage}
        >
          <button onClick={dock.openRequests}>
            Requests{props.fresh > 0 && <span class="requestCount">{props.fresh}</span>}
          </button>
          {intake && !frame.banner?.record.read_only && (
            <a href={intake} onClick={dock.revealPage}>
              Add Sources
            </a>
          )}
        </SessionMenu>
      );
    if (requests) return null;
    if (settings)
      return (
        <div class="wsIndex">
          {start}
          <div class="detailRail">
            <WorkspaceMenu products={portfolio?.products ?? []} decisions={false} />
          </div>
        </div>
      );
    if (!product || !frame.banner)
      return (
        <nav class="wsIndex" aria-label="Products">
          {portfolio?.products.map(p => {
            const { velocity, pace } = metrics(p.banner, true);
            return (
              <a
                class="wsProducts"
                href={p.href}
                key={p.id}
                onClick={e => {
                  if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
                  e.preventDefault();
                  state.openProduct(p.id, p.href);
                }}
              >
                <span>
                  {p.name}
                  <small>
                    Velocity {velocity} · Pace {pace}
                  </small>
                </span>
                <Icon name="more" />
              </a>
            );
          })}
          {portfolio && !portfolio.products.length && (
            <a href="/#new" class="wsRow">
              <Icon name="add" />
              New Product
            </a>
          )}
          {failure && (
            <p role="alert" title={failure}>
              Products unavailable
            </p>
          )}
          <hr />
          {start}
        </nav>
      );
    const values = metrics(portfolio?.products.find(p => p.id === product.id)?.banner ?? frame.banner);
    const at = record ? "&at=" + record : "";
    const icons = { outcomes: "target", releases: "layers", features: "features" } as const;
    const kind = level ? level.kind : record ? "Task" : "Product";
    return (
      <nav class="wsIndex" aria-label={collection ? navTitle : kind}>
        {record && !collection && <small class="wsDetail">{heading === record ? kind : kind + " · " + record}</small>}
        {start}
        {collection ? (
          <div class="detailRail wsCollection">
            <InDetailsRail.Provider value>{props.children}</InDetailsRail.Provider>
          </div>
        ) : (
          <>
            {!record && (
              <>
                <hr />
                {collections.map(key => row(capital(key), productTab(base, key), icons[key]))}
                <hr />
              </>
            )}
            {row("Specification", productTab(root, "spec"), "spec")}
            {row("Sources", record ? sourceHref(root, "here") : productTab(base, "sources"), "sources")}
            {row("Activity", activityHref(base, record), "activity")}
            {row("Runs", productTab(root, "runs"), "runs")}
            {!record && row("Delivery", productTab(base, "deploy"), "upload")}
          </>
        )}
        <div class="wsProductWide" role="group" aria-label="Product-wide">
          <div class="wsGroupLabel">Product-wide</div>
          {row("Velocity", productTab(base, "velocity") + at, "gauge", values.velocity)}
          {row("Pace", productTab(base, "pace") + at, "clock", values.pace)}
          {row("Variations", compareHref(product.id, record ?? null, frame.line), "variation", variation)}
        </div>
      </nav>
    );
  }
  const onlyMenu = small && mobile === "workspace";
  return (
    <TabEdits.Provider value={{ edits: state.edits, changed: state.changed }}>
      <div
        class="workspace"
        ref={details}
        data-left={left}
        data-pane={mobile}
        data-empty={isEmpty}
        style={{ "--rail-width": rail.width + "px" }}
        onClick={e => {
          if (e.defaultPrevented || e.button || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
          const link = (e.target as Element).closest<HTMLAnchorElement>("a[href]");
          if (!link || link.origin !== location.origin || link.target || link.hasAttribute("download")) return;
          if (link.pathname + link.search + link.hash === route.address + location.hash) {
            e.preventDefault();
            navigate(route.address + location.hash);
          }
        }}
      >
        {small && !isEmpty && (
          <nav class="wsMobile" aria-label="Workspace panes">
            <button aria-current={onlyMenu} onClick={reveal}>
              Navigation
            </button>
            {layout.groups.map((_, i) => (
              <button
                key={i}
                aria-current={!onlyMenu && layout.focus === i}
                onClick={() => {
                  switchTo("session");
                  if (layout.focus !== i) state.focus(i);
                }}
              >
                {layout.groups.length === 1 ? "Workspace" : "Pane " + (i + 1)}
              </button>
            ))}
            <SearchButton compact />
          </nav>
        )}
        <aside class="wsWest" aria-label="Navigation and open sessions">
          <header>
            <button type="button" class="wsBrand" title="Show Products" aria-label="Provost – Show Products" onClick={products}>
              <span aria-hidden="true" />
              PROVOST
            </button>
            <SearchButton />
            {!small && (
              <button type="button" title="Hide rail" aria-label="Hide rail" onClick={() => showLeft(false)}>
                <Icon name="left" />
              </button>
            )}
          </header>
          <div class="wsSplit">
            <section class="wsNav" aria-label={navTitle} data-open={navOpen}>
              <div class="wsNavBar">
                {atRoot ? (
                  <>
                    <span class="wsLabel">Products</span>
                    <button
                      type="button"
                      title="Provost settings"
                      aria-label="Provost settings"
                      onClick={() => {
                        reveal();
                        navigate(provostMenu);
                      }}
                    >
                      <Icon name="settings" />
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    class="wsBack"
                    title={navTitle + " — Back to " + backLabel}
                    aria-label={navTitle + ", back to " + backLabel}
                    onClick={back}
                  >
                    <Icon name="back" />
                    <span>{navTitle}</span>
                  </button>
                )}
                <button
                  class="wsToggleNav"
                  title={navToggle.title}
                  aria-label={navToggle.title}
                  aria-controls="wsNavigation"
                  aria-expanded={navOpen}
                  onClick={navToggle.run}
                >
                  <Icon name={navOpen ? "collapse" : "expand"} />
                </button>
              </div>
              <div id="wsNavigation" class="main" ref={navigation} hidden={!navOpen}>
                {nav()}
                {props.requests(
                  {
                    ...edge,
                    folded: !navOpen || !requests || (small ? !onlyMenu : !left),
                    fold: folded => {
                      if (folded) dock.close();
                      else dock.openRequests();
                    },
                  },
                  true,
                )}
              </div>
            </section>
            <PendingWork portfolio={portfolio} open={needsOpen} toggle={needsToggle.run} />
            <section class="wsSessions" aria-label="Open sessions" data-open={sessionsOpen}>
              <div class="wsNavBar">
                <span class="wsLabel">
                  Open sessions <b class="wsCount">{dock.openSessions.length}</b>
                  {props.fresh > 0 && (
                    <span class="wsUnread" title="Unread replies">
                      {props.fresh}
                    </span>
                  )}
                </span>
                <button
                  type="button"
                  class="sessionPicker"
                  title="Search live and saved sessions"
                  aria-label="Search live and saved sessions"
                  aria-expanded={picker}
                  onClick={dock.openMenu}
                >
                  <Icon name="search" />
                </button>
                <button
                  class="wsToggleSessions"
                  aria-controls="wsOpenSessions"
                  aria-expanded={sessionsOpen}
                  aria-label={sessionsToggle.title}
                  title={sessionsToggle.title}
                  onClick={sessionsToggle.run}
                >
                  <Icon name={sessionsOpen ? "collapse" : "expand"} />
                </button>
              </div>
              <div id="wsOpenSessions" hidden={!sessionsOpen}>
                {dock.openSessions.map(s => (
                  <div class="wsOpenRow" key={s.id} ref={s.id === current?.id ? selectedRow : undefined}>
                    <button
                      class="wsSession"
                      onClick={() => visit(s)}
                      disabled={dock.busy}
                      aria-current={s.id === current?.id}
                      title={sessionDescription(s)}
                    >
                      <span class="sessionDot" data-state={ready(s) ? "ready" : s.state} />
                      <span>
                        {conversationName(s)}
                        <small>{state.breadcrumb(state.describe(s)).replace(/ \/ Session$/, "")}</small>
                      </span>
                      <small>{sessionState(s)}</small>
                    </button>
                    <button
                      class="wsClose"
                      aria-label={"Close session " + conversationName(s) + " · " + sessionLocation(s, state.names)}
                      disabled={dock.busy}
                      title="Detach and leave the agent running"
                      onClick={() => state.detach(s)}
                    >
                      ×
                    </button>
                  </div>
                ))}
                {!dock.openSessions.length && <p>No open sessions.</p>}
              </div>
            </section>
          </div>
          <div class="wsAlerts">
            <InterfaceUpdate />
            {frame.update && <span role="status">Provost {frame.update} is ready. Restart to update.</span>}
            {frame.stand_in && <span role="status">A stand-in agent is playing</span>}
            {!props.live && <span role="status">Not live</span>}
          </div>
          <RailFiles address={intake || null} input={fileInput} route={route} frame={frame} onNavigate={dock.revealPage}>
            <button
              class="sessionLink"
              aria-pressed={dock.linked}
              disabled={dock.busy}
              title={linkText}
              onClick={dock.toggleLink}
            >
              <Icon name={dock.linked ? "link" : "unlink"} />
              {dock.linked ? "Linked" : "Unlinked"}
            </button>
            <div class="wsThemes" ref={themeMenu}>
              {palette && (
                <div class="wsThemeList">
                  {themes.map(t => (
                    <button
                      type="button"
                      class="wsRow"
                      key={t}
                      aria-current={t === theme}
                      onClick={() => {
                        setTheme(t);
                        showPalette(false);
                      }}
                    >
                      <span class="swatch" data-swatch={themeNames[t]} />
                      {t}
                    </button>
                  ))}
                </div>
              )}
              <button
                class="wsRow"
                type="button"
                title={"Theme, " + theme}
                aria-label={"Theme, " + theme}
                aria-expanded={palette}
                onClick={() => showPalette(!palette)}
              >
                <span class="swatch" data-swatch={themeNames[theme]} />
                <span>{theme}</span>
              </button>
            </div>
          </RailFiles>
          {!small && (
            <div
              role="separator"
              tabIndex={0}
              aria-label="Resize rail"
              aria-orientation="vertical"
              class="wsResize"
              {...rail.separator}
            />
          )}
        </aside>
        <main id="sessionDock">
          {props.pageError}
          {dock.warning && (
            <p role="alert">
              Sessions unavailable. {dock.warning} <button onClick={dock.refresh}>Retry</button>
            </p>
          )}
          {(dock.problem || state.notice) && <p role="alert">{dock.problem || state.notice}</p>}
          {dock.busy && <p role="status">Opening session…</p>}
          <div class="wsGroups" data-axis={layout.axis}>
            {layout.groups.map((_, i) => (
              <WorkspacePane
                key={i}
                state={state}
                index={i}
                dock={dock}
                showRail={!left && !small && i === 0 ? () => showLeft(true) : undefined}
                start={empty}
                startView={startView}
              />
            ))}
          </div>
        </main>
        <Commands
          frame={frame}
          route={route}
          data={props.data}
          portfolio={portfolio}
          sessions={dock.sessions}
          choose={visit}
          navigate={navigate}
          actions={actions}
          details={details}
          reveal={reveal}
        />
      </div>
    </TabEdits.Provider>
  );
}
