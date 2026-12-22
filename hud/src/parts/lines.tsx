// DEV actions and Variation labels used in the Product workspace.
import type { ComponentChildren } from "preact";
import { useContext, useEffect, useRef, useState } from "preact/hooks";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { browser, change } from "../api";
import type { Cents, DevBody, DevChanged, DevForm, DevPreview, Frame, LineRow } from "../api";
import { lineName, triesWords } from "../frame/page";
export { triesWords };
import { dayOf, money, stampOf, timeOf } from "../format";
import { go, withLine } from "../router";
import { openOnDev } from "./changes";
import { capital, dateOf } from "./rows";
import "./lines.css";
import { tilded } from "./Approx";

/** The active copy, regardless of which row currently holds the main role. */
export function ownInView(lines: LineRow[]): LineRow | null {
  return lines.find((row) => row.in_view && !row.main) ?? null;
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

/** What else is true of a line: that it waits for room, what runs on it, and how far it is behind the line it was made from. */
export function lineActivity(line: LineRow, zone: string): string[] {
  const said: string[] = [];
  if (line.waiting_for_room) said.push("made, not started: the machine is full");
  if (line.running > 0) said.push(line.running === 1 ? "1 run at work on it" : line.running + " runs at work on it");
  if (line.behind !== null && line.behind.landings > 0) {
    const from = line.made_from === null || line.made_from.main ? "The main line" : "The line it was made from";
    said.push(from + " has landed " + line.behind.landings + (line.behind.landings === 1 ? " change" : " changes") + " since this began" + (line.behind.since_ms !== null ? " (" + dateOf(line.behind.since_ms, zone) + ")" : "") + ".");
  }
  return said;
}

/** Result of taking a copy off DEV. */
export type Said = { act: "off"; before: LineRow; after: LineRow };

/** What the acts on a line need from the page they are drawn on. */
export interface LineActs {
  product: { id: string; name: string };
  zone: string;
  /** `?put=` of the address: the line whose confirm is open. */
  put: number | null;
  /** The Product can only be read here: every state is drawn, and no act. */
  locked: boolean;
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

/** The name shown in a DEV confirmation. */
export function shortName(line: LineRow): string {
  if (line.main) return "main";
  const product = line.of?.kind === "product" ? " of " + line.of.name : "";
  return "variation " + (line.letter ?? "Original") + product;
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

/** "Show on DEV": the product on that line's DEV in a new tab, with Provost's window over it. */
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
        {props.label ?? "Show on DEV"}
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
  const rail = useContext(InDetailsRail);
  const { line, acts } = props;
  const [preview, setPreview] = useState<DevPreview | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  const act = useAct();
  const back = withLine(browser.here(), { put: null });
  const confirm = useRef<HTMLDivElement>(null);
  useEffect(() => {
    confirm.current?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [preview]);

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
    <div ref={confirm} class="vdp put" role="group" aria-label={"Put " + shortName(line) + " on DEV"}>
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
      <span class={rail ? "detailActions" : "bt"}>
        {preview !== null && preview.refused === null && (
          <button class="btn sm p doput" type="button" disabled={act.busy} onClick={press}>
            Put it on DEV
          </button>
        )}
        {rail ? <button type="button" class="btn sm notnow" disabled={act.busy} onClick={() => go(back)}>Not now</button> :
        <a class="btn sm notnow" href={back}>
          Not now
        </a>}
      </span>
    </div>
  );
}

/**
 * The same DEV actions are available on Variations and Deploy.
 */
export function DevSlot(props: { line: LineRow; acts: LineActs; see?: string }) {
  const { line, acts } = props;
  const rail = useContext(InDetailsRail);
  const dev = line.dev;
  const act = useAct();
  const up = dev.state === "on_dev" || dev.state === "behind";
  const confirm = line.state === "live" && dev.his && dev.state === "not_on_dev" && acts.put === line.n && !acts.locked;
  if (rail && acts.put === line.n) {
    if (confirm) return <PutConfirm key={line.n} line={line} acts={acts} />;
    if (acts.locked) return <p class="fine">This Product is read-only.</p>;
    return null; // PutNotHere explains why this line cannot be deployed.
  }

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
    head = <span class="dvn none">Off DEV while work is paused</span>;
  } else if (dev.state === "not_on_dev") {
    if (rail && !confirm && !acts.locked) return <div class="detailGroup">
      <DetailRow href={withLine(browser.here(), { put: line.n })} label="Put on DEV" note="Review the price before deploying" />
    </div>;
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
  const rail = useContext(InDetailsRail);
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
          ? name + " is paused. Resume work before deploying it to DEV."
          : line.dev.state === "putting"
            ? name + " is being put on DEV already."
            : line.dev.state === "stopping"
              ? name + " is coming off DEV: wait until it reads not on DEV."
              : name + " is on DEV already.";
  if (rail) return <p class="vsay putnot" role="status">{why}</p>;
  return (
    <p class="vsay putnot" role="status">
      {why}{" "}
      <a class="vact notnow" href={withLine(browser.here(), { put: null })}>
        Not now
      </a>
    </p>
  );
}

/** Report the DEV change once, above the list of copies. */
export function SaidLine(props: { said: Said | null; acts: LineActs }) {
  const { said } = props;
  if (said === null) return null;
  const stopped = said.before.dev.state === "putting";
  const name = capital(shortName(said.before));
  const status = said.after.dev.state === "stopping" ? " is coming off DEV." : " is off DEV.";
  return (
    <p class="vsay" role="status">
      <b>{stopped ? "Deployment stopped. " + name + " is off DEV." : name + status}</b>{" "}
      Its work and data are kept.{" "}
      {stopped ? "No further DEV costs accrue." : tilded("You save " + monthWords(said.before.dev.month_cents) + ".", PRICE)}
    </p>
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
