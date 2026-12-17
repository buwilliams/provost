import type { ComponentChildren } from "preact";
import { useLayoutEffect, useRef, useState } from "preact/hooks";
import type { Session } from "../api";
import { agentRunsHref, productTab, withLine, withSession } from "../router";

export function conversationName(s: Session): string {
  if (s.kind !== "agent") return s.title;
  if (s.conversation_title) return s.conversation_title;
  if (!s.run && (s.detail || !s.live)) return s.title;
  if (!s.run) return s.unused ? "New conversation" : "Unsent draft";
  return s.view_run ? "About " + s.view_run : "Conversation";
}

function runsHref(s: Session) {
  const list = s.product
    ? productTab(withLine("/p/" + encodeURIComponent(s.product), { v: s.line }), "runs")
    : agentRunsHref("products");
  return withSession(list, s.id);
}

export function sessionDescription(s: Session) {
  return [conversationName(s), s.product, s.thing, s.state, s.detail].filter(Boolean).join(" · ");
}

/** A single chooser for this place. Moving focus never attaches a terminal. */
export function SessionMenu({ rows, active, detached, busy, choose, detach, children, revealPage }: {
  rows: Session[];
  active?: Session;
  busy: boolean;
  choose(s: Session): void;
  detach(s: Session): void;
  children: ComponentChildren;
  revealPage(): void;
  detached: string[];
}) {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const focusFirst = useRef(false);
  useLayoutEffect(() => {
    if (!open) return;
    const outside = (event: Event) => {
      const node = event.target as Node;
      if (!menu.current?.contains(node) && !trigger.current?.contains(node)) setOpen(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
        trigger.current?.focus();
      }
    };
    if (focusFirst.current) {
      menu.current?.querySelector<HTMLElement>("button:not(:disabled),a")?.focus();
      focusFirst.current = false;
    }
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      document.removeEventListener("keydown", escape);
    };
  }, [open]);
  function move(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    if (!open) {
      focusFirst.current = true;
      setOpen(true);
      return;
    }
    const links = [...menu.current!.querySelectorAll<HTMLElement>("button:not(:disabled):not(.detach),a:not(.conversationRuns)")];
    const index = links.findIndex(el => el === document.activeElement);
    const next = event.key === "ArrowDown" ? index + 1 : index <= 0 ? links.length - 1 : index - 1;
    if (links.length) links[next % links.length]?.focus();
  }
  // Only disambiguate repeated openings. A later Run never renames the conversation.
  const names = new Map<string, number>();
  if (open) for (const row of rows) {
    const name = conversationName(row);
    names.set(name, (names.get(name) ?? 0) + 1);
  }
  return <>
    <button ref={trigger} type="button" class="sessionPicker" aria-expanded={open} aria-controls={open ? "agentMenu" : undefined}
      onKeyDown={move} onClick={() => setOpen(!open)}>
      Sessions
      <span aria-hidden="true">▾</span>
    </button>
    {open && <div class="agentMenu" id="agentMenu" ref={menu} onKeyDown={move}
      onClick={e => { if ((e.target as Element).closest("button,a")) setOpen(false); }}>
      {children}
      {rows.length > 0 && <section class="sessionList" aria-label="Sessions here">
        <h3>Sessions here</h3>
        {rows.map((s, i) => {
          const name = conversationName(s);
          const hidden = detached.includes(s.id);
          const role = s.kind === "work" ? ["Worker", s.thing].filter(Boolean).join(" ")
            : s.kind === "sources" ? ["Organizing Sources", s.product].filter(Boolean).join(" · ")
            : s.view_run && s.conversation_title ? "About " + s.view_run : null;
          const first = s.runs?.[0] ?? s.run;
          const distinction = names.get(name)! > 1 ? (first ?? "Draft " + (i + 1)) : null;
          const status = !s.live ? "saved" : hidden ? "detached" : s.state;
          return <div class="sessionChoice" key={s.id}>
            <button type="button" onClick={() => choose(s)} title={sessionDescription(s)} disabled={busy}
              aria-current={s.id === active?.id ? "true" : undefined}>
              <span class="sessionDot" data-state={s.state} />
              <span><span class="conversationName">{name}</span>
                <small>{[role, distinction, status].filter(Boolean).join(" · ")}</small>
              </span>
            </button>
            {s.kind === "agent" && first && <a class="conversationRuns" href={runsHref(s)} onClick={revealPage}
              aria-label={"View Runs for " + name}>View Runs</a>}
            {s.live && !hidden && <button type="button" class="detach" title="Detach without stopping work"
              aria-label={"Detach " + name} disabled={busy} onClick={() => detach(s)}>×</button>}
          </div>;
        })}
      </section>}
    </div>}
  </>;
}
