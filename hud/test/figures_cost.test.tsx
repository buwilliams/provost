import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Whole, sections } from "./draw_support";
import { factOf, titles } from "./open_support";
import type { Given } from "../src/api";
import { page as costPage, toCents, toMoment } from "../src/pages/Cost";
import { parse } from "../src/router";
import { banner, frame, LANTERN, PRODUCTS } from "./frame_made_up";
import { leavingRead } from "./leaving_made_up";
import { costRead, figure, taking } from "./figures_made_up";
import { kernel } from "./pages_made_up";

let root: HTMLElement;
beforeEach(() => {

  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const tick = () => new Promise((done) => setTimeout(done, 0));
const nothing = () => {};
// Mount each screen inside the same frame used in the HUD.
const Cost = (props: { data: Parameters<typeof costPage.View>[0]["data"]; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={costPage} data={props.data} route={props.route} again={props.again} />;
const at = parse("/p/lantern/cost", "");
const atComes = parse("/p/lantern/cost", "?tab=comes");
const atBudgets = parse("/p/lantern/cost", "?tab=budgets");

function type(input: Element | null | undefined, value: string) {
  if (!(input instanceof HTMLInputElement)) throw new Error("no box to type in");
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

/** Type one line of the form: what it is for, and the amount. */
async function line(n: number, label: string, amount: string) {
  const boxes = root.querySelectorAll(".gl:not(.gh)")[n]!.querySelectorAll("input");
  type(boxes[0], label);
  await tick();
  type(root.querySelectorAll(".gl:not(.gh)")[n]!.querySelectorAll("input")[1], amount);
  await tick();
}

async function press() {
  root.querySelector<HTMLFormElement>("form.give")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  await tick();
  await tick();
}

const GIVEN: Given = {
  change: 143,
  figure: figure(3, { total_cents: 61234, as_of_ms: Date.UTC(2026, 2, 21, 12, 0) }),
  spent: { total_cents: 61234, approx: false, figure_cents: 61234, figure_as_of_ms: Date.UTC(2026, 2, 21, 12, 0), estimated_since_cents: 0, hosting_since_cents: 0, nearest_cap: null },
};

describe("an amount in dollars, to whole cents", () => {
  it("takes digits, commas and one point", () => {
    expect(toCents("560")).toBe(56000);
    expect(toCents("1,234.56")).toBe(123456);
    expect(toCents(" 36.5 ")).toBe(3650);
    expect(toCents("0.07")).toBe(7);
    expect(toCents(".5")).toBe(50);
    expect(toCents("12.")).toBe(1200);
    expect(toCents("0")).toBe(0);
    // Read digit by digit: a float would make this 113999 or lose the cent.
    expect(toCents("1139.99")).toBe(113999);
    expect(toCents("12,345.67")).toBe(1234567);
  });

  it("refuses anything else", () => {
    for (const typed of ["abc", "", " ", ".", ",", "1.2.3", "1.234", "-5", "$5", "5 dollars", "1e3", "12,.x", "99999999999999999999"]) {
      expect(toCents(typed), typed).toBeNull();
    }
  });
});

describe("a time on the wall in the kernel's zone", () => {
  it("is read in that zone, whatever zone the browser is in", () => {
    expect(toMoment("2026-03-21 09:30", "UTC")).toBe(Date.UTC(2026, 2, 21, 9, 30));
    // New York is four hours behind UTC in late March (summer time began on 03-08) and five in January.
    expect(toMoment("2026-03-21 09:30", "America/New_York")).toBe(Date.UTC(2026, 2, 21, 13, 30));
    expect(toMoment("2026-01-15T09:30", "America/New_York")).toBe(Date.UTC(2026, 0, 15, 14, 30));
    expect(toMoment("2026-03-21 09:30", "Asia/Kolkata")).toBe(Date.UTC(2026, 2, 21, 4, 0));
  });

  it("is refused when it is not a time", () => {
    for (const typed of ["yesterday", "2026-03-21", "2026-13-01 10:00", "2026-02-30 10:00", "2026-03-21 24:00", "2026-03-21 10:60", "03-21 10:00"]) {
      expect(toMoment(typed, "UTC"), typed).toBeNull();
    }
  });
});

describe("the cost figure", () => {
  it("asks the kernel for the cost of the Product in view", async () => {
    const k = kernel(() => costRead());
    vi.stubGlobal("fetch", k.fetch);
    await costPage.read(at);
    expect(k.asked).toEqual(["/api/cost?product=lantern"]);
  });

  it("shows his last figure with its parts and the kernel's sum, adding nothing up itself", () => {
    // The sum here is not what the parts add to: the page must show the kernel's, whatever it is.
    render(<Cost data={costRead({ figures: [figure(2, { total_cents: 77777 })] })} route={at} again={nothing} />, root);
    expect([...root.querySelectorAll("table.parts tr")].map((tr) => clean(tr.textContent))).toEqual(["Modelmodel$560.00", "Hostinghosting$36.00", "Total$777.77"]);
    expect(text(".card.last .fine.first")).toEqual(["COST-2 · Recorded 03-18 12:05"]);
    expect(root.querySelector(".card.last details")).toBeNull();
  });

  it("shows what was estimated since, model and hosting apart and marked, the total, and the caps with the nearest marked", () => {
    render(<Cost data={costRead()} route={atComes} again={nothing} />, root);
    expect(text("dd.figure")).toEqual(["$596.00 as of 03-18 12:00"]);
    expect(text("dd.since")[0]).toContain("Model use $97.50 ~ · Hosting $6.00 ~");
    expect(text("dd.total")).toEqual(["$699.50 ~"]);
    render(<Cost data={costRead()} route={atBudgets} again={nothing} />, root);
    expect(titles(root)).toEqual(["Product and Releases"]);
    expect(factOf(root, "budgets")).toBe("2");
    expect([...root.querySelectorAll("table.caps tbody tr")].map((tr) => clean(tr.textContent))).toEqual(["REL-1First light$400.00$80.00 left", "REL-2Shelvesnearest$1,000.00$300.50 left"]);
    expect([...root.querySelectorAll("table.caps tbody tr")].map((tr) => tr.querySelector(".tag")?.textContent)).toEqual([undefined, "nearest"]);
    // The earlier figures are behind "Show the rows", newest first, on the first tab.
    render(<Cost data={costRead()} route={at} again={nothing} />, root);
    expect([...root.querySelectorAll(".card.last table.earlier tbody tr")].map((tr) => clean(tr.textContent))).toEqual(["COST-203-18 12:0003-18 12:05$596.00", "COST-103-10 12:0003-10 12:10$320.00"]);
  });

  it("says so when there is no figure, no cap, or a cap is passed", () => {
    const none = costRead({ figures: [], caps: [], spent: { total_cents: 1200, approx: true, figure_cents: null, figure_as_of_ms: null, estimated_since_cents: 1200, hosting_since_cents: 0, nearest_cap: null } });
    render(<Cost data={none} route={at} again={nothing} />, root);
    expect(text(".card.last .fine")[0]).toContain("You have given no cost figure yet.");
    render(<Cost data={none} route={atComes} again={nothing} />, root);
    expect(text("dd.figure")).toEqual(["No bill yet"]);
    render(<Cost data={none} route={atBudgets} again={nothing} />, root);
    expect(text(".nocap")).toEqual(["No Release has a budget."]);
    expect(root.querySelector("table.caps")).toBeNull();

    render(<Cost data={costRead({ spent: { ...costRead().spent, total_cents: 59600, approx: false, estimated_since_cents: 0, hosting_since_cents: 0 } })} route={atComes} again={nothing} />, root);
    expect(text("dd.since")).toEqual(["None"]);
    expect(text("dd.total")).toEqual(["$596.00"]);

    const over = costRead({ caps: [{ release: "REL-2", name: "Shelves", cap_cents: 100000, spent_at_start_cents: 0, room_cents: -2550, nearest: true }] });
    render(<Cost data={over} route={atBudgets} again={nothing} />, root);
    expect(clean(root.querySelector("table.caps tbody tr")?.textContent)).toBe("REL-2Shelvesnearest$1,000.00over by $25.50");
  });

  it("gives a figure by posting exactly the contract's body, in whole cents, with an Idempotency-Key", async () => {
    const k = taking(() => ({ status: 200, body: GIVEN }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<Cost data={costRead()} route={at} again={again} />, root);
    await line(0, "  Model, March ", "1,139.99");
    await line(1, "Hosting, March", "36.5");
    await press();

    expect(k.calls.length).toBe(1);
    const call = k.calls[0]!;
    expect(call.url).toBe("/api/give");
    expect(call.method).toBe("POST");
    expect(call.headers["Content-Type"]).toBe("application/json");
    expect(call.headers["Idempotency-Key"]).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/);
    expect(call.body).toEqual({
      product: "lantern",
      what: "figure",
      parts: [
        { label: "Model, March", kind: "model", cents: 113999 },
        { label: "Hosting, March", kind: "hosting", cents: 3650 },
      ],
    });
    // The page then shows the kernel's answer: its sum and the new Spent, not anything added up here.
    expect(text(".given")).toEqual(["Taken as COST-3, as of 03-21 12:00: $612.34 by Provost's sum. Spent is now $612.34."]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelectorAll(".err").length).toBe(0);
    // The boxes are empty again.
    expect([...root.querySelectorAll<HTMLInputElement>(".gl input")].map((i) => i.value)).toEqual(["", "", "", ""]);
  });

  it("given from an ask's page, the figure names that ask, which settles it, and he is back at what needs him", async () => {
    const k = taking(() => ({ status: 200, body: GIVEN }));
    vi.stubGlobal("fetch", k.fetch);
    window.history.replaceState(null, "", "/p/lantern/cost?ask=ASK-7");
    render(<Cost data={costRead()} route={parse("/p/lantern/cost", "?ask=ASK-7")} again={nothing} />, root);
    expect(text("form.give p.h")).toEqual(["One line for each amount on your bills, in dollars. Provost adds them up. Given, it answers ASK-7, and you are back at what needs you."]);
    // Returning through Cost and limits keeps the ask.
    expect(root.querySelector('.overviewHead a[href*="tab=comes"]')?.getAttribute("href")).toBe("/p/lantern/cost?ask=ASK-7&tab=comes");
    await line(0, "Model, March", "600");
    await press();
    expect(k.calls.map((call) => call.body)).toEqual([{ product: "lantern", what: "figure", parts: [{ label: "Model, March", kind: "model", cents: 60000 }], ask: "ASK-7" }]);
    expect(window.location.pathname + window.location.search).toBe("/p/lantern?tab=needs");
    window.history.replaceState(null, "", "/");
  });

  it("sends the kind he picked, a line he added, the time he gave, and leaves out a line left empty", async () => {
    const k = taking(() => ({ status: 200, body: GIVEN }));
    vi.stubGlobal("fetch", k.fetch);
    const data = costRead();
    data.frame = frame([PRODUCTS, LANTERN], { zone: "America/New_York" });
    render(<Cost data={data} route={at} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>("button.add-line")!.click();
    await tick();
    expect(root.querySelectorAll(".gl:not(.gh)").length).toBe(3);
    await line(0, "Model", "560");
    await line(2, "A domain name", "12");
    const kind = root.querySelectorAll(".gl:not(.gh)")[0]!.querySelector("select")!;
    kind.value = "other";
    kind.dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    type(root.querySelector(".asof input"), "2026-03-21 09:30");
    await tick();
    await press();
    expect(k.calls[0]!.body).toEqual({
      product: "lantern",
      what: "figure",
      as_of_ms: Date.UTC(2026, 2, 21, 13, 30),
      parts: [
        { label: "Model", kind: "other", cents: 56000 },
        { label: "A domain name", kind: "other", cents: 1200 },
      ],
    });
  });

  it("refuses abc in the page and sends nothing", async () => {
    const k = taking(() => ({ status: 200, body: GIVEN }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Cost data={costRead()} route={at} again={nothing} />, root);
    await line(0, "Model", "abc");
    await press();
    expect(k.calls).toEqual([]);
    expect(text(".err")[0]).toContain("The amount on line 1 is not understood");
    expect(root.querySelector(".gl input.amt.bad")).not.toBeNull();
    expect(root.querySelector(".given")).toBeNull();
  });

  it("refuses an empty form, an amount with no label, and a time that is not one, each before sending", async () => {
    const k = taking(() => ({ status: 200, body: GIVEN }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Cost data={costRead()} route={at} again={nothing} />, root);
    await press();
    expect(text(".err")[0]).toContain("Nothing is filled in.");

    await line(1, "", "36.00");
    await press();
    expect(text(".err")[0]).toContain("Line 2 has an amount and no label.");

    await line(1, "Hosting", "36.00");
    type(root.querySelector(".asof input"), "yesterday");
    await tick();
    await press();
    expect(text(".err")[0]).toContain("The time is not understood.");
    expect(root.querySelector(".asof input.bad")).not.toBeNull();
    expect(k.calls).toEqual([]);
  });

  it("says the kernel's refusals in plain words and keeps what he typed", async () => {
    const refusals = [
      { status: 503, error: { code: "read_only", message: "Too many changes are unpushed.", detail: { reason: "unpushed" } }, says: "Nothing can be written to this Product's record now, so the figure was not taken. Too many changes are unpushed." },
      { status: 400, error: { code: "invalid", message: "A part needs a label.", detail: { field: "parts" } }, says: "Provost did not take the figure: A part needs a label." },
      { status: 500, error: { code: "internal", message: "The record could not be written." }, says: "The record could not be written." },
    ];
    for (const refusal of refusals) {
      const k = taking(() => ({ status: refusal.status, body: { error: refusal.error } }));
      vi.stubGlobal("fetch", k.fetch);
      const again = vi.fn();
      render(<Cost data={costRead()} route={at} again={again} />, root);
      await line(0, "Model", "560");
      await press();
      expect(k.calls.length).toBe(1);
      expect(text(".err")).toEqual([refusal.says]);
      expect(root.querySelector(".given")).toBeNull();
      expect(again).not.toHaveBeenCalled();
      expect(root.querySelector<HTMLInputElement>(".gl input.amt")!.value).toBe("560");
      render(null, root);
    }
  });

  it("offers no form where the record can only be read", () => {
    const data = costRead();
    data.frame = frame([PRODUCTS, LANTERN], { banner: banner({ record: { ...banner().record, state: "not_holder", read_only: true } }) });
    render(<Cost data={data} route={at} again={nothing} />, root);
    expect(root.querySelector("form.give")).toBeNull();
    expect(text(".err")).toEqual(["This Product's record can only be read now, so no figure can be given here."]);
  });

  it("displays costs and real limits once with variation-aware links to their editors", async () => {
    const k = kernel(url => url.includes("/leaving") ? leavingRead() : costRead());
    vi.stubGlobal("fetch", k.fetch);
    const route = parse("/p/lantern/cost", "?v=3&tab=comes");
    const data = await costPage.read(route);
    expect(k.asked).toEqual(["/api/cost?product=lantern", "/api/leaving?product=lantern&line=3"]);
    render(<Cost data={data} route={route} again={nothing} />, root);
    expect(text("h1")).toEqual(["Cost and limits"]);
    expect(sections(root)).toEqual(["comes", "limits"]);
    expect(root.querySelector("#navbar")).toBeNull();
    expect(text('[data-section="limits"] dd')).toEqual(["No limit set", "15 min", "30 min", "4 per minute"]);
    expect([...root.querySelectorAll(".overviewHead a")].map(a => a.getAttribute("href"))).toEqual([
      "/p/lantern/cost?v=3", "/p/lantern/configure?v=3&tab=budget", "/p/lantern/limits?v=3",
    ]);
    expect(root.querySelector(".secr a")?.getAttribute("href")).toBe("/p/lantern/cost?v=3&tab=budgets");
    expect(root.querySelector("dd.total abbr.approx")?.getAttribute("title")).toMatch(/^about: /);
    render(<Cost data={costRead()} route={atBudgets} again={nothing} />, root);
    expect(sections(root)).toEqual(["budgets"]);
    expect(text("h1")).toEqual(["Budget balances"]);
    expect(root.querySelector("#navbar")).toBeNull();
    // The address the machines had goes straight to where they are now: no half page stands in between.
    window.history.replaceState(null, "", "/p/lantern/cost?tab=machines");
    render(<Cost data={costRead({ machines: [] })} route={parse("/p/lantern/cost", "?tab=machines")} again={nothing} />, root);
    await vi.waitFor(() => expect(window.location.pathname + window.location.search + window.location.hash).toBe("/p/lantern?tab=deploy#machines"));
    expect(sections(root)).toEqual([]);
    window.history.replaceState(null, "", "/");
  });

  it("shows when subscription work will retry, alongside any hosting costs and limits", async () => {
    const data = costRead();
    data.frame.agent = { name: "test", shown: "Test agent", billing: "subscription", cost_about: false };
    const away = leavingRead();
    away.work.subscription_wait = "Retries at 14:30";
    away.limits.stretch = { cents: 2000, spent_since_cents: 2125, room_cents: -125, set_ms: 5000 };
    const k = kernel(url => url.includes("/leaving") ? away : data);
    vi.stubGlobal("fetch", k.fetch);
    render(<Cost data={await costPage.read(atComes)} route={atComes} again={nothing} />, root);
    expect(text(".purpose")).toEqual(["Subscription limit · Retries at 14:30"]);
    expect(text("dd.since")[0]).toContain("Hosting $6.00");
    expect(text('[data-section="limits"] dd')[0]).toBe("Over by $1.25");
  });

  it("pages through budget balances and resets to the first page when sorted", async () => {
    const data = costRead();
    data.caps = Array.from({ length: 26 }, (_, i) => ({ ...data.caps[0]!, release: "REL-" + (i + 1), room_cents: 26 - i }));
    render(<Cost data={data} route={atBudgets} again={nothing} />, root);
    expect(text("table.caps tbody tr")).toHaveLength(25);
    root.querySelector<HTMLButtonElement>(".turn button:last-child")!.click();
    await tick();
    expect(text('table.caps td[data-name="Key"]')).toEqual(["REL-26"]);
    root.querySelector<HTMLButtonElement>("table.caps th:last-child button")!.click();
    await tick();
    expect(text("table.caps tbody tr")).toHaveLength(25);
    expect(text('table.caps td[data-name="Key"]')[0]).toBe("REL-26");
  });

  it("keeps budget balances accessible on a read-only record", () => {
    const data = costRead();
    data.frame = frame([PRODUCTS, LANTERN], { banner: banner({ record: { ...banner().record, state: "not_holder", read_only: true } }) });
    render(<Cost data={data} route={at} again={nothing} />, root);
    expect(sections(root)).toEqual(["give", "last"]);
    expect(factOf(root, "give")).toBe("read only");
    expect(text('section.sec[data-section="give"] .err')).toEqual(["This Product's record can only be read now, so no figure can be given here."]);
    expect(root.querySelector("form.give")).toBeNull();
    render(<Cost data={data} route={atBudgets} again={nothing} />, root);
    expect(sections(root)).toEqual(["budgets"]);
    expect(root.querySelectorAll("table.caps tbody tr").length).toBe(2);
  });

  it("lists the Product's own budget first among the budgets when he has set one, and marks the nearer", () => {
    // The Product's own, with more room than REL-2's: REL-2 stays the nearest.
    const data = costRead();
    data.frame = frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: { cap_cents: 300000, room_cents: 230050, nearest: false } }) });
    render(<Cost data={data} route={atBudgets} again={nothing} />, root);
    expect([...root.querySelectorAll("table.caps tbody tr")].map((tr) => clean(tr.textContent))).toEqual([
      "ProductLantern$3,000.00$2,300.50 left",
      "REL-1First light$400.00$80.00 left",
      "REL-2Shelvesnearest$1,000.00$300.50 left",
    ]);
    expect([...root.querySelectorAll("table.caps tbody tr")].map((tr) => tr.querySelector(".tag")?.textContent)).toEqual([undefined, undefined, "nearest"]);

    // The Product's own is the nearer: it is the one marked, and no Release is.
    data.frame = frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: { cap_cents: 70000, room_cents: 50, nearest: true } }) });
    render(<Cost data={data} route={atBudgets} again={nothing} />, root);
    expect([...root.querySelectorAll("table.caps tbody tr")].map((tr) => clean(tr.textContent))).toEqual([
      "ProductLanternnearest$700.00$0.50 left",
      "REL-1First light$400.00$80.00 left",
      "REL-2Shelves$1,000.00$300.50 left",
    ]);
    expect([...root.querySelectorAll("table.caps tbody tr")].map((tr) => tr.querySelector(".tag")?.textContent)).toEqual(["nearest", undefined, undefined]);

    // Passed, with no Release's budget beside it.
    const alone = costRead({ caps: [] });
    alone.frame = frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: { cap_cents: 60000, room_cents: -9950, nearest: true } }) });
    render(<Cost data={alone} route={atBudgets} again={nothing} />, root);
    expect([...root.querySelectorAll("table.caps tbody tr")].map((tr) => clean(tr.textContent))).toEqual(["ProductLanternnearest$600.00over by $99.50"]);
    expect(text(".nocap")).toEqual(["No Release has a budget."]);

    // An answer with no such field (an old kernel, or no budget of its own) lists the Releases alone, as before.
    render(<Cost data={costRead()} route={atBudgets} again={nothing} />, root);
    expect(text('table.caps td[data-name="Key"]')).toEqual(["REL-1", "REL-2"]);
    expect(root.querySelectorAll("table.caps tbody tr").length).toBe(2);
  });

  it("carries no style attribute", () => {
    render(<Cost data={costRead()} route={at} again={nothing} />, root);
    expect(root.querySelectorAll("[style]").length).toBe(0);
  });
});
