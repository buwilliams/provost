// Variations: the lines of work of one Product, Outcome or Feature. The switch of the thing's lines, "Compare" and
// "+ New variation" are in the frame's navigation bar (frame/NavBar.tsx draws them, from the page's rows and the
// small form `NewVariation` here); when a variation is in view, the Section "This variation" says what it tries and
// where it stands. Drawn from the kernel's rows; nothing is worked out.
// Here too are the acts on a line that are his alone, drawn the same on a thing's page and in the side-by-side view:
// where its DEV stands with the confirm that shows the price first, choosing it with what that does first, and undo.

import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { ApiError, browser, change } from "../api";
import type { Banner, Cents, DevBody, DevChanged, DevForm, DevPreview, DeletedVariation, Frame, Id, LineName, LineRow, MadeVariation, MainBack, MainBody, MainChosen, MainPreview, MakeVariation } from "../api";
import { lineName, triesWords, variationInView } from "../frame/page";
export { triesWords };
import { dayOf, money, stampOf, timeOf } from "../format";
import { current, go, pageUnder, withLine } from "../router";
import { devUp, notUpWords, openOnDev } from "./changes";
import { Section } from "./Section";
import { capital, dateOf } from "./rows";
import { Tell } from "./tell";
import "./lines.css";
import "./making.css";
import { tilded } from "./Approx";

/** The variation of this thing that is in view, from the page's own rows: never the base line, which comes first. */
export function ownInView(lines: LineRow[]): LineRow | null {
  return lines.find((row, i) => i > 0 && row.in_view && !row.main) ?? null;
}

/** What a segment is called: "Main line" for the main line, else its letter. */
export function segmentName(row: LineRow): string {
  return row.main ? "Main line" : row.letter !== null ? row.letter : "Earlier main line";
}

const DEV_WORDS: Record<Exclude<LineRow["dev"]["state"], "stopping">, string> = {
  no_dev: "No DEV",
  not_on_dev: "Not on DEV",
  putting: "Agents are putting it on DEV, at your word",
  on_dev: "On DEV",
  behind: "DEV behind its own work",
  not_known: "DEV not known yet",
};

/** Where a line's DEV stands, in the row's own words. */
export function devWords(line: LineRow, zone: string): string {
  const dev = line.dev;
  if (dev.state === "stopping") return "Stopping" + (dev.since_ms !== null ? " since " + timeOf(dev.since_ms, zone) : "");
  return DEV_WORDS[dev.state];
}

/** What his choice of a line came to, in words; null where it is not chosen. */
export function chosenWords(line: LineRow): string | null {
  const chosen = line.chosen;
  if (chosen === null) return null;
  if (chosen.state === "not_landed") return "Chosen, not yet landed";
  if (chosen.state === "landed") return "Landed";
  if (chosen.state === "undoing") return "Landed; agents are undoing the landing";
  return "Chosen, could not be landed" + (chosen.reason !== null ? ": " + chosen.reason : "");
}

/** What else is true of a line: that it waits for room, what runs on it, and how far it is behind the line it was made from. */
function standingWords(line: LineRow, zone: string): string[] {
  const said: string[] = [];
  if (line.waiting_for_room) said.push("made, not started: the machine is full");
  if (line.running > 0) said.push(line.running === 1 ? "1 run at work on it" : line.running + " runs at work on it");
  if (line.behind !== null && line.behind.landings > 0) {
    const from = line.made_from === null || line.made_from.main ? "The main line" : "The line it was made from";
    said.push(from + " has landed " + line.behind.landings + (line.behind.landings === 1 ? " change" : " changes") + " since this began" + (line.behind.since_ms !== null ? " (" + dateOf(line.behind.since_ms, zone) + ")" : "") + ".");
  }
  return said;
}

// ---- the acts on a line that are his alone: its DEV, choosing it, undo ----

/** What a page said last about an act of his on a line, drawn once above the lines until he leaves. */
export type Said =
  | { act: "chose"; answer: MainChosen }
  | { act: "undone"; answer: MainBack }
  | { act: "off"; before: LineRow; after: LineRow }
  | { act: "brought_back"; line: LineRow }
  | { act: "deleted"; letter: string; answer: DeletedVariation };

/** What the acts on a line need from the page they are drawn on. */
export interface LineActs {
  product: { id: string; name: string };
  zone: string;
  /** `?put=` of the address: the line whose confirm is open. */
  put: number | null;
  /** The Product can only be read here: every state is drawn, and no act. */
  locked: boolean;
  /** Where the landed result is vetted, and where a landing that could not be made asks him. */
  hrefs: { changed: string; needs: string };
  said(what: Said | null): void;
  /** Read the page again: the row has moved. */
  again(): void;
}

/** The acts for a page of the Product in the frame; null at the glance, where there is none. */
export function actsOf(frame: Frame, put: number | null, said: (what: Said | null) => void, again: () => void, locked = false): LineActs | null {
  const banner = frame.banner;
  if (banner === null) return null;
  return {
    product: { id: banner.product.id, name: banner.product.name },
    zone: frame.zone,
    put,
    locked: locked || banner.record.read_only,
    hrefs: { changed: pageUnder(banner.product.href, "changed"), needs: banner.needs.href },
    said,
    again,
  };
}

/** What "~" after a price means, said on the "~". */
const PRICE = "a price is an estimate";

/** A price by the month as the page writes it. Every price is an estimate, so it carries "~". */
export function monthWords(cents: Cents | null): string {
  return cents !== null ? "about " + money(cents) + " a month\u00a0~" : "price not known";
}

/** A line named whole in a sentence: "variation A of FEA-9", "the earlier main line". */
export function shortName(line: LineName | LineRow): string {
  if ("main" in line && line.main) return "the main line";
  if (line.letter === null) return "the earlier main line";
  const of = line.of === null ? null : line.of.kind === "product" ? line.of.name : line.of.id;
  return "variation " + line.letter + (of !== null ? " of " + of : "");
}

function listed(lines: LineName[]): string {
  const names = lines.map(shortName);
  return names.length > 1 ? names.slice(0, -1).join(", ") + " and " + names[names.length - 1] : (names[0] ?? "");
}

function refusalWords(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** One act at a time, with the kernel's refusal kept in its plain words. */
function useAct(): { busy: boolean; refusal: string | null; refuse(words: string | null): void; run(what: () => Promise<void>): Promise<void> } {
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  async function run(what: () => Promise<void>): Promise<void> {
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    try {
      await what();
    } catch (error) {
      setRefusal(refusalWords(error));
    } finally {
      setBusy(false);
    }
  }
  return { busy, refusal, refuse: setRefusal, run };
}

/** "See it on DEV": the product on that line's DEV in a new tab, with Provost's window over it. */
function SeeLine(props: { product: string; line: LineRow; label?: string }) {
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  async function open(): Promise<void> {
    if (busy) return;
    setBusy(true);
    setRefusal(await openOnDev(props.line.main ? { product: props.product } : { product: props.product, line: props.line.n }));
    setBusy(false);
  }
  return (
    <>
      <button class="btn sm seedev" type="button" disabled={busy} title="Opens the product on this line's DEV in a new tab, with Provost's window over it." onClick={() => void open()}>
        {props.label ?? "See it on DEV"}
      </button>
      {refusal !== null && (
        <span class="err" role="alert">
          {refusal}
        </span>
      )}
    </>
  );
}

function formPrice(form: DevForm): string {
  if (form.month_cents === null && form.hour_cents === null) return "price not known";
  const month = form.month_cents !== null ? "about " + money(form.month_cents) + " a month\u00a0~" : null;
  const hour = form.hour_cents !== null ? "about " + money(form.hour_cents) + " an hour\u00a0~" : null;
  return [month, hour].filter((part) => part !== null).join(" · ");
}

function formAbout(form: DevForm): string {
  const source = form.source !== null ? "price from: " + form.source + (form.as_of !== null ? ", as of " + dayOf(form.as_of) : "") : null;
  return [form.text, form.leaves_out !== null ? "leaves out: " + form.leaves_out : null, source].filter((part) => part !== null && part !== "").join(" · ");
}

/**
 * The confirm, open in place while `?put=` names the line: the sizes with their prices, the room under the cap,
 * and the one button that puts it on DEV. No size is picked for him, and a press without one is refused here.
 */
function PutConfirm(props: { line: LineRow; acts: LineActs }) {
  const { line, acts } = props;
  const [preview, setPreview] = useState<DevPreview | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  const act = useAct();
  const back = withLine(browser.here(), { put: null });

  useEffect(() => {
    let wanted = true;
    const body: DevBody = { product: acts.product.id, variation: line.n, preview: true };
    change<DevPreview>("dev", body).then(
      (answer) => wanted && setPreview(answer),
      (error) => wanted && act.refuse(refusalWords(error)),
    );
    return () => {
      wanted = false;
    };
  }, [acts.product.id, line.n]);

  function press(): void {
    if (preview === null) return;
    if (preview.forms.length > 0 && picked === null) {
      act.refuse("Pick a size first: none is picked for you.");
      return;
    }
    void act.run(async () => {
      const body: DevBody = picked !== null ? { product: acts.product.id, variation: line.n, form: picked } : { product: acts.product.id, variation: line.n };
      await change<DevChanged>("dev", body);
      acts.said(null);
      go(back);
      acts.again();
    });
  }

  const cap = preview?.room.cap ?? null;
  return (
    <div class="vdp put" role="group" aria-label={"Put " + shortName(line) + " on DEV"}>
      <b>Put {shortName(line)} on DEV</b>
      {preview === null && act.refusal === null && <p>Reading what it costs…</p>}
      {preview !== null && (
        <>
          {preview.forms.map((form) => (
            <label key={form.name}>
              <input type="radio" name={"dev-form-" + line.n} value={form.name} checked={picked === form.name} disabled={preview.refused !== null} onChange={() => setPicked(form.name)} />
              <span class="n">{form.name}</span>
              <span class="c price">{tilded(formPrice(form), PRICE)}</span>
              {formAbout(form) !== "" && <span class="c about">{formAbout(form)}</span>}
            </label>
          ))}
          {preview.forms.length === 0 && <p class="noprice">Price not known: {acts.product.name} has no sizes recorded with a price. It is still yours to press.</p>}
          <p class="note">{preview.note}</p>
          <p class="room">
            {cap !== null ? money(cap.room_cents) + " left under " + cap.release + "'s budget of " + money(cap.cap_cents) + "." : "No budget is set."}{" "}
            {preview.last_loop_cents !== null ? "The last loop cost " + money(preview.last_loop_cents) + "." : "No loop has been costed yet."}
          </p>
          <p class="caps">
            What it costs is spent against {acts.product.name}'s budget, for as long as it is on DEV.
          </p>
          {preview.refused !== null && (
            <p class="err" role="alert">
              {preview.refused.message}
            </p>
          )}
        </>
      )}
      {act.refusal !== null && (
        <p class="err" role="alert">
          {act.refusal}
        </p>
      )}
      <span class="bt">
        {preview !== null && preview.refused === null && (
          <button class="btn sm p doput" type="button" disabled={act.busy} onClick={press}>
            Put it on DEV
          </button>
        )}
        <a class="btn sm notnow" href={back}>
          Not now
        </a>
      </span>
    </div>
  );
}

/**
 * Where a line's DEV stands, with the acts on it that are his alone. One part, drawn the same under the switch and
 * in the side-by-side view's "On DEV" row. The main line's own DEV has neither act.
 */
export function DevSlot(props: { line: LineRow; acts: LineActs; see?: string }) {
  const { line, acts } = props;
  const dev = line.dev;
  const act = useAct();
  const up = dev.state === "on_dev" || dev.state === "behind";
  const confirm = dev.his && dev.state === "not_on_dev" && acts.put === line.n && !acts.locked;

  function off(): void {
    void act.run(async () => {
      const body: DevBody = { product: acts.product.id, variation: line.n, off: true };
      const answer = await change<DevChanged>("dev", body);
      acts.said({ act: "off", before: line, after: answer.line });
      acts.again();
    });
  }

  let head: ComponentChildren;
  const more: ComponentChildren[] = [];
  if (!dev.his) {
    if (dev.address === null || dev.state === "no_dev") head = <span class="dvn none">No DEV yet</span>;
    else {
      head = <SeeLine product={acts.product.id} line={line} label={props.see} />;
      if (dev.state === "behind") more.push("DEV behind its own work");
      if (dev.state === "not_known") more.push("DEV not known yet");
    }
  } else if (dev.state === "not_on_dev" && line.state !== "live") {
    // Set aside or landed: nothing of it is put on DEV until it is brought back.
    head = <span class="dvn none">{line.state === "landed" ? "Off DEV: it has landed" : "Off DEV while it is set aside"}</span>;
  } else if (dev.state === "not_on_dev") {
    head = (
      <>
        <span class="dvn">Not on DEV</span>
        {!confirm && !acts.locked && (
          <>
            {" "}
            <a class="vact put" href={withLine(browser.here(), { put: line.n })} title="See what it costs first. Nothing is deployed until you press the button there.">
              Put it on DEV&hellip;
            </a>
          </>
        )}
      </>
    );
  } else if (dev.state === "putting") {
    head = <b class="dvn">Agents are putting it on DEV, at your word</b>;
    more.push((dev.form !== null ? capital(dev.form) + ", " : "") + monthWords(dev.month_cents));
    if (dev.since_ms !== null) more.push("you pressed " + stampOf(dev.since_ms, acts.zone));
    if (dev.owed !== null) more.push(dev.owed);
    if (!acts.locked) {
      more.push(
        <button class="vq stop" type="button" disabled={act.busy} title="Its work and its data are kept. Nothing more is spent on its DEV." onClick={off}>
          Stop it
        </button>,
      );
    }
  } else if (up || dev.state === "not_known") {
    // The size he pressed and since when are said on the price's title: the cell is the price and the way off.
    const about = [dev.form !== null ? capital(dev.form) : null, dev.since_ms !== null ? "up since " + stampOf(dev.since_ms, acts.zone) : null].filter((part) => part !== null).join(", ");
    head = up ? <SeeLine product={acts.product.id} line={line} label={props.see} /> : <b class="dvn silent">Its DEV does not answer</b>;
    if (!up) more.push("It was put on DEV and is still counted. Provost asks it again; take it off if it is gone.");
    more.push(<span title={about === "" ? undefined : about}>{tilded(monthWords(dev.month_cents), PRICE)}</span>);
    if (dev.state === "behind") more.push("DEV behind its own work");
    if (!acts.locked) {
      more.push(
        <button class="vq takeoff" type="button" disabled={act.busy} title={"Its work and its data are kept. It stops costing " + monthWords(dev.month_cents) + "."} onClick={off}>
          Take it off DEV
        </button>,
      );
    }
  } else if (dev.state === "stopping") {
    head = <span class="dvn">{devWords(line, acts.zone)}</span>;
    more.push("still counted until its address no longer answers");
    more.push(monthWords(dev.month_cents));
  } else {
    head = <span class="dvn none">{devWords(line, acts.zone)}</span>;
  }

  return (
    <span class={"dvp dev-" + dev.state}>
      <span class="dvh">{head}</span>
      {more.length > 0 && (
        <span class="dvs">
          {more.map((part, i) => (
            <span key={i}>{typeof part === "string" ? tilded(part, PRICE) : part}</span>
          ))}
        </span>
      )}
      {act.refusal !== null && (
        <span class="err" role="alert">
          {act.refusal}
        </span>
      )}
      {confirm && <PutConfirm line={line} acts={acts} />}
    </span>
  );
}

/**
 * `?put=` names a line whose confirm cannot be opened here (a link kept from earlier, or an offer followed late):
 * one quiet line says so where the confirm would be, with the way to clear it. Null where the confirm opens.
 */
export function PutNotHere(props: { lines: LineRow[]; put: number | null }) {
  if (props.put === null) return null;
  const line = props.lines.find((row) => row.n === props.put) ?? null;
  if (line !== null && line.dev.his && line.dev.state === "not_on_dev" && line.state === "live") return null;
  const name = line === null ? null : capital(shortName(line));
  const why =
    line === null || name === null
      ? "Line " + props.put + " is not here to put on DEV."
      : !line.dev.his
        ? name + " is not put on DEV from here: its DEV is deployed by the Product's own steps."
        : line.state !== "live"
          ? name + " is " + (line.state === "landed" ? "landed" : "set aside") + ": it is not put on DEV."
          : line.dev.state === "putting"
            ? name + " is being put on DEV already."
            : line.dev.state === "stopping"
              ? name + " is coming off DEV: wait until it reads not on DEV."
              : name + " is on DEV already.";
  return (
    <p class="vsay putnot" role="status">
      {why}{" "}
      <a class="vact notnow" href={withLine(browser.here(), { put: null })}>
        Not now
      </a>
    </p>
  );
}

/** What choosing does at each level, in the page's fixed words. */
export function choosingWords(level: "product" | "outcome" | "feature"): string {
  return level === "product"
    ? "A chosen one is the main line at once, nothing merged. The others are set aside and kept, off DEV."
    : "A chosen one is not landed at once: agents join it with what the line did since, about one loop, and you confirm the result. The others are set aside and kept, off DEV.";
}

function onDevWords(preview: MainPreview, product: string): string {
  if (preview.dev === "keeps_its_dev") return "It is on DEV now and keeps its DEV" + (preview.at_once ? ", which becomes " + product + "'s own." : ".");
  if (preview.dev === "main_dev_shows_earlier_line") return product + "'s DEV shows the main line as it was, until agents deploy this one.";
  if (preview.dev === "no_dev") return "It is not on DEV, and choosing it puts nothing there.";
  // A line that comes off DEV is said in the sentence before this one: then only the Product's own DEV is unchanged.
  return preview.comes_off_dev.length > 0 ? product + "'s own DEV does not change." : "Nothing changes on DEV.";
}

/** Whether a choice at the Product's level has something to show before it acts: a line off DEV, a DEV that goes on costing, landings left out. */
function worthShowing(preview: MainPreview): boolean {
  return preview.comes_off_dev.length > 0 || (preview.landings_not_in_it ?? 0) > 0 || (preview.its_dev ?? null) !== null;
}

/**
 * "Choose this one". What it would do is read from the kernel first, which writes nothing. Where that is only what
 * the sentence above the lines says beforehand, it is chosen at the one press, and "Undo" takes it back. Where it
 * would take a line off DEV, keep a DEV that costs, or leave landings of the main line out, that is shown first,
 * and nothing is written until the second press.
 * `quiet`: the outlined button, under the switch.
 */
export function Choose(props: { line: LineRow; acts: LineActs; quiet?: boolean }) {
  const { line, acts } = props;
  const [preview, setPreview] = useState<MainPreview | null>(null);
  const act = useAct();
  const letter = line.letter ?? "it";
  const atProduct = line.of === null || line.of.kind === "product";

  async function chooseNow(): Promise<void> {
    const body: MainBody = { product: acts.product.id, variation: line.n };
    const answer = await change<MainChosen>("main", body);
    setPreview(null);
    acts.said({ act: "chose", answer });
    acts.again();
  }
  function press(): void {
    void act.run(async () => {
      const body: MainBody = { product: acts.product.id, variation: line.n, preview: true };
      const answer = await change<MainPreview>("main", body);
      if (!worthShowing(answer)) return chooseNow();
      setPreview(answer);
    });
  }
  function choose(): void {
    void act.run(chooseNow);
  }

  const itsDev = preview?.its_dev ?? null;
  const cap = preview?.room?.cap ?? null;
  return (
    <span class="chp">
      {preview === null && (
        <span class="chh">
          <button class={props.quiet === true ? "btn sm choose" : "btn sm p choose"} type="button" disabled={act.busy} onClick={press}>
            Choose this one
          </button>
        </span>
      )}
      {preview !== null && (
        <div class="vdp chs" role="group" aria-label={"Choose " + shortName(line)}>
          <b>Choose {shortName(line)}</b>
          <p class="does">{atProduct ? "It becomes the main line of " + acts.product.name + " at once. Nothing is merged." : "It is not landed at once: agents join it with what the line it was made from did since, about one loop, and the result comes to you to confirm."}</p>
          {preview.landings_not_in_it !== null && (
            <p class="notin">
              {preview.landings_not_in_it === 0
                ? "Everything the main line has landed is in it."
                : preview.landings_not_in_it === 1
                  ? "1 landing of the main line is not in it."
                  : preview.landings_not_in_it + " landings of the main line are not in it."}
            </p>
          )}
          <p class="aside">{preview.sets_aside.length > 0 ? "Set aside, and kept: " + listed(preview.sets_aside) + "." : "No other line is set aside by it."}</p>
          {preview.comes_off_dev.length > 0 && <p class="offdev">Comes off DEV: {listed(preview.comes_off_dev)}.</p>}
          <p class="ondev">{onDevWords(preview, acts.product.name)}</p>
          {itsDev !== null && (
            <p class="price">
              {tilded((itsDev.form !== null ? capital(itsDev.form) + ": " : "") + monthWords(itsDev.month_cents), PRICE)}
              {tilded(itsDev.hour_cents !== null ? " · about " + money(itsDev.hour_cents) + " an hour\u00a0~" : "", PRICE)}. {itsDev.note}{" "}
              {cap !== null ? money(cap.room_cents) + " left under " + cap.release + "'s budget of " + money(cap.cap_cents) + "." : "No budget is set."}
            </p>
          )}
          {act.refusal !== null && (
            <p class="err" role="alert">
              {act.refusal}
            </p>
          )}
          <span class="bt">
            <button class="btn sm p dochoose" type="button" disabled={act.busy} onClick={choose}>
              Choose {letter}
            </button>
            <button class="btn sm notnow" type="button" onClick={() => setPreview(null)}>
              Not now
            </button>
          </span>
        </div>
      )}
      {preview === null && act.refusal !== null && (
        <span class="err" role="alert">
          {act.refusal}
        </span>
      )}
    </span>
  );
}

/** "Undo": the choice of this line taken back. Going back is choosing again, so nothing is lost by it. */
export function Undo(props: { line: { n: number }; acts: LineActs }) {
  const act = useAct();
  function back(): void {
    void act.run(async () => {
      const body: MainBody = { product: props.acts.product.id, variation: props.line.n, back: true };
      const answer = await change<MainBack>("main", body);
      props.acts.said({ act: "undone", answer });
      props.acts.again();
    });
  }
  return (
    <>
      <button class="vact undo" type="button" disabled={act.busy} onClick={back}>
        Undo
      </button>
      {act.refusal !== null && (
        <span class="err" role="alert">
          {act.refusal}
        </span>
      )}
    </>
  );
}

/** What his choice of a line came to, with where it leads: the landing Task, the result to vet, what it needs from him. */
export function ChosenState(props: { line: LineRow; acts: LineActs }) {
  const chosen = props.line.chosen;
  if (chosen === null) return null;
  return (
    <span class={"is chosen " + chosen.state}>
      {chosenWords(props.line)}
      {chosen.task !== null && chosen.task_href !== null && chosen.state !== "landed" && (
        <>
          {" · "}
          <a href={chosen.task_href}>{chosen.task}</a>
        </>
      )}
      {chosen.state === "landed" && (
        <>
          {" · "}
          <a class="vact tovet" href={props.acts.hrefs.changed}>
            the result is yours to confirm &rsaquo;
          </a>
        </>
      )}
      {chosen.state === "could_not" && (
        <>
          {" · "}
          <a class="vact toask" href={props.acts.hrefs.needs}>
            it needs you &rsaquo;
          </a>
        </>
      )}
    </span>
  );
}

function TaskLink(props: { task: { id: Id; href: string } | null; before: string }) {
  if (props.task === null) return null;
  return (
    <>
      {props.before}
      <a href={props.task.href}>{props.task.id}</a>.
    </>
  );
}

/** What he has just done to a line, said once from the kernel's answer, with "Undo" beside a choice. */
export function SaidLine(props: { said: Said | null; acts: LineActs }) {
  const { said, acts } = props;
  if (said === null) return null;
  if (said.act === "off") {
    const stopped = said.before.dev.state === "putting";
    const name = capital(shortName(said.before));
    return (
      <p class="vsay" role="status">
        <b>{stopped ? "You stopped it: " + shortName(said.before) + " is not on DEV." : said.after.dev.state === "stopping" ? name + " is coming off DEV." : name + " is off DEV."}</b> Its work and its data are kept;{" "}
        {stopped ? "nothing more is spent on its DEV." : tilded("it stops costing " + monthWords(said.before.dev.month_cents) + ".", PRICE)}
      </p>
    );
  }
  if (said.act === "brought_back") {
    return (
      <p class="vsay" role="status">
        <b>{capital(shortName(said.line))} is back beside the line it was made from.</b> It can be chosen or not. It is not on DEV.
      </p>
    );
  }
  if (said.act === "deleted") {
    return (
      <p class="vsay" role="status">
        <b>Variation {said.letter} is deleted.</b> {said.answer.said}
      </p>
    );
  }
  if (said.act === "undone") {
    const back = said.answer.brought_back;
    return (
      <p class="vsay" role="status">
        <b>You took your choice back.</b> {back.length > 0 && "Brought back: " + listed(back) + ". "}
        What the choice took off DEV stays off until you put it there again.
        <TaskLink task={said.answer.task} before=" Agents undo the landing: " />
      </p>
    );
  }
  const answer = said.answer;
  const name = shortName(answer.line);
  return (
    <p class="vsay" role="status">
      <b>{answer.at_once ? "You chose " + (answer.line.letter !== null ? "variation " + answer.line.letter : "the earlier main line") + ". It is the main line of " + acts.product.name + " now." : "You chose " + name + ". Chosen, not yet landed."}</b>
      {!answer.at_once && " Agents join it with what the line did since, about one loop, and the result comes to you to confirm."}
      <TaskLink task={answer.task} before=" The landing is " />
      {answer.set_aside.length > 0 ? " Set aside, and kept: " + listed(answer.set_aside) + "." : ""}
      {answer.came_off_dev.length > 0 ? " Taken off DEV: " + listed(answer.came_off_dev) + "." : ""} <Undo line={answer.line} acts={acts} />
    </p>
  );
}

/**
 * The variation in view, under the part: what it tries in his words, where its DEV stands with the acts on it, and
 * choosing it or what his choice came to.
 */
export function InView(props: { line: LineRow; acts: LineActs }) {
  const { line, acts } = props;
  const standing = standingWords(line, acts.zone);
  const name = lineName(line);
  const canChoose = line.state === "live" && line.chosen === null && !acts.locked;
  return (
    <div class="vin">
      <span class="w" title={line.words ?? undefined}>
        <b>{name.charAt(0).toUpperCase() + name.slice(1)}</b>
        {line.words !== null ? " tries: “" + triesWords(line.words) + "”" : ": the line as it stood."}
      </span>
      <DevSlot line={line} acts={acts} />
      {line.chosen !== null && (
        <span class="chh">
          <ChosenState line={line} acts={acts} />
          {line.chosen.state === "not_landed" && !acts.locked && <Undo line={line} acts={acts} />}
        </span>
      )}
      {canChoose && <Choose line={line} acts={acts} quiet />}
      {standing.length > 0 && <span class="s">{standing.join(" · ")}</span>}
    </div>
  );
}

/**
 * On the page of a thing that is not the one the variation in view belongs to: one row says which variation the
 * page is seen in, and gives the way back to the line this thing is otherwise seen on.
 */
function Elsewhere(props: { line: LineRow; base: LineRow }) {
  const line = props.line;
  const isBase = line.n === props.base.n;
  const back = isBase ? withLine(props.base.href, { v: null, put: null }) : props.base.href;
  const backTo = isBase || props.base.main ? "the main line" : lineName(props.base);
  return (
    <div class="vin elsewhere">
      <span class="w" title={line.words ?? undefined}>
        In <b>{lineName(line)}</b>
        {line.of !== null && (
          <>
            {" of "}
            <a href={line.href}>{line.of.kind === "product" ? line.of.name : line.of.id}</a>
          </>
        )}
        {line.words !== null && ": “" + triesWords(line.words) + "”"}
      </span>
      <span class="a">
        <a class="go" href={back} title={"Put " + backTo + " back in view"}>
          Back to {backTo}
        </a>
      </span>
    </div>
  );
}

/** The small form, open in place: his words only. An empty box is refused here, before any call. */
export function NewVariation(props: { product: string; productName: string; of: Id | null; called: string; base: LineRow | null; close: () => void; banner?: Banner | null }) {
  const [words, setWords] = useState("");
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => box.current?.focus({ preventScroll: true }), []);
  // Shown beside the box, not asked: the room under the nearer budget (the Product's own, or the nearest Release's)
  // and what the last loop cost, as the banner has them.
  const own = props.banner?.product_cap ?? null;
  const cap = own !== null && own.nearest ? { release: props.productName, cap_cents: own.cap_cents, room_cents: own.room_cents, own: true } : (props.banner?.spent.nearest_cap ?? null);
  const lastLoop = props.banner?.last_loop_cents ?? null;

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    if (busy) return;
    if (words.trim() === "") {
      setRefusal("Say first what to try differently: the box is empty.");
      return;
    }
    const body: MakeVariation = { kind: "variation", product: props.product, words };
    if (props.of !== null) body.of = props.of;
    // It is made from the Product-level line the thing is seen on; the main line is not named.
    if (props.base !== null && !props.base.main) body.line = props.base.n;
    setBusy(true);
    setRefusal(null);
    try {
      const made = await change<MadeVariation>("make", body);
      props.close();
      go(made.thing.href);
    } catch (failure) {
      setRefusal(failure instanceof ApiError ? "Provost did not take it: " + failure.message : String(failure));
      setBusy(false);
    }
  }

  return (
    <form class="nf new newv" onSubmit={submit}>
      <h3>A new variation of {props.called}</h3>
      <p class="h">Say what to try differently, in your words. Typed or pasted. Nothing else is asked.</p>
      <textarea class="ta" ref={box} aria-label="What to try differently, in your words" placeholder="What this line tries." value={words} onInput={(e) => setWords(e.currentTarget.value)} />
      <p class="then">It starts from {props.called} as it is in view now, with all its own data, and is in the switch at once.</p>
      <p class="quiet">
        Starting it deploys nothing: it goes on DEV only when you put it there, with the price first. The variation's cost is spent against {props.productName}'s budget.
      </p>
      {props.banner != null && (
        <p class="quiet room">
          {cap !== null ? money(cap.room_cents) + " left under " + cap.release + ("own" in cap ? "'s own budget of " : "'s budget of ") + money(cap.cap_cents) + "." : "No budget is set."}{" "}
          {lastLoop !== null ? "The last loop cost " + money(lastLoop) + "." : "No loop has been costed yet."}
        </p>
      )}
      {refusal !== null && (
        <p class="err" role="alert">
          {refusal}
        </p>
      )}
      <div class="btns">
        <button class="btn sm p" type="submit" disabled={busy}>
          {busy ? "Starting…" : "Start it"}
        </button>
        <button class="btn sm" type="button" onClick={props.close}>
          Cancel
        </button>
        <span>
          Or begin "Try a variation:" in the <Tell />.
        </span>
      </div>
    </form>
  );
}

/** Whether "This variation" has anything to draw: a variation in view (this thing's own, or one of a thing above), or a main line that was once a variation. */
export function hasThisVariation(frame: Frame, lines: LineRow[]): boolean {
  const base = lines[0] ?? null;
  if (ownInView(lines) !== null) return true;
  if (base === null) return false;
  return variationInView(frame) !== null || (base.main && base.letter !== null && base.compare_href !== null);
}

/** The one short fact of "This variation": which it is, and where its DEV stands. */
export function thisVariationFact(frame: Frame, lines: LineRow[]): string {
  const line = ownInView(lines) ?? variationInView(frame);
  if (line === null) {
    const base = lines[0] ?? null;
    return base !== null && base.letter !== null ? "the main line, once variation " + base.letter : "the main line";
  }
  const dev = line.main || !line.dev.his ? "" : " · " + (devUp(line) ? "on DEV" : notUpWords(line));
  return shortName(line) + dev;
}

/**
 * "This variation": what stood under the line of variations inside the content, now a Section of its own. The
 * switch, Compare and "+ New variation" are in the frame's navigation bar (frame/NavBar.tsx), from the page's `nav`.
 * What he has just done to a line, and a `?put=` that cannot open here, are said above it, open or closed.
 * `lines` are the page's: the base line first, then every variation of this thing. `page` is the route's name, for
 * what the Section remembers; `first`: it is the first section this screen draws.
 * Nothing is drawn where the main line is in view and was never a variation: ask `hasThisVariation` to know.
 */
export function ThisVariation(props: { page: string; frame: Frame; lines: LineRow[]; first?: boolean; locked?: boolean; again?: () => void }) {
  const [said, setSaid] = useState<Said | null>(null);
  const acts = actsOf(props.frame, current().put, setSaid, props.again ?? (() => {}), props.locked === true);
  const base = props.lines[0] ?? null;
  const compare = base !== null ? base.compare_href : null;
  const own = ownInView(props.lines);
  const view = variationInView(props.frame);
  return (
    <>
      {acts !== null && <SaidLine said={said} acts={acts} />}
      {acts !== null && <PutNotHere lines={props.lines} put={acts.put} />}
      {hasThisVariation(props.frame, props.lines) && (
        <Section page={props.page} name="this-variation" title="This variation" fact={thisVariationFact(props.frame, props.lines)} first={props.first}>
          {base !== null && base.main && base.letter !== null && compare !== null && (
            <p class="vsay wasvar">
              The main line was variation {base.letter}
              {base.words !== null ? ": “" + triesWords(base.words) + "”" : ""}. You chose it.{" "}
              <a class="vact" href={compare} title="The lines side by side, with Undo">
                See the lines, or undo &rsaquo;
              </a>
            </p>
          )}
          {own !== null && acts !== null ? <InView line={own} acts={acts} /> : view !== null && base !== null && <Elsewhere line={view} base={base} />}
        </Section>
      )}
    </>
  );
}

/** The tag beside a thing's name when a variation of it is in view: "variation A". */
export function LineTag(props: { line: LineRow | null }) {
  if (props.line === null || props.line.main) return null;
  return (
    <span class="tag vtag" title={props.line.words ?? undefined}>
      {lineName(props.line)}
    </span>
  );
}

/** The small tag on the row of a thing that has variations: how many, and the way to see them side by side. */
export function VariationsTag(props: { count: number; href: string }) {
  if (props.count <= 0) return null;
  return (
    <a class="tag q vcount" href={props.href} title="See them side by side">
      {props.count} {props.count === 1 ? "variation" : "variations"}
    </a>
  );
}
