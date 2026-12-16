import type { ComponentChildren } from "preact";
import { destinations } from "./ProductNav";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { hearLive } from "../live";
import type { Frame, LineRow, PlaceAt } from "../api";
import { read } from "../api";
import { recordWords } from "../format";
import type { Route } from "../router";
import { agentRunsHref, withLine } from "../router";
import { crumbsOf, keepTab, lineHref, variationName } from "./crumbs";
import type { Part } from "./crumbs";
import { lineShort, triesWords, variationInView } from "./page";
import type { NavDef } from "./page";
import "./breadcrumbs.css";
import { Fold } from "./TalkEdge";
import type { Edge, Waits } from "./TalkEdge";

const PRODUCTS: Part = { label: "Products", href: "/", title: "Your Products", line: null, tab: false };
const installation = {
  "Your Products": "/",
  "New Product": "/#new",
  "Bring in a Product": "/#bring",
  "Agent Runs": agentRunsHref("products"),
  Uploads: "/uploads",
  "Agent profiles": "/agents",
  Machines: "/machines",
  Tokens: "/tokens",
  "Emergency stop": "/emergency-stop",
};
const profileLinks = { "Agent profiles": "/agents", "Agent Runs": agentRunsHref("profiles") };

/** Reuse this page's live rows. Only an ancestor or a different screen needs a read. */
function LineLinks(props: {
  product: string; of: string | null; frame: Frame; address?: string; lines?: NavDef["lines"];
  line?: number; close: () => void;
}) {
  const { product, of, frame, line } = props;
  const local = props.lines?.of === of ? props.lines.lines : undefined;
  const [fetched, setFetched] = useState<LineRow[]>([]);
  useEffect(() => {
    if (local) return;
    let closed = false;
    void read<PlaceAt<"product" | "feature" | "outcome">>("place", { product, thing: of, line })
      .then(({ page }) => { if (!closed) setFetched(page.lines ?? []); })
      .catch(() => { if (!closed) setFetched([]); });
    return () => { closed = true; };
  }, [product, of, line, frame.change, local]);
  const rows = (local ?? fetched).filter((row, i) => !i || row.state === "live" || row.in_view);
  if (rows.length < 2) return null;
  const selected = rows.find(row => row.in_view)?.n ?? frame.in_view?.made_from?.line;
  return <>
    <section class="nearby" aria-label="Switch variation">
      {rows.map(row => (
        <a key={row.n} href={keepTab(lineHref(row, of), props.address)} onClick={props.close}
          aria-current={row.n === selected ? "true" : undefined} title={row.words ? triesWords(row.words) : undefined}>
          {variationName(row, of)}{row.state === "set_aside" ? ", set aside" : row.state === "landed" ? ", landed" : ""}
        </a>
      ))}
    </section>
    <hr />
  </>;
}

export interface AgentNavigation {
  run: ComponentChildren;
  menu: ComponentChildren;
  revealPage(): void;
}

type Jump = number | "agent";

/** All header arrows share one open menu and the same pointer and keyboard behavior. */
function useNavigation(props: { parts: Part[]; address?: string; lines?: NavDef["lines"]; line?: number | null; into?: string | null; out?: string | null; frame: Frame | null }) {
  const hovered = useRef<Jump | null>(null);
  const [menu, setMenu] = useState<{ at: Jump; address?: string } | null>(null);
  const opened = menu && menu.address === props.address ? menu.at : null;
  const product = props.frame?.banner?.product;
  const line = props.line ?? variationInView(props.frame)?.n;
  const label = typeof opened === "number" ? props.parts[opened]?.label : null;
  const of = opened === 1 ? null : label && /^(OUT|FEA)-\d+$/.test(label) ? label : props.lines?.of ?? null;
  const record = props.frame?.banner && opened === 1 ? recordWords(props.frame.banner.record, props.frame.zone) : null;
  const panel = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const outside = (e: Event) => {
      if (!panel.current?.parentElement?.contains(e.target as Node)) show(null);
    };
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (panel.current?.contains(document.activeElement)) {
          panel.current.parentElement?.querySelector("summary")?.focus();
        }
        show(null);
      }
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    document.addEventListener("keydown", escape);
    return () => {
      clearTimeout(timer.current);
      pending.current++;
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      document.removeEventListener("keydown", escape);
    };
  }, []);
  const [choices, setChoices] = useState<{ index: number; links: { name: string; href: string }[] } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const pending = useRef(0);
  useLayoutEffect(() => {
    show(null);
    setChoices(null);
  }, [props.address]);
  function show(index: Jump | null, focusFrom?: HTMLElement) {
    clearTimeout(timer.current);
    if (index === null) hovered.current = null;
    setMenu(index === null ? null : { at: index, address: props.address });
    const turn = ++pending.current;
    const focusFirst = () => {
      if (focusFrom) queueMicrotask(() => {
        if (turn === pending.current && document.activeElement === focusFrom) panel.current?.querySelector<HTMLElement>("a, button:not(:disabled)")?.focus();
      });
    };
    // On first open, ArrowDown waits for the Product links that precede Your Products.
    const waitForProducts = index === 0 && choices?.index !== 0;
    if (!waitForProducts) focusFirst();
    if (typeof index !== "number" || index === 1) return;
    const put = (links: { name: string; href: string }[]) => {
      if (pending.current !== turn) return;
      setChoices({ index, links });
      if (waitForProducts) focusFirst();
    };
    if (index === 0) {
      void read<PlaceAt<"products">>("place")
        .then((data) => put(data.page.products))
        .catch(() => put([]));
    } else if (product) {
      const label = props.parts[index]!.label;
      if (!/^(OUT-|Outcomes|FEA-|Features|REL-|Releases|RUN-|Runs)/.test(label)) return;
      void read<PlaceAt<"product">>("place", { product: product.id, line })
        .then(({ page }) => {
          const rows = /^(OUT-|Outcomes)/.test(label) ? page.outcomes : /^(FEA-|Features)/.test(label) ? page.features : /^(REL-|Releases)/.test(label) ? page.releases : [];
          put(/^(RUN-|Runs)/.test(label) ? page.runs.map((r) => ({ name: r.id, href: r.href })) : rows.map((r) => ({ name: r.id + " · " + r.name, href: r.href })));
        })
        .catch(() => put([]));
    }
  }
  // Keep a dropdown anchored to its arrow even when the breadcrumb wraps or is near the right edge.
  useLayoutEffect(() => {
    const box = panel.current;
    if (!box || opened === null) return;
    const place = () => {
      const arrow = box.parentElement!.getBoundingClientRect();
      const left = Math.max(10, Math.min(arrow.left - 14, window.innerWidth - box.offsetWidth - 10));
      box.style.left = left + "px";
      box.style.top = arrow.bottom + "px";
      box.style.maxHeight = Math.max(0, window.innerHeight - arrow.bottom - 12) + "px";
    };
    place();
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [opened]);
  const last = props.parts.length - 1;
  const nearby = choices?.index === opened && choices.links.length > 0 && (
    <section class="nearby" aria-label={opened === 0 ? "Switch Product" : "Related records"}>
      {choices.links.map((link) => (
        <a key={link.href} href={link.href} onClick={() => show(null)}>
          {link.name}
        </a>
      ))}
    </section>
  );
  function jump(i: Jump, label: string, body: ComponentChildren) {
    return (
      <details
        class={i === "agent" ? "jump agentJump" : "jump"}
        open={opened === i}
        onMouseEnter={() => {
          clearTimeout(timer.current);
          if (opened !== i)
            timer.current = setTimeout(() => {
              hovered.current = i;
              show(i);
            }, 150);
        }}
        onMouseLeave={() => {
          clearTimeout(timer.current);
          if (hovered.current === i) timer.current = setTimeout(() => show(null), 250);
        }}
      >
        <summary
          aria-label={label}
          aria-expanded={opened === i}
          onKeyDown={(e) => {
            if (e.key !== "ArrowDown") return;
            e.preventDefault();
            hovered.current = null;
            show(i, e.currentTarget);
          }}
          onClick={(e) => {
            e.preventDefault();
            show(opened === i && hovered.current !== i ? null : i);
            hovered.current = null;
          }}
        >
          ▾
        </summary>
        {opened === i && (
          <div class="jumpPanel" ref={panel}>
            {body}
          </div>
        )}
      </details>
    );
  }
  const crumbs = (
    <nav class="crumbs" aria-label="Where you are">
      {props.parts.map((part, i) => (
        <div class="crumbStep" key={i + " " + part.href}>
          {i > 0 && <i>&rsaquo;</i>}
          <a class={i === last ? "here" : undefined} aria-current={i === last ? "page" : undefined} href={part.href} title={part.title}>
            {part.label}
            {part.line !== null && <span class="ln"> &middot; {part.line}</span>}
          </a>
          {(i === 0 || product || part.href === "/agents") && (
            jump(i, "Jump from " + part.label, <>
              {i > 0 && product && props.frame && (i === 1 || part.label === of || part.label === "Variations") && (
                <LineLinks key={of ?? product.id} frame={props.frame} product={product.id} of={of} lines={props.lines}
                  address={props.address} line={line} close={() => show(null)} />
              )}
              {nearby}
              {nearby && <hr />}
              {Object.entries(i === 0 ? installation : product ? destinations(withLine(product.href, { v: line }), of) : profileLinks).map(([title, url]) => (
                <a key={url} href={url} onClick={() => show(null)}>
                  {title}
                </a>
              ))}
              {i === 0 && props.out && (
                <a href={props.out} rel="up" onClick={() => show(null)}>
                  Up one level (−)
                </a>
              )}
              {i === 0 && props.into && (
                <a href={props.into} rel="next" onClick={() => show(null)}>
                  Open next level (+)
                </a>
              )}
              {i === 0 && (
                <section class="account">
                  <a href="https://github.com/buwilliams/provost#readme" target="_blank" rel="noopener" onClick={() => show(null)}>
                    Provost guide ↗
                  </a>
                  <form method="post" action="/signout">
                    <button type="submit">Sign out</button>
                  </form>
                </section>
              )}
              {i === 1 && record && <p class={record.loud ? "record loud" : "record"}>{record.text}</p>}
            </>)
          )}
        </div>
      ))}
    </nav>
  );
  const agentMenu = (menu: ComponentChildren) => jump("agent", "Provost Agent menu",
    <section class="agentMenu" onClick={e => {
      if ((e.target as Element).closest("button, a")) show(null);
    }}>{menu}</section>);
  return { crumbs, agentMenu };
}

/** Reconnecting refreshes records, but a tab keeps the code it loaded.
 * Check the actual browser bundle, since local builds can share a version.
 * Keep the current tab intact for unsent drafts and in-flight transfers. */
function InterfaceUpdate() {
  const [changed, setChanged] = useState(false);
  useEffect(() => {
    const entry = (doc: Document) => doc.querySelector('script[type="module"][src^="/assets/"]')?.getAttribute("src");
    const loaded = entry(document);
    if (!loaded) return;
    let request: AbortController | undefined;
    let disconnected = false;
    const stop = hearLive(on => {
      if (!on) {
        disconnected = true;
        request?.abort();
      } else if (disconnected) {
        disconnected = false;
        request = new AbortController();
        const { signal } = request;
        void fetch("/", { cache: "no-store", redirect: "error", signal }).then(async response => {
          if (!response.ok) return;
          const next = entry(new DOMParser().parseFromString(await response.text(), "text/html"));
          if (next && !signal.aborted) setChanged(next !== loaded);
        }).catch(() => { /* A reconnect or sign-in can interrupt the check. */ });
      }
    });
    return () => { stop(); request?.abort(); };
  }, []);
  return changed ? <span role="status" class="interfaceUpdate">
    <a href={window.location.href} target="_blank" rel="noopener"
      title="Open this page in a new tab. Your drafts stay in this tab.">Open updated Provost ↗</a>
  </span> : null;
}

/** Global controls live under Products. The top bar otherwise contains status and the Agent toggle. */
export function TopBar(props: {
  frame: Frame | null;
  live: boolean;
  into?: string | null;
  out?: string | null;
  crumbs?: Part[] | null;
  lines?: NavDef["lines"];
  route?: Route | null;
  rail?: { edge: Edge; waits: Waits; agent?: AgentNavigation } | null;
}) {
  const frame = props.frame;
  const parts = frame !== null ? (props.crumbs ?? crumbsOf(frame, null)) : [];
  const path = parts[0]?.href === "/" ? [...parts] : [PRODUCTS, ...parts];
  // Keep a way back to the active variation on screens such as Activity and Runs.
  const view = variationInView(frame);
  if (view?.of && view.of.kind !== "product" && frame?.banner && !path.some(p => p.label === view.of?.id)) {
    path.splice(2, 0, { label: view.of.id, href: view.href, title: view.of.name, line: lineShort(view), tab: false });
  }
  const { crumbs, agentMenu } = useNavigation({ into: props.into, out: props.out, frame,
    line: props.route?.line, parts: path, lines: props.lines, address: props.route?.address });
  const agent = props.rail?.agent;
  return (
    <header id="where" onClick={event => {
      // The current breadcrumb can also return to its page without a route change.
      if (!event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey &&
          (event.target as Element).closest(".crumbs a, .mark")) agent?.revealPage();
    }}>
      <a class="mark" href="/">
        Provost
      </a>
      <span class="lbl">You are at</span>
      {crumbs}
      {/* A newer Provost is ready: said once, here, in the frame's own grey. Nothing on the page is moved by it and nothing is pressed. */}
      {frame?.update !== undefined && (
        <span class="update" role="status" title={"Provost " + frame.update + " is ready. Quit and start provost again to use it."}>
          Provost {frame.update} is ready. Quit and start provost again to use it.
        </span>
      )}
      <div class="right">
        {frame && <InterfaceUpdate />}
        {frame?.stand_in === true && (
          <span
            class="standin"
            role="status"
            title="The kernel was started with a stand-in for the agent tool. It reaches no model: nothing is spent, the costs its runs report are made up, and its replies are canned."
          >
            A stand-in agent is playing
          </span>
        )}
        {!props.live && (
          <span class="notlive" role="status" title="The live stream has dropped. What you see may be behind; it catches up when the stream is back.">
            not live
          </span>
        )}
        {agent?.run}
        {props.rail != null && <Fold sessions={frame?.sessions} edge={props.rail.edge} waits={props.rail.waits} />}
        {agent && agentMenu(agent.menu)}
      </div>
    </header>
  );
}
