import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as products } from "../src/pages/Products";
import { parse } from "../src/router";
import { ask } from "./pages_made_up";
import { banner, glance, productsRow, velocity } from "./frame_made_up";
import { work } from "./runs_made_up";
import { fold, openSections, sections } from "./draw_support";

/** The glance's second Section: what needs him across every Product. */
const NEEDS = 'section.sec[data-section="needs"]';

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const tick = () => new Promise((done) => setTimeout(done, 0));
const View = products.View;

function quill() {
  const b = banner({
    product: { id: "quill", name: "Quill", href: "/p/quill", paused: false, halted: false, running: 0 },
    velocity: velocity({ value: null, standing: "none", approx: false }),
    pace: { ...banner().pace, last: null, loops: [] },
    needs: { open: 0, holding: 0, href: "/p/quill/needs" },
    record: { ...banner().record, state: "no_remote", pushed_change: null, pushed_ms: null },
  });
  return productsRow({ id: "quill", name: "Quill", text: null, href: "/p/quill", banner: b, trend: [] });
}

describe("the glance", () => {
  it("says across every Product whether it is safe to leave, in one line that names the Products it is not", () => {
    const leaving = (verdict: "nothing_runs" | "runs_within_limits" | "runs_without_limit" | "waits_on_you", over: { unbounded?: boolean; thrashing?: boolean } = {}) => ({ verdict, unbounded: false, thrashing: false, href: "/p/x/leaving", ...over });
    const thimble = (over: object) => productsRow({ id: "thimble", name: "Thimble", href: "/p/thimble", ...over });
    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits") }), thimble({ leaving: leaving("nothing_runs") })], 0, 2)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Safe to leave. The work goes on in one Product, inside its limits."]);
    expect(root.querySelector("h1.verdict .a")).toBeNull();

    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits", { thrashing: true }) }), thimble({ leaving: { ...leaving("runs_without_limit", { unbounded: true }), href: "/p/thimble/leaving" } })], 0, 2)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["The work goes on with no limit set: Thimble. Thrashing: Lantern."]);
    // No limit set is said plainly and quietly (a Product may have none); only thrashing alone is loud.
    expect(root.querySelector("h1.verdict .a")).toBeNull();
    expect([...root.querySelectorAll("h1.verdict a")].map((link) => link.getAttribute("href"))).toEqual(["/p/thimble/leaving", "/p/x/leaving"]);
    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits", { thrashing: true }) })], 0, 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict .a")).toEqual(["Agents are thrashing:"]);
  });

  it("says across every Product what needs him as the fact of a Section, and lists it in one press, on the glance itself", async () => {
    const mine = ask(1, { holds: true, question: "When is the second Release due?" });
    const other = { ...ask(2, { question: "Which of two covers?" }), href: "/p/thimble/needs/ASK-2" };
    const rows = [productsRow({ asks: [mine] }), productsRow({ id: "thimble", name: "Thimble", href: "/p/thimble", asks: [other] })];
    render(<View data={glance(rows, 1)} route={parse("/", "")} again={() => {}} />, root);
    // No lead line floats over the list (item 262): "Needs you" is the screen's second Section, closed on arriving.
    expect(root.querySelector("p.lede")).toBeNull();
    expect(sections(root)).toEqual(["products", "needs"]);
    expect(openSections(root)).toEqual(["products"]);
    expect(text(NEEDS + " .sech")).toEqual(["▸Needs you · 2 · 1 pauses work"]);
    // Quiet: each row above says its own in the accent, so the screen has one loud thing for one trouble.
    expect(root.querySelector(NEEDS + " .f.loud")).toBeNull();
    expect(root.querySelector("ul.allneeds")).toBeNull();
    fold(root, "needs");
    await tick();
    expect(text("ul.allneeds li")).toEqual(["Lantern When is the second Release due?pauses work", "Thimble Which of two covers?pauses nothing"]);
    expect([...root.querySelectorAll("ul.allneeds a")].map((link) => link.getAttribute("href"))).toEqual([mine.href, "/p/thimble/needs/ASK-2"]);
    expect(window.location.pathname).toBe("/");

    render(null, root);
    window.localStorage.clear();
    render(<View data={glance([productsRow({ asks: [other] })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(NEEDS + " .sech")).toEqual(["▸Needs you · 1 · none pauses work"]);
  });

  it("says in one sentence what holds the work and what is running", () => {
    render(<View data={glance([productsRow()], 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Safe to leave. Nothing is running."]);
    render(<View data={glance([productsRow()], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Safe to leave. Nothing is running."]);
    render(<View data={glance([productsRow()], 3, 2)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Safe to leave. Two agents are running."]);
  });

  it("says no sentence of a Product's work (item 262): only what is loud, in a few words, and how many agents run", () => {
    const owed = { ready: 2, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null };
    const calm = banner({ needs: { open: 1, holding: 0, href: "/p/lantern/needs" } });
    // Features ready with no session at work: Provost starts the next itself. The row says nothing of it, and the headline stays calm.
    render(<View data={glance([productsRow({ banner: calm, work: work({ owed }) }), quill()], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".strip .state.work, .strip .stopmark, .strip .rec")).toBeNull();
    expect(text("h1.verdict")[0]).not.toMatch(/woken|Provost holds/);
    // A row that lists no questions is counted by its own Needs you figure: the Section never says "nothing" over a row that says 1.
    expect(text(NEEDS + " .f")).toEqual(["· 1 · none pauses work"]);

    // Sessions that settle nothing, one after another, are loud: a few words, leading to the figures on its Runs tab.
    const braked = work({ owed: { ...owed, idle_sessions: 3 }, again_at_ms: Date.UTC(2026, 2, 21, 14, 2) });
    render(<View data={glance([productsRow({ banner: calm, work: braked })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".strip .state.work.loud")).toEqual(["the last 3 sessions settled nothing"]);
    expect(root.querySelector(".state.work.loud a")?.getAttribute("href")).toBe("/p/lantern?tab=runs#work");
    // A machine not heard from, and landed work that would not push, are the other two.
    const far = work({ machine: { name: "atlas", here: false, state: "lost" } as never, not_pushed: { branch: "main", reason: "rejected" } as never });
    render(<View data={glance([productsRow({ banner: calm, work: far })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".strip .state.work.loud")).toEqual(["machine atlas not heard from · landed work is not on the remote"]);

    // An ask of the Product that holds work is counted as before.
    render(<View data={glance([productsRow({ work: work({ owed: { ...owed, ready: 0, his: 1 } }) })], 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Safe to leave. Nothing is running."]);
    expect(text(NEEDS + " .f")).toEqual(["· 2 · 1 pauses work"]);

    // Work that goes, work he paused himself, and a Product with nothing to say: a figure, the mark, and nothing.
    const held = banner({ needs: calm.needs, product: { ...calm.product, paused: true }, stopped: { what: "paused", thing: null, since_ms: Date.UTC(2026, 2, 21, 14, 2) } });
    render(<View data={glance([productsRow({ banner: calm, work: work({ running: 2 }), running: 2 }), productsRow({ id: "b", banner: held, work: work({ hold: "paused" }) }), productsRow({ id: "c", banner: calm, work: work() })], 0, 2)} route={parse("/", "")} again={() => {}} />, root);
    const strips = [...root.querySelectorAll(".rows > .strip")];
    expect(strips.map((strip) => [...strip.querySelectorAll(".ql a.running")].map((e) => e.textContent?.trim()))).toEqual([["2 running"], [], []]);
    expect(strips.map((strip) => [...strip.querySelectorAll(".m.need .stopmark")].map((e) => e.textContent))).toEqual([[], ["paused"], []]);
    // The mark is the banner's own: a link to where the work is set going again, the whole of it on hover.
    const mark = strips[1]!.querySelector<HTMLAnchorElement>(".stopmark")!;
    expect(mark.getAttribute("href")).toBe("/p/lantern?tab=runs#work");
    expect(mark.getAttribute("title")).toContain("Paused by you since");
    expect(root.querySelector(".state.work")).toBeNull();
    expect(text("h1.verdict")).toEqual(["Safe to leave. Two agents are running."]);
    expect(root.querySelector("p.lede")).toBeNull();
  });

  it("marks a paused or halted Product from the banner's own hold where the kernel gives no more, and says the runs at work", () => {
    const paused = banner({ product: { id: "lantern", name: "Lantern", href: "/p/lantern", paused: true, halted: false, running: 1 } });
    render(<View data={glance([productsRow({ banner: paused, running: 1 })], 0, 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".strip .m.need .stopmark")).toEqual(["paused"]);
    expect(text(".strip .ql a.running")).toEqual(["1 running"]);
    const halted = banner({ product: { id: "lantern", name: "Lantern", href: "/p/lantern", paused: false, halted: true, running: 0 } });
    render(<View data={glance([productsRow({ banner: halted })], 0, 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".strip .m.need .stopmark")).toEqual(["halted"]);
    expect(root.querySelector(".strip .ql a.running")).toBeNull();
  });

  it("the row's Needs you cell holds three links: the list, what is his to confirm, and the mark where a budget is reached", () => {
    const stopped = banner({ needs: { open: 4, holding: 2, href: "/p/lantern/needs", to_vet: "/p/lantern/brought" }, stopped: { what: "product_cap", thing: { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" }, since_ms: null } });
    render(<View data={glance([productsRow({ banner: stopped, bring: { state: "to_vet", since_ms: 0, href: "/p/lantern/brought" } })], 0)} route={parse("/", "")} again={() => {}} />, root);
    const cell = root.querySelector(".strip .m.need")!;
    expect(cell.tagName).toBe("DIV");
    expect([...cell.querySelectorAll("a")].map((a) => [a.textContent?.trim(), a.getAttribute("href")])).toEqual([
      ["Needs you", "/p/lantern/needs"],
      ["stopped: budget", "/p/lantern/r/REL-2#budget"],
      ["4", "/p/lantern/needs"],
      ["1 to confirm", "/p/lantern/brought"],
      ["2 pause work", "/p/lantern/needs"],
      ["Open the list", "/p/lantern/needs"],
    ]);
    // "1 to confirm" is said once: no second link beside the name repeats it.
    expect(root.querySelector(".strip .bringline")).toBeNull();
    // A record that takes no change is the mark too, told at once; the calm record line is gone from the row.
    const lost = banner({ record: { ...banner().record, state: "cannot_reach" } });
    render(<View data={glance([productsRow({ banner: lost })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".strip .m.need [role=alert] .stopmark")).toEqual(["record: unreachable"]);
    expect(root.querySelector(".strip .rec")).toBeNull();
  });

  it("says what \"~\" means on the \"~\" itself", () => {
    render(<View data={glance([productsRow({ banner: banner({ approx_why: "brought in, not yet confirmed" }) })], 0)} route={parse("/", "")} again={() => {}} />, root);
    const marks = [...root.querySelectorAll(".strip abbr.approx")];
    expect(marks.length).toBeGreaterThan(0);
    for (const mark of marks) expect([mark.getAttribute("title"), mark.getAttribute("aria-label")]).toEqual(["about: brought in, not yet confirmed", "about: brought in, not yet confirmed"]);
  });

  it("draws one row for each Product with the figures it was given, and drawings as SVG", () => {
    render(<View data={glance([productsRow(), quill()], 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text('section.sec[data-section="products"] .sech .f')).toEqual(["· 2"]);
    const rows = [...root.querySelectorAll(".rows > .strip")];
    expect(rows.length).toBe(2);

    const lantern = rows[0]!;
    expect(lantern.querySelector(".name a")?.getAttribute("href")).toBe("/p/lantern");
    expect([...lantern.querySelectorAll(".mh")].map((e) => e.textContent)).toEqual(["Velocity", "Pace", "Estimate for completion", "Needs you"]);
    expect([...lantern.querySelectorAll(".mv")].map((e) => e.textContent)).toEqual(["+0.116\u00a0~", "55 min", "03-26\u00a0~", "2"]);
    expect([...lantern.querySelectorAll(".mw")].map((e) => e.textContent)).toEqual(["behind", "standard 60 min", "due 04-10", "1 pauses work"]);
    expect([...lantern.querySelectorAll(".ms")].map((e) => e.textContent)).toEqual(["convergence −1", "3 Features left", "1 pauses nothing"]);
    expect(lantern.querySelectorAll("svg polyline").length).toBe(1);
    expect(lantern.querySelectorAll("svg rect").length).toBe(4);
    expect([...lantern.querySelectorAll(".need a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/needs", "/p/lantern/needs", "/p/lantern/needs", "/p/lantern/needs"]);
    expect(lantern.querySelector(".need a.op")?.textContent).toBe("Open the list");
    // No line of where its record is stored up to (item 263): that is at the foot of the Menu, inside the Product.
    expect(lantern.querySelector(".rec")).toBeNull();

    const other = rows[1]!;
    expect([...other.querySelectorAll(".mv")].map((e) => e.textContent)).toEqual(["no figures yet", "0"]);
    expect(other.querySelector(".wide .mh")?.textContent).toBe("Velocity · Pace · Estimate for completion");
    expect(other.querySelector(".need .mw")?.textContent).toBe("nothing needs you");
    // A Product with no remote says so in a few quiet words among its row's small links, which lead to where one is
    // attached (its "Remote" part, opened); no line of the record is on the row.
    expect(other.querySelector(".rec")).toBeNull();
    expect(other.querySelector(".ql a.onemachine")?.getAttribute("href")).toBe("/p/quill#remote");
    expect(other.querySelectorAll("svg").length).toBe(0);
  });

  it("writes no style by script: no element of the glance carries a style attribute", () => {
    render(<View data={glance([productsRow(), quill()], 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelectorAll("[style]").length).toBe(0);
  });

  it("shows a Product that is not found on this machine, loud, with why and how it comes back, and takes it off by its typed name", async () => {
    const posted: { address: string; body: unknown }[] = [];
    vi.stubGlobal("fetch", async (address: string, init?: RequestInit) => {
      posted.push({ address, body: JSON.parse(String(init?.body)) });
      return new Response(JSON.stringify({ product: "quill", deleted: true, remote_branch: "left_as_it_is", said: "" }), { status: 200 });
    });
    const again = vi.fn();
    const data = glance([productsRow()], 1);
    data.page.shut = [{ id: "quill", name: "Quill", remote: "/srv/git/quill.git", missing: true, reason: "its record is not on this machine" }];
    render(<View data={data} route={parse("/", "")} again={again} />, root);
    expect(text('section.sec[data-section="products"] .sech .f')).toEqual(["· 2"]);
    expect(text(".strip.shut .name")).toEqual(["Quill"]);
    expect(text(".strip.shut .rec.loud")).toEqual(["Not found: its record is not on this machine."]);
    expect(text(".strip.shut .mw")[0]).toContain("Press Bring in an existing Product and name its remote again: /srv/git/quill.git");
    expect(root.querySelector(".strip.shut a")).toBeNull();

    root.querySelector<HTMLButtonElement>(".strip.shut button.go")?.click();
    await tick();
    const send = root.querySelector<HTMLButtonElement>(".strip.shut form button[type=submit]")!;
    expect(send.disabled).toBe(true);
    const box = root.querySelector<HTMLInputElement>(".strip.shut form input")!;
    box.value = "Quill";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    expect(send.disabled).toBe(false);
    root.querySelector<HTMLFormElement>(".strip.shut form")?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await tick();
    await tick();
    expect(posted).toEqual([{ address: "/api/delete", body: { product: "quill", name: "Quill" } }]);
    expect(again).toHaveBeenCalledTimes(1);
  });
});
