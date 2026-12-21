// What changed, drawn: one row of a change, its "vetted" tick, git's difference as plain text, where DEV stands,
// and the button that opens the window on DEV. Everything an agent wrote is drawn as text, never as HTML.

import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { useContext, useState } from "preact/hooks";
import { change } from "../api";
import type { ChangeRow, Dev, Difference, LineRow, WindowOpenBody, WindowOpened } from "../api";
import { stampOf } from "../format";
import { lineName } from "../frame/page";
import { withLine } from "../router";
import "./changes.css";

/** What a commit's row says of DEV; nothing where the line has no DEV or the change is not a commit. */
export function devTag(row: ChangeRow): string | null {
  if (row.dev === "on_dev") return "on DEV";
  if (row.dev === "not_on_dev") return "not on DEV yet";
  if (row.dev === "not_known") return "DEV not heard";
  return null;
}

const ACTS: Record<NonNullable<ChangeRow["variation"]>["act"], string> = {
  started: "started",
  chosen: "chosen",
  landed: "landed",
  set_aside: "set aside",
  brought_back: "brought back",
  dev_asked: "asked onto DEV",
  dev_off: "taken off DEV",
  deleted: "deleted",
};

/**
 * The variation a change belongs to, in the page's fixed words by its act: "variation A started", "variation A
 * asked onto DEV"; the commit that landed one reads "landed variation A". Null where the change names none.
 */
export function variationWords(row: ChangeRow): string | null {
  const v = row.variation;
  if (v === null) return null;
  const name = lineName({ main: false, letter: v.letter });
  return row.kind === "commit" ? ACTS[v.act] + " " + name : name + " " + ACTS[v.act];
}

/** The tag of a change: only on the commit that landed a variation. An act on a line says itself once, in its title. */
export function variationTag(row: ChangeRow): string | null {
  return row.kind === "commit" ? variationWords(row) : null;
}

const ACT_SAID: Record<NonNullable<ChangeRow["variation"]>["act"], string> = {
  started: "started",
  chosen: "chosen, not yet landed",
  landed: "landed",
  set_aside: "set aside",
  brought_back: "brought back",
  dev_asked: "put on DEV at your word",
  dev_off: "taken off DEV",
  deleted: "deleted",
};

/** An act on a line as one sentence, in his words: "Variation A of FEA-9 put on DEV at your word". */
function lineActWords(row: ChangeRow, v: NonNullable<ChangeRow["variation"]>): string {
  const name = v.letter !== null ? "Variation " + v.letter : "The earlier main line";
  const atProduct = row.thing === null || row.thing.kind === "product";
  const of = v.letter === null ? "" : atProduct ? " of the Product" : " of " + (row.thing?.id ?? "");
  const said = v.act === "chosen" && atProduct ? "chosen: it is the main line" : ACT_SAID[v.act];
  return name + of + " " + said;
}

/** Whether a line's DEV can be looked at: a variation's once he has put it there and it is up; the main line's where it has an address. */
export function devUp(line: LineRow): boolean {
  return line.dev.his ? line.dev.state === "on_dev" || line.dev.state === "behind" : line.dev.address !== null;
}

/** Why a variation in view cannot be looked at on DEV, in a few quiet words. */
export function notUpWords(line: LineRow): string {
  if (line.dev.state === "putting") return "being put on DEV, at your word";
  if (line.dev.state === "stopping") return "coming off DEV";
  return "not on DEV";
}

/**
 * The fields that moved, as plain words: "due: 2026-03-30 → 2026-03-20". None for an act on a line:
 * its title and its tag say the act, and the line's own fields are the kernel's names, not his words.
 */
export function movedWords(row: ChangeRow): string[] {
  if (row.kind === "thing" && row.variation !== null) return [];
  return row.moved.map((m) => m.field + ": " + (m.from === null ? (m.to ?? "cleared") : m.from + " → " + (m.to ?? "none")));
}

/**
 * The words of a change, in his terms: a commit by the Task it was made for and the Feature that serves (the
 * commit's own subject is the agent's, and is drawn quietly after them by `commitNote`), a document by its name
 * and revision, a thing by its number and name.
 */
export function changeWords(row: ChangeRow): string {
  if (row.kind === "commit" && (row.tasks.length > 0 || row.features.length > 0)) {
    const task = row.tasks[0];
    const feature = row.features[0];
    const said: string[] = [];
    // A Task named by his own sentence ends in its stop; "second., for" would read as a slip.
    if (task !== undefined) said.push(feature !== undefined ? task.name.replace(/[.!?]+$/, "") : task.name);
    if (feature !== undefined) said.push((task !== undefined ? "for " : "") + feature.name);
    return said.join(", ");
  }
  if (row.kind === "document") return "The document " + (row.doc?.name ?? row.title) + (row.doc !== null ? ", revision " + row.doc.revision : "");
  if (row.kind === "thing" && row.variation !== null) return lineActWords(row, row.variation);
  if (row.kind === "thing" && row.thing !== null && row.thing.kind !== "product") return row.thing.id + " " + row.title;
  return row.title;
}

/** The agent's own subject of a commit and its short name, where the row leads with his terms; null otherwise. */
export function commitNote(row: ChangeRow): string | null {
  if (row.kind !== "commit" || (row.tasks.length === 0 && row.features.length === 0)) return null;
  return "the commit “" + row.title + "”" + (row.commit !== null ? " · " + row.commit.short : "");
}

/** One sentence on where the line's DEV stands, from the frame's own answer. */
export function devWords(dev: Dev, zone: string): string {
  const asked = dev.asked_ms !== null ? ", asked " + stampOf(dev.asked_ms, zone) : "";
  if (dev.state === "no_dev") return "No DEV address is registered for this line, so no change says whether it is on DEV.";
  if (dev.state === "on_dev") return "DEV serves the newest commit" + (dev.short !== null ? " (" + dev.short + ")" : "") + asked + ".";
  if (dev.state === "behind") return "DEV is behind: the newest changes are not on DEV yet" + (dev.asked_ms !== null ? ". Asked " + stampOf(dev.asked_ms, zone) + "." : ".");
  return "DEV has not been heard" + (dev.said !== null ? ": " + dev.said : ".");
}

/** The tick that is his alone: vetted, or not. Pressing it again takes the tick away. */
export function VetTick(props: { on: boolean; busy: boolean; toggle(): void }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={props.on}
      class={props.on ? "vet on" : "vet"}
      disabled={props.busy}
      title={props.on ? "Confirmed by you. Press to take the tick away." : "Tick it when it reads right to you."}
      onClick={props.toggle}
    >
      <i></i>confirmed
    </button>
  );
}

/** Git's difference as it came, in monospace: a line is tinted by its first character and is never anything but text. */
export function DiffText(props: { difference: Difference }) {
  const d = props.difference;
  if (d.kind === "none") return <p class="fine nodiff">{d.text}</p>;
  const lines = d.text.replace(/\n$/, "").split("\n");
  return (
    <>
      <pre class="diff" aria-label={d.kind === "patch" ? "The commit's patch" : "The document's difference"}>
        {lines.map((line, i) => {
          const head = line.startsWith("+++") || line.startsWith("---") || line.startsWith("@@") || line.startsWith("diff ");
          const tint = head ? "h" : line.startsWith("+") ? "a" : line.startsWith("-") ? "r" : undefined;
          return (
            <span key={i} class={tint}>
              {line + "\n"}
            </span>
          );
        })}
      </pre>
      {d.cut && <p class="fine nodiff">The difference is longer than is shown here.</p>}
    </>
  );
}

/** A tab opened before the kernel is asked, so that the browser takes it as his own click. Tests put their own in. */
export interface DevTab {
  go(address: string): void;
  close(): void;
}
export const tabs = {
  open(): DevTab | null {
    const tab = window.open("", "_blank");
    if (tab === null) return null;
    // The product's page is not given a way back into the HUD.
    tab.opener = null;
    return {
      go: (address) => {
        tab.location.href = address;
      },
      close: () => tab.close(),
    };
  },
};

/**
 * Opens the product on DEV with Provost's window over it: a blank tab at once (so the browser takes it as his own
 * click), the kernel asked for the window's one-time address, the tab sent there. Answers why not, where it could not.
 */
export async function openOnDev(body: WindowOpenBody): Promise<string | null> {
  const tab = tabs.open();
  if (tab === null) return "Your browser did not open a new tab. Allow Provost to open one, and press again.";
  try {
    tab.go((await change<WindowOpened>("window/open", body)).address);
    return null;
  } catch (error) {
    tab.close();
    return error instanceof Error ? error.message : String(error);
  }
}

/**
 * "Show on DEV": shown only when what is in view is on DEV. On the main line that is where the line has a DEV
 * address; with a variation in view (`view`) it is that variation's own DEV, up at his word: until then the button
 * is not drawn, and one quiet line says so and leads to the confirm that puts it there. On the click a blank tab is
 * opened at once, the kernel is asked for the window's one-time address, and the tab is sent there; a refusal closes
 * it and is shown.
 */
export function SeeOnDev(props: { product: string; line: number | null; dev: Dev | null; view?: LineRow | null; path?: string; quiet?: boolean; done?: () => void }) {
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const rail = useContext(InDetailsRail);
  const view = props.view ?? null;
  if (view !== null && !view.main && view.dev.his) {
    if (!devUp(view)) {
      if (rail && view.dev.state !== "putting" && view.dev.state !== "stopping" && view.state === "live")
        return <DetailRow label="Put it on DEV…" note={notUpWords(view)} href={withLine(view.href, { put: view.n })} />;
      return (
        <span class="seedev-off">
          {notUpWords(view)}
          {view.dev.state !== "putting" && view.dev.state !== "stopping" && view.state === "live" && (
            <>
              {" · "}
              <a class="go" href={withLine(view.href, { put: view.n })} title={"See what it would cost first; nothing is deployed until you press there."}>
                Put it on DEV&hellip;
              </a>
            </>
          )}
        </span>
      );
    }
  } else if (props.dev === null || props.dev.address === null) return null;

  async function open(): Promise<void> {
    if (busy) return;
    setRefusal(null);
    setBusy(true);
    const body: WindowOpenBody = { product: props.product };
    if (props.line !== null) body.line = props.line;
    if (props.path !== undefined) body.path = props.path;
    const refused = await openOnDev(body);
    setRefusal(refused);
    setBusy(false);
    if (refused === null) props.done?.();
  }

  return (
    <>
      <button class={props.quiet ? "go seedev" : "btn sm seedev"} type="button" disabled={busy} title="Opens the product on DEV in a new tab, with Provost's window over it." onClick={() => void open()}>
        Show on DEV
      </button>
      {refusal !== null && (
        <span class="err seedev-no" role="alert">
          {refusal}
        </span>
      )}
    </>
  );
}
