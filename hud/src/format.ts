// How the kernel's figures are written out. Nothing is worked out here; a figure is only put into words.

import type { Banner, Cents, Day, Estimate, Ms, RecordState, Velocity } from "./api";

const MINUS = "−";

/** Velocity with its sign and the requested precision; null where there is no figure yet. */
export function velocityFigure(value: number | null, standing?: Velocity["standing"], places = 3): string | null {
  if (value === null) return null;
  if (standing === "completion") return Math.round(value * 100) + "%";
  const digits = Math.abs(value).toFixed(places);
  if (Number(digits) === 0) return digits;
  return (value < 0 ? MINUS : "+") + digits;
}

/** A term of Velocity (time, cost, scope, quality): three decimals, no sign. */
export function term(value: number): string {
  return value.toFixed(3);
}

export function standingWords(standing: Velocity["standing"]): string {
  switch (standing) {
    case "completion": return "complete";
    case "on_plan":
      return "on plan";
    case "ahead":
      return "ahead";
    case "behind":
      return "behind";
    case "none":
      return "";
  }
}

/** Minutes as a figure: whole minutes, and seconds for anything under one, so a loop of 40 seconds, or one over in an instant, does not read "0 min". */
export function minutes(value: number): string {
  if (value >= 0 && value < 1) return Math.round(value * 60) + " sec";
  return Math.round(value) + " min";
}

/** His standard for a loop, beside a figure that may read in seconds: always with its unit. "standard 60 min". */
export function standardWords(standard: number): string {
  return "standard " + Math.round(standard) + " min";
}

/** Money from whole cents: $1,234.56. */
export function money(cents: Cents): string {
  const whole = Math.trunc(Math.abs(cents) / 100);
  const rest = Math.abs(cents) % 100;
  const grouped = String(whole).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return (cents < 0 ? MINUS : "") + "$" + grouped + "." + String(rest).padStart(2, "0");
}

/** A count with its signed mark, for convergence: +2, 0, −1. */
export function signed(value: number): string {
  if (value === 0) return "0";
  return (value < 0 ? MINUS : "+") + Math.abs(value);
}

/** A calendar day as the HUD writes it: month and day. */
export function dayOf(day: Day): string {
  return day.length === 10 ? day.slice(5) : day;
}

function parts(ms: Ms, zone: string): Record<string, string> {
  const format = new Intl.DateTimeFormat("en-US", {
    timeZone: zone,
    weekday: "short",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
    timeZoneName: "short",
  });
  const found: Record<string, string> = {};
  for (const part of format.formatToParts(new Date(ms))) found[part.type] = part.value;
  return found;
}

/** A time of day in the kernel's zone: 09:30. */
export function timeOf(ms: Ms, zone: string): string {
  const p = parts(ms, zone);
  return p.hour + ":" + p.minute;
}

/** A time of day to the second, where order and length are read from it: 09:30:07. */
export function secondOf(ms: Ms, zone: string): string {
  const p = parts(ms, zone);
  return p.hour + ":" + p.minute + ":" + p.second;
}

/** A moment in the kernel's zone: 03-19 09:30. */
export function stampOf(ms: Ms, zone: string): string {
  const p = parts(ms, zone);
  return p.month + "-" + p.day + " " + p.hour + ":" + p.minute;
}

/** The top bar's clock: the moment and the zone's short name. */
export function clockOf(ms: Ms, zone: string): { moment: string; zone: string } {
  const p = parts(ms, zone);
  return { moment: p.weekday + " " + p.month + "-" + p.day + " " + p.hour + ":" + p.minute, zone: p.timeZoneName ?? zone };
}

/** " ~" after a figure that holds an estimated part. */
export function approx(text: string, flag: boolean): string {
  return flag ? text + " ~" : text;
}

/** The estimate for completion in the words the banner uses. The date is always an estimate. */
export function estimateWords(estimate: Estimate): { figure: string | null; approx: boolean; words: string } {
  const due = estimate.due ? "due " + dayOf(estimate.due) : "";
  switch (estimate.reason) {
    case "ok":
      return { figure: estimate.date ? dayOf(estimate.date) : null, approx: true, words: due };
    case "no_rate":
      return { figure: null, approx: false, words: "no date at this rate" };
    case "nothing_left":
      // The estimate counts the Features of dated Releases only: work in an undated Release may still be going on.
      return { figure: null, approx: false, words: "all counted Features complete" };
    case "no_dated_release":
      return { figure: null, approx: false, words: "no figures yet" };
    default:
      // A reason this HUD does not know: the kernel gave no date, and nothing is made up for it.
      return { figure: null, approx: false, words: "no figures yet" };
  }
}

/** Open asks, a plan to confirm, and at most one live warning about repeated work. */
export function needsCount(needs: Banner["needs"]): number {
  return needs.open + Number(!!needs.to_vet) + (needs.actions?.length ?? 0);
}

export function needWords(open: number, holding: number): string {
  if (holding === 1) return "1 pauses work";
  if (holding > 1) return holding + " pause work";
  return open > 0 ? "none pauses work" : "nothing needs you";
}

/** Where the record of a Product stands; loud when it is anything but stored or waiting to be pushed. */
export function recordWords(record: RecordState, zone: string): { text: string; loud: boolean } {
  const stored =
    record.pushed_change !== null && record.pushed_ms !== null
      ? "Record stored on the remote up to change " + record.pushed_change + ", " + timeOf(record.pushed_ms, zone) + "."
      : "Nothing of this record is on the remote yet.";
  const waiting =
    record.waiting > 0
      ? record.waiting +
        (record.waiting === 1 ? " change" : " changes") +
        " on this machine only" +
        (record.waiting_since_ms !== null ? " since " + timeOf(record.waiting_since_ms, zone) : "") +
        "."
      : "";
  const why = record.reason ? " " + record.reason : "";
  // The kernel's reason as a sentence of its own.
  const said = record.reason ? " " + record.reason.charAt(0).toUpperCase() + record.reason.slice(1) + (/[.!?]$/.test(record.reason) ? "" : ".") : "";
  // Whatever the state is called, a record that takes no change is never drawn as calmly stored.
  if ((record.state === "stored" || record.state === "waiting") && (record.read_only || record.reason !== null)) {
    return { text: ("Nothing is written to this record now." + said + " " + stored).trim(), loud: true };
  }
  switch (record.state) {
    case "stored":
      return { text: stored, loud: false };
    case "waiting":
      return { text: (stored + " " + waiting).trim(), loud: false };
    case "in_doubt":
      return { text: ("This record does not hold together." + said + " " + stored).trim(), loud: true };
    case "no_remote":
      // The kernel's reason says the same thing; it is said once.
      // One quiet line: it is in no count and asks nothing of him.
      return { text: "On this machine only: no remote is attached.", loud: false };
    case "cannot_reach":
      return { text: ("The remote cannot be reached. " + waiting + " " + stored).trim() + why, loud: true };
    case "remote_moved":
      return { text: "The record on the remote moved on without this machine. Nothing is written here until that is settled." + why, loud: true };
    case "full":
      return { text: ("Too many changes are unpushed; nothing more is written until a push goes through. " + waiting).trim() + why, loud: true };
    case "not_holder":
      return { text: "Another Provost, " + record.holder + ", holds this record. Here it can only be read." + why, loud: true };
  }
}

const WORDS = ["Nothing", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];

/** A small count as a word at the head of a sentence; figures from ten up. */
export function countWord(count: number): string {
  return WORDS[count] ?? String(count);
}

/**
 * Whose budget a cost is counted against, said where the Product has a budget of its own too and "the budget"
 * alone would not say which: "REL-2's budget" where the read gives exactly one Release holding that budget, else
 * "a Release's budget" (none, or two with the same amount: neither is named on a guess).
 */
export function releaseBudgetWords(cap_cents: number, known: ({ release: string; cap_cents: number } | null)[]): string {
  const holding = new Set(known.filter((one) => one !== null && one.cap_cents === cap_cents).map((one) => one!.release));
  return (holding.size === 1 ? [...holding][0] + "'s" : "a Release's") + " budget";
}

/** Older records used these exact built-in notes. Leave free-form reports and commands untouched. */
export function workNote(text: string): string {
  if (text === "halted by you") return "stopped by you";
  if (text === "closed by your halt") return "closed by you";
  return text;
}
