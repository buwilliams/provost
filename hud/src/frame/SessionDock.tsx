import { createContext, type ComponentChildren } from "preact";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { change, read, type Frame, type Session } from "../api";
import { agentRunsHref, current as browserRoute, go, listen, pageUnder, runsSession, withLine, type Route } from "../router";
import { AgentTerminal } from "../terminal/AgentTerminal";
import { wantsAgent } from "../parts/discover";
import { hearProducts, hearRuns } from "../live";
import { useOpenRow } from "./about";
import { lineName } from "./page";
import { thingHref } from "./crumbs";
import { DetailRow } from "./DetailRow";
import { InDetailsRail } from "./detailContext";
import { DeliveryContext } from "./Drafts";
import { conversationName, sessionLocation } from "./SessionMenu";
import { sourceAddress } from "./Talk";
import { TELL } from "./TalkEdge";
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
  const rail = useContext(InDetailsRail);
  return <div class="conversationFilter">
    <span>Conversation</span>{" "}
    {session && <strong>{conversationName(session)}</strong>}
    {rail ? <div class="detailGroup"><DetailRow label="Show all Runs" href={clear} /></div>
      : <a class="go" href={clear}>Show all Runs</a>}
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
    setList(rows => rows?.some(row => row.id === session.id)
      ? rows.map(row => row.id === session.id ? session : row)
      : [...(rows ?? []), session]);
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
export type Dock = ReturnType<typeof useDock>;

export function SessionDock({ frame, route, children }: {
  frame: Frame; route: Route; children(dock: Dock): ComponentChildren;
}) {
  const dock = useDock(frame, route);
  return <Enter.Provider value={dock.enter}>{children(dock)}</Enter.Provider>;
}

function useDock(frame: Frame, route: Route) {
  const { list, loaded, refresh, receive, warning } = useSessions();
  // The shell keeps the last successful read visible while another page
  // loads. Check at the moment of the action too, before the next render.
  const settled = () => browserRoute().address === route.address;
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
  const [opened, markOpened] = useState<string[]>([]);
  const [jump, setJump] = useState<{ id: string; href: string; resume: boolean }>();
  // An unlinked pane can be empty. Keep its choice separate from the remembered
  // choice for each page, even if the selected session disappears during a poll.
  const [independent, setIndependent] = useState<{ id?: string }>();
  const [overlay, show] = useState<"Requests" | "Sessions">();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const [focus, setFocus] = useState(0);
  const flight = useRef<symbol | null>(null);
  const offsets = useRef(new Map<string, number>());
  const matches = (s: Session) => s.kind === "sources" ? uploads
    : belongs(s, launch) || (!!pageRun && belongs(s, { ...scope, run: pageRun }));
  const sessions = list.filter(s => s.live || (s.kind === "agent" && (s.run || s.conversation_title || s.detail)));
  const here = historyId && !history ? [] : sessions.filter(matches);
  const visible: Session[] = [];
  const other: Session[] = [];
  for (const s of here) {
    if (!detached.includes(s.id) && (s.live || opened.includes(s.id))) visible.push(s);
    else other.push(s);
  }
  // A saved history link must never silently attach a different live conversation.
  const preferred = historyId ? undefined : (uploads ? visible.find(s => s.live && s.kind === "sources") : undefined)
    ?? (pageRun ? visible.find(s => s.live && hasRun(s, pageRun)) : undefined)
    ?? visible.find(s => s.live && !s.unused) ?? visible.find(s => s.live);
  const pageActive = visible.find(s => s.id === selected && s.live) ?? preferred ?? visible.find(s => s.id === selected);
  const active = independent ? list.find(s => s.id === independent.id) : pageActive;
  const primary = pageActive?.kind === "agent" ? pageActive : visible.find(s => s.kind === "agent" && belongs(s, launch));
  const resume = other.find(s => s.id === selected) ?? history ?? other.find(s => s.kind === "agent") ?? other[0];
  const waitingForHistory = !!historyId && !history;
  const missing = independent ? !!independent.id && !active : waitingForHistory;
  const form = overlay ?? (source ? "Add Sources" : undefined);
  // During a cross-record selection, the destination can already have other
  // live sessions. Never attach its default before resolving the chosen id.
  const resolving = jump?.href === route.address;
  const current = busy || problem || resolving ? undefined : active;
  const context = independent
    ? current ? { where: sessionLocation(current), name: conversationName(current) }
      : { where: "Provost Agent", name: missing ? "Session unavailable" : "Sessions" }
    : sessionContext(frame, launch, current ?? history, route.name === "configure" ? row?.name : undefined);

  function leaveTerminal() {
    flight.current = null;
    setBusy(false);
    setFocus(0);
    setProblem("");
  }
  function revealPage() {
    leaveTerminal();
    show(undefined);
  }
  function close() {
    revealPage();
    if (source && !overlay) go("/");
  }
  function choose(s: Session) {
    if (matches(s)) remember(s.id);
    if (independent) setIndependent({ id: s.id });
    hide(ids => ids.filter(id => id !== s.id));
    markOpened(ids => ids.includes(s.id) ? ids : [...ids, s.id]);
    setFocus(n => n + 1);
    if (source && !independent) go("/");
  }
  function detach(s: Session) {
    hide(ids => [...ids, s.id]);
    markOpened(ids => ids.filter(id => id !== s.id));
    if (s.id !== active?.id) return;
    if (s.id === selected) remember();
    if (independent) {
      setIndependent({});
      return;
    }
    if (!form) {
      const i = visible.indexOf(s);
      const next = visible[i + 1] ?? visible[i - 1];
      if (next) choose(next);
    }
  }
  async function attach(s?: Session, request: { run?: string; fresh?: boolean } = {}) {
    if (flight.current || !settled()) return;
    if (!s && waitingForHistory) return;
    if (!independent || overlay !== "Requests") show(undefined);
    setProblem("");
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
      if (flight.current === ticket && settled()) choose(result);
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
  function openMenu() {
    leaveTerminal();
    show(overlay === "Sessions" ? undefined : "Sessions");
  }
  function openRequests() {
    if (!settled()) return;
    leaveTerminal();
    show("Requests");
  }
  function toggleLink() {
    leaveTerminal();
    setIndependent(independent ? undefined : { id: active?.id });
  }
  useEffect(() => {
    const tell = () => {
      if (profiles || delivery || route.name === "need") openRequests();
      else void attach(primary);
    };
    window.addEventListener(TELL, tell);
    window.addEventListener("provost:requests", openRequests);
    return () => {
      window.removeEventListener(TELL, tell);
      window.removeEventListener("provost:requests", openRequests);
    };
  });
  useLayoutEffect(() => {
    revealPage();
  }, [route.address, place]);
  // Only an explicit choice of a saved conversation can resume it. A live
  // terminal might have exited while the new record was loading.
  function visit(row: Session) {
    const href = sessionHref(row);
    leaveTerminal();
    if (independent || route.address === href) {
      void attach(row);
      return;
    }
    setJump({ id: row.id, href, resume: !row.live });
    go(href);
  }
  useLayoutEffect(() => {
    if (!jump) return;
    // The browser address can change before a slow page read finishes, even
    // back to the page still on screen. Discard that choice on the next move.
    if (window.location.pathname + window.location.search !== jump.href) return setJump(undefined);
    if (route.address !== jump.href) return listen(() => setJump(undefined));
    setJump(undefined);
    const target = here.find(row => row.id === jump.id);
    if (target && (target.live || jump.resume)) void attach(target);
    else {
      setProblem(jump.resume ? "This conversation is unavailable here." : "This agent is no longer live here.");
    }
  }, [jump, route.address, place]);
  const create = () => void attach(undefined, { fresh: true });
  useEffect(() => {
    if (product && route.name === "product" && wantsAgent(product.id)) create();
  }, [product?.id, route.name]);

  // The rail follows open agents across Products. The tab strip belongs
  // to the Product in view, including its other records and variations.
  const openSessions = sessions.filter(s => s.live && !detached.includes(s.id));
  const tabs = openSessions.filter(s => uploads ? s.kind === "sources" || !s.product
    : (s.product ?? undefined) === product?.id && (product || s.kind !== "sources"));
  const terminal = <>
    {warning && <p class="sessionMessage" role="alert">Sessions unavailable. {warning} <button class="go" onClick={refresh}>Retry</button></p>}
    {(busy || problem) && <p class="sessionMessage" role={problem ? "alert" : "status"}>{problem || "Opening session…"}</p>}
    {!busy && !problem && !active && <div class="sessionStart">
      <strong>{context.name}</strong>
      {missing ? <p role="status">{independent ? "This session is no longer available." : loaded ? "This conversation is unavailable here." : "Finding this conversation…"}</p> :
        independent ? <p>Select an open session or link to the current record.</p> :
        loaded && !warning && <button type="button" disabled={!settled()} onClick={() => void attach(resume)}>
          {resume ? resume.live ? "Enter session" : "Resume session" : "Start session"}
        </button>}
    </div>}
    {visiblePage && <AgentTerminal id={current?.live ? current.id : undefined} positions={offsets.current}
      refresh={refresh} focus={current?.id === (independent?.id ?? selected) ? focus : 0} />}
    {current && !current.live && <p class="sessionMessage" role="status">{current.detail || "Session closed."}{" "}
      {current.kind === "agent" && <button class="go" disabled={!settled()} onClick={() => void attach(current)}>Resume session</button>}</p>}
  </>;
  return {
    target: sessionContext(frame, launch, undefined, route.name === "configure" ? row?.name : undefined),
    enter: { sessions: here, history, open: enter }, intake, form, terminal, context, active: current,
    sessions, openSessions, tabs, detached, busy, loaded, warning, visit, detach, create, canCreate: settled() && loaded && !busy && !waitingForHistory && !warning,
    linked: !independent, toggleLink, close, openMenu, openRequests, revealPage, focus,
  };
}
