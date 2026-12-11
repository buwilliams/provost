import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Whole, sections } from "./draw_support";
import { everySectionOpen, factOf, titles } from "./open_support";
import { page as measuresPage, paceLine, plain } from "../src/pages/Measures";
import { parse } from "../src/router";
import { LANTERN, PRODUCTS, banner, frame, loop, velocity } from "./frame_made_up";
import { CASES, estimate, measuresRead } from "./figures_made_up";
import { kernel } from "./pages_made_up";

let root: HTMLElement;
beforeEach(() => {
  everySectionOpen();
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
const nothing = () => {};
const Measures = (props: { data: Parameters<typeof measuresPage.View>[0]["data"]; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={measuresPage} data={props.data} route={props.route} again={props.again} />;
const at = parse("/p/lantern/measures", "");
const atPace = parse("/p/lantern/measures", "?tab=pace");
const atEstimate = parse("/p/lantern/measures", "?tab=estimate");

/** The cells of the row of the Velocity table whose first cell starts with `name`. */
function row(name: string): Record<string, string> {
  const found = [...root.querySelectorAll("table.tm tbody tr")].find((tr) => clean(tr.querySelector("td.id")?.textContent).startsWith(name));
  if (!found) throw new Error("no row for " + name);
  const cell = (c: string) => clean(found.querySelector("td." + c)?.textContent);
  return { id: cell("id"), time: cell("time"), cost: cell("cost"), scope: cell("scope"), quality: cell("quality"), velocity: cell("velocity") };
}

describe("the measures, closer", () => {
  it("asks the kernel for the measures of the Product in view, on the line in view", async () => {
    const k = kernel(() => measuresRead());
    vi.stubGlobal("fetch", k.fetch);
    await measuresPage.read(at);
    await measuresPage.read(parse("/p/lantern/measures", "?v=2"));
    expect(k.asked).toEqual(["/api/measures?product=lantern", "/api/measures?product=lantern&line=2"]);
  });

  it("says what Velocity is, and draws the trend as a line with the line of zero", () => {
    render(<Measures data={measuresRead()} route={at} again={nothing} />, root);
    expect(titles(root)).toEqual(["Velocity"]);
    expect(factOf(root, "velocity")).toBe("+0.116 ~ · behind");
    expect(text(".card.velocity p.formula")).toEqual(["max(time used, cost used) − scope done × quality. 0 is on plan; below 0 is ahead. Of the Releases that have their dates."]);
    const svg = root.querySelector(".card.velocity .big svg")!;
    expect(svg.querySelectorAll("polyline").length).toBe(1);
    expect(svg.querySelector("polyline")!.getAttribute("points")!.split(" ").length).toBe(3);
    expect(svg.querySelectorAll("line[stroke-dasharray]").length).toBe(1);
    expect(clean(svg.querySelector("text")?.textContent)).toBe("0");
  });

  it("draws no chart where there is no trend", () => {
    render(<Measures data={measuresRead({ trend: [] })} route={at} again={nothing} />, root);
    expect(root.querySelector(".card.velocity .big")).toBeNull();
  });

  it("gives one row to each Velocity, term by term, with the figures each term rests on", () => {
    render(<Measures data={measuresRead()} route={at} again={nothing} />, root);
    expect(root.querySelectorAll("table.tm tbody tr").length).toBe(Object.keys(CASES).length);
    expect(text("table.tm thead th")).toEqual(["", "Time used", "Cost used", "Scope done", "Quality", "Velocity"]);
    expect(row("Lantern")).toEqual({
      id: "Lantern",
      time: "0.50020.5 of 41 days",
      cost: "0.700 ~$699.50 of $1,000.00",
      scope: "0.7509 of 12",
      quality: "0.778correctness 0.889 × speed 0.875",
      velocity: "+0.116 ~behind",
    });
    // The Product's own row is not a link; a Release's goes to that Release.
    expect([...root.querySelectorAll("table.tm td.id a")].map((a) => a.getAttribute("href")).slice(0, 2)).toEqual(["/p/lantern/r/REL-3", "/p/lantern/r/REL-4"]);
  });

  it("says whose budget the Product's cost is counted against, where the Product has one of its own too", () => {
    const cap = frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: { cap_cents: 300000, room_cents: 230050, nearest: false } }) });
    // The Release of the table that holds that budget is named.
    const rel2 = velocity({ of: { kind: "release", id: "REL-2", name: "Shelves" }, cost: { value: 0.6995, spent_cents: 69950, spent_at_start_cents: 0, cap_cents: 100000, approx: true } });
    const rel3 = Object.values(CASES).find((v) => v.of.id === "REL-3")!;
    render(<Measures data={measuresRead({ frame: cap, velocities: [velocity(), rel3, rel2] })} route={at} again={nothing} />, root);
    expect(row("Lantern").cost).toBe("0.700 ~$699.50 of $1,000.00 (REL-2's budget)");
    // A Release's own row is its own budget and says no more.
    expect(row("REL-2 Shelves").cost).toBe("0.700 ~$699.50 of $1,000.00");
    expect(row("REL-3").cost).toBe("0.322 ~$699.50 of $1,500.00$320.00 spent before it began");
    // Two Releases hold the same amount: neither is named on a guess.
    render(<Measures data={measuresRead({ frame: cap, velocities: [velocity(), rel2, { ...rel2, of: { kind: "release", id: "REL-5", name: "Later" } }] })} route={at} again={nothing} />, root);
    expect(row("Lantern").cost).toBe("0.700 ~$699.50 of $1,000.00 (a Release's budget)");
    // No Release of the read holds it: none is named wrongly.
    render(<Measures data={measuresRead({ frame: cap, velocities: [velocity(), rel3] })} route={at} again={nothing} />, root);
    expect(row("Lantern").cost).toBe("0.700 ~$699.50 of $1,000.00 (a Release's budget)");
    // The Product has none of its own: as it was.
    render(<Measures data={measuresRead({ velocities: [velocity(), rel3, rel2] })} route={at} again={nothing} />, root);
    expect(row("Lantern").cost).toBe("0.700 ~$699.50 of $1,000.00");
  });

  it("says a missing term in words: no dates, no cap", () => {
    render(<Measures data={measuresRead()} route={at} again={nothing} />, root);
    expect(row("REL-3").time).toBe("no dates");
    expect(row("REL-3").cost).toBe("0.322 ~$699.50 of $1,500.00$320.00 spent before it began");
    expect(row("REL-4").cost).toBe("no cap");
    expect(row("REL-4").time).toBe("0.2416.5 of 27 days");
    expect(row("REL-4").velocity).toBe("−0.197ahead");
  });

  it("says no figures yet, not measured, on plan, and as it stood when met", () => {
    render(<Measures data={measuresRead()} route={at} again={nothing} />, root);
    expect(row("REL-5").velocity).toBe("no figures yet");
    expect(row("REL-5").quality).toBe("not measuredcounted as 1");
    expect(row("REL-6").quality).toBe("not measuredcounted as 1");
    expect(row("REL-6").velocity).toBe("+0.250behind");
    expect(row("REL-7").velocity).toBe("+0.002on plan");
    expect(row("REL-1").id).toBe("REL-1 First lightas it stood when met");
    expect(row("REL-1").time).toBe("0.9759.75 of 10 days");
  });

  it("names the half of quality that is not measured", () => {
    const v = { ...CASES.product, quality: { ...CASES.product.quality, correctness: { value: 1, passed: 0, done: 0, measured: false } } };
    render(<Measures data={measuresRead({ velocities: [v] })} route={at} again={nothing} />, root);
    expect(row("Lantern").quality).toBe("0.778correctness not measured × speed 0.875");
  });

  it("keeps the rows behind scope, correctness and speed under Show the rows", () => {
    render(<Measures data={measuresRead()} route={at} again={nothing} />, root);
    const details = root.querySelector(".card.velocity details.rw")!;
    expect(details.hasAttribute("open")).toBe(false);
    expect(details.querySelector("summary .sh")).not.toBeNull();
    expect([...details.querySelectorAll("table.feas tbody td.id a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/f/FEA-7", "/p/lantern/f/FEA-8", "/p/lantern/f/FEA-13"]);
    expect([...details.querySelectorAll("table.speed tbody tr")].map((tr) => clean(tr.textContent))).toEqual(["screens8100.800"]);
  });

  it("marks a kind of speed check the Product does not count, and gives it no value", () => {
    const read = measuresRead();
    read.velocities[0]!.quality.speed.kinds = [
      { kind: "exports", passed: 13, of: 16, value: 0.8125, counted: false },
      { kind: "screens", passed: 8, of: 10, value: 0.8, counted: true },
    ];
    render(<Measures data={read} route={at} again={nothing} />, root);
    expect([...root.querySelectorAll("table.speed tbody tr")].map((tr) => clean(tr.textContent))).toEqual(["exports1316not counted", "screens8100.800"]);
  });

  it("draws the last loops as bars against the standard, the last one dark, with one plain line and their rows", () => {
    render(<Measures data={measuresRead()} route={atPace} again={nothing} />, root);
    const svg = root.querySelector(".card.pace .big svg")!;
    const bars = [...svg.querySelectorAll("rect")];
    expect(bars.length).toBe(4);
    const fills = bars.map((b) => b.getAttribute("fill"));
    expect(new Set(fills.slice(0, 3)).size).toBe(1);
    expect(fills[3]).not.toBe(fills[0]);
    expect(svg.querySelectorAll("line[stroke-dasharray]").length).toBe(1);
    expect(clean(svg.querySelector("text")?.textContent)).toBe("60");
    expect(factOf(root, "pace")).toBe("the last four landed, in minutes; your standard is 60");
    expect(text(".card.pace > .fine")).toEqual([
      "The last loop, LOOP-4, took 55 minutes. Three of the four were within 60. It made 0 Tasks.",
    ]);
    const rows = [...root.querySelectorAll(".card.pace table.loops tbody tr")];
    expect(rows.map((tr) => clean(tr.querySelector("td.id")?.textContent))).toEqual(["LOOP-1", "LOOP-2", "LOOP-3", "LOOP-4"]);
    expect(rows[3]!.className).toBe("cur");
    // The loop over the standard has its minutes in bold.
    expect(rows.map((tr) => tr.querySelectorAll("td.n b").length)).toEqual([0, 0, 1, 0]);
  });

  it("words the Pace line for his pause, a claimed landing, his own word for a loop, and no loop at all", () => {
    const b = banner();
    // A pass over FEA-9 that made 3 Tasks, after one over the same Feature that made 1.
    const earlier = { ...loop(4, 55, 1), feature: "FEA-9", tasks_made: 1 };
    const paused = { ...loop(5, 80, 2), paused_minutes: 40, claimed: true, within: false, feature: "FEA-9", tasks_made: 3 };
    expect(paceLine({ standard_minutes: 60, label: "batch", last: paused, loops: [...b.pace.loops.slice(0, 3), earlier, paused] })).toBe(
      "The last batch, LOOP-5, took 80 minutes (40 more were paused by you), its landing claimed and not yet seen. Three of the five were within 60. It made 3 Tasks on FEA-9, 2 more than the batch before it there.",
    );
    // With no earlier pass over the same Feature among those shown, nothing is compared.
    expect(paceLine({ standard_minutes: 60, label: "batch", last: paused, loops: [paused] })).toContain("It made 3 Tasks on FEA-9.");
    expect(paceLine({ standard_minutes: 60, label: "loop", last: b.pace.loops[0]!, loops: [b.pace.loops[0]!] })).toContain("It was within 60.");
    expect(paceLine({ standard_minutes: 60, label: "loop", last: null, loops: [] })).toBe("No loop has landed yet.");

    render(<Measures data={measuresRead({ pace: { standard_minutes: 60, label: "loop", last: null, loops: [] } })} route={atPace} again={nothing} />, root);
    expect(root.querySelector(".card.pace svg")).toBeNull();
    expect(root.querySelector(".card.pace details")).toBeNull();
    expect(text(".card.pace > .fine")).toEqual(["No loop has landed yet."]);
  });

  it("gives the estimate with its mark and what it rests on, and what stands outside it", () => {
    render(<Measures data={measuresRead()} route={atEstimate} again={nothing} />, root);
    expect(text(".card.est dd.date")).toEqual(["03-26 ~: a rate, not a date."]);
    expect(text(".card.est dd.left")).toEqual(["3 Features are not done."]);
    expect(text(".card.est dd.rate")).toEqual(["3 Features reached done and 1 regressed: 0.67 a day, net."]);
    expect(text(".card.est dd.needed")).toEqual(["0.15 a day to finish by the due date, 04-10."]);
    expect(text(".card.est dd.outside")).toEqual(["REL-3 Later: 2 Features with no dates."]);
    expect(root.querySelector(".card.est dd.outside a")?.getAttribute("href")).toBe("/p/lantern/r/REL-3");
  });

  it("says no date at this rate in those words, and the other reasons plainly", () => {
    render(<Measures data={measuresRead({ estimate: estimate({ date: null, reason: "no_rate", done_3d: 1, regressed_3d: 1, rate_per_day: 0 }), outside: [] })} route={atEstimate} again={nothing} />, root);
    expect(text(".card.est dd.date")).toEqual(["no date at this rate"]);
    expect(text(".card.est dd.rate")).toEqual(["1 Feature reached done and 1 regressed: 0 a day, net."]);
    expect(text(".card.est dd.outside")).toEqual(["Nothing: every Release has its dates."]);

    render(<Measures data={measuresRead({ estimate: estimate({ date: null, reason: "nothing_left", left: 0 }) })} route={atEstimate} again={nothing} />, root);
    expect(text(".card.est dd.date")).toEqual(["nothing left in dated Releases"]);
    expect(text(".card.est dd.left")).toEqual(["Nothing is left to do in the dated Releases."]);

    render(<Measures data={measuresRead({ estimate: estimate({ date: null, reason: "no_dated_release", left: 0, due: null, needed_per_day: null }) })} route={atEstimate} again={nothing} />, root);
    expect(text(".card.est dd.date")).toEqual(["no figures yet: no Release has both its dates."]);
    expect(text(".card.est dd.needed")).toEqual(["There is no due date to finish by."]);
  });

  it("shows one measure at a time: three tabs that are links, Velocity first, the head above them on each", () => {
    render(<Measures data={measuresRead()} route={at} again={nothing} />, root);
    const tabs = () => [...root.querySelectorAll('#navbar .tabs a[role="tab"]')].map((a) => clean(a.textContent) + " " + a.getAttribute("href") + (a.getAttribute("aria-selected") === "true" ? " on" : ""));
    expect(tabs()).toEqual(["Velocity /p/lantern/measures on", "Pace /p/lantern/measures?tab=pace", "Estimate /p/lantern/measures?tab=estimate"]);
    expect(root.querySelectorAll(".card").length).toBe(1);
    expect(root.querySelector(".card.velocity")).not.toBeNull();
    render(<Measures data={measuresRead()} route={atPace} again={nothing} />, root);
    expect(tabs()[1]).toBe("Pace /p/lantern/measures?tab=pace on");
    expect(sections(root)).toEqual(["pace"]);
    expect([...root.querySelectorAll(".card")].map((c) => c.className)).toEqual(["card msr pace"]);
    render(<Measures data={measuresRead()} route={atEstimate} again={nothing} />, root);
    expect([...root.querySelectorAll(".card")].map((c) => c.className)).toEqual(["card msr est"]);
    // A tab it has not opens the first; the line in view is kept on each tab's link.
    render(<Measures data={measuresRead()} route={parse("/p/lantern/measures", "?v=2&tab=cost")} again={nothing} />, root);
    expect(root.querySelector(".card.velocity")).not.toBeNull();
    expect(tabs()).toEqual(["Velocity /p/lantern/measures?v=2 on", "Pace /p/lantern/measures?v=2&tab=pace", "Estimate /p/lantern/measures?v=2&tab=estimate"]);
    // Nothing stands between the bar and the first Section.
    expect(root.querySelector(".ph")).toBeNull();
    expect(root.children[1]?.matches("section.sec")).toBe(true);
  });

  it("writes a count with at most two decimals and none where there are none", () => {
    expect(plain(20.5)).toBe("20.5");
    expect(plain(41)).toBe("41");
    expect(plain(0.666667)).toBe("0.67");
    expect(plain(6.4999999)).toBe("6.5");
  });

  it("carries no style attribute", () => {
    render(<Measures data={measuresRead()} route={at} again={nothing} />, root);
    expect(root.querySelectorAll("[style]").length).toBe(0);
  });
});
