import {SpecFile} from "./SpecFile";
// A new Product from his words or a spec, and bringing an existing Product in: the one box of each at the glance,
// the line that says where Provost stands with it, the notice of a Product that is on one machine only, and the
// box that attaches its remote. He initiates; Provost studies, formalizes and configures; he vets what was made.

import { useEffect, useRef, useState } from "preact/hooks";
import { ApiError, change } from "../api";
import type { AgentChoice, Bring, ChangeRemote, Made, MakeProduct } from "../api";
import "./making.css";
import "./bring.css";

/** The example under the bring-in box: a made-up folder, and what he might want of it. */
/** The part of the Product's page where a remote is attached: an address ending "#remote" opens it. */
export const REMOTE = "remote";

export const BRING_EXAMPLE = "It is in the folder ~/projects/my-product. Bring it in as it stands, and tell me what is done and what is left.";

const THAT_IS_ALL = "That is all you do. Provost studies it, formalizes it and configures it; what it makes of it is then yours to confirm.";

/** Where Provost stands with a Product started from a spec or brought in, in one line. */
export function bringWords(state: Bring["state"]): string {
  switch (state) {
    case "studying":
      return "Provost is studying it";
    case "formalizing":
      return "Provost is formalizing it";
    case "to_vet":
      return "yours to confirm";
    case "could_not":
      return "Provost could not finish it";
    case "vetted":
      return "confirmed by you";
  }
}

/** The one line on a Product's row and page while what Provost made of it is not vetted. Vetted, nothing is drawn. */
export function BringLine(props: { bring: { state: Bring["state"]; href: string } | null }) {
  const bring = props.bring;
  if (bring === null || bring.state === "vetted") return null;
  return (
    <div class={bring.state === "could_not" ? "bringline loud" : bring.state === "to_vet" ? "bringline vet" : "bringline"}>
      <a href={bring.href}>
        {bringWords(bring.state)} <span class="ch">&rsaquo;</span>
      </a>
    </div>
  );
}

/** The ask for a remote, where work has nowhere to land without one; null for a Product that merely has none. */
export function remoteHref(bring: Bring | null): string | null {
  return bring?.asks.find((ask) => ask.kind === "remote")?.href ?? null;
}

/**
 * A Product with no remote: one quiet line where it matters, in no count and raised as no ask. `href` goes where a
 * remote is attached (its ask, where one holds the work; the Product's own page from the glance). With `product`
 * and no `href`, the box opens here, in place.
 */
export function OneMachine(props: { href?: string | null; product?: string; again?: () => void; said?: boolean }) {
  const [open, setOpen] = useState(false);
  const href = props.href ?? null;
  return (
    <>
      <p class="onemachine">
        {props.said !== true && <>On this machine only: no remote is attached. </>}
        {href !== null ? (
          <a href={href}>Attach a remote</a>
        ) : (
          <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
            Attach a remote
          </button>
        )}
      </p>
      {open && props.product !== undefined && <RemoteBox product={props.product} settled={false} again={props.again ?? (() => {})} />}
    </>
  );
}

/** Git's own line for a place that could not be fetched, to be drawn quietly under the plain words; null for any other refusal. */
export function refusalFine(error: unknown): string | null {
  if (!(error instanceof ApiError) || error.code !== "remote_failed") return null;
  // A remote that wanted a login: the kernel's words are the plain ones, and git's own line is carried apart.
  return "git: " + (noLogin(error) && typeof error.detail.git === "string" ? error.detail.git : error.message);
}

/** Whether a refusal says the remote wanted a login this machine does not hold, or did not take the one it holds. */
function noLogin(error: ApiError): boolean {
  return error.code === "remote_failed" && error.detail.reason === "no_login";
}

/** A remote that wanted a login, in plain words: what is missing and where it is given. */
export function noLoginWords(error: ApiError): string {
  return error.detail.credential_given === true
    ? "That remote did not take the login this machine holds. PROVOST_GIT_CREDENTIAL answers for its own host only, and its token must reach this repository."
    : "That remote wants a login, and this machine holds none. On a host, give it the secret PROVOST_GIT_CREDENTIAL (deploy/README.md, \"A private remote\"); on your own PC, sign git in to that remote.";
}

/** The kernel's refusal of a new Product or of one brought in, in plain words. */
export function refusalWords(error: unknown): string {
  if (!(error instanceof ApiError)) return "It could not be made: " + String(error);
  const reason = error.detail.reason;
  switch (error.code) {
    case "held_by_another": {
      const holder = typeof error.detail.holder === "string" ? error.detail.holder : "another Provost";
      return "The record at that place is held by another Provost, named " + holder + ". The Product was added here to be read only.";
    }
    case "remote_failed":
      if (noLogin(error)) return noLoginWords(error);
      return "Nothing could be fetched from that place. Is it a git repository, and can this machine reach it?";
    case "invalid":
      if (reason === "already_here") return error.message;
      if (reason === "no_place") return "Provost found no place in your words: " + error.message;
      if (error.detail.field === "name") return "It has no name Provost can use: " + error.message;
      return "That cannot be used: " + error.message;
    case "read_only":
      return "Nothing can be written now: " + error.message;
    default:
      return error.message;
  }
}

interface BoxProps {
  draft?: string;
  onDraft?:(text:string)=>void;
  agents?: AgentChoice[] | undefined;
  close: () => void;
  made: (made: Made) => void;
  /** The list is read again: a Product held elsewhere is still added, read only. */
  again: () => void;
}

/**
 * One box of his words and nothing else. `body` makes what is posted from them. `more`: the optional lines.
 * "bring": two, folded away under the box of a Product brought in (the branch to work on, made halted); left as
 * they are, nothing of them is posted.
 * "words": one, folded away under the box of a new Product (made halted).
 */
function WordsBox(props: BoxProps & { title: string; aside: string; label: string; example: string | null; start: string; starting: string; empty: string; more?: "bring" | "words"; body: (words: string) => MakeProduct }) {
  const [words, setWords] = useState(props.draft ?? "");
  useEffect(()=>props.onDraft?.(words),[words]);
  const [billing, setBilling] = useState(props.agents?.[0]?.default_billing);
  const [model, setModel] = useState("");
  const [agent, setAgent] = useState("");
  const choice = props.agents?.find((tool) => tool.name === agent) ?? props.agents?.[0];
  const [branch, setBranch] = useState("");
  const [planning,setPlanning]=useState(false);
  const [halted, setHalted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fine, setFine] = useState<string | null>(null);
  const [held, setHeld] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => box.current?.focus({ preventScroll: true }), []);

  async function send(takeOver: boolean): Promise<void> {
    if (busy) return;
    if (words.trim() === "") {
      setError(props.empty);
      return;
    }
    const body = props.body(words);
    if (billing && billing !== props.agents?.[0]?.default_billing) body.billing = billing;
    if (model.trim()) body.agent_model = model.trim();
    if (agent) body.agent = agent;
    if (branch.trim() !== "") body.main_branch = branch.trim();
    if (planning||halted) body.halted = true;
    setBusy(true);
    setError(null);
    setFine(null);
    setHeld(false);
    try {
      const made=await change<Made>("make", takeOver ? { ...body, take_over: true } : body);
      props.made(made);
    } catch (failure) {
      // His words stay in the box: he changes them, or presses again.
      setError(refusalWords(failure));
      setFine(refusalFine(failure));
      if (failure instanceof ApiError && failure.code === "held_by_another") {
        setHeld(true);
        props.again();
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      class="newp"
      onSubmit={(event) => {
        event.preventDefault();
        void send(false);
      }}
    >
      <div class="h2r">
        <h2>{props.title}</h2>
        <span>{props.aside}</span>
      </div>
      <textarea ref={box} class="ta" aria-label={props.label} placeholder={props.label} value={words} onInput={(e) => setWords(e.currentTarget.value)} />
      <p class="fine">Starting or planning can use your subscription or API credits.</p>
      <button type="button" class="btn sm" aria-pressed={planning} disabled={busy} onClick={()=>{setPlanning(!planning);box.current?.focus();}}>Plan with Agent</button>{" "}
      {planning&&<p class="fine">Describe your idea or include the existing project’s location. The Agent will prepare a plan for review. This can use your subscription or API credits. Implementation and chat wait until you resume the Product.</p>}
      <SpecFile append={text=>setWords(old=>old?old+"\n\n"+text:text)}/>
      {props.example !== null && <p class="sub2 eg">For example: &ldquo;{props.example}&rdquo;</p>}
      {choice && (
        <details class="more"><summary>{choice.shown} · {billing==="subscription"?"Subscription":"Pay as you go"} · Change setup</summary>
        <div class="remote more">
          <label for="make-agent">Coding agent</label>
          <select class="in" id="make-agent" value={agent} disabled={busy} onChange={(e) => { setAgent(e.currentTarget.value); setModel(""); }}>
            {props.agents?.map((tool, i) => (
              <option key={tool.name} value={i === 0 ? "" : tool.name}>{tool.shown}{i === 0 ? " (default)" : ""}</option>
            ))}
          </select>
          <label for="make-model">Model</label>
          <input class="in" id="make-model" value={model} disabled={busy} onInput={(e) => setModel(e.currentTarget.value)} placeholder="Agent default" autocomplete="off" spellcheck={false} />
          {billing && <>
            <label for="make-billing">Payment</label>
            <select class="in" id="make-billing" value={billing} disabled={busy} onChange={(e) => setBilling(e.currentTarget.value === "subscription" ? "subscription" : "metered")}>
              <option value="subscription">Subscription</option>
              <option value="metered">Pay as you go</option>
            </select>
            {billing === "subscription" && <p class="sub2">Sign in with your plan. Provost waits and retries when usage resets.</p>}
          </>}
          {(billing === "subscription" ? choice.subscription_notes ?? choice.differs : choice.differs).map((line) => <p key={line} class="sub2">{line}</p>)}
        </div></details>
      )}
      {!planning && props.more === "words" && (
        <details class="more">
          <summary>Only if you want: start it paused</summary>
          <div class="remote more">
            <label class="tick">
              <input type="checkbox" checked={planning||halted} disabled={planning} onChange={(e) => setHalted(e.currentTarget.checked)} />
              Prepare the plan now. Wait for Resume before implementation.
            </label>
          </div>
        </details>
      )}
      {props.more === "bring" && (
        <details class="more">
          <summary>Only if you want: name the branch to work on, or start it paused</summary>
          <div class="remote more">
            <label for="bring-branch">The branch to work on</label>
            <input id="bring-branch" class="in" value={branch} onInput={(e) => setBranch(e.currentTarget.value)} placeholder="none: a new branch, provost-main-line; its own main is left alone" autocomplete="off" spellcheck={false} />
            <label class="tick">
              <input type="checkbox" checked={planning||halted} disabled={planning} onChange={(e) => setHalted(e.currentTarget.checked)} />
              Prepare the plan now. Wait for Resume before implementation.
            </label>
          </div>
        </details>
      )}
      {error !== null && (
        <p class="err" role="alert">
          {error}{" "}
          {held && (
            <button class="btn sm takeover" type="button" disabled={busy} onClick={() => void send(true)}>
              Take it over
            </button>
          )}
          {fine !== null && <span class="gitsaid">{fine}</span>}
        </p>
      )}
      <div class="btns">
        <button class="btn p" type="submit" disabled={busy}>
          {busy ? props.starting : planning ? "Prepare plan for review" : props.start}
        </button>
        <button class="btn" type="button" onClick={props.close}>
          Cancel
        </button>
        <span>{THAT_IS_ALL}</span>
      </div>
    </form>
  );
}

/** A new Product: his words, or a spec he pastes. Provost names it from them. No remote is asked here. */
export function NewProduct(props: BoxProps) {
  return (
    <WordsBox
      {...props}
      title="New Product"
      aside="Describe what you want or paste a specification."
      label="Your words, or a spec you paste"
      example={null}
      start="Start"
      starting="Starting…"
      empty="Say what it is first: a line is enough."
      more="words"
      body={(words) => ({ kind: "product", words })}
    />
  );
}

/** Bringing an existing Product in: where it is and what he wants of it, in his words. */
export function BringIn(props: BoxProps) {
  return (
    <WordsBox
      {...props}
      title="Bring in a Product"
      aside="Include the repository location and what you want to accomplish."
      label="Where it is, and what you want of it, in your words."
      example={BRING_EXAMPLE}
      start="Bring it in"
      starting="Bringing it in…"
      empty="Say where it is first: a folder or a git address, and what you want of it."
      more="bring"
      body={(words) => ({ kind: "product", bring_in: true, words })}
    />
  );
}

/**
 * The remote of a Product that has none: one box. Attached, it says where the record is now stored.
 * `settled`: the ask is answered already; then only what was attached on this visit is said.
 */
export function RemoteBox(props: { product: string; settled: boolean; again: () => void; moves?: boolean }) {
  const [remote, setRemote] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [stored, setStored] = useState<string | null>(null);

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    if (busy) return;
    const place = remote.trim();
    if (place === "") {
      setError("Type its remote first: a git address or a path.");
      return;
    }
    const body: ChangeRemote = { product: props.product, thing: props.product, remote: place };
    setBusy(true);
    setError(null);
    try {
      await change("change", body);
      setStored(place);
      props.again();
    } catch (failure) {
      if (failure instanceof ApiError && noLogin(failure)) setError(noLoginWords(failure));
      else if (failure instanceof ApiError && failure.code === "remote_failed") setError("That remote could not be reached or used. Is it a git repository that takes pushes? (git: " + failure.message + ")");
      else setError("Provost did not take it: " + (failure instanceof Error ? failure.message : String(failure)));
    } finally {
      setBusy(false);
    }
  }

  if (stored !== null) {
    return (
      <div class="card give remote">
        <p class="fine attached" role="status">
          <b>Attached.</b> Its record and its code are now stored at {stored}, and pushed there as they change.
        </p>
      </div>
    );
  }
  if (props.settled) return null;
  return (
    <form class="card give remote" onSubmit={submit}>
      <div class="fh">
        <b>{props.moves ? "Give its remote here" : "Attach it here"}</b>
        <span>{props.moves ? "Its code is carried there and its record pushed; the folder it came from is left as it is." : "Until then its record and its code are on this machine only."}</span>
      </div>
      <div class="row">
        <label for="remote-box">Its remote: a git address or a path</label>
        <input id="remote-box" class="in" value={remote} onInput={(e) => setRemote(e.currentTarget.value)} autocomplete="off" spellcheck={false} />
        <button class="btn p sm" type="submit" disabled={busy}>
          {busy ? "Attaching…" : "Attach it"}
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
