// The banner's one short mark: where the work at the place in view is stopped, paused or halted, in a word or two,
// as a link to the place that lifts it (items 262, 263: "a short mark in the banner"). Nothing while the work goes.
// A record that takes no change is trouble of the same kind and is said here too, first.
// One mark at a time: where two things hold, the outer one shows and the other is in its hover.

import type { Banner } from "../api";
import { useContext } from "preact/hooks";
import { DetailRow } from "./DetailRow";
import { InDetailsRail } from "./detailContext";
import { railHref, startAdvice } from "./detailLinks";
import { recordWords, timeOf } from "../format";
import { budgetHref } from "../parts/Budget";
import { tabHref } from "../parts/head";
import { pageUnder } from "../router";
import "./mark.css";

/** What stops the work at the place in view, as the kernel's banner gives it (`banner.stopped`); absent while the work goes. */
export interface BannerStopped {
  what: "halted" | "paused" | "product_cap" | "stretch_limit" | "due" | "parked";
  /** Where it is lifted: the Product or the Release whose budget or due date is reached, the Feature parked. */
  thing: { id: string; name: string; href: string } | null;
  /** Since when, for his halt and his pause. */
  since_ms: number | null;
  /** The Product was made halted: no work has started. */
  from_start?: boolean;
  /** A second thing that stops it, under the first. */
  also?: "product_cap" | "stretch_limit" | "due" | "parked" | null;
}

// The banner's type is api.ts's; the mark's field is added here, so that file is left as it is.
declare module "../api" {
  interface Banner {
    stopped?: BannerStopped | null;
  }
}

/** The section of the Product’s Runs tab with detailed work figures. */
export const WORK = "work";
/** The section of a Feature's own tab where a parked Feature is set building again. */
export const PARKED = "parked";

export interface MarkOf {
  /** The short loud word: "stopped: budget", "paused". */
  word: string;
  /** Where it is fixed. */
  href: string;
  /** The whole of it, for the hover and a screen reader. */
  title: string;
  /** Which state it is, for a test and a style. */
  what: string;
}

const ALSO: Record<NonNullable<BannerStopped["also"]>, string> = {
  product_cap: "a budget is reached",
  stretch_limit: "your limit for this stretch is reached",
  due: "a due date is reached",
  parked: "this Feature is parked",
};

/** The word of a record that takes no change. */
function recordWord(banner: Banner): string {
  switch (banner.record.state) {
    case "cannot_reach":
      return "record: unreachable";
    case "remote_moved":
      return "record: moved";
    case "full":
      return "record: full";
    case "in_doubt":
      return "record: in doubt";
    default:
      return "read only";
  }
}

/** The work's own mark, from `banner.stopped`; where the kernel gives none, from the hold the banner always carried. */
function stoppedOf(banner: Banner, zone: string, rail: boolean): MarkOf | null {
  const product = banner.product;
  const stopped: BannerStopped | null = banner.stopped ?? (product.halted ? { what: "halted", thing: null, since_ms: null } : product.paused ? { what: "paused", thing: null, since_ms: null } : null);
  if (stopped === null) return null;
  const since = stopped.since_ms !== null ? " since " + timeOf(stopped.since_ms, zone) : "";
  const also = stopped.also != null ? " Also: " + ALSO[stopped.also] + "." : "";
  const of = stopped.thing !== null ? " of " + stopped.thing.name : "";
  const start = startAdvice(rail);
  const controls = rail ? railHref(product.href, "controls") : product.href;
  switch (stopped.what) {
    case "halted":
      return stopped.from_start === true
        ? { what: "not_started", word: "not started", href: controls, title: "Paused by you" + since + ", from the start. " + start + " when ready." + also }
        : { what: "halted", word: "stopped", href: controls, title: "Stopped by you" + since + ". " + start + " to continue." + also };
    case "paused":
      return { what: "paused", word: "paused", href: controls, title: "Paused by you" + since + ". " + start + " to continue." + also };
    case "product_cap":
      return { what: "product_cap", word: "stopped: budget", href: budgetHref(stopped.thing?.href ?? product.href), title: "Stopped: the budget" + of + " is reached. Raise it here." };
    case "stretch_limit":
      return { what: "stretch_limit", word: "stopped: your limit", href: pageUnder(product.href, "limits"), title: "Stopped: your limit for this stretch is reached. Raise or lift it on Limits." };
    case "due":
      return { what: "due", word: "stopped: due date", href: budgetHref(stopped.thing?.href ?? product.href), title: "Stopped: the due date" + of + " is reached. Move it here." };
    case "parked":
      return { what: "parked", word: "parked", href: tabHref(stopped.thing?.href ?? product.href, "feature", "feature") + "#" + PARKED, title: "Parked: no agent works it, and nothing starts it again by itself. Set it building again here." };
    default:
      // A state this HUD does not know: nothing is made up for it.
      return null;
  }
}

/** A sentence ends with a full stop: the record's words may end on a commit's name. */
function sentence(text: string): string {
  const trimmed = text.trim();
  return /[.!?]$/.test(trimmed) ? trimmed : trimmed + ".";
}

/**
 * The one mark of a banner: a record that takes no change first, then what stops the work. Null while the work
 * goes and the record is kept. Where both hold, the second is in the first's words.
 */
export function markOf(banner: Banner, zone: string, rail = false): MarkOf | null {
  const work = stoppedOf(banner, zone, rail);
  const record = recordWords(banner.record, zone);
  if (!record.loud) return work;
  return {
    what: "record",
    word: recordWord(banner),
    // Moved by another hand: History has a Section for it ("The record"), and the address opens it even if he closed it.
    href: pageUnder(banner.product.href, "history") + (banner.record.state === "remote_moved" ? "#record" : ""),
    title: sentence(record.text) + (banner.record.state === "remote_moved" ? " See both ends and rule which stands." : "") + (work !== null ? " Also: " + work.word + "." : ""),
  };
}

/** The mark, drawn: a short loud word that is a link to where it is fixed. Nothing when there is none. */
export function Mark(props: { banner: Banner; zone: string }) {
  const rail = useContext(InDetailsRail);
  const mark = markOf(props.banner, props.zone, rail);
  if (mark === null) return null;
  if (rail) return <DetailRow attention label={mark.word} title={mark.title} href={mark.href} />;
  // "stopped: budget" is "stopped: " and "budget": a narrow cell shows the second alone, and the whole is the hover.
  const at = mark.word.indexOf(": ");
  const pre = at >= 0 ? mark.word.slice(0, at + 2) : "";
  const rest = at >= 0 ? mark.word.slice(at + 2) : mark.word;
  const link = (
    <a class={mark.word.length > 15 ? "stopmark long" : "stopmark"} data-what={mark.what} href={mark.href} title={mark.title} aria-label={mark.word + ". " + mark.title}>
      {pre !== "" && <span class="pre">{pre}</span>}
      {rest}
    </a>
  );
  // A record that takes no change is told at once, as the line under the banner told it.
  return mark.what === "record" ? <span role="alert">{link}</span> : link;
}
