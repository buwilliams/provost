// Deleting, which is his alone and is done only here on the HUD: a whole Product (he types its name), or one thing
// (one confirm). What will be removed is said first, in plain words; the kernel's own words say what became of it.

import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { useContext, useState } from "preact/hooks";
import { ApiError, change } from "../api";
import type { Id } from "../api";
import "./docs.css";

/** The kernel's answer to deleting a Product. */
export interface ProductDeleted {
  product: string;
  deleted: boolean;
  remote_branch: string;
  said: string;
}

/** The kernel's answer to `delete` with `preview`: what a delete of the Product would remove and keep. Nothing is written. */
export interface ProductDeletePreview {
  preview: true;
  name: string;
  removes: {
    record_here: boolean;
    remote_branch: "removed" | "no_remote" | "left_to_its_holder" | "not_ours" | "left_as_it_is";
    code_here: boolean;
    work_folders: boolean;
    tokens: number;
    secrets: number;
    runs_ended: number;
    unpushed: number;
    /** The work branch Provost made where the code is kept when it brought the Product in, and what a delete does with it; null where it made none. */
    work_branch: { name: string; fate: "removed" | "left_with_work" | "not_there" | "not_known" } | null;
  };
  keeps: { code: boolean; remote: string | null; devs_up: { line: number; letter: string | null; address: string | null }[]; machines_up: string[] };
}

/** The same for one thing. */
export interface ThingDeletePreview {
  preview: true;
  id: Id;
  removes: { thing: boolean; asks_lapsed: Id[] };
  keeps: { history: boolean; named_by: { kind: string; id: Id; name: string }[]; runs_live: Id[] };
}

const some = (n: number, one: string, many: string) => n + " " + (n === 1 ? one : many);

const BRANCH: Record<ProductDeletePreview["removes"]["remote_branch"], string> = {
  removed: "Provost's own branch on its remote is removed. The Product's code there, and its other branches, are not touched.",
  no_remote: "It has no remote.",
  left_to_its_holder: "Provost's branch on its remote is left where it is: another Provost holds it.",
  not_ours: "Provost's branch on its remote is left where it is: another hand moved it.",
  left_as_it_is: "Provost's branch on its remote is left as it is.",
};

/** What deleting the Product removes and keeps, each a sentence, from the kernel's own preview. `loud` marks what cannot be had back from anywhere. */
export function previewWords(p: ProductDeletePreview): { text: string; loud: boolean }[] {
  const said: { text: string; loud: boolean }[] = [];
  const { removes, keeps } = p;
  said.push({ text: "All that Provost keeps of it on this machine: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.", loud: false });
  if (removes.code_here) said.push({ text: "Its code is on this machine only, in a repository Provost made, and goes too: it is gone for good.", loud: true });
  else if (keeps.code) said.push({ text: "Its code is not touched" + (keeps.remote !== null ? ": it stays at " + keeps.remote + "." : "."), loud: false });
  said.push({ text: BRANCH[removes.remote_branch], loud: false });
  const made = removes.work_branch ?? null;
  if (made !== null && made.fate === "removed") said.push({ text: "The branch " + made.name + ", which Provost made there and nothing was landed on, is removed too.", loud: false });
  if (made !== null && made.fate === "left_with_work") said.push({ text: "The branch " + made.name + ", which Provost made there, holds work now and is left.", loud: false });
  if (made !== null && made.fate === "not_known") said.push({ text: "The branch " + made.name + ", which Provost made there, is removed only if nothing was landed on it: the remote could not be asked just now.", loud: false });
  if (removes.unpushed > 0) said.push({ text: some(removes.unpushed, "change", "changes") + " written here " + (removes.unpushed === 1 ? "is" : "are") + " not on the remote yet, and " + (removes.unpushed === 1 ? "is" : "are") + " lost.", loud: true });
  const small = [removes.tokens > 0 ? some(removes.tokens, "token", "tokens") : "", removes.secrets > 0 ? some(removes.secrets, "secret you gave", "secrets you gave") : "", removes.work_folders ? "the working copies and folders Provost made for it" : ""].filter((w) => w !== "");
  if (small.length > 0) said.push({ text: "Also removed: " + small.join(", ") + ".", loud: false });
  said.push({ text: removes.runs_ended > 0 ? (removes.runs_ended === 1 ? "The 1 run at work for it is ended." : "The " + removes.runs_ended + " runs at work for it are ended.") : "Nothing runs for it now.", loud: false });
  if (keeps.devs_up.length > 0) {
    const devs = keeps.devs_up.map((dev) => dev.address ?? (dev.letter !== null ? "variation " + dev.letter + "'s" : "line " + dev.line + "'s"));
    said.push({ text: "Not stopped by this: " + some(keeps.devs_up.length, "DEV that is up", "DEVs that are up") + " (" + devs.join(", ") + "). " + (keeps.devs_up.length === 1 ? "It goes on costing until it is taken down on its host." : "They go on costing until they are taken down on their host."), loud: true });
  }
  if (keeps.machines_up.length > 0) said.push({ text: "Not stopped by this: its " + (keeps.machines_up.length === 1 ? "machine " : "machines ") + keeps.machines_up.join(", ") + ", recorded as up. " + (keeps.machines_up.length === 1 ? "It goes" : "They go") + " on costing until stopped on the host.", loud: true });
  return said;
}

function words(failure: unknown): string {
  return failure instanceof ApiError ? "Provost did not delete it: " + failure.message : String(failure);
}

/**
 * A quiet "Delete <name>…" that opens what will be removed and a box for the Product's name. `remote`: whether the
 * Product has one (with none, its code is on this machine only and goes too). `running`: its runs at work now.
 */
export function DeleteProduct(props: { product: string; name: string; remote: boolean; running: number; done?: (answer: ProductDeleted) => void }) {
  const rail = useContext(InDetailsRail);
  const [asking, setAsking] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [gone, setGone] = useState<ProductDeleted | null>(null);
  // What the kernel says a delete would remove and keep; null until it has answered, or where it gave no preview.
  const [preview, setPreview] = useState<ProductDeletePreview | null>(null);

  async function ask(): Promise<void> {
    setAsking(true);
    setPreview(null);
    try {
      const answer = await change<ProductDeletePreview>("delete", { product: props.product, preview: true });
      if (answer.preview === true && answer.removes !== undefined) setPreview(answer);
    } catch {
      // Without the preview the page says what a delete removes in its own words, below.
    }
  }

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    if (busy || typed !== props.name) return;
    setBusy(true);
    setError(null);
    try {
      const answer = await change<ProductDeleted>("delete", { product: props.product, name: typed });
      setGone(answer);
      props.done?.(answer);
    } catch (failure) {
      if (failure instanceof ApiError && failure.code === "not_signed_in") return;
      setError(words(failure));
    } finally {
      setBusy(false);
    }
  }

  if (gone !== null) {
    return (
      <div class="card del gone" role="status">
        <p class="then">
          <b>{props.name} is deleted.</b> {gone.said}
        </p>
        {rail ? <div class="detailGroup"><DetailRow label="Products" href="/?rail=summaries" /></div> : <p class="btns">
          <a class="btn sm" href="/">
            Back to your Products
          </a>
        </p>}
      </div>
    );
  }
  if (!asking) {
    return (
      <p class={rail ? "detailActions" : "del quiet"}>
        <button class="lnk delete" type="button" onClick={() => void ask()}>
          Delete {props.name}&hellip;
        </button>
      </p>
    );
  }
  return (
    <form class="card del" onSubmit={submit}>
      <div class="fh">
        <b>Delete {props.name}</b>
        <span>this cannot be taken back</span>
      </div>
      <p class="then">What is removed:</p>
      {preview !== null ? (
        <ul class="delwhat told">
          {previewWords(preview).map((row, i) => (
            <li key={i} class={row.loud ? "loud" : undefined}>
              {row.text}
            </li>
          ))}
          <li>Any page of it open in the HUD stops showing it.</li>
        </ul>
      ) : (
      <ul class="delwhat">
        <li>All that Provost keeps of it: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.</li>
        <li>Its tokens, and the working copies and folders Provost made for it on this machine.</li>
        {props.remote ? (
          <li>Provost's own branch on its remote. The Product's code there, and its other branches, are not touched.</li>
        ) : (
          <li class="loud">It has no remote: its record and its code are on this machine only, and both are gone for good.</li>
        )}
        <li>{props.running > 0 ? (props.running === 1 ? "The 1 run at work for it is ended." : "The " + props.running + " runs at work for it are ended.") : "Nothing runs for it now."} Any page of it open in the HUD stops showing it.</li>
      </ul>
      )}
      <p class="for">
        <label>
          Type its name, {props.name}, to delete it:{" "}
          <input class="in" aria-label={"The name of " + props.name} value={typed} onInput={(e) => setTyped(e.currentTarget.value)} autocomplete="off" />
        </label>
      </p>
      <div class={rail ? "detailActions" : "btns"}>
        <button class="btn sm" type="submit" disabled={busy || typed !== props.name}>
          Delete it
        </button>
        <button
          class="btn sm"
          type="button"
          onClick={() => {
            setAsking(false);
            setTyped("");
            setError(null);
          }}
        >
          Cancel
        </button>
      </div>
      {error !== null && (
        <p class="err" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}

/** What deleting one thing removes, said before he confirms. */
export function deleteThingWords(id: Id): string {
  return "Delete " + id + "? No page shows it after this; its entries stay in the history. What names it is kept and shown without it, and an open ask about it lapses. This cannot be taken back.";
}

/** What the kernel's preview adds for this one thing; "" where it adds nothing. */
export function thingPreviewWords(p: ThingDeletePreview): string {
  const said: string[] = [];
  if (p.removes.asks_lapsed.length > 0) said.push("Lapses: " + p.removes.asks_lapsed.join(", ") + ".");
  if (p.keeps.named_by.length > 0) said.push("Still names it: " + p.keeps.named_by.map((row) => row.id).join(", ") + ".");
  if (p.keeps.runs_live.length > 0) said.push((p.keeps.runs_live.length === 1 ? "A run is" : "Runs are") + " at work on it and " + (p.keeps.runs_live.length === 1 ? "is" : "are") + " not ended by this: " + p.keeps.runs_live.join(", ") + ".");
  return said.join(" ");
}

/** Asks the kernel what deleting this one thing takes with it; "" where it adds nothing or gives no preview. Writes nothing. */
export async function askThingPreview(product: string, thing: Id, line: number | null = null): Promise<string> {
  try {
    const answer = await change<ThingDeletePreview>("delete", { product, thing, preview: true, ...(line !== null ? { line } : {}) });
    return answer.preview === true && answer.removes !== undefined ? thingPreviewWords(answer) : "";
  } catch {
    // The fixed sentence stands alone.
    return "";
  }
}

/** The one change that deletes a thing. */
export function deleteThing(product: string, thing: Id, line: number | null = null): Promise<unknown> {
  return change("delete", { product, thing, ...(line !== null ? { line } : {}) });
}

/** A quiet "Delete…" for one thing, with one confirm that says what goes. `what`: what follows "Delete", as "this figure". */
export function DeleteThing(props: { product: string; thing: Id; line?: number | null; what?: string; again: () => void }) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // What the kernel says goes with it: open asks that lapse, what still names it, runs at work on it.
  const [more, setMore] = useState<string>("");

  async function ask(): Promise<void> {
    setAsking(true);
    setMore("");
    setMore(await askThingPreview(props.product, props.thing, props.line ?? null));
  }

  async function yes(): Promise<void> {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await deleteThing(props.product, props.thing, props.line ?? null);
      setAsking(false);
      props.again();
    } catch (failure) {
      if (failure instanceof ApiError && failure.code === "not_signed_in") return;
      setError(words(failure));
    } finally {
      setBusy(false);
    }
  }

  if (!asking) {
    return (
      <button class="lnk delete" type="button" onClick={() => void ask()}>
        Delete{props.what !== undefined ? " " + props.what : ""}&hellip;
      </button>
    );
  }
  return (
    <span class="delask">
      {deleteThingWords(props.thing)}
      {more !== "" && <span class="more"> {more}</span>}{" "}
      <button class="lnk yes" type="button" disabled={busy} onClick={() => void yes()}>
        Yes, delete it
      </button>{" "}
      <button class="lnk" type="button" onClick={() => setAsking(false)}>
        No
      </button>
      {error !== null && (
        <span class="err" role="alert">
          {" "}
          {error}
        </span>
      )}
    </span>
  );
}
