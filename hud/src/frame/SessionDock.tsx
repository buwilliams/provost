import { createContext, type ComponentChildren } from "preact";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { change, read, type Frame, type Session } from "../api";
import { agentRunsHref, go, pageUnder, productTab, withLine, type Route } from "../router";
import { AgentTerminal } from "../terminal/AgentTerminal";
import { hearProducts, hearRuns } from "../live";
import { useOpenRow } from "./about";
import { thingHref } from "./crumbs";
import { DeliveryContext } from "./Drafts";
import { useSplit } from "./SessionGrip";
import { sourceAddress } from "./Talk";
import { TELL, type Edge } from "./TalkEdge";
import "./sessions.css";

function productHref(session: Session): string {
  return withLine("/p/" + encodeURIComponent(session.product!), { v: session.line });
}

export function runHref(session: Session, run: string): string {
  return session.product ? pageUnder(productHref(session), "run/" + encodeURIComponent(run)) : agentRunsHref("products", run);
}

/** Session, record and Run ids are different namespaces. Unqualified FEA-1 or RUN-1
 * can name different work in every Product, including other Variations. */
export function sessionHref(session: Session): string {
  if (session.kind === "sources") return "/uploads";
  if (session.view_run) return runHref(session, session.view_run);
  if (!session.product) return "/";
  const base = productHref(session);
  const record = session.thing ?? session.features?.[0];
  return (record && thingHref(base, record)) ||
    (session.kind === "work" && session.run ? runHref(session, session.run) : base);
}

type Scope = { product?: string; line?: number; thing?: string; run?: string; view_run?: string };
function hasRun(session: Session, run: string) {
  return session.run === run || !!session.runs?.includes(run);
}

export function belongs(session: Session, scope: Scope): boolean {
  if ((session.product ?? undefined) !== scope.product) return false;
  if (scope.product && session.line && scope.line && session.line !== scope.line) return false;
  if (scope.run) return hasRun(session, scope.run);
  if (!scope.view_run && session.kind === "work" && scope.thing && session.features?.includes(scope.thing)) return true;
  return (session.thing ?? undefined) === scope.thing && (session.view_run ?? undefined) === scope.view_run;
}

const Enter = createContext<{ sessions: Session[]; open(run: string): void } | null>(null);

/** A Run opens its own session. Never create a fresh conversation from an old Run. */
export function EnterSession({ run, product }: { run: string; product?: string }) {
  const api = useContext(Enter);
  if (!api) return null;
  const row = api.sessions.find(s => belongs(s, { product, run }));
  if (!row || (!row.live && row.kind !== "agent")) return null;
  return <button class="btn" type="button" onClick={() => api.open(run)}>
    {!row.live && row.kind === "agent" ? "Resume session" : "Enter session"}
  </button>;
}

function useSessions() {
  const [list, setList] = useState<Session[]>([]);
  const [warning, setWarning] = useState("");
  const version = useRef(0);
  const refresh = useCallback(async () => {
    const ticket = ++version.current;
    try {
      const { sessions } = await read<{ sessions: Session[] }>("sessions");
      if (version.current !== ticket) return;
      // A new message may change the order of recent sessions on the server.
      // Keep existing tabs still while someone is typing.
      setList(old => {
        const remaining = new Map(sessions.map(s => [s.id, s]));
        const ordered: Session[] = [];
        for (const s of old) {
          const current = remaining.get(s.id);
          if (current) ordered.push(current);
          remaining.delete(s.id);
        }
        return [...ordered, ...remaining.values()];
      });
      setWarning("");
    } catch (error) {
      if (version.current === ticket) setWarning(String(error));
    }
  }, []);
  useEffect(() => {
    const poll = () => { if (document.visibilityState !== "hidden") void refresh(); };
    poll();
    // Update the Run link as soon as the agent starts work. A periodic read
    // catches process-only changes such as an idle terminal closing.
    let scheduled: number | undefined;
    const soon = () => {
      if (scheduled === undefined) scheduled = window.setTimeout(() => {
        scheduled = undefined;
        poll();
      }, 150);
    };
    const products = hearProducts(soon);
    const runs = hearRuns(event => { if (event.moved) soon(); });
    const timer = window.setInterval(poll, 5000);
    document.addEventListener("visibilitychange", poll);
    window.addEventListener("online", poll);
    return () => {
      version.current++;
      products();
      runs();
      window.clearTimeout(scheduled);
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", poll);
      window.removeEventListener("online", poll);
    };
  }, [refresh]);
  const receive = (session: Session) => {
    version.current++;
    setList(rows => [...rows.filter(row => row.id !== session.id), session]);
  };
  return { list, refresh, receive, warning };
}

function status(s: Session) {
  return [s.title, s.product, s.thing, s.run, s.state, s.detail].filter(Boolean).join(" · ");
}

function sessionOptions(visible: Session[], list: Session[], choose: (id: string) => void) {
  const others = list.filter(s => !visible.includes(s) && (s.live || s.kind === "agent"));
  if (!others.length) return null;
  return <select class="allSessions" aria-label="Other sessions" value="" onChange={e => {
    const value = e.currentTarget.value;
    e.currentTarget.value = "";
    if (value) choose(value);
  }}>
    <option value="" disabled>Sessions</option>
    {others.map(s => <option key={s.id} value={s.id}>{status(s)}</option>)}
  </select>;
}

/** The dock is the viewer. Opening an agent or resuming a saved conversation is
 * always a user action. Navigation can follow an existing live terminal. */
export function SessionDock({ frame, route, edge, children, requests }: {
  frame: Frame;
  route: Route;
  edge: Edge;
  children(edge: Edge): ComponentChildren;
  requests(edge: Edge): ComponentChildren;
}) {
  const { list, refresh, receive, warning } = useSessions();
  const { height, grip } = useSplit();
  const row = useOpenRow();
  const delivery = useContext(DeliveryContext)?.focus;
  const product = frame.banner?.product;
  const profiles = route.name === "agents" || route.name === "profile-runs";
  const source = route.name === "products" && !!new URLSearchParams(route.address.split("?")[1]).get("sources");
  const pageRun = route.name === "run" || route.name === "agent-runs" ? route.thing ?? undefined : undefined;
  const record = route.name === "configure" ? row?.id : route.thing;
  const thing = record && /^(OUT|FEA|TSK|REL)-\d+$/.test(record) ? record : undefined;
  const scope: Scope = product ? { product: product.id, line: route.line ?? frame.line, thing } : {};
  const launch = { ...scope, view_run: pageRun };
  const intake = !frame.banner?.record.read_only && sourceAddress(route, product, thing);
  const history = product ? productTab(withLine(product.href, { v: route.line }), "runs")
    : agentRunsHref(profiles ? "profiles" : "products");

  const [selected, select] = useState<string>();
  const [visiblePage, setVisiblePage] = useState(document.visibilityState !== "hidden");
  useEffect(() => {
    // Browsers limit simultaneous streams per origin. Keep one terminal
    // stream open only in the visible tab, as with the HUD's own live feed.
    const visible = () => setVisiblePage(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", visible);
    return () => document.removeEventListener("visibilitychange", visible);
  }, []);
  const [detached, hide] = useState<string[]>([]);
  const [pinned, pin] = useState<string[]>([]);
  const [expanded, expand] = useState(false);
  const [showRequests, show] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const [focus, setFocus] = useState(0);
  const flight = useRef(false);
  const offsets = useRef(new Map<string, number>());
  const bar = useRef<HTMLDivElement>(null);
  const currentPage = useRef("");
  currentPage.current = route.address;
  const narrow = edge.window <= 780;
  const matches = (s: Session) => s.kind === "sources" ? route.name === "uploads"
    : belongs(s, launch) || (!!pageRun && belongs(s, { ...scope, run: pageRun }));
  const visible = list.filter(s => !detached.includes(s.id) && (s.live || pinned.includes(s.id)));
  const scoped = visible.filter(matches);
  const active = scoped.find(s => s.id === selected) ?? scoped.find(s => s.live);
  const primary = visible.find(s => s.kind === "agent" && belongs(s, launch));
  const secondary = visible.filter(s => s !== primary);
  const form = source || showRequests;
  const open = !edge.folded && !!(form || active || problem || busy);
  const big = open && (expanded || narrow);

  function prepare() {
    if (source) go("/");
    show(false);
    setProblem("");
    edge.fold(false);
  }
  function choose(s: Session, navigate = true) {
    select(s.id);
    hide(ids => ids.filter(id => id !== s.id));
    pin(ids => ids.includes(s.id) ? ids : [...ids, s.id]);
    setFocus(n => n + 1);
    if (navigate && !matches(s)) go(sessionHref(s));
  }
  function detach(s: Session) {
    hide(ids => [...ids, s.id]);
    pin(ids => ids.filter(id => id !== s.id));
    if (s.id === active?.id) {
      select(undefined);
      expand(false);
    }
  }
  async function attach(s?: Session, request: { run?: string; fresh?: boolean } = {}) {
    if (flight.current) return;
    const from = route.address;
    prepare();
    if (s?.live) {
      choose(s);
      return;
    }
    if (s && s.kind !== "agent") {
      setProblem(s.detail || "This session has ended. Its Run is still available.");
      return;
    }
    setBusy(true);
    flight.current = true;
    try {
      const target = s ? { session: s.id } : request.run ? { ...scope, run: request.run } : { ...launch, ...request };
      const result = await change<Session>("session/open", { ...target, cols: 100, rows: 20 });
      receive(result);
      // A delayed launch must never redirect someone who has already moved on.
      if (currentPage.current === from || (source && currentPage.current === "/")) choose(result, !request.run);
    } catch (error) {
      if (currentPage.current === from) setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      flight.current = false;
      setBusy(false);
    }
  }
  function enter(run: string) {
    void attach(list.find(s => belongs(s, { ...scope, run })), { run });
  }
  function openRequests() {
    setProblem("");
    show(true);
    edge.fold(false);
  }
  function toggle(folded: boolean) {
    if (!folded && !form && !active) {
      void attach(primary);
      return;
    }
    edge.fold(folded);
    if (folded) expand(false);
  }
  useEffect(() => {
    const tell = () => {
      if (profiles || delivery || route.name === "need") openRequests();
      else void attach(primary);
    };
    window.addEventListener(TELL, tell);
    return () => window.removeEventListener(TELL, tell);
  });
  useLayoutEffect(() => {
    setProblem("");
    show(false);
    if (!source) expand(false);
    if (route.name === "emergency-stop") edge.fold(true);
  }, [route.address]);
  useLayoutEffect(() => {
    bar.current?.querySelector(".sessionTab.selected")?.scrollIntoView?.({ inline: "nearest", block: "nearest" });
  }, [active?.id, open, form]);
  const showMain = () => {
    edge.fold(true);
    expand(false);
  };

  function tab(s?: Session) {
    const on = !!s && !form && s.id === active?.id && open;
    const title = !s || s === primary ? "Provost Agent"
      : s.kind === "agent" && s.title === "Provost Agent" ? s.view_run ?? s.product ?? "Products" : s.title;
    return <div key={s?.id ?? "start"} class={"sessionTab" + (on ? " selected" : "")}>
      <button type="button" aria-pressed={on} disabled={busy}
        title={s ? status(s) : "Open a coding session here"} onClick={() => void attach(s)}>
        {s && <span class="sessionDot" role="img" data-state={s.state} aria-label={s.state} />}
        <span class="sessionName">{title}</span>
      </button>
      {s && <button type="button" class="detach" title="Detach without stopping work"
        aria-label={"Detach " + title} onClick={() => detach(s)}>×</button>}
    </div>;
  }

  return <Enter.Provider value={{ sessions: list, open: enter }}>
    {children({ ...edge, folded: !open, fold: toggle })}
    <section id="sessionDock" aria-label="Agent sessions" class={big ? "full" : open ? "split" : "compact"}
      style={open && !big ? { height: height + "px" } : undefined}>
      {open && !big && grip}
      <div class="sessionBar">
        <div class="sessionTabs" ref={bar}>
          {tab(primary)}
          {secondary.map(s => tab(s))}
          <button type="button" class="newSession" title="New session here" aria-label="New session here" disabled={busy}
            onClick={() => void attach(undefined, { fresh: true })}>+</button>
          {sessionOptions(visible, list, id => { const session = list.find(s => s.id === id); if (session) void attach(session); })}
        </div>
        <div class="sessionActions">
          {active?.run && !form && <a href={runHref(active, active.run)} class="sessionRun" onClick={() => { if (big) showMain(); }}>
            {active.run}<span class="sessionState">{active.state}</span>
          </a>}
          {active?.runs && active.runs.length > 1 && !form && <select class="previousRuns" value="" aria-label="Runs in this session"
            title="Runs in this session" onChange={event => {
              const run = event.currentTarget.value;
              event.currentTarget.value = "";
              if (big) showMain();
              if (run) go(runHref(active, run));
            }}>
            <option value="" disabled>Runs in this session</option>
            {active.runs.slice().reverse().map(run => <option key={run} value={run}>{run}</option>)}
          </select>}
          <a href={history} onClick={() => { if (big) showMain(); }}>Runs</a>
          <button type="button" aria-pressed={form && open} onClick={openRequests}
            title="Queued messages, earlier conversations and contextual requests">Requests</button>
          {intake && <a href={intake} onClick={() => { if (big && product) showMain(); }}>Add Sources</a>}
          {open && !narrow && <button type="button" title={big ? "Show both" : "Expand session"}
            aria-label={big ? "Show both" : "Expand session"} onClick={() => expand(!big)}>{big ? "↙" : "↗"}</button>}
          {open && <button type="button" title="Show HUD" aria-label="Show HUD" onClick={showMain}>{narrow ? "HUD" : "⌄"}</button>}
        </div>
      </div>
      {warning && <p class="sessionMessage" role="alert">Sessions unavailable. {warning} <button class="go" onClick={refresh}>Retry</button></p>}
      {open && (busy || problem) && <p class="sessionMessage" role={problem ? "alert" : "status"}>{problem || "Opening session…"}</p>}
      {open && visiblePage && !form && !problem && !busy && active && (active.live
        ? <AgentTerminal key={active.id} id={active.id} positions={offsets.current} refresh={refresh} focus={active.id === selected ? focus : 0} />
        : <p class="sessionMessage" role="status">{active.detail || "Session closed."}{" "}
          {active.kind === "agent" && <button class="go" onClick={() => void attach(active)}>Resume session</button>}</p>)}
      {requests({ ...edge, folded: !open || !form })}
    </section>
  </Enter.Provider>;
}
