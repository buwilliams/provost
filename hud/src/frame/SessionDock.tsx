import { createContext, type ComponentChildren } from "preact";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { change, read, type Frame, type Session } from "../api";
import { agentRunsHref, go, pageUnder, runsSession, withLine, type Route } from "../router";
import { AgentTerminal } from "../terminal/AgentTerminal";
import { wantsAgent } from "../parts/discover";
import { hearProducts, hearRuns } from "../live";
import { useOpenRow } from "./about";
import { lineName } from "./page";
import { thingHref } from "./crumbs";
import { DeliveryContext } from "./Drafts";
import { conversationName, SessionMenu, sessionDescription } from "./SessionMenu";
import { sourceAddress } from "./Talk";
import { Grip, TELL, type Edge } from "./TalkEdge";
import type { AgentNavigation } from "./TopBar";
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
  if (scope.product && scope.line !== undefined && session.line !== scope.line) return false;
  if (scope.run) return hasRun(session, scope.run);
  if (!scope.thing && session.kind === "work" && session.features?.length) return false;
  if (!scope.view_run && session.kind === "work" && scope.thing && session.features?.includes(scope.thing)) return true;
  return (session.thing ?? undefined) === scope.thing && (session.view_run ?? undefined) === scope.view_run;
}

const Enter = createContext<{ sessions: Session[]; history?: Session; open(run: string): void } | null>(null);

/** The same filter label serves Product Runs and installation Agent Runs,
 * including bookmarked history opened with the pane closed. */
export function ConversationFilter({ clear }: { clear: string }) {
  const session = useContext(Enter)?.history;
  return <div class="conversationFilter">
    <span>Conversation</span>
    {session && <strong>{conversationName(session)}</strong>}
    <a class="go" href={clear}>Show all Runs</a>
  </div>;
}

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
  const [list, setList] = useState<Session[]>();
  const [warning, setWarning] = useState("");
  const version = useRef(0);
  const refresh = useCallback(async () => {
    const ticket = ++version.current;
    try {
      const { sessions } = await read<{ sessions: Session[] }>("sessions");
      if (version.current !== ticket) return;
      // A new message may change the order of recent sessions on the server.
      // Keep the session list still while someone is choosing.
      setList(old => {
        const remaining = new Map(sessions.map(s => [s.id, s]));
        const ordered: Session[] = [];
        for (const s of old ?? []) {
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
    setList(rows => [...(rows ?? []).filter(row => row.id !== session.id), session]);
  };
  return { list: list ?? [], loaded: !!list, refresh, receive, warning };
}

/** Name the work given to the terminal. A Run can show its own worker,
 * a conversation that produced it, or a separate discussion about it. */
function sessionContext(frame: Frame, scope: Scope, active?: Session, rowName?: string) {
  const product = frame.banner?.product.name;
  const line = frame.in_view && !frame.in_view.main ? lineName(frame.in_view) : undefined;
  const target = active?.thing ?? scope.thing;
  const about = active ? active.view_run : scope.view_run;
  if (active?.kind === "sources") return { where: active.product ?? "Uploads", name: "Organizing Sources" };
  if (about) return { where: [product ?? "Products", line].filter(Boolean).join(" · "), name: "About " + about };
  if (target) {
    const name = frame.path.find(c => c.id === target)?.name || (scope.thing === target && rowName) || active?.title || target;
    const work = scope.thing && scope.thing !== target ? target + " for " + scope.thing : target;
    return { where: [product, work, line, active?.kind === "work" && "Worker"].filter(Boolean).join(" · "), name };
  }
  return { where: [product ? "Product" : "Provost Agent", line].filter(Boolean).join(" · "), name: product ?? "Products" };
}

/** The dock is the viewer. Opening an agent or resuming a saved conversation is
 * always a user action. Navigation can follow an existing live terminal. */
export function SessionDock({ frame, route, edge, children, requests, fresh }: {
  frame: Frame;
  route: Route;
  edge: Edge;
  fresh: number;
  children(edge: Edge, agent: AgentNavigation): ComponentChildren;
  requests(edge: Edge): ComponentChildren;
}) {
  const { list, loaded, refresh, receive, warning } = useSessions();
  const row = useOpenRow();
  const delivery = useContext(DeliveryContext)?.focus;
  const product = frame.banner?.product;
  const profiles = route.name === "agents" || route.name === "profile-runs";
  const source = route.name === "products" && !!new URLSearchParams(route.address.split("?")[1]).get("sources");
  const historyId = runsSession(route);
  const history = historyId ? list.find(s => s.id === historyId && s.kind === "agent" &&
    (s.product ?? undefined) === product?.id && (!product || s.line === (route.line ?? frame.line))) : undefined;
  const pageRun = history?.view_run ?? (route.name === "run" || route.name === "agent-runs" ? route.thing ?? undefined : undefined);
  const record = history?.thing ?? (route.name === "configure" ? row?.id : route.thing);
  const thing = record && /^(OUT|FEA|TSK|REL)-\d+$/.test(record) ? record : undefined;
  const scope: Scope = product ? { product: product.id, line: route.line ?? frame.line, thing } : {};
  const launch = { ...scope, view_run: pageRun };
  const intake = !frame.banner?.record.read_only && sourceAddress(route, product, thing);
  const uploads = route.name === "uploads";
  const place = JSON.stringify([product?.id, scope.line, thing, pageRun, uploads, historyId]);
  const [choices, setChoices] = useState(() => new Map<string, string>());
  const selected = choices.get(place) ?? historyId;
  const remember = (id?: string) => setChoices(previous => {
    const next = new Map(previous);
    if (id) next.set(place, id);
    else next.delete(place);
    return next;
  });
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
  // An existing worker should never cover a record just because it is live.
  // The user opens the pane once. Changing the page only changes what it
  // watches. A new process, including a resume, always needs a deliberate action.
  const [following, follow] = useState(false);
  const [expanded, expand] = useState(false);
  const [showRequests, show] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const [focus, setFocus] = useState(0);
  const flight = useRef<symbol | null>(null);
  const offsets = useRef(new Map<string, number>());
  const matches = (s: Session) => s.kind === "sources" ? uploads
    : belongs(s, launch) || (!!pageRun && belongs(s, { ...scope, run: pageRun }));
  const here = historyId && !history ? [] : list.filter(matches);
  const visible: Session[] = [];
  const other: Session[] = [];
  for (const s of here) {
    if (s.kind === "agent" && !s.live && !s.run && !s.conversation_title && !s.detail) continue;
    if (!detached.includes(s.id) && (s.live || pinned.includes(s.id))) visible.push(s);
    else if (s.live || s.kind === "agent") other.push(s);
  }
  // A saved history link must never silently attach a different live conversation.
  const preferred = historyId ? undefined : (pageRun ? visible.find(s => s.live && hasRun(s, pageRun)) : undefined)
    ?? visible.find(s => s.live && !s.unused) ?? visible.find(s => s.live);
  const active = visible.find(s => s.id === selected && s.live) ?? preferred ?? visible.find(s => s.id === selected);
  const primary = active?.kind === "agent" ? active : visible.find(s => s.kind === "agent" && belongs(s, launch));
  const resume = other.find(s => s.id === selected) ?? history ?? other.find(s => s.kind === "agent") ?? other[0];
  const waitingForHistory = !!historyId && !history;
  const form = source ? "Add Sources" : showRequests ? "Requests" : undefined;
  const open = following || !!form;
  const full = open && (!!form || expanded);
  const current = form || busy || problem ? undefined : active;
  const context = sessionContext(frame, launch, current ?? history, route.name === "configure" ? row?.name : undefined);
  const width = edge.set ? edge.width : Math.min(edge.greatest, Math.round(edge.window * 0.4));

  function leaveTerminal() {
    flight.current = null;
    setBusy(false);
    setFocus(0);
    setProblem("");
  }
  function revealPage() {
    leaveTerminal();
    expand(false);
    show(false);
  }
  function close() {
    revealPage();
    follow(false);
    if (source) go("/");
  }
  function choose(s: Session) {
    remember(s.id);
    hide(ids => ids.filter(id => id !== s.id));
    pin(ids => ids.includes(s.id) ? ids : [...ids, s.id]);
    setFocus(n => n + 1);
    follow(true);
    if (source) go("/");
  }
  function detach(s: Session) {
    hide(ids => [...ids, s.id]);
    pin(ids => ids.filter(id => id !== s.id));
    if (s.id !== active?.id) return;
    remember();
    if (open && !form) {
      const i = visible.indexOf(s);
      const next = visible[i + 1] ?? visible[i - 1];
      if (next) choose(next);
    }
  }
  async function attach(s?: Session, request: { run?: string; fresh?: boolean } = {}) {
    if (flight.current) return;
    if (waitingForHistory) {
      follow(true);
      return;
    }
    show(false);
    setProblem("");
    follow(true);
    if (s?.live) {
      choose(s);
      return;
    }
    if (s && s.kind !== "agent") {
      setProblem(s.detail || "This session has ended. Its Run is still available.");
      return;
    }
    setBusy(true);
    const ticket = Symbol();
    flight.current = ticket;
    try {
      const target = s ? { session: s.id } : request.run ? { ...scope, run: request.run } : { ...launch, ...request };
      const result = await change<Session>("session/open", { ...target, cols: 100, rows: 20 });
      receive(result);
      // A delayed launch must never redirect someone who has already moved on.
      if (flight.current === ticket) choose(result);
    } catch (error) {
      if (flight.current === ticket) setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      if (flight.current === ticket) {
        flight.current = null;
        setBusy(false);
      }
    }
  }
  function enter(run: string) {
    void attach(list.find(s => belongs(s, { ...scope, run })), { run });
  }
  function openRequests() {
    leaveTerminal();
    show(true);
    expand(false);
  }
  function toggle(folded: boolean) {
    if (folded) {
      close();
    } else if (!source) {
      void attach(active ?? resume);
    }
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
    revealPage();
    if (route.name === "emergency-stop") follow(false);
  }, [route.address, place]);
  const create = () => void attach(undefined, { fresh: true });
  useEffect(() => {
    if (product && route.name === "product" && wantsAgent(product.id)) create();
  }, [product?.id, route.name]);

  return <Enter.Provider value={{ sessions: here, history, open: enter }}>
    {children({ ...edge, folded: !open, fold: toggle }, { full, revealPage })}
    <section id="sessionDock" aria-label="Provost Agent" class={!open ? "compact" : full ? "full" : "split"}
      style={{ "--talk-w": width + "px" }}>
      {open && !full && <Grip edge={{ ...edge, width, folded: false, now: () => edge.set ? edge.now() : width }} />}
      {open && <div class="sessionHead">
        <div id="agentContext" aria-live="polite" aria-atomic="true" title={context.where + " · " + context.name}>
          <small>{context.where}</small>
          <strong>{context.name}</strong>
        </div>
        {current?.run && <a href={runHref(current, current.run)} class="sessionRun"
          title={sessionDescription(current)} onClick={revealPage}>
          <span role="img" aria-label={current.state} class="sessionDot" data-state={current.state} />{current.run}
        </a>}
        <SessionMenu key={place + route.address} rows={[...visible, ...other].filter(s => !s.unused || s === current)}
          active={current} detached={detached} busy={busy} choose={attach} detach={detach} revealPage={revealPage}>
          <button type="button" disabled={busy || waitingForHistory} onClick={create}>New session here</button>
          {!source && <button type="button" aria-pressed={showRequests} onClick={openRequests}>
            Requests{fresh > 0 && <span class="requestCount">{fresh}</span>}
          </button>}
          {intake && !source && <a href={intake} onClick={() => { if (product) revealPage(); }}>Add Sources</a>}
        </SessionMenu>
        {!form && <button type="button" class="sessionExpand" aria-label={full ? "Return to split view" : "Expand terminal"}
          title={full ? "Return to split view" : "Expand terminal"} onClick={() => expand(!full)}>
          <svg viewBox="0 0 20 20" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
            <path d={full ? "M3 8h5V3M17 8h-5V3M3 12h5v5M17 12h-5v5" : "M3 8V3h5M12 3h5v5M8 17H3v-5M17 12v5h-5"}/>
          </svg>
        </button>}
      </div>}
      <div id="sessionPanel" role="region" aria-labelledby={open ? "agentContext" : undefined}>
        {warning && <p class="sessionMessage" role="alert">Sessions unavailable. {warning} <button class="go" onClick={refresh}>Retry</button></p>}
        {open && (busy || problem) && <p class="sessionMessage" role={problem ? "alert" : "status"}>{problem || "Opening session…"}</p>}
        {open && !form && !warning && waitingForHistory && <p class="sessionMessage" role="status">
          {loaded ? "This conversation is unavailable here." : "Finding this conversation…"}
        </p>}
        {open && !form && !problem && !busy && !active && !waitingForHistory && <div class="sessionStart">
          <button type="button" class="btn" onClick={() => void attach(resume)}>
            {resume ? resume.live ? "Enter session" : "Resume session" : "Start session"}
          </button>
        </div>}
        {open && visiblePage && !form && !problem && !busy && <AgentTerminal
          id={active?.live ? active.id : undefined} positions={offsets.current} refresh={refresh}
          focus={active?.id === selected ? focus : 0} />}
        {open && !form && !problem && !busy && active && !active.live &&
          <p class="sessionMessage" role="status">{active.detail || "Session closed."}{" "}
            {active.kind === "agent" && <button class="go" onClick={() => void attach(active)}>Resume session</button>}</p>}
        {requests({ ...edge, folded: !open || !form, fold: toggle })}
      </div>
    </section>
  </Enter.Provider>;
}
