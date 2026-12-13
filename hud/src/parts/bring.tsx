import {SpecFile} from "./SpecFile";
// A new Product from his words or a spec, and bringing an existing Product in: the one box of each at the glance,
// the line that says where Provost stands with it, the notice of a Product that is on one machine only, and the
// box that attaches its remote. He initiates; Provost studies, formalizes and configures; he vets what was made.

import { useContext, useEffect, useId, useLayoutEffect, useRef, useState } from "preact/hooks";
import { ApiError, change } from "../api";
import { go } from "../router";
import { Creations } from "../frame/Drafts";
import type { AgentProfile, Bring, ChangeRemote, Made, MakeProduct } from "../api";
import "./making.css";
import "./bring.css";

/** The example under the bring-in box: a made-up folder, and what he might want of it. */
/** The part of the Product's page where a remote is attached: an address ending "#remote" opens it. */
export const REMOTE = "remote";

export const BRING_EXAMPLE = "It is in the folder ~/projects/my-product. Bring it in as it stands, and tell me what is done and what is left.";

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
  onDraft?: (text: string) => void;
  profiles?: AgentProfile[] | null;
  close: () => void;
  made: (made: Made) => void;
  /** The list is read again: a Product held elsewhere is still added, read only. */
  again: () => void;
}

/** New and existing Products share a profile picker and a single planning option. */
function WordsBox(props: BoxProps & { title: string; aside: string; label: string; example: string | null; start: string; starting: string; empty: string; more: "bring" | "words"; body: (words: string) => MakeProduct }) {
  const id = useId();
  const drafts = useContext(Creations);
  const scope = props.onDraft ? "panel" : "main";
  const kept = drafts?.[scope];
  const [words, setWords] = useState(kept?.words ?? props.draft ?? "");
  const [profile, setProfile] = useState(kept?.profile || props.profiles?.[0]?.id || "");
  const [branch, setBranch] = useState(kept?.branch ?? "");
  const [planning, setPlanning] = useState(kept?.planning ?? false);
  const choice = profile ? props.profiles?.find((item) => item.id === profile) : props.profiles?.[0];
  const unavailable = props.profiles !== undefined && !choice;
  // Remember the initial default too. A deleted choice must never start work under a different command.
  useLayoutEffect(() => {
    if (!profile && choice) setProfile(choice.id);
  }, [profile, choice?.id]);
  useLayoutEffect(() => {
    if (drafts) drafts[scope] = { from: props.more, words, profile, planning, branch };
    props.onDraft?.(words);
  }, [words, profile, planning, branch]);
  function clear() {
    if (drafts) delete drafts[scope];
  }
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fine, setFine] = useState<string | null>(null);
  const [held, setHeld] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => box.current?.focus({ preventScroll: true }), []);

  async function send(takeOver: boolean): Promise<void> {
    if (busy || unavailable) return;
    if (words.trim() === "") {
      setError(props.empty);
      return;
    }
    const body = props.body(words);
    if (choice) body.agent_profile = choice.id;
    if (props.more === "bring" && branch.trim() !== "") body.main_branch = branch.trim();
    if (planning) body.halted = true;
    setBusy(true);
    setError(null);
    setFine(null);
    setHeld(false);
    try {
      const made = await change<Made>("make", takeOver ? { ...body, take_over: true } : body);
      clear();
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

  const spec = <SpecFile append={(text) => setWords((old) => old ? old + "\n\n" + text : text)} />;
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
        {scope === "main" && spec}
      </div>
      <textarea ref={box} class="ta" aria-label={props.label} placeholder={props.label} value={words} onInput={(e) => setWords(e.currentTarget.value)} />
      <div class="tools creationOptions">
        {props.profiles !== undefined && (
          <div class="profilePicker">
            {props.profiles?.length ? (
              <>
                <label for={id}>Agent profile</label>
                <select
                  class="in"
                  id={id}
                  value={choice?.id ?? ""}
                  disabled={busy}
                  onChange={(event) => {
                    const select = event.currentTarget;
                    if (select.value) setProfile(select.value);
                    else if (choice) {
                      select.value = choice.id;
                      go("/agents");
                    }
                  }}
                >
                  {!choice && <option value="" disabled>Choose another profile</option>}
                  {props.profiles.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
                  {choice && <option value="">Agent profiles…</option>}
                </select>
                {!choice && <span role="alert">Your selected profile was deleted. Choose another to continue.</span>}
              </>
            ) : (
              <span>{props.profiles === null ? "Loading Agent profiles…" : "Add an Agent profile to start."}</span>
            )}
            {!choice && props.profiles !== null && <a class="btn sm" href="/agents">Agent profiles</a>}
          </div>
        )}
        {scope === "panel" && spec}
        <button type="button" class="btn sm" aria-pressed={planning} disabled={busy} onClick={() => { setPlanning(!planning); box.current?.focus(); }}>
          Plan with Agent
        </button>
      </div>
      {planning && <p class="fine">Review the plan first. Implementation and chat wait until you resume the Product.</p>}
      {props.example !== null && <p class="sub2 eg">For example: &ldquo;{props.example}&rdquo;</p>}
      {props.more === "bring" && (
        <details class="more">
          <summary>Choose a work branch</summary>
          <div class="remote more">
            <label for={id + "-branch"}>The branch to work on</label>
            <input id={id + "-branch"} class="in" value={branch} onInput={(e) => setBranch(e.currentTarget.value)} placeholder="provost-main-line" autocomplete="off" spellcheck={false} />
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
        <button class="btn p" type="submit" disabled={busy || unavailable}>
          {busy ? props.starting : planning ? "Prepare plan for review" : props.start}
        </button>
        <button class="btn" type="button" disabled={busy} onClick={() => { clear(); props.close(); }}>
          Cancel
        </button>
        <span>Starting or planning can use your subscription or API credits.</span>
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
