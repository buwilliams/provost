// Shared record controls for Runs, Release budgets and links from work status.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { InDetailsRail } from "../src/frame/detailContext";
import { BudgetAndDates, budgetHref, budgetWords, datesWords, ownWords } from "../src/parts/Budget";
import { RunsCard } from "../src/parts/runs";
import { WorkStrip } from "../src/parts/work";
import { parse } from "../src/router";
import { taking } from "./figures_made_up";
import { LANTERN, PRODUCTS, T0, frame } from "./frame_made_up";
import { release } from "./pages_made_up";
import { ended, run, work } from "./runs_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((node) => node.textContent?.replace(/\s+/g, " ").trim());
/** Press it, and let the page draw what the press changed. */
const press = async (selector: string) => {
  root.querySelector<HTMLButtonElement>(selector)!.click();
  await new Promise((done) => setTimeout(done, 0));
};
const type = async (selector: string, value: string) => {
  const input = root.querySelector<HTMLInputElement>(selector)!;
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  await new Promise((done) => setTimeout(done, 0));
};

describe("the runs of one thing", () => {
  const answer = (runs: unknown[], more = false) => ({ status: 200, body: { frame: frame([PRODUCTS, LANTERN]), runs, more } });

  it("reads runs with the thing and the line, and lists what came, newest first", async () => {
    const k = taking(() => answer([run(9), ended(7, "finished")]));
    vi.stubGlobal("fetch", k.fetch);
    render(<RunsCard product="lantern" line={4} thing="FEA-9" stamp={1} now={T0} zone="UTC" again={() => undefined} />, root);
    expect(text(".card.runs .fine")).toEqual(["Reading…"]);
    await vi.waitFor(() => expect(root.querySelectorAll(".card.runs tbody tr").length).toBe(2));
    const asked = new URL(k.calls[0]!.url, "http://provost.test");
    expect(asked.pathname).toBe("/api/runs");
    expect(Object.fromEntries(asked.searchParams)).toEqual({ product: "lantern", line: "4", thing: "FEA-9" });
    expect(text(".card.runs .h2r span")).toEqual(["of FEA-9, newest first"]);
    // The whole list is on view: there is nothing to switch to.
    expect(root.querySelector("button.allruns")).toBeNull();
    expect(root.querySelector(".runs td button")).toBeNull();
  });

  it("reads only the chosen session including older pages and never flashes the Product preview", async () => {
    const k = taking(c => c.url.includes("before=RUN-8") ? answer([ended(1, "finished")]) : answer([{ ...run(8), prompt: "Show my notes" }], true));
    vi.stubGlobal("fetch", k.fetch);
    render(<RunsCard bare session="chat-3" product="lantern" line={4} rows={[run(12)]} now={T0} zone="UTC" again={() => undefined} />, root);
    expect(root.textContent).not.toContain("RUN-12");
    await vi.waitFor(() => expect(root.querySelector("button.older")).toBeTruthy());
    expect(text('.runs td[data-name="Message"]')).toEqual(["Show my notes"]);
    expect(root.querySelector(".runs tbody a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-8?session=chat-3");
    await press("button.older");
    await vi.waitFor(() => expect(root.querySelectorAll(".runs tbody tr")).toHaveLength(2));
    expect(k.calls.map(c => Object.fromEntries(new URL(c.url, "http://provost.test").searchParams))).toEqual([
      { product: "lantern", line: "4", session: "chat-3" },
      { product: "lantern", line: "4", session: "chat-3", before: "RUN-8" },
    ]);
    expect(root.querySelector(".allruns")).toBeNull();
  });

  it("says so when nothing has run for it", async () => {
    vi.stubGlobal("fetch", taking(() => answer([])).fetch);
    render(<RunsCard product="lantern" line={null} thing="REL-2" stamp={1} now={T0} zone="UTC" again={() => undefined} />, root);
    await vi.waitFor(() => expect(text(".card.runs .fine")).toEqual(["Nothing has run for REL-2 yet."]));
  });

  it("reads again when the page was read again, and when the thing is another", async () => {
    const k = taking((call) => answer(call.url.includes("TSK-9") ? [run(12)] : [run(9)]));
    vi.stubGlobal("fetch", k.fetch);
    const draw = (thing: string, stamp: unknown) => render(<RunsCard product="lantern" line={null} thing={thing} stamp={stamp} now={T0} zone="UTC" again={() => undefined} />, root);
    draw("FEA-9", 1);
    await vi.waitFor(() => expect(text(".card.runs td.id, .card.runs tbody tr td:first-child").join(" ")).toContain("RUN-9"));
    draw("FEA-9", 1);
    await new Promise((done) => setTimeout(done, 0));
    expect(k.calls.length).toBe(1);
    draw("FEA-9", 2);
    await vi.waitFor(() => expect(k.calls.length).toBe(2));
    draw("TSK-9", 2);
    // Another thing's rows are not shown as this one's while its own are read.
    expect(root.querySelector(".card.runs table")).toBeNull();
    await vi.waitFor(() => expect(root.querySelector(".card.runs table")?.textContent).toContain("RUN-12"));
    expect(k.calls.length).toBe(3);
  });

  it("reads the older ones a page at a time", async () => {
    const k = taking((call) => (call.url.includes("before=RUN-8") ? answer([ended(5, "finished")]) : answer([run(9), ended(8, "finished")], true)));
    vi.stubGlobal("fetch", k.fetch);
    render(<RunsCard product="lantern" line={null} thing="OUT-3" stamp={1} now={T0} zone="UTC" again={() => undefined} />, root);
    await vi.waitFor(() => expect(root.querySelector("button.older")).not.toBeNull());
    await press("button.older");
    await vi.waitFor(() => expect(root.querySelectorAll(".card.runs tbody tr").length).toBe(3));
    expect(root.querySelector("button.older")).toBeNull();
  });

  it("shows the kernel's words when the read is refused", async () => {
    vi.stubGlobal("fetch", taking(() => ({ status: 400, body: { error: { code: "invalid", message: '"OUT-3" is not a Feature or a Task', detail: { field: "thing" } } } })).fetch);
    render(<RunsCard product="lantern" line={null} thing="OUT-3" stamp={1} now={T0} zone="UTC" again={() => undefined} />, root);
    await vi.waitFor(() => expect(text(".card.runs .err")).toEqual(['"OUT-3" is not a Feature or a Task']));
    expect(root.querySelector(".card.runs .fine")).toBeNull();
  });

  it("of a Product is as it was: the page's rows, and All runs", () => {
    vi.stubGlobal("fetch", taking(() => answer([])).fetch);
    render(<RunsCard product="lantern" line={null} rows={[run(7), ended(5, "finished")]} now={T0} zone="UTC" again={() => undefined} />, root);
    expect(root.querySelectorAll(".card.runs tbody tr").length).toBe(2);
    expect(text(".card.runs .h2r span:not(.r)")).toEqual(["1 running"]);
    expect(text("button.allruns")).toEqual(["All runs"]);
  });
});

describe("Product budget amounts", () => {
  it("distinguishes no budget from a budget without a reported cost", () => {
    const own = { name: "Lantern", cap: { cap_cents: 300000, room_cents: 230050, nearest: false }, spent_cents: 69950 };
    expect(ownWords(own)).toBe("$699.50 spent of $3,000.00");
    expect(ownWords({ ...own, spent_cents: null })).toBe("budget $3,000.00");
    expect(ownWords({ ...own, cap: null })).toBe("no budget of its own");
    expect(ownWords({ name: "Thimble", cap: undefined, spent_cents: 0 })).toBe("no budget of its own");
  });
});

describe("Budget and dates, on a Release's own tab", () => {
  it("says a Release's figures in the Product's own words", () => {
    expect(budgetWords(release(2, { spent_whole_cents: null }))).toBe("budget $1,000.00");
    expect(budgetWords(release(2, { cap_cents: null, spent_cents: null, spent_whole_cents: null }))).toBe("no budget");
    expect(datesWords(release(2, { starts: null }))).toBe("due 03-30");
    expect(datesWords(release(2, { starts: null, due: null }))).toBe("no dates");
  });

  it("opens on the budget, submits only changed fields and closes after saving", async () => {
    const kernel = taking(() => ({ status: 200, body: { change: 143 } }));
    vi.stubGlobal("fetch", kernel.fetch);
    const again = vi.fn();
    render(<BudgetAndDates product="lantern" row={release(2)} locked={false} again={again} />, root);
    await press("button.budget");
    const amount = 'form.given input[inputmode="decimal"]';
    expect(document.activeElement).toBe(root.querySelector(amount));
    await type(amount, "2,500");
    await press("form.given button[type=submit]");
    expect(kernel.calls.map(call => [call.method, call.url, call.body])).toEqual([["POST", "/api/change", { product: "lantern", thing: "REL-2", cap_cents: 250000 }]]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelector("form.given")).toBeNull();
  });

  it("can change a due date and remove a Release budget together", async () => {
    const kernel = taking(() => ({ status: 200, body: { change: 143 } }));
    vi.stubGlobal("fetch", kernel.fetch);
    render(<BudgetAndDates product="lantern" row={release(2)} locked={false} again={() => undefined} />, root);
    await press("button.budget");
    await type("form.given label:nth-of-type(2) input", "2026-04-02");
    await type('form.given input[inputmode="decimal"]', "");
    await press("form.given button[type=submit]");
    expect(kernel.calls.map(call => [call.url, call.body])).toEqual([
      ["/api/give", { product: "lantern", what: "date", release: "REL-2", due: "2026-04-02" }],
      ["/api/change", { product: "lantern", thing: "REL-2", clear: ["cap_cents"] }],
    ]);
  });

  it("sends a variation's dates and budget together from the selected Release in Details", async () => {
    const kernel = taking(() => ({ status: 200, body: { change: 143 } }));
    vi.stubGlobal("fetch", kernel.fetch);
    const route = parse("/p/lantern/r/REL-2", "?v=4&rail=budget");
    render(<InDetailsRail.Provider value>
      <BudgetAndDates bare product="lantern" route={route} row={release(2)} locked={false} again={() => undefined} />
    </InDetailsRail.Provider>, root);
    await press(".detailActions button.budget");
    await type("form.given label:nth-of-type(1) input", "");
    await type("form.given label:nth-of-type(2) input", "2026-04-02");
    await type('form.given input[inputmode="decimal"]', "");
    await press("form.given .detailActions button[type=submit]");
    expect(kernel.calls.map(call => [call.url, call.body])).toEqual([
      ["/api/change", { product: "lantern", thing: "REL-2", line: 4, due: "2026-04-02", clear: ["starts", "cap_cents"] }],
    ]);
  });

  it("keeps refused Release edits and validates amounts before submitting", async () => {
    const kernel = taking(() => ({ status: 403, body: { error: { code: "not_allowed", message: "A budget is yours alone to give.", detail: {} } } }));
    vi.stubGlobal("fetch", kernel.fetch);
    render(<BudgetAndDates product="lantern" row={release(2)} locked={false} again={() => undefined} />, root);
    await press("button.budget");
    await type('form.given input[inputmode="decimal"]', "plenty");
    await press("form.given button[type=submit]");
    expect(kernel.calls).toEqual([]);
    expect(text("form.given .err")).toEqual(["The budget is an amount in dollars, such as 1,000 or 1000.50."]);
    await type('form.given input[inputmode="decimal"]', "3000");
    await press("form.given button[type=submit]");
    expect(text("form.given .err")).toEqual(["Provost did not take it: A budget is yours alone to give."]);
  });

  it("is one press that opens the form, and Cancel closes it", async () => {
    render(<BudgetAndDates product="lantern" row={release(2)} locked={false} again={() => undefined} />, root);
    expect(text("#budget button.go.budget")).toEqual(["Budget and dates"]);
    await press("button.budget");
    expect(root.querySelector("#budget form.given")).not.toBeNull();
    expect(root.querySelector("button.budget")).toBeNull();
    await press("form.given button[type=button]");
    expect(root.querySelector("form.given")).toBeNull();
  });

  it("is not offered for a Release that is met or dropped, or on a read-only record", () => {
    render(<BudgetAndDates product="lantern" row={release(1, { state: "met" })} locked={false} again={() => undefined} />, root);
    expect(root.innerHTML).toBe("");
    render(<BudgetAndDates product="lantern" row={release(5, { state: "dropped" })} locked={false} again={() => undefined} />, root);
    expect(root.innerHTML).toBe("");
    render(<BudgetAndDates product="lantern" row={release(2)} locked={true} again={() => undefined} />, root);
    expect(root.innerHTML).toBe("");
  });

  it("an address ending in #budget opens the form, and the mark is taken off the address", () => {
    window.history.replaceState(null, "", "/p/lantern/r/REL-2?v=4#budget");
    render(<BudgetAndDates product="lantern" row={release(2)} locked={false} again={() => undefined} route={parse("/p/lantern/r/REL-2", "?v=4")} />, root);
    return vi.waitFor(() => {
      expect(root.querySelector("#budget form.given")).not.toBeNull();
      expect(window.location.pathname + window.location.search + window.location.hash).toBe("/p/lantern/r/REL-2?v=4");
    });
  });

  it("a link to it followed while he is there opens it too, and without the mark it stays shut", async () => {
    const draw = () => render(<BudgetAndDates product="lantern" row={release(2)} locked={false} again={() => undefined} route={parse("/p/lantern/r/REL-2", "")} />, root);
    window.history.replaceState(null, "", "/p/lantern/r/REL-2");
    draw();
    await new Promise((done) => setTimeout(done, 0));
    expect(root.querySelector("form.given")).toBeNull();
    window.history.replaceState(null, "", "/p/lantern/r/REL-2#budget");
    draw();
    await vi.waitFor(() => expect(root.querySelector("form.given")).not.toBeNull());
  });
});

describe("the address of a budget", () => {
  it("is the page's, at its budget, with the line in view kept and a tab dropped", () => {
    expect(budgetHref("/p/lantern/r/REL-2")).toBe("/p/lantern/r/REL-2#budget");
    expect(budgetHref("/p/lantern?v=4")).toBe("/p/lantern?v=4#budget");
    expect(budgetHref("/p/lantern?tab=runs&v=4#told")).toBe("/p/lantern?v=4#budget");
  });
});

describe("where a budget, a due date or his limit is reached: the strip's figure, and where it leads", () => {
  const rel = { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" };
  const owed = { ready: 2, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null };
  const strip = (w: ReturnType<typeof work>) => {
    render(null, root);
    render(<WorkStrip productHref="/p/lantern" work={w} zone="UTC" />, root);
    return [text('dl.workstrip [data-figure="short"] dd')[0] ?? null, root.querySelector("a.tobudget")?.getAttribute("href") ?? null];
  };

  it("a Release's budget leads to that Release's page, at its budget; the Product's own to the Product's", () => {
    expect(strip(work({ owed, short: { what: "product_cap", release: rel } }))).toEqual(["budget of Shelves reached", "/p/lantern/r/REL-2#budget"]);
    expect(strip(work({ owed, short: { what: "product_cap", release: null, product: { id: "lantern", name: "Lantern", href: "/p/lantern" } } }))).toEqual(["budget of Lantern reached", "/p/lantern#budget"]);
  });

  it("a due date leads to its Release too, his own limit to Limits; with nothing reached there is no such figure", () => {
    expect(strip(work({ owed, short: { what: "due", release: rel } }))).toEqual(["due date of Shelves reached", "/p/lantern/r/REL-2#budget"]);
    expect(strip(work({ owed, short: { what: "stretch_limit", release: null } }))).toEqual(["your limit for this stretch reached", "/p/lantern/limits"]);
    expect(strip(work({ owed, short: { what: "product_cap", release: null } }))).toEqual(["budget reached", null]);
    expect(strip(work({ running: 2 }))).toEqual([null, null]);
  });

  it("no part of the HUD makes a sentence of the work any more (item 262)", async () => {
    const parts = (await import("../src/parts/work")) as Record<string, unknown>;
    expect(parts.workWords).toBeUndefined();
    expect(parts.WorkWords).toBeUndefined();
  });
});
