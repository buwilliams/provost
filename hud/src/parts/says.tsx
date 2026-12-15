// The conversation, drawn: his words on the right, Provost's replies on the left.
// Everything here that he, an agent or a turn wrote is drawn as text, never as HTML.

import { useState } from "preact/hooks";
import { read } from "../api";
import type { DidRow, Offer, Place, ReplyRow, SayRow, TakenBack, ThingLink } from "../api";
import { stampOf, workNote } from "../format";
import { deletionReview, go, withLine } from "../router";

/** How a thing is named in a line: a Product by its name, an ask as "this one thing", anything else by its number. */
export function thingWord(thing: ThingLink): string {
  if (thing.kind === "product") return thing.name;
  if (thing.kind === "ask") return "this one thing (" + thing.id + ")";
  return thing.id;
}

/** The line above his words: "You · 03-21 12:01 · about FEA-9", and what he pointed at. */
export function sayMeta(say: SayRow, zone: string, inAsk: boolean): string {
  const said = ["You", stampOf(say.said_ms, zone), "about " + thingWord(say.level)];
  if (say.focus) said.push(say.focus);
  if (say.pointed !== null) {
    const what = say.pointed.label ?? say.pointed.text ?? say.pointed.mark;
    said.push(what !== null && what !== "" ? "pointing at “" + what + "” on " + say.pointed.screen : "on the screen " + say.pointed.screen);
  } else if (say.from === "window") {
    said.push("from the window on DEV");
  }
  if (say.ask !== null && !inAsk) said.push("with " + say.ask + " open");
  if (say.outside) said.push("from outside");
  return said.join(" · ");
}

const DID: Record<string, string> = {
  halt: "Stopped",
  make: "Made",
  change: "Changed",
  move: "Moved",
  drop: "Dropped",
  stand: "Stands",
  standing: "Stands",
  "ask raise": "Asked",
  "destination save": "Saved",
};

/** What was done to a row Provost changed on his words: "Made", "Changed", "Dropped". */
export function didVerb(row: DidRow): string {
  return DID[row.command] ?? row.command;
}

/** The field that moved, where one did: "due: 2026-03-30 → 2026-03-20". */
export function didField(row: DidRow): string | null {
  if (row.field === null) return null;
  const field = row.field === "halted" ? "stopped" : row.field;
  return field + ": " + (row.from === null ? workNote(row.to ?? "changed") : workNote(row.from) + " → " + workNote(row.to ?? "none"));
}

const PLACED: Record<ReplyRow["intervention"], string | null> = {
  correction: "A correction",
  change: "A change",
  redirection: "A redirection",
  standing: "It stands",
  answer: "An answer",
  outside: "From outside",
  question: "A question",
  none: null,
};

/** What pressing an offer does, in fixed words made from its command and input: the label is the turn's own
 *  words, so it is never the only thing he reads before pressing. */
export function offerDoes(offer: Offer): string {
  const input = offer.input as Record<string, unknown>;
  const text = (name: string): string | null => (typeof input[name] === "string" ? (input[name] as string) : null);
  const ask = text("ask") ?? "an ask";
  const product = text("product") ?? "the Product";
  if (offer.command === "dev") return "opens the prices; nothing is deployed until you press there";
  if (offer.command === "resume") return "resumes the work of " + product;
  if (offer.command === "pause") return "pauses the work of " + product;
  if (offer.command === "park") return input.back === true ? "takes " + ask + " up again" : "parks " + ask + " for later";
  if (offer.command === "decide") {
    const how = input.keep_default === true ? "keeps its default" : "answers “" + (text("answer") ?? "") + "”";
    return "decides " + ask + ": " + how + (input.always === true ? ", and for every time" : "");
  }
  if (offer.command === "give" && text("what") === "date") {
    const days = [text("starts") !== null ? "starts " + text("starts") : null, text("due") !== null ? "due " + text("due") : null].filter((day) => day !== null);
    return "gives " + (text("release") ?? "a Release") + " its dates: " + (days.length > 0 ? days.join(", ") : "none");
  }
  // Anything else is shown as it will be sent, whole.
  return "sends “" + offer.command + "” with " + JSON.stringify(offer.input);
}

/** The commands a reply may offer as a button, in step with the kernel's own list (words.rs, OFFERED). */
export const OFFERED = ["decide", "park", "resume", "pause", "give", "dev"];

/**
 * An offer to put a variation on DEV is never posted from here: words alone deploy nothing. Its button goes to the
 * variation's own page with the confirm open, where the prices are shown first. The address is the kernel's: the
 * line's own `href`, read with that line in view.
 */
export async function openPutConfirm(offer: Offer): Promise<void> {
  const product = offer.input.product;
  const variation = offer.input.variation;
  if (typeof product !== "string" || typeof variation !== "number") throw new Error("This offer does not name the variation to put on DEV.");
  const place = await read<Place>("place", { product, line: variation });
  const line = place.frame.in_view;
  if (line === null || line.n !== variation) throw new Error("Provost does not have that variation in " + product + ".");
  go(withLine(line.href, { put: variation }));
}

/** The rows of what a turn changed that say something its placement line does not: a field that moved, or a
 *  second thing. The thing it made and placed his words at is named by the placement already. */
export function didWorthSaying(reply: ReplyRow): DidRow[] {
  return reply.did.filter((row) => !(row.command === "make" && row.field === null && row.thing !== null && reply.placed !== null && row.thing.id === reply.placed.id));
}

function ThingName(props: { thing: ThingLink }) {
  const thing = props.thing;
  return (
    <>
      <a href={thing.href}>{thing.kind === "product" ? thing.name : thing.id}</a>
      {thing.kind !== "product" && thing.name !== "" && <span> {thing.name}</span>}
    </>
  );
}

function DidList(props: { rows: DidRow[] }) {
  return (
    <ul class="did">
      {props.rows.map((row, i) => (
        <li key={row.change + "/" + i}>
          {didVerb(row)}
          {row.thing !== null && (
            <>
              {" "}
              <ThingName thing={row.thing} />
            </>
          )}
          {didField(row) !== null && <span> &middot; {didField(row)}</span>}
        </li>
      ))}
    </ul>
  );
}

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export interface SayActs {
  /** POST take/back for the words; the answer says what was put back and what was left. */
  takeBack(say: SayRow): Promise<TakenBack>;
  /** POST the offer's command with its input exactly, then read the conversation again. */
  press(offer: Offer): Promise<void>;
}

/** The address of a reply's changes in the record, as they took effect: the Product's history opened at the last of them. Null: it changed nothing. */
export function tookEffectHref(reply: ReplyRow, history: string | null): string | null {
  if (history === null || reply.did.length === 0) return null;
  const last = Math.max(...reply.did.map((row) => row.change));
  return history + (history.includes("?") ? "&" : "?") + "change=" + last;
}

function TurnLink({ turn }: Pick<SayRow, "turn">) {
  if (!turn.run || !turn.href) return null;
  return <> &middot; <a href={turn.href} title={"Open " + turn.run}>{turn.run}</a></>;
}

function Reply(props: { say: SayRow; reply: ReplyRow; zone: string; acts: SayActs; history: string | null; taken(result: TakenBack): void }) {
  const { reply, say } = props;
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [pressed, setPressed] = useState<string | null>(null);

  async function act(what: () => Promise<void>): Promise<void> {
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    try {
      await what();
    } catch (error) {
      setRefusal(message(error));
    } finally {
      setBusy(false);
    }
  }

  const placedAs = PLACED[reply.intervention];
  const effect = tookEffectHref(reply, props.history);
  return (
    <div class="pv">
      <div class="meta">
        <b>Provost</b> &middot; {stampOf(reply.at_ms, props.zone)}
        {reply.by === "program" && <span class="prog"> &middot; answered by the program{!say.turn.run && ", no turn"}</span>}
        {say.replies.at(-1) === reply && (say.turn.state === "answered" || say.turn.state === "none") && <TurnLink turn={say.turn} />}
      </div>
      <div class="pvb">
        {reply.placed !== null && placedAs !== null && (
          <div class="placed">
            {placedAs}, at <ThingName thing={reply.placed} />
          </div>
        )}
        <div class="said">{reply.text}</div>
        {reply.will !== null && (
          <div class="tk">
            <b class="tkl">What Provost will do:</b> <span class="tkw">{reply.will}</span>
          </div>
        )}
        {didWorthSaying(reply).length > 0 && <DidList rows={didWorthSaying(reply)} />}
        {effect !== null && (
          <div class="effect">
            <a href={effect} title="The record of what Provost changed on these words: each change as it was made, what it moved and from what.">
              As it took effect, in the record
            </a>
          </div>
        )}
        {say.taken_back_ms === null && reply.offers.map(({ command, input }) => {
          if (command !== "delete" || input.preview !== true || typeof input.product !== "string" ||
              typeof input.thing !== "string" || typeof input.line !== "number") return null;
          const review = deletionReview(input.product, input.thing, input.line);
          return review && (
            <div class="offer" key={review}>
              <a class="btn sm delete" href={review}>Delete {input.thing}…</a>
              <span>Review what changes before you confirm.</span>
            </div>
          );
        })}
        {reply.offers.filter((offer) => OFFERED.includes(offer.command)).map((offer, i) => (
          <div class="offer" key={i}>
            <button
              class="btn sm"
              type="button"
              disabled={busy}
              onClick={() =>
                void act(async () => {
                  if (offer.command === "dev") return openPutConfirm(offer);
                  await props.acts.press(offer);
                  setPressed(offer.label);
                })
              }
            >
              {offer.label}
            </button>
            <span>
              {offer.spends && offer.command !== "dev" ? "yours alone · it spends" : "yours alone"} &middot; it {offerDoes(offer)}
            </span>
          </div>
        ))}
        {pressed !== null && <div class="placed">Done at your word: {pressed}</div>}
        {reply.can_take_back && say.taken_back_ms === null && (
          <div class="tb">
            <button class="go" type="button" disabled={busy} onClick={() => void act(async () => props.taken(await props.acts.takeBack(say)))}>
              take it back
            </button>
          </div>
        )}
        {refusal !== null && (
          <div class="err" role="alert">
            {refusal}
          </div>
        )}
      </div>
    </div>
  );
}

/** What 'take it back' came to: what was put back, and what was left with why. */
function TakenBackResult(props: { result: TakenBack }) {
  const { put_back, left } = props.result;
  return (
    <div class="pv">
      <div class="pvb">
        <div class="tk">Taken back.</div>
        {put_back.length > 0 ? (
          <>
            <div class="placed">Put back:</div>
            <DidList rows={put_back} />
          </>
        ) : (
          <div class="placed">Nothing had to be put back.</div>
        )}
        {left.length > 0 && (
          <>
            <div class="placed">Left as it is:</div>
            <ul class="did">
              {left.map((row, i) => (
                <li key={i}>
                  {row.thing !== null && (
                    <>
                      <ThingName thing={row.thing} />:{" "}
                    </>
                  )}
                  {row.why}
                </li>
              ))}
            </ul>
          </>
        )}
      </div>
    </div>
  );
}

/** Where a file he gave is read: the Product's documents, on the line the history address names. */
export function givenHref(history: string | null): string | null {
  if (history === null) return null;
  const [path, query] = history.split("?");
  if (!path!.endsWith("/history")) return null;
  const line = new URLSearchParams(query ?? "").get("v");
  return path!.slice(0, -"/history".length) + "/configure?tab=documents" + (line !== null ? "&v=" + line : "");
}

/** One entry of his, and everything Provost answered to it. */
export function Say(props: { say: SayRow; zone: string; inAsk: boolean; acts: SayActs; history?: string | null }) {
  const { say, zone } = props;
  const [result, setResult] = useState<TakenBack | null>(null);
  const back = say.taken_back_ms;
  const turn = say.turn;
  return (
    <>
      <div class="me" data-say={say.id}>
        <div class="meta">{sayMeta(say, zone, props.inAsk)}</div>
        <div class={back !== null ? "you back" : "you"}>{say.text}</div>
        {say.file != null && (
          <div class="meta file">
            with the file <b>{say.file.name}</b>, kept whole
            {givenHref(props.history ?? null) !== null && (
              <>
                {" "}
                among <a href={givenHref(props.history ?? null)!}>the documents</a>
              </>
            )}
          </div>
        )}
        {back !== null && <div class="meta">taken back {stampOf(back, zone)}</div>}
      </div>
      {say.replies.map((reply) => (
        <Reply key={reply.id} say={say} reply={reply} zone={zone} acts={props.acts} history={props.history ?? null} taken={setResult} />
      ))}
      {result !== null && <TakenBackResult result={result} />}
      {(turn.state === "waiting" || turn.state === "working") && (
        <div class="pv">
          <div class="pvb wait" role="status">
            {turn.state === "waiting" ? "Queued" : "Provost is reading it"}
            <TurnLink turn={turn} />
          </div>
        </div>
      )}
      {turn.state === "failed" && (
        <div class="pv">
          <div class="pvb wait failed" role="status">
            Provost's turn on these words failed. Your words are kept. You can send them again.
            <TurnLink turn={turn} />
          </div>
        </div>
      )}
    </>
  );
}
