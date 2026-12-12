// The Release and Product budget editors share the same dollar validation.
// Each displayed budget and spending figure comes from the kernel.

import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { ApiError, change } from "../api";
import type { Banner, ReleaseRow } from "../api";
import { dayOf, money } from "../format";
import type { Route } from "../router";
import { useAskedFor } from "./Section";
import "./parts.css";

/** Dollars as typed ("1,000" or "1000.50") in whole cents, or null when it is not an amount. */
export function centsOf(typed: string): number | null {
  const found = /^\$?\s*(\d{1,3}(?:,\d{3})+|\d+)(?:\.(\d{1,2}))?$/.exec(typed.trim());
  if (found === null) return null;
  return Number(found[1]!.replace(/,/g, "")) * 100 + Number((found[2] ?? "").padEnd(2, "0"));
}

/** The part of a page that holds the budget: what `budgetHref` opens at. */
export const BUDGET = "budget";

/**
 * The address that opens a page at its budget: a Release's own page ("/p/lantern/r/REL-2" gives
 * "/p/lantern/r/REL-2#budget", where the form opens), or the Product's ("/p/lantern#budget", routed to Budget and dates).
 * Keep a variation (`?v=`) and drop any previous tab.
 */
export function budgetHref(href: string): string {
  const whole = href.split("#")[0]!;
  const queryAt = whole.indexOf("?");
  const query = new URLSearchParams(queryAt >= 0 ? whole.slice(queryAt + 1) : "");
  query.delete("tab");
  const text = query.toString();
  return (queryAt >= 0 ? whole.slice(0, queryAt) : whole) + (text !== "" ? "?" + text : "") + "#" + BUDGET;
}

/** The budget's box, with the cursor in it when its form opens: he presses "Change", types and presses Enter. */
function useCursorIn() {
  const box = useRef<HTMLInputElement>(null);
  useLayoutEffect(() => {
    box.current?.focus();
    box.current?.select();
  }, []);
  return box;
}

/**
 * True, once, when the address asks for the budget ("#budget"): the part is scrolled to and the mark is taken off
 * the address, so the same link asks again the next time. Asked at every move (`route` is new at each).
 */
function useAsked(route: Route | undefined, asked: () => void, off = false): void {
  useEffect(() => {
    // Inside a Section the Section answers the address (and tells what is inside by `useAskedFor`).
    if (off || window.location.hash !== "#" + BUDGET) return;
    asked();
    document.getElementById(BUDGET)?.scrollIntoView?.();
    window.history.replaceState(window.history.state, "", window.location.pathname + window.location.search);
  }, [route]);
}

/**
 * Budget and dates: his own word on when a Release starts, when it is due and what it may cost.
 * Only what he changed is sent; the page is read again and every figure follows.
 */
export function Given(props: { product: string; row: ReleaseRow; again: () => void; close: () => void }) {
  const row = props.row;
  const capWas = row.cap_cents !== null ? (row.cap_cents / 100).toFixed(2) : "";
  const [starts, setStarts] = useState(row.starts ?? "");
  const [due, setDue] = useState(row.due ?? "");
  const [cap, setCap] = useState(capWas);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const box = useCursorIn();

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    const dates: { starts?: string; due?: string; clear?: string[] } = {};
    const clear: string[] = [];
    if (starts !== (row.starts ?? "")) {
      if (starts === "") clear.push("starts");
      else dates.starts = starts;
    }
    if (due !== (row.due ?? "")) {
      if (due === "") clear.push("due");
      else dates.due = due;
    }
    if (clear.length > 0) dates.clear = clear;
    const capMoved = cap.trim() !== capWas;
    const cents = cap.trim() === "" ? null : centsOf(cap);
    if (capMoved && cap.trim() !== "" && cents === null) {
      setError("The budget is an amount in dollars, such as 1,000 or 1000.50.");
      return;
    }
    if (Object.keys(dates).length === 0 && !capMoved) {
      props.close();
      return;
    }
    setBusy(true);
    setError(null);
    try {
      if (Object.keys(dates).length > 0) await change("give", { product: props.product, what: "date", release: row.id, ...dates });
      if (capMoved) await change("change", cents === null ? { product: props.product, thing: row.id, clear: ["cap_cents"] } : { product: props.product, thing: row.id, cap_cents: cents });
      props.again();
      props.close();
    } catch (failure) {
      setError(failure instanceof ApiError ? "Provost did not take it: " + failure.message : String(failure));
      props.again();
    } finally {
      setBusy(false);
    }
  }

  return (
    <form class="given" onSubmit={submit}>
      <p class="h">Its dates and its budget are yours to give. Leave one empty and it has none.</p>
      <div class="row">
        <label>
          Starts <input class="in" type="date" value={starts} onInput={(e) => setStarts(e.currentTarget.value)} />
        </label>
        <label>
          Due <input class="in" type="date" value={due} onInput={(e) => setDue(e.currentTarget.value)} />
        </label>
        <label>
          Budget, in dollars <input class="in" ref={box} value={cap} onInput={(e) => setCap(e.currentTarget.value)} inputMode="decimal" autocomplete="off" />
        </label>
        <button class="btn p sm" type="submit" disabled={busy}>
          {busy ? "Giving…" : "Give them"}
        </button>
        <button class="btn sm" type="button" onClick={props.close}>
          Cancel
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

/**
 * "Budget and dates", the one act of a Release's own tab, with its form in place. It is offered for a Release that
 * is open, on a record that can be written (`locked`: the record is read-only); otherwise nothing is drawn.
 * An address ending in "#budget" opens the form (give `route`, so a link followed while he is here does too).
 * `bare`: it stands inside a Section whose id is "budget"; the Section answers the address and this opens its form.
 */
export function BudgetAndDates(props: { product: string; row: ReleaseRow; locked: boolean; again: () => void; route?: Route; bare?: boolean }) {
  const [giving, setGiving] = useState(false);
  useAsked(props.route, () => setGiving(true), props.bare === true);
  useAskedFor(() => setGiving(true));
  if (props.row.state !== "open" || props.locked) return null;
  return (
    <div class="budact" id={props.bare === true ? undefined : BUDGET}>
      {giving ? (
        <Given product={props.product} row={props.row} again={props.again} close={() => setGiving(false)} />
      ) : (
        <button class="go budget" type="button" onClick={() => setGiving(true)}>
          {/* Inside the Section "Budget and dates" the Section's name says what it changes. */}
          {props.bare === true ? "Change" : "Budget and dates"}
        </button>
      )}
    </div>
  );
}

/** What a Release has spent of its budget. A budget is on the Product's whole spend, so that is what stands beside it. */
export function budgetWords(row: ReleaseRow): string {
  if (row.spent_whole_cents !== null && row.cap_cents !== null) return money(row.spent_whole_cents) + " spent of " + money(row.cap_cents);
  if (row.cap_cents !== null) return "budget " + money(row.cap_cents);
  if (row.spent_cents !== null) return money(row.spent_cents) + " spent, no budget";
  return "no budget";
}

/** A Release's dates, short: "2026-03-10 to 03-24", "from 2026-03-10, no due date", "due 03-24", "no dates". */
export function datesWords(row: ReleaseRow): string {
  if (row.starts !== null && row.due !== null) return row.starts + " to " + dayOf(row.due);
  if (row.starts !== null) return "from " + row.starts + ", no due date";
  if (row.due !== null) return "due " + dayOf(row.due);
  return "no dates";
}

/** The Product's own budget as its Budget part is given it: the Product's name, the budget (none: it has none of its own) and the Product's whole spend. */
export interface OwnBudget {
  name: string;
  cap: Banner["product_cap"];
  spent_cents: number | null;
}

/** The Product's own budget in words: "$699.50 spent of $3,000.00", or "no budget of its own". */
export function ownWords(own: OwnBudget): string {
  const cap = own.cap ?? null;
  if (cap === null) return "no budget of its own";
  return own.spent_cents !== null ? money(own.spent_cents) + " spent of " + money(cap.cap_cents) : "budget " + money(cap.cap_cents);
}

/**
 * The one short fact of the Product's Budget section: the Product's own budget where it has one, else the nearest
 * open Release's, named by its id (the one whose budget is reached, else the current one, else the first that has
 * a budget). `loud`: that budget is reached.
 */
export function budgetFact(own: OwnBudget | undefined, rows: ReleaseRow[]): { fact: string; loud: boolean } {
  const cap = own?.cap ?? null;
  if (own !== undefined && cap !== null) return { fact: ownWords(own), loud: cap.room_cents <= 0 };
  const open = rows.filter((row) => row.state === "open" && row.cap_cents !== null);
  const row = open.find(reached) ?? open.find((one) => one.current) ?? open[0] ?? null;
  if (row === null) return { fact: "no budget", loud: false };
  // A Release's budget is named as that Release's: it is not the Product's own.
  return { fact: row.id + ": " + budgetWords(row), loud: reached(row) };
}

/** An open Release's budget is reached: the Product's whole spend stands at it or past it. */
export function reached(row: ReleaseRow): boolean {
  return row.state === "open" && row.cap_cents !== null && row.spent_whole_cents !== null && row.spent_whole_cents >= row.cap_cents;
}

/** Set or clear the Product budget. The Release budgets remain independent. */
export function GivenOwn(props: { product: string; line: number | null; cap: Banner["product_cap"]; again: () => void; close: () => void }) {
  const cap = props.cap ?? null;
  const was = cap !== null ? (cap.cap_cents / 100).toFixed(2) : "";
  const [typed, setTyped] = useState(was);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const box = useCursorIn();

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    const cents = typed.trim() === "" ? null : centsOf(typed);
    if (typed.trim() !== "" && cents === null) {
      setError("The budget is an amount in dollars, such as 1,000 or 1000.50.");
      return;
    }
    if (typed.trim() === was) {
      props.close();
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await change("change", {
        product: props.product,
        thing: props.product,
        line: props.line ?? undefined,
        ...(cents === null ? { clear: ["cap_cents"] } : { cap_cents: cents }),
      });
      props.again();
      props.close();
    } catch (failure) {
      setError(failure instanceof ApiError ? "Provost did not take it: " + failure.message : String(failure));
      props.again();
    } finally {
      setBusy(false);
    }
  }

  return (
    <form class="given own" aria-label="Product budget" onSubmit={submit}>
      <div class="row">
        <label>
          Budget ($)
          <input class="in" aria-label="Product budget in dollars" ref={box} value={typed} onInput={(e) => setTyped(e.currentTarget.value)} inputMode="decimal" autocomplete="off" />
        </label>
        <button class="btn sm" type="submit" disabled={busy}>{busy ? "Saving…" : "Save"}</button>
        <button class="btn sm" type="button" onClick={props.close} disabled={busy}>Cancel</button>
      </div>
      <p class="fine">Work pauses at the first budget reached. Clear this field to remove the Product budget.</p>
      {error !== null && (
        <p class="err" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}
