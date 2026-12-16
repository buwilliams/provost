import { useLayoutEffect, useRef } from "preact/hooks";
import type { Session } from "../api";

export function sessionDescription(s: Session) {
  return [s.title, s.product, s.thing, s.run ?? s.view_run, s.state, s.detail].filter(Boolean).join(" · ");
}

/** The tabs follow the runner's sessions. Switching one attaches to the
 * existing terminal. Arrow keys only move focus until Enter or Space. */
export function SessionTabs({ rows, selected, form, busy, choose, detach, create }: {
  rows: Session[];
  selected?: string;
  form?: string;
  busy: boolean;
  choose(s: Session): void;
  detach(s: Session): void;
  create(): void;
}) {
  const tabs = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    tabs.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ inline: "nearest", block: "nearest" });
  }, [selected, form]);

  const titles = rows.map(s => s.title === "Provost Agent" ? s.view_run ?? s.product ?? s.title : s.title);
  // Run numbers are local to a Product. Two identically named sessions
  // can even have the same Run number, or have no Run yet.
  const runs = rows.map(s => s.run ?? s.view_run);
  function move(event: KeyboardEvent, index: number) {
    const buttons = tabs.current?.querySelectorAll<HTMLButtonElement>('[role="tab"]');
    if (!buttons?.length) return;
    const n = buttons.length;
    const next = event.key === "Home" ? 0 : event.key === "End" ? n - 1
      : event.key === "ArrowLeft" ? (index + n - 1) % n
      : event.key === "ArrowRight" ? (index + 1) % n : null;
    if (next !== null) {
      event.preventDefault();
      buttons[next]?.focus();
    } else if (event.key === "Delete" && rows[index] && !busy) {
      event.preventDefault();
      detach(rows[index]);
    }
  }
  return <div class="sessionTabs">
    <div role="tablist" aria-label="Agent sessions" ref={tabs}>
      {rows.map((s, i) => {
        const on = !form && selected === s.id;
        const title = titles[i]!;
        const same = titles.indexOf(title) !== titles.lastIndexOf(title);
        const run = runs[i];
        const byRun = same && run && runs.indexOf(run) === runs.lastIndexOf(run);
        const suffix = same ? (byRun ? run : String(i + 1)) : null;
        const label = suffix ? title + " · " + suffix : title;
        return <div key={s.id} class="sessionTab" role="presentation">
          <button type="button" role="tab" id={"tab-" + s.id} title={sessionDescription(s)} aria-label={label}
            aria-controls="sessionPanel" aria-selected={on} tabIndex={on ? 0 : -1} disabled={busy}
            onKeyDown={e => move(e, i)} onClick={() => choose(s)}>
            <span class="sessionDot" role="img" aria-label={s.state} data-state={s.state} />
            <span class={byRun ? "sessionName repeated" : "sessionName"}>{title}</span>
            {suffix && <span class="sessionSuffix">{suffix}</span>}
          </button>
          <button type="button" class="detach" aria-label={"Detach " + label} disabled={busy}
            tabIndex={-1} title="Detach without stopping work" onClick={() => detach(s)}>×</button>
        </div>;
      })}
      {form && <button type="button" role="tab" id="tab-form" aria-selected="true" aria-controls="sessionPanel"
        onKeyDown={e => move(e, rows.length)}>{form}</button>}
    </div>
    <button type="button" class="newSession" title="New session here" aria-label="New session here" disabled={busy}
      onClick={create}>+</button>
  </div>;
}
