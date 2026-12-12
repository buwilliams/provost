import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { factOf, titles } from "./open_support";
import { ageWords, linesOf, page as reportPage, textOf } from "../src/pages/Report";
import { parse } from "../src/router";
import { LANTERN, PRODUCTS, T0, banner, frame, velocity } from "./frame_made_up";
import { estimate, reportRead } from "./figures_made_up";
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
const Report = reportPage.View;
const at = parse("/p/lantern/report", "");

/** The lines as they are drawn: "Label: words", one for each row of the list. */
function drawnLines(): string[] {
  const labels = text("dl.rp dt");
  const words = text("dl.rp dd");
  return labels.map((label, i) => label + ": " + words[i]);
}

const line = (data: ReturnType<typeof reportRead>, label: string) => {
  const found = linesOf(data).find((l) => l.label === label)!;
  return found.before + found.bold + found.after;
};

describe("the report for those who fund the work", () => {
  it("asks the kernel for the report of the Product in view", async () => {
    const k = kernel(() => reportRead());
    vi.stubGlobal("fetch", k.fetch);
    await reportPage.read(at);
    expect(k.asked).toEqual(["/api/report?product=lantern"]);
  });

  it("says when and at which change it stands, and gives six lines made from the kernel's figures", () => {
    render(<Report data={reportRead()} route={at} again={nothing} />, root);
    expect(titles(root)).toEqual(["Summary", "How it was calculated"]);
    expect(root.querySelector(".overviewHead a")?.getAttribute("href")).toBe("/p/lantern/history");
    expect(factOf(root, "report")).toBe("as it stood 03-21 12:00");
    expect(text(".card.lead p.as")).toEqual(["Lantern, as it stands on 03-21 at 12:00 UTC."]);
    expect(drawnLines()).toEqual([
      "Progress: 9 of 12 Features done. REL-1 First light: 4 of 4, met. REL-2 Shelves: 4 of 6, due 2026-03-30. Outcomes achieved: 1 of 3.",
      "Spent: $699.50 ~ of $1,000.00 (70.0% of the budget). By your figure of 03-18 12:00, $596.00, and an estimate of what was spent since.",
      "Time: 20.5 of 41 days used. Began 2026-03-01, ends 2026-04-10.",
      "Velocity: +0.116 ~: behind. 0 is on plan; below 0 is ahead.",
      "To completion: 3 Features not done. 0.67 a day over the last three days, against 0.15 a day needed. 2026-03-26 ~ at this rate; due 2026-04-10.",
      "Not in this: REL-3 Later: 2 Features with no dates.",
    ]);
    // The part that leads the eye is bold: the counts, the money, the figure, the date.
    expect(text("dl.rp dd b")).toEqual(["9 of 12 Features done", "$699.50 ~ of $1,000.00", "+0.116 ~", "2026-03-26 ~"]);
  });

  it("copies exactly the lines it shows, as plain text, under the line that says when it stands", async () => {
    const copied: string[] = [];
    vi.stubGlobal("navigator", { clipboard: { writeText: async (words: string) => void copied.push(words) } });
    const data = reportRead();
    render(<Report data={data} route={at} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>("button.copy")!.click();
    await tick();
    await tick();
    expect(copied.length).toBe(1);
    expect(copied[0]).toBe(textOf(data));
    expect(copied[0]!.split("\n")).toEqual(["Lantern, as it stands on 03-21 at 12:00 UTC.", ...drawnLines()]);
    expect(copied[0]).not.toMatch(/[<>]/);
    expect(text("[role=status]")).toEqual(["Copied, as plain text."]);
  });

  it("says so when the browser does not let it copy", async () => {
    vi.stubGlobal("navigator", { clipboard: { writeText: async () => Promise.reject(new Error("denied")) } });
    render(<Report data={reportRead()} route={at} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>("button.copy")!.click();
    await tick();
    await tick();
    expect(text("[role=status]")[0]).toContain("The browser did not let it be copied.");
  });

  it("words each line for what is missing: no cap, no figure, no dates, no figures yet, not measured", () => {
    const bare = reportRead({
      velocity: velocity({ value: null, standing: "none", approx: false, time: null, cost: null }),
      spent: { total_cents: 1200, approx: true, figure_cents: null, figure_as_of_ms: null, estimated_since_cents: 1200, hosting_since_cents: 0, nearest_cap: null },
      estimate: estimate({ date: null, reason: "no_dated_release", left: 0, due: null, needed_per_day: null }),
      outside: [],
    });
    expect(line(bare, "Spent")).toBe("$12.00 ~. No budget is set. By estimate alone: you have given no cost figure.");
    // No Release has a budget and the Product has one of its own: the report does not say that none is set.
    const own = { ...bare, frame: frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: { cap_cents: 3000, room_cents: 1800, nearest: true } }) }) };
    expect(line(own, "Spent")).toBe("$12.00 ~. No Release has a budget; Lantern's own is $30.00. By estimate alone: you have given no cost figure.");
    // Both are set: the share is of a Release's budget, and the line says whose, not "the budget".
    const cap = (product_cap: { cap_cents: number; room_cents: number; nearest: boolean }) => frame([PRODUCTS, LANTERN], { banner: banner({ product_cap }) });
    const both = reportRead({ frame: cap({ cap_cents: 300000, room_cents: 230050, nearest: false }) });
    const named = { ...both, spent: { ...both.spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 30050 } } };
    expect(line(named, "Spent")).toBe("$699.50 ~ of $1,000.00 (70.0% of REL-2's budget). By your figure of 03-18 12:00, $596.00, and an estimate of what was spent since.");
    // The Product's own budget is the nearer one: it stops the work first, and the line names it with what is left.
    const nearer = { ...named, frame: cap({ cap_cents: 70000, room_cents: 50, nearest: true }) };
    expect(line(nearer, "Spent")).toBe("$699.50 ~ of $1,000.00 (70.0% of REL-2's budget). Lantern's own budget of $700.00 comes first: $0.50 left. By your figure of 03-18 12:00, $596.00, and an estimate of what was spent since.");
    expect(line({ ...named, frame: cap({ cap_cents: 60000, room_cents: -9950, nearest: true }) }, "Spent")).toContain("Lantern's own budget of $600.00 comes first: over by $99.50.");
    expect(line(named, "Spent")).not.toContain("comes first");
    // The read names no Release that holds that budget (the nearest is another's): no Release is named wrongly.
    const other = { ...both, frame: { ...both.frame, banner: { ...both.frame.banner!, spent: { ...both.frame.banner!.spent, nearest_cap: null } } }, spent: { ...both.spent, nearest_cap: { release: "REL-4", cap_cents: 80000, room_cents: 10050 } } };
    expect(line(other, "Spent")).toContain("(70.0% of a Release's budget).");
    // The Product has none of its own: as it was.
    expect(line({ ...named, frame: frame([PRODUCTS, LANTERN]) }, "Spent")).toContain("(70.0% of the budget).");
    expect(line(bare, "Time")).toBe("No Release has both its dates, so no time is counted.");
    expect(line(bare, "Velocity")).toBe("no figures yet.");
    expect(line(bare, "To completion")).toBe("No Release has both its dates, so there is no estimate.");
    expect(line(bare, "Not in this")).toBe("Nothing: every Release has its dates.");

    const unmeasured = reportRead({ velocity: velocity({ approx: false, quality: { ...velocity().quality, measured: false } }) });
    expect(line(unmeasured, "Velocity")).toBe("+0.116: behind. 0 is on plan; below 0 is ahead. Quality is not measured and is counted as 1.");
  });

  it("says no date at this rate, and nothing left, in plain words", () => {
    const stalled = reportRead({ estimate: estimate({ date: null, reason: "no_rate", done_3d: 0, regressed_3d: 0, rate_per_day: 0 }) });
    expect(line(stalled, "To completion")).toBe("3 Features not done. 0 a day over the last three days, against 0.15 a day needed. There is no date at this rate.");
    const done = reportRead({ estimate: estimate({ date: null, reason: "nothing_left", left: 0 }) });
    expect(line(done, "To completion")).toBe("All counted Features are complete.");
  });

  it("says what it rests on: the age of his cost figure, that the date is a rate, and when it stood", () => {
    render(<Report data={reportRead()} route={at} again={nothing} />, root);
    expect(text(".card.rests dd.cost")[0]).toContain("Your figure of 03-18 12:00, 3 days old. What was spent since is an estimate.");
    expect(text(".card.rests dd.date")[0]).toContain("A rate, not a date: the last three days, in which 3 Features reached done and 1 regressed.");
    expect(text(".card.rests dd.record")[0]).toContain("As it stood 03-21 12:00, at change ");
    expect([...root.querySelectorAll(".card.rests a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/cost", "/p/lantern?tab=velocity", "/p/lantern/report?at=" + reportRead().change]);
  });

  it("gives an age in hours, then in days", () => {
    expect(ageWords(T0 - 20 * 60000, T0)).toBe("under an hour old");
    expect(ageWords(T0 - 3600000, T0)).toBe("1 hour old");
    expect(ageWords(T0 - 5.5 * 3600000, T0)).toBe("5 hours old");
    expect(ageWords(T0 - 72 * 3600000, T0)).toBe("3 days old");
  });

  it("carries no style attribute", () => {
    render(<Report data={reportRead()} route={at} again={nothing} />, root);
    expect(root.querySelectorAll("[style]").length).toBe(0);
  });
});
