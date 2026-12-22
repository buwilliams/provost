// Spending, limits, bills and budget balances all use totals supplied by the kernel.

import { useContext, useEffect, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { Cents, Cost, Figure, FigurePart, GiveFigure, Given, Leaving, Ms } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { railHref } from "../frame/detailLinks";
import { approx, money, stampOf } from "../format";
import { pageUnder, go, productTab, replace, withLine } from "../router";
import { Collection, usePagination } from "../parts/Collection";
import { DeleteThing } from "../parts/Delete";
import { Approx, tilded } from "../parts/Approx";
import { tabHref, tabOf } from "../parts/head";
import { Section } from "../parts/Section";
import "./figures.css";
import "../parts/docs.css";
import "./sections-c.css";
import "./settingsPages.css";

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
          <td>Total</td>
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

function Give(props: { product: string; zone: string; again: () => void; ask?: { id: string; list: string; line?: number } | null }) {
  const rail = useContext(InDetailsRail);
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
      const answer = await change<Given>("give", ask !== null ? { ...asked.body, ask: ask.id, line: ask.line } : asked.body);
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
            <button class="btn sm drop-line" type="button" onClick={() => setLines(lines.filter((l) => l.key !== line.key))}>
              Remove
            </button>
          ) : (
            <span></span>
          )}
        </div>
      ))}
      <button class="btn sm add-line" type="button" onClick={add}>
        + Add line
      </button>
      <label class="asof">
        As of, if not now
        <input type="text" class={refused?.at === "asof" ? "bad" : undefined} placeholder="2026-03-21 09:30" value={asOf} onInput={(e) => setAsOf(e.currentTarget.value)} />
        <span>The time the bills were read, in {props.zone}. Left empty, it is now.</span>
      </label>
      <div class={rail ? "detailActions" : "btns"}>
        <button class="btn p" type="submit" disabled={busy}>
          Record bill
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

type CostPage = Cost & { limits?: Leaving["limits"]; wait?: string | null };

function Balances({ data, base }: { data: Cost; base: string }) {
  const own = data.frame.banner?.product_cap;
  const setBudget = productTab(pageUnder(base, "configure"), "budget");
  const rows = data.caps.map(cap => ({
    key: cap.release,
    name: cap.name,
    href: pageUnder(base, "r/" + encodeURIComponent(cap.release)),
    cap: cap.cap_cents,
    room: cap.room_cents,
    nearest: cap.nearest && !own?.nearest,
  }));
  if (own) rows.unshift({
    key: "Product",
    name: data.frame.banner!.product.name,
    href: setBudget + "#budget",
    cap: own.cap_cents,
    room: own.room_cents,
    nearest: own.nearest,
  });
  return (
    <Section page={PAGE} name="budgets" title="Product and Releases" fact={rows.length || "none set"} bare>
      {rows.length > 0 && (
        <Collection
          name="Budget balances"
          tableClass="caps"
          rows={rows}
          href={row => row.href}
          railRow={row => <DetailRow href={row.key === "Product" ? setBudget + "&setting=product" : railHref(row.href, "budget")} label={row.name}
            note={row.key + " · " + balance(row.room, row.cap) + (row.nearest ? " · nearest" : "")} />}
          columns={[
            { title: "Key", value: row => row.key, sortValue: row => row.key === "Product" ? "" : row.key },
            { title: "Name", value: row => row.name, display: row => <>{row.name}{row.nearest && <span class="tag">nearest</span>}</> },
            { title: "Budget", value: row => row.cap, display: row => money(row.cap) },
            { title: "Balance", value: row => row.room, display: row => row.room < 0 ? "over by " + money(-row.room) : money(row.room) + " left" },
          ]}
        />
      )}
      {!data.caps.length && <p class="fine nocap">No Release has a budget.</p>}
    </Section>
  );
}

function balance(room: Cents, cap: Cents) {
  return room < 0 ? "Over by " + money(-room) : money(room) + " of " + money(cap) + " left";
}

function Summary({ data, cost }: { data: CostPage; cost: string }) {
  const rail = useContext(InDetailsRail);
  const { frame, spent, limits } = data;
  const own = frame.banner?.product_cap;
  const nearest = own?.nearest ? { ...own, release: "Product" } : spent.nearest_cap;
  const subscription = frame.agent?.billing === "subscription";
  return (
    <>
      {(subscription || data.wait) && <p class="purpose" role="status">{data.wait ? "Subscription limit · " + data.wait : "Subscription · Work retries automatically after a usage limit."}</p>}
      <div class="costSummary">
        <Section page={PAGE} name="comes" title="Spending"
          right={!rail && <a class="btn sm" href={productTab(cost, "budgets")}>Budget balances</a>}>
          <dl>
            <dt>Recorded</dt>
            <dd class="figure">{spent.figure_cents === null || spent.figure_as_of_ms === null ? "No bill yet" : money(spent.figure_cents) + " as of " + stampOf(spent.figure_as_of_ms, frame.zone)}</dd>
            <dt>Estimated since</dt>
            <dd class="since">
              {spent.estimated_since_cents === 0 && spent.hosting_since_cents === 0 ? "None" : (
                <>Model use {money(spent.estimated_since_cents)}<Approx /> · Hosting {money(spent.hosting_since_cents)}<Approx /></>
              )}
            </dd>
            <dt>Total spent</dt>
            <dd class="total"><b>{money(spent.total_cents)}{spent.approx && <Approx why={frame.banner?.approx_why} />}</b></dd>
            {nearest && (
              <>
                <dt>{nearest.release} balance</dt>
                <dd>{balance(nearest.room_cents, nearest.cap_cents)}</dd>
              </>
            )}
          </dl>
        </Section>
        {!!data.by_variation?.length && <Section page={PAGE} name="variations" title="Direct costs by Variation">
          <p class="fine">Estimates since the latest bill. Shared machines and Product-wide charges appear only in the total.</p>
          <dl>{data.by_variation.map(row => <>
            <dt>{row.main ? "main" : row.letter || "Original"}{row.deleted && " (deleted)"}</dt>
            <dd>Model use {money(row.estimated_cents)} · DEV {money(row.hosting_cents)}</dd>
          </>)}</dl>
        </Section>}
        {limits && (
          <Section page={PAGE} name="limits" title="Run limits">
            <dl>
              <dt>Unattended spending</dt>
              <dd>{limits.stretch ? balance(limits.stretch.room_cents, limits.stretch.cents) : "No limit set"}</dd>
              <dt>Silent before stalled</dt>
              <dd>{limits.run.stall_minutes} min</dd>
              {limits.starts_per_minute > 0 && <><dt>Run starts</dt><dd>{limits.starts_per_minute} per minute</dd></>}
            </dl>
          </Section>
        )}
      </div>
    </>
  );
}

function Bills({ data, href, selected, again }: { data: Cost; href: string; selected: string | null; again: () => void }) {
  const { frame, figures } = data;
  if (selected) {
    const figure = figures.find(row => row.id === selected);
    if (!figure) return <p class="fine">This bill is unavailable.</p>;
    return <>
      <h1>Bill {figure.id}</h1>
      <p class="fine">As of {stampOf(figure.as_of_ms, frame.zone)} · Recorded {stampOf(figure.given_ms, frame.zone)}</p>
      <Bill figure={figure} />
      {figure === figures[0] && frame.banner && !frame.banner.record.read_only &&
        <div class="detailActions">
          <DeleteThing product={frame.banner.product.id} thing={figure.id} what="this figure" again={again} />
        </div>}
    </>;
  }
  return <>
    <h1>Bills</h1>
    <Collection name="Bills" rows={figures} initial={-1} empty="No bills recorded."
      href={row => href + "&bill=" + encodeURIComponent(row.id)}
      columns={[
        { title: "Bill", preview: "title", value: row => row.id, display: row => row.id + " · " + money(row.total_cents) },
        { title: "As of", preview: "note", value: row => row.as_of_ms, display: row => "As of " + stampOf(row.as_of_ms, frame.zone) },
        { title: "Total", value: row => row.total_cents },
      ]} />
  </>;
}

const TABS = ["last", "comes", "budgets", "machines"] as const;

function View(props: PageProps<CostPage>) {
  const rail = useContext(InDetailsRail);
  const { frame, figures } = props.data;
  const product = frame.banner?.product ?? null;
  const last = figures[0] ?? null;
  const bills = usePagination(figures);
  const readOnly = frame.banner?.record.read_only ?? false;
  const asked = tabOf(props.route.address, TABS);
  const answers = askOf(props.route.address);
  const base = withLine(product?.href ?? "/p/" + encodeURIComponent(props.route.product ?? ""), { v: props.route.line ?? undefined });
  const url = pageUnder(base, "cost");
  const cost = answers ? url + (url.includes("?") ? "&" : "?") + "ask=" + encodeURIComponent(answers) : url;
  const moved = asked === "machines" && product !== null ? tabHref(base, "deploy", "product") + "#machines" : null;
  useEffect(() => {
    if (moved !== null) replace(moved);
  }, [moved]);
  if (moved !== null) return null;
  const tab = asked === "machines" ? "last" : asked;
  const billsHref = productTab(url, "bills");
  const query = new URLSearchParams(props.route.address.split("?")[1]);
  if (rail && (query.get("tab") === "bills" || (tab === "last" && readOnly))) {
    return <div class="costPage">
      <Bills data={props.data} href={billsHref} selected={query.get("bill")} again={props.again} />
    </div>;
  }
  return (
    <div class="costPage">
      <div class="overviewHead">
        <h1>{tab === "comes" ? "Cost and limits" : tab === "budgets" ? "Budget balances" : "Record a bill"}</h1>
        {!rail && <div class="tools">
          {tab === "comes" ? (
            <>
              <a class="btn sm" href={cost}>{readOnly ? "Bills" : "Record a bill"}</a>
              <a class="btn sm" href={productTab(pageUnder(base, "configure"), "budget")}>Budget and dates</a>
              <a class="btn sm" href={pageUnder(base, "limits")}>{readOnly ? "View limits" : "Edit limits"}</a>
            </>
          ) : (
            <>
              {tab === "budgets" && <a class="btn sm" href={productTab(pageUnder(base, "configure"), "budget")}>Budget and dates</a>}
              <a class="btn sm" href={productTab(cost, "comes")}>Back to Cost and limits</a>
            </>
          )}
        </div>}
      </div>
      {frame.stand_in && <p class="fine standin-cost" role="status">The stand-in agent simulates costs. No money was spent.</p>}
      {tab === "comes" && <Summary data={props.data} cost={cost} />}
      {tab === "budgets" && <Balances data={props.data} base={base} />}
      {rail && tab === "comes" && <div class="detailGroup">
        <DetailRow label="Budget balances" href={productTab(cost, "budgets")} />
        <DetailRow label="Budget and dates" href={productTab(pageUnder(base, "configure"), "budget")} />
        <DetailRow label={readOnly ? "View limits" : "Edit limits"} href={pageUnder(base, "limits")} />
      </div>}
      {rail && tab === "budgets" && <div class="detailGroup">
        <DetailRow label="Budget and dates" href={productTab(pageUnder(base, "configure"), "budget")} />
      </div>}
      {rail && (tab === "comes" || (tab === "last" && !answers)) && <div class="detailGroup">
        {!answers && <DetailRow label="Bills" href={billsHref} value={figures.length} note={last && "Latest bill · " + money(last.total_cents)} />}
        {tab === "comes" && !readOnly && <DetailRow label="Record a bill" href={cost} />}
      </div>}
      {tab === "last" && product !== null && (
        <Section page={PAGE} name="give" title="Bill items" fact={readOnly ? "read only" : answers !== null ? "answers " + answers : "what the bills say, in dollars"} loud={readOnly}>
          {readOnly ? (
            <p class="err" role="status">
              This Product's record can only be read now, so no figure can be given here.
            </p>
          ) : (
            <Give product={product.id} zone={frame.zone} again={props.again} ask={answers !== null ? { id: answers, list: productTab(base, "needs"), line: props.route.line ?? undefined } : null} />
          )}
        </Section>
      )}
      {!rail && tab === "last" && (
        <Section page={PAGE} name="last" title="Latest bill" fact={last === null ? "none yet" : money(last.total_cents) + ", as of " + stampOf(last.as_of_ms, frame.zone)}>
          <div class="card last">
            {last === null ? (
              <p class="fine">You have given no cost figure yet. Until you do, Spent holds only what is estimated.</p>
            ) : (
              <>
                <p class="fine first">
                  {last.id} · Recorded {stampOf(last.given_ms, frame.zone)}
                </p>
                <Bill figure={last} />
                {product !== null && !readOnly && (
                  <p class="fine delfig">
                    <DeleteThing product={product.id} thing={last.id} what="this figure" again={props.again} />
                  </p>
                )}
              </>
            )}
            {figures.length > 1 && (
              <div class="rw">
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
                    {bills.visible.map(figure => (
                      <tr key={figure.id} class={figure === last ? "cur" : undefined}>
                        <td class="id">{figure.id}</td>
                        <td class="q">{stampOf(figure.as_of_ms, frame.zone)}</td>
                        <td class="q">{stampOf(figure.given_ms, frame.zone)}</td>
                        <td class="n">{money(figure.total_cents)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {bills.pager}
              </div>
            )}
          </div>
        </Section>
      )}
    </div>
  );
}

export const page: PageDef<CostPage> = {
  read: async (route) => {
    const cost = read<Cost>("cost", { product: route.product });
    if (tabOf(route.address, TABS) !== "comes") return cost;
    const [data, leaving] = await Promise.all([cost, read<Leaving>("leaving", { product: route.product, line: route.line })]);
    return { ...data, limits: leaving.limits, wait: leaving.work.subscription_wait };
  },
  frame: (data) => data.frame,
  View,
};
