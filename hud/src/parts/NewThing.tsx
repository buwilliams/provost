import {SpecFile} from "./SpecFile";
// Making the next thing down, from his words alone: "+ New Outcome", "+ New Release", "+ New Feature", "+ New Task"
// at the head of a list, and the one box that opens in place. Nothing but his words is asked.

import { InDetailsRail } from "../frame/detailContext";
import { useContext, useEffect, useRef, useState } from "preact/hooks";
import { ApiError, change } from "../api";
import { useSourceDropHold } from "../frame/Drafts";
import { withLine } from "../router";
import type { Id, MadeBelow, MakeBelow } from "../api";
import "./making.css";
import { Tell } from "./tell";

export type NewKind = MakeBelow["kind"];

/** Where the new thing is made: the Outcome or Release a Feature is made in, the Features a Task serves. */
export interface NewParent {
  outcome?: Id;
  release?: Id;
  features?: Id[];
}

const WORD: Record<NewKind, string> = { outcome: "Outcome", release: "Release", feature: "Feature", task: "Task" };

const ASKS: Record<NewKind, { hint: string; holder: string }> = {
  outcome: { hint: "Say what the product must do, and for whom, in your words. Typed or pasted. Nothing else is asked.", holder: "What must be true when it is achieved." },
  release: { hint: "Say what it holds, with its budget and its date if you have them, in your words. Nothing else is asked.", holder: "What goes into it; how much; by when." },
  feature: { hint: "Say what a person should be able to do, in your words. Nothing else is asked.", holder: "What it lets someone do." },
  task: { hint: "Say the one thing to be done or put right, in your words. Nothing else is asked.", holder: "The one thing." },
};

/** "A new Feature in OUT-2", "A new Task for FEA-9", "A new Outcome of Lantern". */
function titleOf(kind: NewKind, parent: NewParent, productName: string): string {
  const first = "A new " + WORD[kind];
  if ((kind === "feature" || kind === "task") && (parent.outcome ?? parent.release) !== undefined) return first + " in " + (parent.outcome ?? parent.release);
  if (kind === "task" && parent.features !== undefined && parent.features.length > 0) return first + " for " + parent.features.join(", ");
  return first + (kind === "task" ? " in " : " of ") + productName;
}

/** The button at the head of a list. */
export function AddButton(props: { kind: NewKind; open: boolean; press: () => void }) {
  return (
    <button class="add" type="button" aria-expanded={props.open} onClick={props.press}>
      + Add {WORD[props.kind]}
    </button>
  );
}

/** The form, open in place under the list's head. `made` is told what the kernel made; the page reads again there. */
export function NewThing(props: {
  product: string;
  line?: number | null;
  productName: string;
  kind: NewKind;
  parent?: NewParent;
  /** Outcome, Release and Feature choices for the Task link. */
  features?: { id: Id; name: string }[];
  close: () => void;
  made: (made: MadeBelow) => void;
}) {
  const rail = useContext(InDetailsRail);
  const choose = props.kind === "task" && props.features !== undefined && (props.parent?.features ?? []).length === 0;
  const [feature, setFeature] = useState<Id>("");
  const parent: NewParent = !choose ? props.parent ?? {} : feature.startsWith("OUT-") ? { outcome: feature }
    : feature.startsWith("REL-") ? { release: feature } : feature.startsWith("FEA-") ? { features: [feature] } : {};
  const [words, setWords] = useState("");
  const [paused, setPaused] = useState(false);
  useSourceDropHold(!!words || !!feature || paused);
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => box.current?.focus({ preventScroll: true }), []);

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    if (busy) return;
    if (words.trim() === "") {
      setRefusal("Say it in your words first: the box is empty.");
      return;
    }
    if (choose && feature === "") {
      setRefusal("Choose what to link this Task to.");
      return;
    }
    const body: MakeBelow = { kind: props.kind, product: props.product, line: props.line ?? undefined, words, ...parent };
    if (paused && props.kind !== "task") body.paused = true;
    setBusy(true);
    setRefusal(null);
    try {
      props.made(await change<MadeBelow>("make", body));
    } catch (failure) {
      setRefusal(failure instanceof ApiError ? "Provost did not take it: " + failure.message : String(failure));
      setBusy(false);
    }
  }

  return (
    <form class="nf new" onSubmit={submit}>
      <h3>{titleOf(props.kind, parent, props.productName)}</h3>
      <p class="h">{ASKS[props.kind].hint}</p>
      <textarea class="ta" ref={box} aria-label="In your words" placeholder={ASKS[props.kind].holder} value={words} onInput={(e) => setWords(e.currentTarget.value)} />
      {choose && (
        <p class="for">
          <label>
            Link to{" "}
            <select class="in" value={feature} onChange={(e) => setFeature(e.currentTarget.value)}>
              <option value="">Choose one</option>
              <option value="product">Product · {props.productName}</option>
              {(props.features ?? []).map((row) => (
                <option key={row.id} value={row.id}>
                  {row.id + " · " + row.name}
                </option>
              ))}
            </select>
          </label>
        </p>
      )}
      <p class="then">
        It is numbered and joins this list at once. Your words are kept with it, word for word.
        {!rail && props.kind === "release" && (
          <>
            {" "}
            You can set a budget and schedule after creating the Release in{" "}
            <a href={withLine("/p/" + encodeURIComponent(props.product) + "/configure?tab=budget", { v: props.line })}>Budget and dates</a>.
          </>
        )}
      </p>
      {props.kind !== "task" && (
        <div class="tools pauseCreation">
          <label class="startPaused"><input type="checkbox" checked={paused} disabled={busy} onChange={(event) => setPaused(event.currentTarget.checked)} />Start paused</label>
          {paused && <span class="fine">Agents wait until you press Start.</span>}
        </div>
      )}
      {refusal !== null && (
        <p class="err" role="alert">
          {refusal}
        </p>
      )}
      <div class={rail ? "detailActions" : "btns"}>
        <button class="btn sm p" type="submit" disabled={busy}>
          {paused ? busy ? "Saving…" : "Save paused" : busy ? "Starting…" : "Start it"}
        </button>
        <button class="btn sm" type="button" onClick={props.close}>
          Cancel
        </button>
        <SpecFile append={text=>setWords(old=>old?old+"\n\n"+text:text)}/>
        <Tell class="btn sm">Plan with Agent</Tell>
      </div>
    </form>
  );
}

/**
 * The head of a list with its "+ New" and, once pressed, the form under it. `locked` is a Product that can only be
 * read here: nothing is offered.
 */
export function useNew(props: { product: string | null; line?: number | null; productName: string; kind: NewKind; parent?: NewParent; features?: { id: Id; name: string }[]; locked: boolean; again: () => void }) {
  const [open, setOpen] = useState(false);
  const product = props.product;
  if (product === null || props.locked) return { button: null, form: null };
  return {
    button: <AddButton kind={props.kind} open={open} press={() => setOpen(true)} />,
    form: open ? (
      <NewThing
        product={product}
        line={props.line}
        productName={props.productName}
        kind={props.kind}
        parent={props.parent}
        features={props.features}
        close={() => setOpen(false)}
        made={() => {
          setOpen(false);
          props.again();
        }}
      />
    ) : null,
  };
}

/** A rail list ends in a single action, replaced by its form while editing. */
export function NewAction({ form, button }: ReturnType<typeof useNew>) {
  return form ?? (button && <div class="detailActions">{button}</div>);
}
