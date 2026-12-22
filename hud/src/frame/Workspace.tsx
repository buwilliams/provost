import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { read, type Frame, type PlaceAt, type ProductsPage, type Session } from "../api";
import { minutes, velocityFigure } from "../format";
import { hearChanges, hearProducts, hearRuns } from "../live";
import { go, withLine, type Route } from "../router";
import { Commands, openCommands } from "./Commands";
import type { Choice } from "./commandSearch";
import { DetailsRail, railParent, railTitle } from "./DetailsRail";
import { provostMenu } from "./detailLinks";
import { InterfaceUpdate } from "./TopBar";
import { conversationName, ready, sessionDescription, sessionLocation, sessionState, SessionMenu } from "./SessionMenu";
import { runHref, sessionHref, type Dock } from "./SessionDock";
import { RailFiles } from "./RailFiles";
import type { NavDef } from "./page";
import type { Part } from "./crumbs";
import type { Edge } from "./TalkEdge";
import "./workspace.css";

const paths = {
  left: "M3 5h18v14H3z M9 5v14",
  more: "M9 6l6 6-6 6", back: "M15 6l-6 6 6 6", up: "M6 15l6-6 6 6",
  grow: "M4 10V4h6 M20 14v6h-6 M4 4l6 6 M20 20l-6-6", shrink: "M10 4v6H4 M14 20v-6h6 M4 4l6 6 M20 20l-6-6",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0 M15 15l6 6",
  add: "M5 12h14M12 5v14",
  jump: "M5 19L19 5M7 5h12v12",
  link:"M10 7l2-2a5 5 0 0 1 7 7l-2 2 M14 17l-2 2a5 5 0 0 1-7-7l2-2 M9 15l6-6",
  unlink:"M10 7l2-2a5 5 0 0 1 7 7l-2 2 M14 17l-2 2a5 5 0 0 1-7-7l2-2 M4 3l2 2m12 14l2 2",
};
function Icon({ name }: { name: keyof typeof paths }) {
  return <svg class="wsIcon" viewBox="0 0 24 24" aria-hidden="true"><path d={paths[name]} /></svg>;
}

const themeNames = {
  "Walnut": "walnut",
  "Paper": "paper",
  "Pine": "pine",
  "Dusk": "dusk",
  "Catppuccin Mocha": "mocha",
  "Tokyo Night": "tokyo",
  "Nord": "nord",
  "Dracula": "dracula",
  "Gruvbox": "gruvbox",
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
  } catch { return "Walnut"; }
}

function usePortfolio(given?: ProductsPage) {
  const [portfolio, set] = useState(given);
  const [failure, warn] = useState("");
  useEffect(() => {
    if (given) { set(given); warn(""); return; }
    let ticket = 0;
    let timer: number | undefined;
    async function refresh() {
      timer = undefined;
      const turn = ++ticket;
      try {
        const { page } = await read<PlaceAt<"products">>("place");
        if (turn === ticket) { set(page); warn(""); }
      } catch (error) {
        if (turn === ticket) warn(String(error));
      }
    }
    const soon = () => { timer ??= window.setTimeout(refresh, 500); };
    const stop = [hearChanges(soon), hearProducts(soon), hearRuns(event => { if (event.moved) soon(); })];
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
  return <button type="button" class="wsSearch" aria-label="Search sessions, pages and actions" title="Search sessions, pages and actions"
    aria-haspopup="dialog" aria-controls="commands" aria-keyshortcuts="Control+k Meta+k" onClick={openCommands}>
    <Icon name="search" />{!compact && <kbd>{/Mac/.test(navigator.platform) ? "⌘ K" : "Ctrl K"}</kbd>}
  </button>;
}

export function Workspace(props: Props) {
  const { frame, route, dock, edge } = props;
  const product = frame.banner?.product;
  const { portfolio, failure } = usePortfolio(props.portfolio);
  const [theme, setTheme] = useState(savedTheme);
  const [left, showLeft] = useState(true);
  const [navOpen, showNav] = useState(true);
  const [sessionsOpen, showSessions] = useState(true);
  const selectedRow = useRef<HTMLDivElement>(null);
  const lastShownSession = useRef<string | undefined>(undefined);
  const productsById = new Map(portfolio?.products.map(p => [p.id, p.name]));
  if (product) productsById.set(product.id, product.name);
  // Returning to the list is local to navigation. Changing the route here
  // would also switch the linked terminal and its Product tabs.
  const [browsing, browse] = useState(false);
  const [full, expand] = useState(false);
  const [mobile, switchTo] = useState<Pane>("workspace");
  const railVisible = edge.window > 680 ? left : mobile === "workspace";
  const picker = dock.form === "Sessions";
  const [palette, showPalette] = useState(false);
  const themeMenu = useRef<HTMLDivElement>(null);
  const details = useRef<HTMLDivElement>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const tabs = useRef<HTMLDivElement>(null);
  const restore = useRef<HTMLButtonElement>(null);
  const positions = useRef(new Map<string, number>());
  const trail = useRef<{ label: string; href: string }[]>([]);
  const current = dock.active;
  const view = dock.form;
  const address = route.address;
  const home = product ? withLine(product.href, { v: route.line ?? undefined }) : provostMenu;
  const crumb = props.crumbs?.at(-1);
  const name = railTitle(route) ?? (address === home ? product?.name ?? "Provost" : crumb?.label ?? product?.name ?? "Products");
  const parent = props.crumbs?.at(-2);
  const trailIndex = trail.current.findIndex(at => at.href === address);
  const from = trailIndex > 0 ? trail.current[trailIndex-1] : undefined;
  const ancestor = railParent(route);
  const hash = window.location.hash;
  const planForm = hash === "#plan-spec" || hash === "#plan-repo";
  const onboarding = !product && (planForm || hash === "#plan" || hash === "#new" || hash === "#bring");
  const atList = browsing || (address === "/" && !onboarding);
  const list = atList && !picker && view !== "Requests";
  const root = address === home && !view && !onboarding;
  const back = planForm ? "/#plan" : hash === "#plan" ? "/#new"
    : onboarding ? from?.href ?? "/" : from?.href ?? ancestor ?? parent?.href ?? home;
  const scopeName = product?.name ?? "Provost";
  const backLabel = root || atList ? "Products"
    : view === "Add Sources" ? (ancestor === "/" ? "Products" : "Add Sources")
    : view ? name : planForm ? "Start with a plan" : hash === "#plan" ? "New Product"
    : back === "/" ? "Products" : back === home ? scopeName
    : from?.label ?? (ancestor && ancestor !== parent?.href ? "Back" : parent?.label) ?? "Back";

  useLayoutEffect(() => {
    document.documentElement.dataset.workspaceTheme = themeNames[theme];
    try { localStorage.setItem("provost.workspace.theme", theme); } catch { /* Private browsing */ }
    return () => { delete document.documentElement.dataset.workspaceTheme; };
  }, [theme]);
  useLayoutEffect(() => {
    const pane = details.current;
    if (!pane) return;
    const key = list ? "products" : [address, view, onboarding ? hash : ""].join("|");
    pane.scrollTop = positions.current.get(key) ?? 0;
    return () => { positions.current.set(key, pane.scrollTop); };
  }, [address, view, onboarding, hash, list]);
  // The hash can change before the new page arrives. Only trim the
  // trail when the destination address is actually on screen.
  useLayoutEffect(() => {
    if (trailIndex >= 0) {
      trail.current.length = trailIndex + 1;
      trail.current[trailIndex] = { href:address, label:name };
    }
    else trail.current = [];
  }, [address]);
  useLayoutEffect(() => {
    browse(false);
    switchTo("workspace");
  }, [address, hash]);
  useLayoutEffect(() => {
    if (dock.form) reveal();
  }, [dock.form]);
  useLayoutEffect(() => {
    if (dock.focus) { expand(false); switchTo("session"); }
  }, [dock.focus]);
  useLayoutEffect(() => {
    const tab = tabs.current?.querySelector<HTMLElement>('[aria-selected="true"]');
    if (tab) tab.parentElement?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [current?.id, mobile, left, full, dock.tabs.length]);
  useLayoutEffect(() => {
    // Follow a new selection, including one made while the list was hidden.
    // Closing a different row or resizing the list should keep the reader's place.
    if (!sessionsOpen || !railVisible || current?.id === lastShownSession.current) return;
    selectedRow.current?.scrollIntoView?.({ block:"nearest" });
    lastShownSession.current = current?.id;
  }, [current?.id, sessionsOpen, railVisible]);
  useLayoutEffect(() => {
    const outside = (e: Event) => {
      if (!themeMenu.current?.contains(e.target as Node)) showPalette(false);
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || document.querySelector("dialog[open]")) return;
      if (palette) showPalette(false);
      else if (picker) dock.revealPage();
      else if (full) toggleFull();
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      document.removeEventListener("keydown", key);
    };
  }, [palette, picker, full]);

  function showRail() {
    showLeft(true);
    switchTo("workspace");
  }
  function reveal() {
    showRail();
    showNav(true);
  }
  function toggleFull() {
    showRail();
    expand(!full);
    restore.current?.focus({ preventScroll:true });
  }
  function products() {
    if (view) dock.revealPage();
    reveal();
    browse(true);
  }
  function navigate(href: string) {
    openItem();
    if (href !== location.pathname + location.search + location.hash) go(href);
  }
  function openItem(event?: MouseEvent) {
    if (event && (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey || event.button)) return;
    // Also reveal the record on same-address clicks, when the router
    // leaves the URL alone and no route effect will close the list.
    dock.revealPage();
    reveal();
    browse(false);
  }
  function toHome() {
    navigate(home);
    if (details.current) details.current.scrollTop = 0;
  }
  function goBack() {
    if (root) products();
    else if (view === "Add Sources" && ancestor) navigate(ancestor);
    else if (view) { dock.close(); reveal(); }
    else if (back) navigate(back);
  }
  function choose(s: Session) {
    expand(false);
    switchTo("session");
    if (dock.linked) browse(false);
    dock.visit(s);
  }
  function closeSession(s: Session) {
    return <button type="button" class="wsClose" disabled={dock.busy}
      aria-label={"Close session " + conversationName(s) + " · " + sessionLocation(s, productsById)}
      title="Close session here and leave the agent running" onClick={() => dock.detach(s)}>×</button>;
  }
  function create() {
    expand(false);
    switchTo("session");
    dock.create();
  }
  function menu() {
    if (navOpen || !picker) dock.openMenu();
    reveal();
  }
  function openFiles() {
    reveal();
    fileInput.current?.click();
  }
  function setPane(pane: Pane) {
    expand(false);
    switchTo(pane);
  }
  function sectionToggle(name: string, open: boolean, setOpen: (value: boolean) => void) {
    return {
      title: (open ? "Collapse " : "Expand ") + name,
      run() { showRail(); setOpen(!open); },
    };
  }
  const navToggle = sectionToggle("Products", navOpen, showNav);
  const sessionsToggle = sectionToggle("Open sessions", sessionsOpen, showSessions);
  const jump = !dock.linked && current ? sessionHref(current) : null;
  const linkText = dock.linked ? "Unlink session" : "Link session";
  const fullText = full ? "Restore workspace" : "Expand navigation to full screen";
  const leftText = left ? "Hide navigation" : "Show navigation";
  const toggleLeft = () => { showLeft(!left); expand(false); };
  const actions: Choice[] = [
    { title:"Home", detail:scopeName, run:toHome },
    { title:"Open sessions", detail:"All Products", keywords:"saved conversations detached", run:menu },
    { title:"Requests", detail:scopeName, quick:true, run:()=>{ dock.openRequests(); reveal(); } },
    { title:linkText, detail:scopeName, quick:true, run:dock.toggleLink },
    navToggle, sessionsToggle,
    ...themes.map(value => ({title:value, detail:"Theme", keywords:"colors appearance theme", run:()=>setTheme(value)})),
  ];
  if (dock.canCreate) actions.unshift({ title:"New session", detail:dock.target.name, keywords:"start agent conversation", quick:true, run:create });
  if (jump) actions.push({ title:"Go to session record", detail:dock.context.name, keywords:"jump", quick:true, run:()=>navigate(jump) });
  const intake = dock.intake;
  if (intake) actions.push({ title:"Add files", detail:dock.target.name, keywords:"upload attach", quick:true, run:openFiles },
    { title:"Add Sources", detail:dock.target.name, local:true, href:intake, run:()=>navigate(intake) });
  if (!list) actions.push({ title:"Back", detail:backLabel, run:goBack },
    { title:"Product list", keywords:"all products navigation", run:products });
  if (edge.window>680) actions.push({ title:fullText, keywords:"fullscreen rail", run:toggleFull },
    {title:leftText, keywords:"left rail", run:toggleLeft});
  else actions.push(...(["workspace","session"] as Pane[]).map(pane=>({ title:"Show "+pane, run:()=>setPane(pane) })));

  return <div class="workspace" data-left={left} data-full={full} data-pane={mobile}>
    <nav class="wsMobile" aria-label="Workspace panes">
      {(["workspace","session"] as Pane[]).map(pane=><button key={pane} aria-current={mobile===pane?"true":undefined}
        onClick={()=>setPane(pane)}>{pane==="workspace"?"Workspace":"Session"}</button>)}
      {mobile==="session" && <SearchButton compact />}
    </nav>
    <aside class="wsWest" aria-label="Navigation and open sessions">
      <header>
        <button type="button" class="wsBrand" title="Show Products" aria-label="Provost – Show Products" onClick={products}>
          <span aria-hidden="true" />PROVOST
        </button>
        <SearchButton />
        <button class="wsFull" ref={restore} type="button" title={fullText} aria-label={fullText} onClick={toggleFull}>
          <Icon name={full?"shrink":"grow"} />
        </button>
      </header>
      <div class="wsSplit">
        <section class="wsNav" aria-label="Products" data-open={navOpen}>
          <div class="wsNavBar">
            {list || !navOpen
              ? <div class="wsLabels"><span class="wsLabel">Products</span>{navOpen && <><span>Velocity</span><span>Pace</span></>}</div>
              : <button type="button" class="wsBack" title={backLabel === "Back" ? "Back" : "Back to "+backLabel} onClick={goBack}>
                  <Icon name="back" /><span>{backLabel}</span>
                </button>}
            <button type="button" class="wsToggleNav" title={navToggle.title} aria-label={navToggle.title}
              aria-controls="wsNavigation" aria-expanded={navOpen} onClick={navToggle.run}><Icon name="up" /></button>
          </div>
          <div class="main" id="wsNavigation" hidden={!navOpen} ref={details} onClickCapture={e=>{
            if (list || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            const link = (e.target as Element).closest<HTMLAnchorElement>("a[href]");
            if (!link || link.target || link.origin !== location.origin) return;
            const next = link.pathname + link.search;
            if (next === address || next === home || view) return;
            // Keep one acyclic trail. Returning through a related record or tab
            // discards its descendants instead of creating circular Back links.
            if (!trail.current.some(at => at.href === next)) {
              if (trail.current.at(-1)?.href !== address) trail.current = [{ href:address, label:name }];
              trail.current.push({ href:next, label:link.textContent?.trim() || name });
            }
          }}>
            {props.pageError}
            {list && <nav class="wsIndex" aria-label="Products">
              <a class="wsRow wsProvost" href={provostMenu} onClick={openItem}>Provost<Icon name="more" /></a>
              {portfolio?.products?.map(row=>{
                const {velocity,pace} = row.banner;
                const active = row.id===product?.id;
                const v = velocityFigure(velocity.value, velocity.standing, 2);
                return <a class="wsProducts" key={row.id} href={row.href} aria-current={active?"true":undefined}
                  onClick={openItem}>
                  <span>{row.name}</span>
                  <span title={velocity.approx ? "Approximate velocity" : undefined}>{v ?? "—"}</span>
                  <span>{pace.last ? minutes(pace.last.minutes).replace(" min","m").replace(" sec","s") : "—"}</span>
                  <Icon name="more" />
                </a>;
              })}
              <a class="wsRow wsNewProduct" href="/#new" onClick={openItem}>+ New Product</a>
              {failure && <p role="alert" title={failure}>Products unavailable</p>}
            </nav>}
            {!list && root && <h2 class="wsTitle">{scopeName}</h2>}
            {picker && <SessionMenu rows={dock.sessions} product={product?.id} products={productsById} active={current} detached={dock.detached}
              busy={dock.busy} choose={choose} detach={dock.detach} onNavigate={openItem}>
              <button type="button" disabled={!dock.canCreate} onClick={create}>New session here</button>
              <button type="button" onClick={dock.openRequests}>Requests{props.fresh>0 && <span class="requestCount">{props.fresh}</span>}</button>
              {dock.intake && <a href={dock.intake} onClick={openItem}>Add Sources</a>}
              {current?.run && <a href={runHref(current,current.run)} onClick={openItem}>Current Run · {current.run}</a>}
            </SessionMenu>}
            <div hidden={list || !!view} class="wsPage">
              <DetailsRail frame={frame} route={route} nav={props.nav} data={props.data} again={props.again}>
                {props.children}
              </DetailsRail>
            </div>
            {props.requests({...edge, folded:!navOpen || !railVisible || list || !view || picker,
              fold:folded=>{if(folded)dock.close();else dock.openRequests();}}, view === "Requests")}
          </div>
        </section>
        <section class="wsSessions" aria-label="Open sessions" data-open={sessionsOpen}>
          <div class="wsNavBar">
            <button type="button" class="wsLabel sessionPicker" aria-expanded={picker && navOpen} onClick={menu}
              title="Search live and saved sessions">Open sessions
              <span class="wsCount">{dock.openSessions.length}</span>
              {props.fresh>0 && <span class="wsUnread" title="Unread replies">{props.fresh}</span>}
              <Icon name="search" />
            </button>
            <button type="button" class="wsToggleSessions" title={sessionsToggle.title} aria-label={sessionsToggle.title}
              aria-controls="wsOpenSessions" aria-expanded={sessionsOpen} onClick={sessionsToggle.run}><Icon name="up" /></button>
          </div>
          <div id="wsOpenSessions" hidden={!sessionsOpen}>
            {dock.openSessions.map(s=><div key={s.id} class="wsOpenRow" ref={current?.id===s.id ? selectedRow : undefined}>
              <button class="wsSession" type="button" onClick={()=>choose(s)} disabled={dock.busy}
                aria-current={current?.id===s.id?"true":undefined} title={sessionDescription(s)}>
                <span class="sessionDot" data-state={ready(s)?"ready":s.state} />
                <span>{conversationName(s)}<small>{sessionLocation(s, productsById)}</small></span>
                <small>{sessionState(s)}</small>
              </button>{closeSession(s)}
            </div>)}
            {!dock.openSessions.length && dock.loaded && !dock.warning && <button class="wsRow" disabled={!dock.canCreate} onClick={create}>
              <Icon name="add" />New session</button>}
          </div>
        </section>
      </div>
      <div class="wsAlerts">
        <InterfaceUpdate />
        {frame.update && <span role="status">Provost {frame.update} is ready. Restart to update.</span>}
        {frame.stand_in && <span role="status">A stand-in agent is playing</span>}
        {!props.live && <span role="status">Not live</span>}
      </div>
      <RailFiles onNavigate={openItem} input={fileInput} address={dock.intake || null} route={route} frame={frame}>
        <button type="button" class="sessionLink" aria-pressed={dock.linked} disabled={dock.busy}
          title={linkText} onClick={dock.toggleLink}>
          <Icon name={dock.linked?"link":"unlink"} />{dock.linked?"Linked":"Unlinked"}
        </button>
        <div class="wsThemes" ref={themeMenu}>
          {palette && <div class="wsThemeList">{themes.map(t=>
            <button type="button" class="wsRow" key={t} aria-current={t===theme?"true":undefined} onClick={()=>{setTheme(t);showPalette(false);}}>
              <span class="swatch" data-swatch={themeNames[t]} />{t}
            </button>)}</div>}
          <button class="wsRow" type="button" title={"Theme, "+theme} aria-label={"Theme, "+theme} aria-expanded={palette} onClick={()=>showPalette(!palette)}>
            <span class="swatch" data-swatch={themeNames[theme]} /><span>{theme}</span><Icon name="up" />
          </button>
        </div>
      </RailFiles>
    </aside>
    <section id="sessionDock" aria-label="Provost Agent">
      <header class="wsTabs">
        <button class="wsPanel" type="button" title={leftText} aria-label={leftText} onClick={toggleLeft}><Icon name="left"/></button>
        {dock.tabs.length>0 && <div role="tablist" aria-label={scopeName+" sessions"} ref={tabs}
          onKeyDown={event=>{
            if (!(event.target as Element).matches('[role="tab"]')) return;
            if (!["ArrowLeft","ArrowRight","Home","End","Delete"].includes(event.key)) return;
            const items=[...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role=tab]')];
            const i=items.indexOf(event.target as HTMLButtonElement);
            if (event.key==="Delete") {
              event.preventDefault();
              if (!event.repeat && !dock.busy) dock.detach(dock.tabs[i]!);
              return;
            }
            const next=event.key==="Home"?0:event.key==="End"?items.length-1:(i+items.length+(event.key==="ArrowLeft"?-1:1))%items.length;
            event.preventDefault();
            items[next]?.click();
            items[next]?.focus();
          }}>
          {dock.tabs.map((s,i)=><div class="wsTab" key={s.id} role="presentation"><button type="button" role="tab" aria-selected={current?.id===s.id}
            tabIndex={current?.id===s.id || (!i && !dock.tabs.some(s=>s.id===current?.id)) ? 0 : -1}
            aria-controls="sessionPanel" title={sessionDescription(s)} onClick={()=>choose(s)}>{conversationName(s)}</button>{closeSession(s)}</div>)}
        </div>}
        <button type="button" class="wsNew" aria-label={"New session for "+dock.target.name}
          title={"New session for "+dock.target.name} disabled={!dock.canCreate} onClick={create}><Icon name="add" /></button>
        {jump && <a class="wsJump" href={jump} title={"Go to "+dock.context.where+" for "+dock.context.name}
          aria-label={"Go to session record for "+dock.context.name} onClick={openItem}>
          <span>{dock.context.name}</span><Icon name="jump" /></a>}
      </header>
      <div id="sessionPanel" role="tabpanel" aria-label={dock.context.where+" · "+dock.context.name}>{dock.terminal}</div>
    </section>
    <Commands frame={frame} route={route} data={props.data} portfolio={portfolio} sessions={dock.sessions} choose={choose}
      navigate={navigate} actions={actions} details={details} reveal={reveal} />
  </div>;
}
