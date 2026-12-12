import { destinations } from "./ProductNav";
import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { Frame, PlaceAt } from "../api";
import { read } from "../api";
import { clockOf } from "../format";
import type { Route } from "../router";
import { withLine } from "../router";
import { crumbsOf, placeOf } from "./crumbs";
import type { Part } from "./crumbs";
import { Menu } from "./Menu";
import { Fold } from "./TalkEdge";
import type { Edge, Waits } from "./TalkEdge";

/**
 * The breadcrumb: every part a link going back, the last one where he is. Nothing follows it: what a page is, is
 * its own last part, and what it says of itself is that part's hover.
 */
function Crumbs(props: { parts: Part[]; into?: string | null; out?: string | null; frame: Frame | null }) {
  const hovered = useRef<number | null>(null);
  const [opened, setOpened] = useState<number | null>(null);
  const menu = useRef<HTMLElement>(null);
  const product = props.frame?.banner?.product;
  useEffect(() => {
    const outside = (e: Event) => {
      if (!menu.current?.contains(e.target as Node)) {
        clearTimeout(timer.current);
        setOpened(null);
      }
    };
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        clearTimeout(timer.current);
        setOpened(null);
      }
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", escape);
    };
  }, []);
  const [choices, setChoices] = useState<{ index: number; links: { name: string; href: string }[] } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const pending = useRef(0);
  function show(index: number | null) {
    clearTimeout(timer.current);
    setOpened(index);
    const turn = ++pending.current;
    if (index === null || index === 1) return;
    const put = (links: { name: string; href: string }[]) => {
      if (pending.current === turn) setChoices({ index, links });
    };
    if (index === 0) {
      void read<PlaceAt<"products">>("place")
        .then((data) => put(data.page.products))
        .catch(() => put([]));
    } else if (product) {
      const label = props.parts[index]!.label;
      void read<PlaceAt<"product">>("place", { product: product.id, line: props.frame?.line })
        .then(({ page }) => {
          const rows = /^(OUT-|Outcomes)/.test(label) ? page.outcomes : /^(FEA-|Features)/.test(label) ? page.features : /^(REL-|Releases)/.test(label) ? page.releases : [];
          put(/^(RUN-|Runs)/.test(label) ? page.runs.map((r) => ({ name: r.id, href: r.href })) : rows.map((r) => ({ name: r.id + " · " + r.name, href: r.href })));
        })
        .catch(() => put([]));
    }
  }
  useEffect(() => () => clearTimeout(timer.current), []);
  const last = props.parts.length - 1;
  return (
    <nav ref={menu} class="crumbs" aria-label="Where you are">
      {props.parts.map((part, i) => (
        <>
          {i > 0 && <i>&rsaquo;</i>}
          <a key={i + " " + part.href} class={i === last ? "here" : undefined} aria-current={i === last ? "page" : undefined} href={part.href} title={part.title}>
            {part.label}
            {part.line !== null && <span class="ln"> &middot; {part.line}</span>}
          </a>
          {(i === 0 || product) && (
            <details
              class="jump"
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
                timer.current = setTimeout(() => setOpened((current) => (current === i ? null : current)), 250);
              }}
            >
              <summary
                aria-label={"Jump from " + part.label}
                onClick={(e) => {
                  e.preventDefault();
                  show(opened === i && hovered.current !== i ? null : i);
                  hovered.current = null;
                }}
              >
                ▾
              </summary>
              {opened === i && (
                <div>
                  {choices?.index === i &&
                    choices.links.map((link) => (
                      <a key={link.href} href={link.href} onClick={() => show(null)}>
                        {link.name}
                      </a>
                    ))}
                  {Object.entries(
                    i === 0
                      ? { "Your Products": "/", "New Product": "/#new", "Bring in a Product": "/#bring", "Coding sessions": "/terminals", Machines: "/machines", Tokens: "/tokens" }
                      : destinations(withLine(product!.href, { v: props.frame?.line ?? undefined })),
                  ).map(([title, url]) => (
                    <a key={url} href={url} onClick={() => setOpened(null)}>
                      {title}
                    </a>
                  ))}
                  {i === 0 && props.out && (
                    <a href={props.out} rel="up" onClick={() => setOpened(null)}>
                      Up one level (−)
                    </a>
                  )}
                  {i === 0 && props.into && (
                    <a href={props.into} rel="next" onClick={() => setOpened(null)}>
                      Open next level (+)
                    </a>
                  )}
                </div>
              )}
            </details>
          )}
        </>
      ))}
    </nav>
  );
}

/**
 * The top bar, in its order: the mark, "You are at", the breadcrumb, the one line of a newer Provost
 * that is ready, the notices, the toggle of "Provost Agent",
 * and the Menu last. `crumbs` are the parts for the page in view (crumbs.ts); with none they are the frame's path.
 * `here` gives the page's own entries of the Menu, handed the way to close it. `rail` is the fold of "You and
 * Provost" and what waits in it; without it no toggle is drawn. The Menu closes when he moves to another address:
 * an entry that took him somewhere (Open Claude Code here) has gone through. Closed so, it stays closed when he
 * comes back to the address: only its button opens it.
 */
export function TopBar(props: {
  frame: Frame | null;
  live: boolean;
  into?: string | null;
  out?: string | null;
  crumbs?: Part[] | null;
  route?: Route | null;
  here?: ((close: () => void) => ComponentChildren) | null;
  rail?: { edge: Edge; waits: Waits } | null;
}) {
  // The Menu is open at the address it was opened at: a move to another address closes it.
  const address = props.route?.address ?? null;
  const [openAt, setOpenAt] = useState<{ address: string | null } | null>(null);
  const open = openAt !== null && openAt.address === address;
  const setOpen = (to: boolean) => setOpenAt(to ? { address } : null);
  // A move closes it for good: back at the address it was opened at, it is not open again by itself.
  useEffect(() => {
    setOpenAt((was) => (was !== null && was.address !== address ? null : was));
  }, [address]);
  const wrap = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  // Bound as soon as the Menu is drawn, so Esc right after opening it is heard.
  useLayoutEffect(() => {
    if (!open) return;
    // The path of the click as it was made: an entry that redraws itself at the press is still inside the Menu.
    const away = (event: MouseEvent) => {
      if (wrap.current === null || !event.composedPath().includes(wrap.current)) setOpen(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      // Closed from inside with Esc, he is back on the button that opened it, not nowhere on the page.
      if (wrap.current !== null && wrap.current.contains(document.activeElement)) button.current?.focus();
      setOpen(false);
    };
    document.addEventListener("click", away);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("click", away);
      document.removeEventListener("keydown", escape);
    };
  }, [open]);
  const frame = props.frame;
  const clock = frame && clockOf(frame.now_ms, frame.zone);
  const parts = frame !== null ? (props.crumbs ?? crumbsOf(frame, null)) : [];
  const close = () => setOpen(false);
  return (
    <header id="where">
      <a class="mark" href="/">
        Provost
      </a>
      <span class="lbl">You are at</span>
      <Crumbs into={props.into} out={props.out} key={props.route?.address} frame={frame} parts={parts} />
      {/* A newer Provost is ready: said once, here, in the frame's own grey. Nothing on the page is moved by it and nothing is pressed. */}
      {frame?.update !== undefined && (
        <span class="update" role="status" title={"Provost " + frame.update + " is ready. Quit and start provost again to use it."}>
          Provost {frame.update} is ready. Quit and start provost again to use it.
        </span>
      )}
      <span class="right">
        {clock && (
          <time class="when" title={frame?.zone}>
            {clock.moment} {clock.zone}
          </time>
        )}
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
        {props.rail != null && <Fold edge={props.rail.edge} waits={props.rail.waits} />}
        <span class="menuw" ref={wrap}>
          <button ref={button} class={open ? "menub on" : "menub"} type="button" aria-haspopup="true" aria-expanded={open} onClick={() => setOpen(!open)}>
            <i></i>Menu
          </button>
          {open && <Menu frame={frame} route={props.route ?? null} place={placeOf(parts)} here={props.here ? props.here(close) : null} close={close} />}
        </span>
      </span>
    </header>
  );
}
