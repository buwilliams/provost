// A single decision. Keep the answer and its consequences together, and show supporting detail once.

import { Fragment } from "preact";
import { useContext, useRef, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { AskRow, Needs, NeedDetail, ThingLink } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { draftKey, useDraft } from "../frame/Drafts";
import { lineOf, lineWords } from "../frame/page";
import { stampOf } from "../format";
import { RemoteBox } from "../parts/bring";
import { Tell } from "../parts/tell";
import { go, pageUnder, productTab, withLine } from "../router";
import { reviewSummary } from "../parts/Attempts";
import { questionPreview } from "../parts/question";
import { Markdown } from "../parts/Markdown";
import { Section } from "../parts/Section";
import "../parts/parts.css";
import "./needs.css";
import "./sectioned.css";
import "./questionPage.css";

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
  return ask.state === "open" || ask.state === "parked";
}

/** A choice that ran on its default and that he has not vetted. */
function toVet(ask: AskRow): boolean {
  return ask.ran_on_default && ask.state === "open";
}

function Pill(props: { ask: AskRow }) {
  const ask = props.ask;
  if (ask.state === "parked") return <span class="pill k">For later</span>;
  if (toVet(ask)) return <span class="pill k">To confirm</span>;
  if (ask.state === "decided") return <span class="pill k">Answered</span>;
  if (ask.state === "lapsed") return <span class="pill k">Expired</span>;
  if (ask.state === "dismissed") return <span class="pill k">Dismissed</span>;
  return ask.holds ? (
    <span class="pill" title="Work on this item is paused until you answer.">
      Holding up work
    </span>
  ) : (
    <span class="pill k" title="Work continues without your answer.">
      Can wait
    </span>
  );
}

function Thing(props: { thing: ThingLink }) {
  const thing = props.thing;
  if (useContext(InDetailsRail)) return thing.kind === "product" ? thing.name : [thing.id, thing.name].filter(Boolean).join(" · ");
  return (
    <>
      <a href={thing.href}>{thing.kind === "product" ? thing.name : thing.id}</a>
      {thing.kind !== "product" && thing.name !== "" && " " + thing.name}
    </>
  );
}

/** A long explanation belongs with the full question, below the decision. */
function shortContext(text: string | null): boolean {
  return !!text && text.length <= 180 && !text.includes("\n");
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
      <p class="q1">Provost stores the secret separately from the Product record and never displays it again.</p>
      <div class="row">
        {fixed !== null ? (
          <b class="sname">{fixed}</b>
        ) : (
          <label>
            Secret name <input class="in" ref={named} name="secret-name" placeholder="MAIL_KEY" autocomplete="off" spellcheck={false} />
          </label>
        )}
        <input
          class="in sec"
          ref={box}
          type="password"
          name="secret-value"
          aria-label="The secret's value"
          placeholder="Secret value"
          autocomplete="new-password"
          spellcheck={false}
        />
        <button class="btn p sm" type="submit" disabled={props.busy}>
          Save secret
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
  const rail = useContext(InDetailsRail);
  const [boxes, setBoxes] = useState<Record<string, Dates>>({});
  const of = (id: string): Dates => boxes[id] ?? { starts: "", due: "" };
  const put = (id: string, field: keyof Dates, value: string) => setBoxes({ ...boxes, [id]: { ...of(id), [field]: value } });

  function submit(event: Event): void {
    event.preventDefault();
    const given = props.releases
      .map((release) => ({
        release: release.id,
        ...(of(release.id).starts !== "" ? { starts: of(release.id).starts } : {}),
        ...(of(release.id).due !== "" ? { due: of(release.id).due } : {}),
      }))
      .filter((row) => row.starts !== undefined || row.due !== undefined);
    if (given.length === 0) return props.refuse("Give at least one date first.");
    props.give(given);
  }

  const field = (id: string, key: keyof Dates) => <input class="in" type="date"
    aria-label={(key === "starts" ? "Start of " : "Due date of ") + id}
    value={of(id)[key]} onInput={e => put(id, key, e.currentTarget.value)} />;
  return (
    <form class="card give dt" onSubmit={submit}>
      {rail ? props.releases.map(release => <fieldset class="releaseDates" key={release.id}>
        <legend><Thing thing={release} /></legend>
        <label>Start{field(release.id, "starts")}</label>
        <label>Due{field(release.id, "due")}</label>
      </fieldset>) : <table>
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
              <td data-name="Start">
                {field(release.id, "starts")}
              </td>
              <td data-name="Due">
                {field(release.id, "due")}
              </td>
            </tr>
          ))}
        </tbody>
      </table>}
      <div class="btns">
        <button class="btn p sm" type="submit" disabled={props.busy}>
          Save dates
        </button>
      </div>
    </form>
  );
}

function View(props: PageProps<Need>) {
  const rail = useContext(InDetailsRail);
  const { frame, detail } = props.data;
  const ask = detail.ask;
  const zone = frame.zone;
  const product = frame.banner?.product ?? null;
  const base = product ? withLine(product.href,{v:props.route.line}) : "/";
  const list = product ? productTab(base, "needs") : "/";
  const title = questionPreview(ask.question);
  const full = ask.question.trim();
  // Avoid repeating a complete question. If the title is an excerpt, keep the full original below.
  const extra = !title.endsWith("…") && full.startsWith(title) ? full.slice(title.length).trim() : full;
  const summary = shortContext(ask.means);
  const [words, setWords] = useDraft(draftKey(product?.id ?? "",frame.line,ask.id),"");
  const [always, setAlways] = useState(false);
  const [instead, setInstead] = useState(false);
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [current, setCurrent] = useState<AskRow | null>(null);

  /** One act of his. Done, he is back at the list (or the page is read again); refused, the kernel's words are shown. */
  async function act(what: (product: string) => Promise<unknown>, then: "list" | "later" | "here"): Promise<void> {
    if (busy || product === null) return;
    setBusy(true);
    setRefusal(null);
    setCurrent(null);
    try {
      await what(product.id);
      if (then === "list" && words) setWords("");
      if (then !== "here") go(list);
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

  const line = lineOf(props.route) ?? undefined;
  const every = always ? { always: true } : {};
  const decide = (body: { answer: string } | { keep_default: true }) => void act((id) => change("decide", { product: id, line, ask: ask.id, ...body, ...every }), "list");
  // Reviewing an applied default is reversible. A standing answer is a new decision.
  function keep(): void {
    if (toVet(ask) && !always) void act((id) => change("vetted", { product: id, line, ask: ask.id }), "list");
    else decide({ keep_default: true });
  }
  const releases = [ask.thing, ...detail.touches].filter(
    (thing, i, all): thing is ThingLink => thing !== null && thing.kind === "release" && all.findIndex((other) => other?.id === thing.id) === i,
  );
  const open = answerable(ask);
  const answeredWithDefault = ask.state === "decided" && (ask.answer === ask.default || (ask.ran_on_default && ask.answer === null));
  const typed = words.trim() !== "";
  // A secret is given in its own box, never in words: words are kept in the record, and a secret never is.
  const secret = ask.gives === "secret" || ask.kind === "secrets";
  // A remote is entered in a dedicated form.
  const remote = ask.kind === "remote";
  // Dates are set in their own form, and a figure is given on the cost page: each is the one box of its ask.
  const dates = ask.gives === "date" && releases.length > 0;
  const figure = ask.gives === "figure" && product !== null;
  // For dates or costs, switch between the specialized form and an answer in words.
  const own = dates || figure;
  const worded = !secret && !remote;
  const inWords = worded && (!own || instead);
  // Only words or the default can become a standing answer.
  const everyTime = inWords || (worded && ask.default !== null);
  const raisedBy = ["kernel", "provost"].includes(detail.raised.by) ? "Provost" : detail.raised.by;
  const related = new Map([ask.thing, ...detail.touches].filter((thing): thing is ThingLink => !!thing).map(thing => [thing.href, thing]));
  const standing = ask.settled_by && product && productTab(pageUnder(product.href, "configure"), "stands");
  const remember = everyTime && <label class="al">
    <input type="checkbox" checked={always} onChange={(e) => setAlways(e.currentTarget.checked)} /> Remember this answer for similar questions
  </label>;

  return (
    <div class="need questionPage">
      <div class="pbar">
        <b class="askid">{ask.id}</b>
        <Pill ask={ask} />
        <span>
          {ask.thing !== null ? <Thing thing={ask.thing} /> : (product?.name ?? "the Product")}
          {lineWords(ask.line, frame) !== null && " · " + lineWords(ask.line, frame)}
        </span>
      </div>
      <h1>{title}</h1>
      {ask.attempt_review && <p>{reviewSummary(ask.attempt_review)}</p>}
      {summary && ask.means && (
        <div class="meaning">
          <Markdown whole text={ask.means} />
        </div>
      )}
      <Section
        page="need"
        name="answer"
        title={open || ask.state === "decided" ? "Your answer" : "Status"}
        fact={ask.state === "open" && ask.default === null ? "No default" : undefined}
      >
        {ask.default !== null && !answeredWithDefault && (
          <div class="defaultChoice">
            <b>{ask.ran_on_default ? "Default used" : "Default"}</b>
            <p class="dflt">{ask.default}</p>
          </div>
        )}
        {open && dates && !instead && (
          <DatesOf
            releases={releases}
            busy={busy}
            refuse={setRefusal}
            give={(given) =>
              void act(async (id) => {
                // The last date given carries the ask: that one decides it.
                for (const [i, dates] of given.entries()) await change("give", { product: id, line, what: "date", ...dates, ...(i === given.length - 1 ? { ask: ask.id } : {}) });
              }, "list")
            }
          />
        )}
        {open && figure && !instead && (rail ? <div class="detailGroup">
          <DetailRow label="Give a cost figure" note="Enter the amount from your bill" href={costFor(base, ask.id)} />
        </div> :
          <div class="card give fig">
            <p class="q1">Enter the amount from your bill on the cost page.</p>
            <a class="btn p" href={costFor(base, ask.id)}>
              Give a cost figure
            </a>
          </div>
        )}
        {open && secret && (
          <Secret
            ask={ask}
            busy={busy}
            refuse={setRefusal}
            give={(name, value) => void act((id) => change("give", { product: id, line, what: "secret", name, value, ask: ask.id }), "list")}
          />
        )}

        {remote && product !== null && (
          <RemoteBox product={product.id} settled={!open} again={props.again} moves={frame.banner != null && frame.banner.record.state !== "no_remote"} />
        )}

        {open && inWords && (
          <div class="said">
            <textarea
              class="ta"
              rows={3}
              aria-label="Your answer, in your own words"
              placeholder={toVet(ask) ? "What should change?" : "Answer in your own words"}
              value={words}
              onInput={(e) => setWords(e.currentTarget.value)}
            />
          </div>
        )}
        {refusal !== null && (
          <p class="err" role="alert">
            Provost did not take it: {refusal}
            {current !== null && (
              <span class="now">
                {" "}
                It stands as {current.state}
                {current.answer !== null ? ": " + current.answer : ""}.
              </span>
            )}
          </p>
        )}
        {rail && open && remember}
        <div class={rail ? "dec detailActions" : "dec"}>
          {open ? (
            <>
              {inWords && (
                <button class={typed || ask.default === null ? "btn p" : "btn"} type="button" disabled={busy || !typed} onClick={() => decide({ answer: words })}>
                  Answer
                </button>
              )}
              {worded && ask.default !== null && (
                <button class={typed || (own && !instead) ? "btn" : "btn p"} type="button" disabled={busy} onClick={keep}>
                  Keep the default
                </button>
              )}
              {ask.state === "parked" ? (
                <button class="btn back-in" type="button" disabled={busy} onClick={() => void act((id) => change("park", { product: id, line, ask: ask.id, back: true }), "here")}>
                  Bring it back
                </button>
              ) : (
                ask.state === "open" &&
                !toVet(ask) && (
                  <button class="btn park" type="button" disabled={busy} onClick={() => void act((id) => change("park", { product: id, line, ask: ask.id }), "later")}>
                    Later
                  </button>
                )
              )}
              {/* The third answer (item 275): it does not need him. Not answered, pausing nothing, kept under "Dismissed". */}
              {!toVet(ask) && (
                <button
                  class="btn dismiss"
                  type="button"
                  disabled={busy}
                  title="Dismiss without answering. You can reopen it from Needs you."
                  onClick={() => void act((id) => change("dismiss", { product: id, line, ask: ask.id }), "list")}
                >
                  Dismiss
                </button>
              )}
              {own && (
                <button class="btn inwords" type="button" disabled={busy} onClick={() => setInstead(!instead)}>
                  {!instead ? "Answer in words instead" : dates ? "Set the dates instead" : "Give the figure instead"}
                </button>
              )}
              {!rail && remember}
              {rail ? <>
                <Tell class="btn sm">Ask Provost Agent</Tell>
                {secret && <span>Use the secure field above. Never send secrets to the Provost Agent.</span>}
              </> : <span>
                {secret ? (
                  <>
                    Use the secure field above. Never send secrets to the <Tell />.
                  </>
                ) : remote ? (
                  <>
                    Need help with the remote? Ask the <Tell />.
                  </>
                ) : (
                  <>
                    Or answer through the <Tell />.
                  </>
                )}
              </span>}
            </>
          ) : ask.state === "lapsed" ? (
            <span>This question has expired and no longer holds up work.</span>
          ) : ask.state === "dismissed" ? (
            <>
              <b>Dismissed by you{ask.decided_ms !== null && " " + stampOf(ask.decided_ms, zone)}.</b>
              <span>Work continues without an answer.</span>
              <button
                class="btn back-in undismiss"
                type="button"
                disabled={busy}
                onClick={() => void act((id) => change("dismiss", { product: id, line, ask: ask.id, back: true }), "here")}
              >
                Bring it back
              </button>
            </>
          ) : (
            <>
              <span class="was">{ask.answer ?? (ask.ran_on_default && ask.default !== null ? "The default: " + ask.default : "Given.")}</span>
              <span>
                {ask.decided_ms !== null && "Settled " + stampOf(ask.decided_ms, zone) + ". "}
                {!rail && standing && (
                  <>
                    Answered by rule <a href={standing}>{ask.settled_by}</a>.{" "}
                  </>
                )}
                {ask.vetted_ms !== null && "Confirmed by you " + stampOf(ask.vetted_ms, zone) + "."}
              </span>
              {ask.ran_on_default && ask.vetted_ms !== null && (
                <button class="btn unvet" type="button" disabled={busy} onClick={() => void act((id) => change("vetted", { product: id, line, ask: ask.id, undo: true }), "here")}>
                  Undo confirmation
                </button>
              )}
            </>
          )}
        </div>
      </Section>
      {extra !== "" && (
        <Section page="need" name="record-words" title={extra === full ? "Full question" : "Details"}>
          <Markdown whole text={extra} />
        </Section>
      )}
      {!summary && ask.means && (
        <Section page="need" name="meaning" title="Why it matters">
          <Markdown whole text={ask.means} />
        </Section>
      )}
      {rail && (related.size > 0 || detail.raised.run_href || standing) && <Section page="need" name="touches" title="Related work">
        <div class="detailGroup">
          {Array.from(related.values(), thing => <DetailRow key={thing.href} href={thing.href}
            label={thing.name || thing.id} note={thing.kind === "product" ? "Product" : thing.name && thing.id} />)}
          {detail.raised.run_href && <DetailRow href={detail.raised.run_href} label="Run that raised this question" />}
          {standing && <DetailRow href={standing} label={"Answered by rule " + ask.settled_by} />}
        </div>
      </Section>}
      {!rail && detail.touches.length > 0 && (
        <Section page="need" name="touches" title="Related work">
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
        </Section>
      )}
      <p class="sub2">
        Raised by {raisedBy}, {stampOf(detail.raised.at_ms, zone)} · {ask.kind.replace(/_/g, " ")}
        {ask.his_alone && " · Only you can answer"}
        {!rail && detail.raised.run_href !== null && (
          <>
            {" "}
            · <a href={detail.raised.run_href}>View run</a>
          </>
        )}
      </p>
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
  tail: (data) => tailOf(questionPreview(data.detail.ask.question)),
  // One view: the bar names the ask, so the frame does not move between the list and one row of it.
  nav: (data) => ({ tabs: [{ key: "need", label: data.detail.ask.id }] }),
  View,
};
