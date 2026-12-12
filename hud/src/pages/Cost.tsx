// The cost figure: his last one with its parts, what has been estimated since, the caps, and the place to give a new one.
// The Product's machines are listed on its Deploy tab (parts/deploy.tsx); what they cost stays here, in Spent, as hosting.
// The page adds nothing up: every sum and every room under a cap is the kernel's.

import { useEffect, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { Cents, Cost, Figure, FigurePart, GiveFigure, Given, Ms } from "../api";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { approx, money, stampOf } from "../format";
import { pageUnder, go, productTab, replace } from "../router";
import { DeleteThing } from "../parts/Delete";
import { Approx, tilded } from "../parts/Approx";
import { tabHref, tabOf } from "../parts/head";
import { Section } from "../parts/Section";
import "./figures.css";
import "../parts/docs.css";
import "./sections-c.css";

/** The route's name: what its Sections are remembered by. */
const PAGE = "cost";

/**
 * An amount in dollars, as he types it, to whole cents: digits, commas and one point, at most two places after it.
 * Null for anything else. It is read digit by digit, so no cent is lost to rounding.
 */
export function toCents(typed: string): Cents | null {
  const text = typed.trim();
  const found = /^(\d[\d,]*)?(?:\.(\d{0,2}))?$/.exec(text);
  if (found === null || !/\d/.test(text)) return null;
  const whole = (found[1] ?? "0").replace(/,/g, "");
  const cents = Number(whole) * 100 + Number((found[2] ?? "").padEnd(2, "0"));
  return Number.isSafeInteger(cents) ? cents : null;
}

/** The hour and minute a moment shows on the wall in a zone, as if they were UTC. */
function wall(ms: Ms, zone: string): Ms {
  const format = new Intl.DateTimeFormat("en-US", { timeZone: zone, year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
  const p: Record<string, string> = {};
  for (const part of format.formatToParts(new Date(ms))) p[part.type] = part.value;
  return Date.UTC(Number(p.year), Number(p.month) - 1, Number(p.day), Number(p.hour), Number(p.minute));
}

/** "2026-03-21 09:30" as a time on the wall in the kernel's zone, to milliseconds. Null when it is not such a time. */
export function toMoment(typed: string, zone: string): Ms | null {
  const found = /^(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2})$/.exec(typed.trim());
  if (found === null) return null;
  const [year, month, day, hour, minute] = found.slice(1).map(Number) as [number, number, number, number, number];
  const asked = Date.UTC(year, month - 1, day, hour, minute);
  const back = new Date(asked);
  if (back.getUTCMonth() !== month - 1 || back.getUTCDate() !== day || hour > 23 || minute > 59) return null;
  // Move the guess by how far the zone's wall is from UTC there; twice, for a guess that falls across a change of the clocks.
  let guess = asked;
  for (let i = 0; i < 2; i++) guess += asked - wall(guess, zone);
  return guess;
}

interface Line {
  key: number;
  label: string;
  kind: FigurePart["kind"];
  amount: string;
}

const KINDS: { kind: FigurePart["kind"]; words: string }[] = [
  { kind: "model", words: "model" },
  { kind: "hosting", words: "hosting" },
  { kind: "other", words: "other" },
];

export type Asked = { body: GiveFigure } | { refused: string; at: number | "asof" | null };

/** What is typed, as the body the kernel takes, or why it is not sent. */
export function bodyOf(product: string, lines: Line[], asOf: string, zone: string): Asked {
  const parts: FigurePart[] = [];
  for (const [i, line] of lines.entries()) {
    const label = line.label.trim();
    if (label === "" && line.amount.trim() === "") continue;
    if (label === "") return { refused: "Line " + (i + 1) + " has an amount and no label. Say what it is for.", at: i };
    const cents = toCents(line.amount);
    if (cents === null) {
      return { refused: "The amount on line " + (i + 1) + " is not understood. Use digits, commas and one point, to the cent: 1,234.56", at: i };
    }
    parts.push({ label, kind: line.kind, cents });
  }
  if (parts.length === 0) return { refused: "Nothing is filled in. Give at least one line: what it is for, and the amount.", at: null };
  const body: GiveFigure = { product, what: "figure", parts };
  if (asOf.trim() !== "") {
    const moment = toMoment(asOf, zone);
    if (moment === null) return { refused: "The time is not understood. Write it as 2026-03-21 09:30, or leave it empty for now.", at: "asof" };
    body.as_of_ms = moment;
  }
  return { body };
}

function refusal(error: unknown): string {
  if (!(error instanceof ApiError)) return error instanceof Error ? error.message : String(error);
  if (error.code === "read_only") return "Nothing can be written to this Product's record now, so the figure was not taken. " + error.message;
  if (error.code === "invalid") return "Provost did not take the figure: " + error.message;
  return error.message;
}

function Bill(props: { figure: Figure }) {
  return (
    <table class="bill num parts">
      <tbody>
        {props.figure.parts.map((part, i) => (
          <tr key={i}>
            <td>{part.label}</td>
            <td class="q">{part.kind}</td>
            <td class="n">{money(part.cents)}</td>
          </tr>
        ))}
        <tr>
          <td>Together, by Provost's sum</td>
          <td></td>
          <td class="n">{money(props.figure.total_cents)}</td>
        </tr>
      </tbody>
    </table>
  );
}

/** The ask a figure given here answers, when the address names one (`?ask=`): the page of that ask sends him here. */
export function askOf(address: string): string | null {
  const queryAt = address.indexOf("?");
  return queryAt < 0 ? null : new URLSearchParams(address.slice(queryAt + 1).split("#")[0]).get("ask");
}

function Give(props: { product: string; zone: string; again: () => void; ask?: { id: string; list: string } | null }) {
  const blank = (key: number, kind: FigurePart["kind"]): Line => ({ key, label: "", kind, amount: "" });
  const [lines, setLines] = useState<Line[]>([blank(0, "model"), blank(1, "hosting")]);
  const [next, setNext] = useState(2);
  const [asOf, setAsOf] = useState("");
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<{ words: string; at: number | "asof" | null } | null>(null);
  const [given, setGiven] = useState<Given | null>(null);

  const set = (key: number, over: Partial<Line>) => setLines(lines.map((line) => (line.key === key ? { ...line, ...over } : line)));
  const add = () => {
    setLines([...lines, blank(next, "other")]);
    setNext(next + 1);
  };

  const give = async (event: Event) => {
    event.preventDefault();
    if (busy) return;
    const asked = bodyOf(props.product, lines, asOf, props.zone);
    if ("refused" in asked) {
      setRefused({ words: asked.refused, at: asked.at });
      return;
    }
    setBusy(true);
    setRefused(null);
    try {
      const ask = props.ask ?? null;
      const answer = await change<Given>("give", ask !== null ? { ...asked.body, ask: ask.id } : asked.body);
      // Given for an ask, the figure settles it, and he is back at the list.
      if (ask !== null) return go(ask.list);
      setGiven(answer);
      setLines([blank(next, "model"), blank(next + 1, "hosting")]);
      setNext(next + 2);
      setAsOf("");
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setRefused({ words: refusal(error), at: null });
    } finally {
      setBusy(false);
    }
  };

  return (
    <form class="card give" onSubmit={give} noValidate>
      <div class="fh">
        <b>Give it here</b>
      </div>
      <p class="h">
        One line for each amount on your bills, in dollars. Provost adds them up.
        {(props.ask ?? null) !== null && " Given, it answers " + props.ask!.id + ", and you are back at what needs you."}
      </p>
      <div class="gl gh" aria-hidden="true">
        <span>What it is for</span>
        <span>Kind</span>
        <span>Amount, $</span>
        <span></span>
      </div>
      {lines.map((line, i) => (
        <div class="gl" key={line.key}>
          <input type="text" aria-label={"Line " + (i + 1) + ": what it is for"} placeholder={line.kind === "model" ? "Model use, March" : line.kind === "hosting" ? "Hosting, March" : "What it is for"} value={line.label} onInput={(e) => set(line.key, { label: e.currentTarget.value })} />
          <select aria-label={"Line " + (i + 1) + ": kind"} value={line.kind} onChange={(e) => set(line.key, { kind: e.currentTarget.value as FigurePart["kind"] })}>
            {KINDS.map((k) => (
              <option key={k.kind} value={k.kind}>
                {k.words}
              </option>
            ))}
          </select>
          <input
            type="text"
            inputMode="decimal"
            class={refused?.at === i ? "amt bad" : "amt"}
            aria-label={"Line " + (i + 1) + ": amount in dollars"}
            placeholder="0.00"
            value={line.amount}
            onInput={(e) => set(line.key, { amount: e.currentTarget.value })}
          />
          {lines.length > 1 ? (
            <button class="go drop-line" type="button" onClick={() => setLines(lines.filter((l) => l.key !== line.key))}>
              remove
            </button>
          ) : (
            <span></span>
          )}
        </div>
      ))}
      <button class="go add-line" type="button" onClick={add}>
        add a line
      </button>
      <label class="asof">
        As of, if not now
        <input type="text" class={refused?.at === "asof" ? "bad" : undefined} placeholder="2026-03-21 09:30" value={asOf} onInput={(e) => setAsOf(e.currentTarget.value)} />
        <span>The time the bills were read, in {props.zone}. Left empty, it is now.</span>
      </label>
      <div class="btns">
        <button class="btn p" type="submit" disabled={busy}>
          Give it
        </button>
        <span>Spent and Velocity follow it on every page.</span>
      </div>
      {refused !== null && (
        <p class="err" role="alert">
          {refused.words}
        </p>
      )}
      {given !== null && (
        <p class="given" role="status">
          Taken as <b>{given.figure.id}</b>, as of {stampOf(given.figure.as_of_ms, props.zone)}: <b>{money(given.figure.total_cents)}</b> by Provost's sum. Spent is now{" "}
          <b>{tilded(approx(money(given.spent.total_cents), given.spent.approx))}</b>.
        </p>
      )}
    </form>
  );
}

/** The tabs beneath the form: giving the figure is the page; what it rests on and what it comes to are read one at a time. */
const TABS = ["last", "comes", "budgets", "machines"] as const;

function View(props: PageProps<Cost>) {
  const { frame, spent, figures, caps } = props.data;
  const product = frame.banner?.product ?? null;
  const last = figures[0] ?? null;
  const readOnly = frame.banner?.record.read_only ?? false;
  // The Product's own budget, above its Releases': the first row when he has set one.
  const own = frame.banner?.product_cap ?? null;
  const asked = tabOf(props.route.address, TABS);
  const answers = askOf(props.route.address);
  // The machines were a tab here, and are on the Deploy tab now: the old address goes straight there, and where the
  // frame names no Product it shows the first tab.
  const moved = asked === "machines" && product !== null ? tabHref(product.href, "deploy", "product") + "#machines" : null;
  useEffect(() => {
    if (moved !== null) replace(moved);
  }, [moved]);
  const tab = asked === "machines" ? "last" : asked;
  // A stand-in agent's costs are made up: said once, in the first Section of the tabs that show a sum.
  const standIn = frame.stand_in === true && (
    <p class="fine standin-cost" role="status">
      A stand-in agent is playing. What its runs say they cost is made up: nothing was spent, though the figures below count it as any run's.
    </p>
  );
  if (moved !== null) return null;
  return (
    <>
      {tab === "last" && product !== null && (
        <Section page={PAGE} name="give" title="Give a figure" fact={readOnly ? "read only" : answers !== null ? "answers " + answers : "what the bills say, in dollars"} loud={readOnly} first>
          {standIn}
          {readOnly ? (
            <p class="err" role="status">
              This Product's record can only be read now, so no figure can be given here.
            </p>
          ) : (
            <Give product={product.id} zone={frame.zone} again={props.again} ask={answers !== null ? { id: answers, list: productTab(product.href, "needs") } : null} />
          )}
        </Section>
      )}
      {tab === "last" && (
        <Section page={PAGE} name="last" title="Your last figure" fact={last === null ? "none yet" : money(last.total_cents) + ", as of " + stampOf(last.as_of_ms, frame.zone)} first={product === null}>
        <div class="card last">
          {last === null ? (
            <p class="fine">You have given no cost figure yet. Until you do, Spent holds only what is estimated.</p>
          ) : (
            <>
              <p class="fine first">
                <b>{money(last.total_cents)}</b>, as of {stampOf(last.as_of_ms, frame.zone)}; given {stampOf(last.given_ms, frame.zone)} ({last.id}).
              </p>
              <Bill figure={last} />
              {product !== null && !readOnly && (
                <p class="fine delfig">
                  Typed wrong? <DeleteThing product={product.id} thing={last.id} what="this figure" again={props.again} />
                </p>
              )}
            </>
          )}
          {figures.length > 1 && (
            <details class="rw">
              <summary>
                <span class="sh"></span>
              </summary>
              <table class="mt num earlier">
                <thead>
                  <tr>
                    <th>Figure</th>
                    <th>As of</th>
                    <th>Given</th>
                    <th class="n">Sum</th>
                  </tr>
                </thead>
                <tbody>
                  {figures.map((figure, i) => (
                    <tr key={figure.id} class={i === 0 ? "cur" : undefined}>
                      <td class="id">{figure.id}</td>
                      <td class="q">{stampOf(figure.as_of_ms, frame.zone)}</td>
                      <td class="q">{stampOf(figure.given_ms, frame.zone)}</td>
                      <td class="n">{money(figure.total_cents)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </details>
          )}
        </div>
        </Section>
      )}
      {tab==="comes"&&frame.banner&&<div class="overviewHead"><h1>Cost and limits</h1>
        <a class="btn" href={pageUnder(frame.banner.product.href,"limits")}>Work limits</a>
        {frame.agent?.billing==="subscription"&&<p>Subscription · Work waits for usage to reset and retries automatically.</p>}
      </div>}
      {tab === "comes" && (
        <Section page={PAGE} name="comes" title="What it comes to" fact={<>{money(spent.total_cents)}{spent.approx && <Approx why={frame.banner?.approx_why} />} in all</>} first>
        {standIn}
        <div class="card touches">
          <dl class="form">
            <dt>Your figure</dt>
            <dd class="figure">{spent.figure_cents === null || spent.figure_as_of_ms === null ? "none yet" : money(spent.figure_cents) + ", as of " + stampOf(spent.figure_as_of_ms, frame.zone)}</dd>
            <dt>Since then</dt>
            <dd class="since">
              {spent.estimated_since_cents === 0 && spent.hosting_since_cents === 0 ? (
                "Nothing has been estimated since."
              ) : (
                <>
                  Model use {money(spent.estimated_since_cents)}
                  <Approx /> and hosting {money(spent.hosting_since_cents)}
                  <Approx />, estimated; they stand beside your figure, never in place of it.
                </>
              )}
            </dd>
            <dt>Spent</dt>
            <dd class="total">
              <b>
                {money(spent.total_cents)}
                {spent.approx && <Approx why={frame.banner?.approx_why} />}
              </b>{" "}
              in all.
            </dd>
          </dl>
        </div>
        </Section>
      )}
      {tab === "budgets" && (
        <Section page={PAGE} name="budgets" title="The budgets, and what is left under each" fact={caps.length + (own !== null ? 1 : 0) === 0 ? "none set" : String(caps.length + (own !== null ? 1 : 0))} first>
        {standIn}
        <div class="card budgets">
          {caps.length === 0 && own === null ? (
            <p class="fine nocap">No Release has a budget.</p>
          ) : (
            <table class="bill caps num">
              <tbody>
                {own !== null && (
                  <tr class={own.nearest ? "own near" : "own"}>
                    <td>
                      {product !== null ? product.name : "The Product"}, its own
                      {own.nearest && <span class="tag">nearest</span>}
                    </td>
                    <td class="n">budget {money(own.cap_cents)}</td>
                    <td class="n">{own.room_cents < 0 ? "over by " + money(-own.room_cents) : money(own.room_cents) + " left"}</td>
                  </tr>
                )}
                {caps.map((cap) => {
                  // The Product's own is the nearer where the kernel says so: no Release is then marked.
                  const nearest = cap.nearest && own?.nearest !== true;
                  return (
                    <tr key={cap.release} class={nearest ? "near" : undefined}>
                      <td>
                        {cap.release} {cap.name}
                        {nearest && <span class="tag">nearest</span>}
                      </td>
                      <td class="n">budget {money(cap.cap_cents)}</td>
                      <td class="n">{cap.room_cents < 0 ? "over by " + money(-cap.room_cents) : money(cap.room_cents) + " left"}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
          {caps.length === 0 && own !== null && <p class="fine nocap">No Release has a budget.</p>}
        </div>
        </Section>
      )}
    </>
  );
}

/** What the navigation bar holds: the three tabs. The machines are on the Product's Deploy tab. */
function nav(): NavDef {
  return { tabs: [{ key: "last", label: "Last figure" }, { key: "comes", label: "What it comes to" }, { key: "budgets", label: "Budgets" }] };
}

export const page: PageDef<Cost> = {
  read: (route) => read<Cost>("cost", { product: route.product }),
  frame: (data) => data.frame,
  nav,
  View,
};
