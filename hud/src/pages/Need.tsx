// One thing that needs him, with what he needs to talk about it and decide: the record's words, what it touches,
// what happens if he says nothing, and his answer: one box, suited to the kind of ask (the dates form for dates, a
// secret's own box, a remote's, the way to the cost page for a figure, words otherwise), with "Later" beside it.
// A dates or a figure ask can still be answered in words, kept at its default or settled for every time: "Answer in
// words instead" puts the words box in the place of its own box, so one box is on the page at a time.
// "Provost Agent" on this page is about this one thing. Answered, he is back at the list.
// The page is Sections (item 262): "Your answer" first and open; the record's words, what it touches and what
// happens if he says nothing are under it, closed until he opens them.

import { Fragment } from "preact";
import { useRef, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { AskRow, Needs, NeedDetail, ThingLink } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { lineOf, lineWords } from "../frame/page";
import { stampOf } from "../format";
import { RemoteBox } from "../parts/bring";
import { Tell } from "../parts/tell";
import { TO_CONFIRM, go, pageUnder, productTab } from "../router";
import { Section } from "../parts/Section";
import "../parts/parts.css";
import "./needs.css";
import "./sectioned.css";

interface Need extends Needs {
  detail: NeedDetail;
}

/** What the top bar says after his place: "needs you: " and the question, begun small where it is a plain word. */
export function tailOf(question: string): string {
  const small = /^[A-Z][a-z]/.test(question) ? question.charAt(0).toLowerCase() + question.slice(1) : question;
  return "needs you: " + small;
}

/** The cost page, told which ask the figure given there answers: given, the ask is settled and he is back at the list. */
export function costFor(productHref: string, ask: string): string {
  const cost = pageUnder(productHref, "cost");
  return cost + (cost.includes("?") ? "&" : "?") + "ask=" + encodeURIComponent(ask);
}

/** True while his word can still settle it: open, parked, or run on a default he has not looked at. */
function answerable(ask: AskRow): boolean {
  return ask.state === "open" || ask.state === "parked" || toVet(ask);
}

/** A choice that ran on its default and that he has not vetted. */
function toVet(ask: AskRow): boolean {
  return ask.ran_on_default && ask.vetted_ms === null && ask.state !== "parked" && ask.state !== "lapsed" && ask.state !== "dismissed";
}

function Pill(props: { ask: AskRow }) {
  const ask = props.ask;
  if (ask.state === "parked") return <span class="pill k">for later</span>;
  if (toVet(ask)) return <span class="pill k">yours to confirm</span>;
  if (ask.state === "decided") return <span class="pill k">answered</span>;
  if (ask.state === "lapsed") return <span class="pill k">lapsed</span>;
  if (ask.state === "dismissed") return <span class="pill k">dismissed by you</span>;
  return ask.holds ? <span class="pill">pauses work</span> : <span class="pill k">pauses nothing</span>;
}

function Thing(props: { thing: ThingLink }) {
  const thing = props.thing;
  return (
    <>
      <a href={thing.href}>{thing.kind === "product" ? thing.name : thing.id}</a>
      {thing.kind !== "product" && thing.name !== "" && " " + thing.name}
    </>
  );
}

/** What the work does while he says nothing, in one sentence, from the row's own flags. */
const KIND_WORDS: Record<string, string> = {
  secrets: "a secret only you have",
  dates: "dates only you can set",
  money: "money only you can give",
  choice: "a choice",
  scope: "a choice of scope",
  reached: "a budget, a limit of yours or a due date that is reached",
};

/** What kind of thing is asked, in plain words: "dates only you can set", "a choice". */
export function kindWords(ask: AskRow): string {
  const known = KIND_WORDS[ask.kind];
  if (known !== undefined) return known;
  return ask.his_alone ? ask.kind + ", yours alone" : ask.kind;
}

/** The one short fact beside "Your answer": whether the work waits on it, or how it was settled. */
function answerFact(ask: AskRow): string {
  if (ask.state === "parked") return "for later";
  if (toVet(ask)) return "ran on its default";
  if (ask.state === "decided") return "answered";
  if (ask.state === "lapsed") return "lapsed";
  if (ask.state === "dismissed") return "dismissed";
  return ask.holds ? "pauses work" : "pauses nothing";
}

/** The one short fact beside "If you say nothing". */
function nothingFact(ask: AskRow): string {
  if (ask.default === null) return "there is no default";
  return ask.ran_on_default ? "the default stood" : "the default stands";
}

function workWords(ask: AskRow): string {
  if (ask.state === "parked") return "Put off by you. It pauses nothing.";
  if (ask.state === "dismissed") return "Dismissed by you. It pauses nothing.";
  if (ask.ran_on_default) return "The work went on by the default.";
  if (ask.holds) return "The work that needs this is paused until you answer.";
  return "The work goes on without it.";
}

/** A secret's box. What he types is held by the box alone: it is taken out at once, sent, and never drawn. */
function Secret(props: { ask: AskRow; busy: boolean; give(name: string, value: string): void; refuse(why: string): void }) {
  const box = useRef<HTMLInputElement>(null);
  const named = useRef<HTMLInputElement>(null);
  const fixed = props.ask.secret_name;

  function submit(event: Event): void {
    event.preventDefault();
    const value = box.current?.value ?? "";
    if (box.current) box.current.value = "";
    const name = fixed ?? named.current?.value.trim() ?? "";
    if (!/^[A-Za-z0-9_]{1,64}$/.test(name)) return props.refuse("The secret's name is letters, digits and _ only, 64 at most.");
    if (value === "") return props.refuse("Type or paste the secret's value first.");
    props.give(name, value);
  }

  return (
    <form class="card give secret" onSubmit={submit} autocomplete="off">
      <div class="fh">
        <b>Give it here</b>
        <span>It is locked away at once and written in no file of the record. It is never shown again.</span>
      </div>
      <div class="row">
        {fixed !== null ? (
          <b class="sname">{fixed}</b>
        ) : (
          <label>
            Its name <input class="in" ref={named} name="secret-name" placeholder="MAIL_KEY" autocomplete="off" spellcheck={false} />
          </label>
        )}
        <input class="in sec" ref={box} type="password" name="secret-value" aria-label="The secret's value" placeholder="the value" autocomplete="new-password" spellcheck={false} />
        <button class="btn p sm" type="submit" disabled={props.busy}>
          Give it
        </button>
      </div>
    </form>
  );
}

interface Dates {
  starts: string;
  due: string;
}

/** The Releases an ask about dates touches, each with a start and a due box. Only what he fills in is sent. */
function DatesOf(props: { releases: ThingLink[]; busy: boolean; give(dates: { release: string; starts?: string; due?: string }[]): void; refuse(why: string): void }) {
  const [boxes, setBoxes] = useState<Record<string, Dates>>({});
  const of = (id: string): Dates => boxes[id] ?? { starts: "", due: "" };
  const put = (id: string, field: keyof Dates, value: string) => setBoxes({ ...boxes, [id]: { ...of(id), [field]: value } });

  function submit(event: Event): void {
    event.preventDefault();
    const given = props.releases
      .map((release) => ({ release: release.id, ...(of(release.id).starts !== "" ? { starts: of(release.id).starts } : {}), ...(of(release.id).due !== "" ? { due: of(release.id).due } : {}) }))
      .filter((row) => row.starts !== undefined || row.due !== undefined);
    if (given.length === 0) return props.refuse("Give at least one date first.");
    props.give(given);
  }

  return (
    <form class="card give dt" onSubmit={submit}>
      <div class="fh">
        <b>Set them here</b>
      </div>
      <table>
        <thead>
          <tr>
            <th>Release</th>
            <th>Start</th>
            <th>Due</th>
          </tr>
        </thead>
        <tbody>
          {props.releases.map((release) => (
            <tr key={release.id}>
              <td class="id">
                <Thing thing={release} />
              </td>
              <td>
                <input class="in" type="date" aria-label={"Start of " + release.id} value={of(release.id).starts} onInput={(e) => put(release.id, "starts", e.currentTarget.value)} />
              </td>
              <td>
                <input class="in" type="date" aria-label={"Due date of " + release.id} value={of(release.id).due} onInput={(e) => put(release.id, "due", e.currentTarget.value)} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <div class="btns">
        <button class="btn p sm" type="submit" disabled={props.busy}>
          Save them
        </button>
      </div>
    </form>
  );
}

function View(props: PageProps<Need>) {
  const { frame, detail } = props.data;
  const ask = detail.ask;
  const zone = frame.zone;
  const product = frame.banner?.product ?? null;
  // The list he is back at: an ask that ran on its default is on the "Yours to vet" tab, every other on the first.
  const list = product !== null ? productTab(product.href, "needs") + (toVet(detail.ask) ? "#" + TO_CONFIRM : "") : "/";
  const [words, setWords] = useState("");
  const [always, setAlways] = useState(false);
  const [instead, setInstead] = useState(false);
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [current, setCurrent] = useState<AskRow | null>(null);

  /** One act of his. Done, he is back at the list (or the page is read again); refused, the kernel's words are shown. */
  async function act(what: (product: string) => Promise<unknown>, then: "list" | "here"): Promise<void> {
    if (busy || product === null) return;
    setBusy(true);
    setRefusal(null);
    setCurrent(null);
    try {
      await what(product.id);
      if (then === "list") go(list);
      else props.again();
    } catch (error) {
      setRefusal(error instanceof Error ? error.message : String(error));
      if (error instanceof ApiError && error.code === "stale") {
        // Someone, or he in another window, settled it first: what stands now is shown, and the page reads again.
        const now = error.detail["current"] as AskRow | undefined;
        if (now !== undefined && typeof now === "object") setCurrent(now);
        props.again();
      }
    } finally {
      setBusy(false);
    }
  }

  const every = always ? { always: true } : {};
  const decide = (body: { answer: string } | { keep_default: true }) => void act((id) => change("decide", { product: id, ask: ask.id, ...body, ...every }), "list");
  const releases = [ask.thing, ...detail.touches].filter((thing, i, all): thing is ThingLink => thing !== null && thing.kind === "release" && all.findIndex((other) => other?.id === thing.id) === i);
  const open = answerable(ask);
  const typed = words.trim() !== "";
  // A secret is given in its own box, never in words: words are kept in the record, and a secret never is.
  const secret = ask.gives === "secret" || ask.kind === "secrets";
  // A remote is given in its own box: words, a default and "for every time" mean nothing for it.
  const remote = ask.kind === "remote";
  // Dates are set in their own form, and a figure is given on the cost page: each is the one box of its ask.
  const dates = ask.gives === "date" && releases.length > 0;
  const figure = ask.gives === "figure" && product !== null;
  // Every other ask is answered in words: the words box, with "Keep the default" and "and for every time". A dates or
  // a figure ask takes words too, once he asks for the words box in the place of its own.
  const own = dates || figure;
  const worded = !secret && !remote;
  const inWords = worded && (!own || instead);
  // "and for every time" goes with an answer in words and with the default kept: it is drawn where one of them is.
  const everyTime = inWords || (worded && ask.default !== null);
  const raisedBy = detail.raised.by === "kernel" ? "Provost" : detail.raised.by;

  return (
    <div class="need">
      <div class="ph">
        <h2>{ask.question}</h2>
      </div>
      <div class="pbar">
        <span>
          <Pill ask={ask} /> &nbsp;{kindWords(ask)} &middot; at {ask.thing !== null ? <Thing thing={ask.thing} /> : (product?.name ?? "the Product")}
          {lineWords(ask.line, frame) !== null && " · " + lineWords(ask.line, frame)} <span class="askid">&middot; {ask.id}</span>
        </span>
      </div>
      <Section page="need" name="answer" title="Your answer" fact={answerFact(ask)} loud={ask.state === "open" && ask.holds && !toVet(ask)} first>
        {open && dates && !instead && (
          <DatesOf
            releases={releases}
            busy={busy}
            refuse={setRefusal}
            give={(given) =>
              void act(async (id) => {
                // The last date given carries the ask: that one decides it.
                for (const [i, dates] of given.entries()) await change("give", { product: id, what: "date", ...dates, ...(i === given.length - 1 ? { ask: ask.id } : {}) });
              }, "list")
            }
          />
        )}
        {open && figure && !instead && (
          <div class="card give fig">
            <div class="fh">
              <b>Give it on the cost page</b>
            </div>
            <p class="q1">
              A figure from your bill answers this. <a class="go" href={costFor(product.href, ask.id)}>Give a cost figure</a>
            </p>
          </div>
        )}
        {open && ask.gives === "secret" && <Secret ask={ask} busy={busy} refuse={setRefusal} give={(name, value) => void act((id) => change("give", { product: id, what: "secret", name, value, ask: ask.id }), "list")} />}

        {remote && product !== null && <RemoteBox product={product.id} settled={!open} again={props.again} moves={frame.banner != null && frame.banner.record.state !== "no_remote"} />}

        {open && inWords && (
          <div class="said">
            <textarea class="ta" rows={3} aria-label="Your answer, in your own words" placeholder={toVet(ask) ? "Reverse it: say what it should be instead" : "Your answer, in your own words"} value={words} onInput={(e) => setWords(e.currentTarget.value)} />
          </div>
        )}
        {refusal !== null && (
          <p class="err" role="alert">
            Provost did not take it: {refusal}
            {current !== null && <span class="now"> It stands as {current.state}{current.answer !== null ? ": " + current.answer : ""}.</span>}
          </p>
        )}
        <div class="dec">
          {open ? (
            <>
              {inWords && (
                <>
                  <b>Your answer:</b>
                  <button class={typed || ask.default === null ? "btn p" : "btn"} type="button" disabled={busy || !typed} onClick={() => decide({ answer: words })}>
                    Answer
                  </button>
                </>
              )}
              {worded && ask.default !== null && (
                <button class={typed || (own && !instead) ? "btn" : "btn p"} type="button" disabled={busy} onClick={() => decide({ keep_default: true })}>
                  Keep the default
                </button>
              )}
              {ask.state === "parked" ? (
                <button class="btn back-in" type="button" disabled={busy} onClick={() => void act((id) => change("park", { product: id, ask: ask.id, back: true }), "here")}>
                  Bring it back
                </button>
              ) : (
                ask.state === "open" &&
                !toVet(ask) && (
                  <button class="btn park" type="button" disabled={busy} onClick={() => void act((id) => change("park", { product: id, ask: ask.id }), "list")}>
                    Later
                  </button>
                )
              )}
              {/* The third answer (item 275): it does not need him. Not answered, pausing nothing, kept under "Dismissed". */}
              {!toVet(ask) && (
                <button class="btn dismiss" type="button" disabled={busy} title="It does not need you: it is not answered, pauses nothing more, and is kept under Dismissed, where you can bring it back" onClick={() => void act((id) => change("dismiss", { product: id, ask: ask.id }), "list")}>
                  Dismiss
                </button>
              )}
              {own && (
                <button class="btn inwords" type="button" disabled={busy} onClick={() => setInstead(!instead)}>
                  {!instead ? "Answer in words instead" : dates ? "Set the dates instead" : "Give the figure instead"}
                </button>
              )}
              {everyTime && (
                <label class="al">
                  <input type="checkbox" checked={always} onChange={(e) => setAlways(e.currentTarget.checked)} /> and for every time
                </label>
              )}
              <span>
                {secret ? (
                  <>
                    A secret is given in its own box, never in words. Anything else about it is said to the <Tell />.
                  </>
                ) : remote ? (
                  <>
                    Its remote is given in the box above. Anything else about it is said to the <Tell />.
                  </>
                ) : (
                  <>
                    Or say it to the <Tell />. Answered, you are back at the list.
                  </>
                )}
              </span>
            </>
          ) : ask.state === "lapsed" ? (
            <>
              <b>It lapsed.</b>
              <span>It pauses nothing any more.</span>
            </>
          ) : ask.state === "dismissed" ? (
            <>
              <b>Dismissed by you{ask.decided_ms !== null && " " + stampOf(ask.decided_ms, zone)}.</b>
              <span>It was not answered, and it pauses nothing.</span>
              <button class="btn back-in undismiss" type="button" disabled={busy} onClick={() => void act((id) => change("dismiss", { product: id, ask: ask.id, back: true }), "here")}>
                Bring it back
              </button>
            </>
          ) : (
            <>
              <b>Your answer:</b>
              <span class="was">{ask.answer ?? (ask.ran_on_default && ask.default !== null ? "The default: " + ask.default : "Given.")}</span>
              <span>
                {ask.decided_ms !== null && "Settled " + stampOf(ask.decided_ms, zone) + ". "}
                {ask.settled_by !== null && product !== null && (
                  <>
                    By what stands, <a href={product.href + "/configure?tab=stands"}>{ask.settled_by}</a>.{" "}
                  </>
                )}
                {ask.vetted_ms !== null && "Confirmed by you " + stampOf(ask.vetted_ms, zone) + "."}
              </span>
              {ask.ran_on_default && ask.vetted_ms !== null && (
                <button class="back unvet" type="button" disabled={busy} onClick={() => void act((id) => change("vetted", { product: id, ask: ask.id, undo: true }), "here")}>
                  put it back
                </button>
              )}
            </>
          )}
        </div>
      </Section>
      <Section page="need" name="record-words" title="The record's words" fact={"raised by " + raisedBy + " " + stampOf(detail.raised.at_ms, zone).slice(0, 5)}>
        <p class="quote">{ask.question}</p>
        {ask.means !== null && <p class="q1">{ask.means}</p>}
        <p class="sub2">
          Raised by {raisedBy}, {stampOf(detail.raised.at_ms, zone)}
          {detail.raised.run_href !== null && (
            <>
              {" "}
              &middot; <a href={detail.raised.run_href}>the run that raised it</a>
            </>
          )}
        </p>
      </Section>
      <Section page="need" name="touches" title="What it touches" fact={detail.touches.length === 0 ? "nothing below " + (product?.name ?? "the Product") : detail.touches.length === 1 ? "1 thing" : detail.touches.length + " things"}>
        {detail.touches.length === 0 ? (
          <p class="sub2">Nothing below {product?.name ?? "the Product"} is named by it.</p>
        ) : (
          <dl class="form t">
            {detail.touches.map((thing) => (
              <Fragment key={thing.id}>
                <dt>{thing.kind === "product" ? "Product" : thing.id}</dt>
                <dd>
                  <a href={thing.href}>{thing.name}</a>
                </dd>
              </Fragment>
            ))}
          </dl>
        )}
      </Section>
      <Section page="need" name="say-nothing" title="If you say nothing" fact={nothingFact(ask)}>
        <dl class="form">
          <dt>The default</dt>
          <dd class="dflt">{ask.default ?? "There is none: only your word settles it."}</dd>
          <dt>The work</dt>
          <dd>{workWords(ask)}</dd>
        </dl>
      </Section>
    </div>
  );
}

export const page: PageDef<Need> = {
  read: async (route) => {
    const answer = await read<Needs>("needs", { product: route.product, ask: route.thing, line: lineOf(route) });
    if (answer.detail === undefined) throw new ApiError(404, "not_found", "The kernel gave no detail for " + (route.thing ?? "this ask") + ".");
    return { ...answer, detail: answer.detail };
  },
  frame: (data) => data.frame,
  tail: (data) => tailOf(data.detail.ask.question),
  // One view: the bar names the ask, so the frame does not move between the list and one row of it.
  nav: (data) => ({ tabs: [{ key: "need", label: data.detail.ask.id }] }),
  View,
};
