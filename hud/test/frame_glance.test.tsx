import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as products } from "../src/pages/Products";
import { page as uploads } from "../src/pages/Uploads";
import { Uploads } from "../src/frame/Uploads";
import { kernelOf, until } from "./speak_made_up";
import { parse } from "../src/router";
import { crumbsOf } from "../src/frame/crumbs";
import { ask, productPlace, needsRead } from "./pages_made_up";
import { needsPage, Whole } from "./draw_support";
import { page as product } from "../src/pages/Product";
import { banner, glance, productsRow, velocity } from "./frame_made_up";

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
    estimate: {...banner().estimate,date:null,due:null,reason:"no_dated_release",left:0},
    needs: { open: 0, holding: 0, href: "/p/quill/needs" },
    record: { ...banner().record, state: "no_remote", pushed_change: null, pushed_ms: null },
  });
  return productsRow({ id: "quill", name: "Quill", text: null, href: "/p/quill", banner: b, trend: [] });
}

describe("the glance", () => {
  it("keeps personal tasks off Products even with data from an older kernel", () => {
    const data = glance([productsRow()], 0);
    const page = { ...data.page, general: [{ id: 1, action: "Old reminder", assignee: "user", finished_ms: null }] };
    render(<View data={{ ...data, page }} route={parse("/", "")} again={() => {}} />, root);
    expect(root.textContent).not.toMatch(/General Tasks|Old reminder/);
    expect(root.querySelector(".project .need small")?.textContent).toBe("Needs you");
  });

  it("keeps both saved proposals from an older upload in Uploads without adding them to Products", async () => {
    const jobs = [{
      id: "JOB-1", product: null, state: "ready", total: 3, updated_ms: 2, ids: ["a", "b", "c"],
      names: ["book.txt", "notes.md", "index.txt"],
      plans: [
        { id: "PLN-1", name: "Reader", ids: ["a", "b"], product: null, status: "proposed" },
        { id: "PLN-2", name: "Archive", ids: ["b", "c"], product: null, status: "proposed" },
      ],
    }];
    const calls = kernelOf({ "GET /api/sources": () => ({ jobs }) });
    const data = glance([quill()], 0);
    render(<Uploads signedIn><View data={data} route={parse("/", "")} again={() => {}} /></Uploads>, root);
    await until("saved upload", () => !!root.querySelector('.uploadToggle[href="/uploads"]'));
    expect(text(".productList > .project h2")).toEqual(["Quill ›"]);
    expect(root.querySelector(".productList .requestSummary")).toBeNull();
    expect(root.textContent).not.toMatch(/Reader|Archive|Review proposal/);
    render(<Uploads signedIn viewing><uploads.View data={data} route={parse("/uploads", "")} again={() => {}} /></Uploads>, root);
    await until("both saved destinations", () => root.querySelectorAll(".uploadDestination").length === 2);
    expect(text(".uploadDestination b")).toEqual(["Reader", "Archive"]);
    expect([...root.querySelectorAll(".uploadDestination .btn")].map(a => a.getAttribute("href")))
      .toEqual(["/uploads?sources=PLN-1", "/uploads?sources=PLN-2"]);
    expect(calls.every(call => call.method === "GET" && call.query.get("jobs") === "true")).toBe(true);
  });

  it("directs unmatched files to Uploads without adding proposal links to existing Products", async () => {
    const jobs = [{
      id: "JOB-2", product: null, state: "unassigned", ids: ["a", "b"], unassigned: ["b"],
      plans: [{ id: "PLN-3", name: "Quill", ids: ["a"], product: "quill", line: 1, status: "proposed" }],
    }];
    kernelOf({ "GET /api/sources": () => ({ jobs }) });
    render(<Uploads signedIn><View data={glance([quill()], 0)} route={parse("/", "")} again={() => {}} /></Uploads>, root);
    await until("unmatched file", () => !!root.querySelector('.productList > .fine a[href="/uploads"]'));
    expect(text(".productList > .fine")[0]).toContain("One Source needs a Product.");
    expect(root.querySelector('.productList a[href*="PLN-"]')).toBeNull();
    expect(root.textContent).not.toContain("Review proposed changes");
  });

  it("keeps standalone Sources off Products without displacing pagination", () => {
    const rows = Array.from({ length: 26 }, (_, i) => productsRow({ id: "reader-" + i, name: "Reader " + i }));
    render(<View data={glance(rows, 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".sources, .srcComposer")).toBeNull();
    expect(root.querySelector(".rows > .project + .turn span")?.textContent).toBe("1–25 of 26");
    expect(root.querySelectorAll(".project")).toHaveLength(25);
  });

  it.each(["", "?sources=add"])("leaves intake to the Agent before the first Product on /%s", search => {
    render(<View data={glance([], 0)} route={parse("/", search)} again={() => {}} />, root);
    expect(root.querySelector(".sources, .srcComposer")).toBeNull();
    expect(text(".portfolio .tools button")).toEqual(["+ New Product", "Bring in a Product"]);
  });

  it("keeps repeated work off Products, even when there is also a spending warning", () => {
    const leaving = (verdict: "nothing_runs" | "runs_within_limits" | "runs_without_limit" | "waits_on_you", over: { unbounded?: boolean; thrashing?: boolean } = {}) => ({ verdict, unbounded: false, thrashing: false, href: "/p/x/leaving", ...over });
    const thimble = (over: object) => productsRow({ id: "thimble", name: "Thimble", href: "/p/thimble", ...over });
    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits") }), thimble({ leaving: leaving("nothing_runs") })], 0, 2)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual([]);
    expect(root.querySelector("h1.verdict .a")).toBeNull();

    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits", { thrashing: true }) }), thimble({ leaving: { ...leaving("runs_without_limit", { unbounded: true }), href: "/p/thimble/leaving" } })], 0, 2)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Work has no limit set · Thimble"]);
    expect(root.querySelector("h1.verdict .a")).toBeNull();
    expect([...root.querySelectorAll("h1.verdict a")].map((link) => link.getAttribute("href"))).toEqual(["/p/thimble/leaving"]);
    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits", { thrashing: true }) })], 0, 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual([]);
    expect(root.textContent).not.toMatch(/thrashing|repeating work/i);
  });

  it("keeps repeated work with the Agent until a decision is needed", () => {
    const evidence = "/p/lantern?tab=needs&review=runs";
    const needs = { open: 0, holding: 0, href: "/p/lantern/needs", thrashing: evidence };
    const row = productsRow({ banner: banner({ needs }) });
    render(<View data={glance([row], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".project a.need b")).toEqual(["0"]);
    expect(root.querySelector(".project a.need")?.getAttribute("href")).toBe(needs.href);
    expect(root.textContent).not.toMatch(/thrashing|repeating work/i);
    const overview = productPlace();
    overview.frame.banner!.needs = needs;
    render(<Whole def={product} data={overview} route={parse("/p/lantern", "")} />, root);
    expect(root.querySelector(".productnav")?.textContent).not.toContain("Needs you (1)");
    expect(root.querySelector(".requestSummary")).toBeNull();
    overview.frame.banner!.needs = { ...needs, open: 1, holding: 1, to_vet: "/p/lantern/brought" };
    overview.page.work.overview = { action: "needs", text: "Work is waiting for your answer." };
    render(<Whole def={product} data={overview} route={parse("/p/lantern", "")} />, root);
    expect(root.querySelector(".productnav")?.textContent).toContain("Needs you (2)");
    expect(text(".workStatus .btn")).toEqual(["Needs you (2)"]);
    expect(root.querySelector(".requestSummary")).toBeNull();
    const queue = needsRead([]);
    queue.frame.banner!.needs = needs;
    queue.assignments = [{key:"Runs", scope:"Runs", links:[], action:"Review repeated work", assignee:"agent", state:"open", href:evidence}];
    render(<needsPage.View data={queue} route={parse("/p/lantern","?tab=needs")} again={() => {}} />,root);
    expect(root.textContent).toContain("Nothing pending.");
    render(<Whole def={product} data={{...overview, needs:queue}} route={parse("/p/lantern","?tab=tasks")} />,root);
    expect(text("[data-name=Assignee]")).toEqual(["Agent"]);
    expect(root.querySelector(".assignments tbody a")?.getAttribute("href")).toBe(evidence);
  });

  it("links the exact Runs behind the warning once each and preserves the variation", () => {
    const route = parse("/p/lantern", "?tab=needs&review=runs&v=3");
    const queue = needsRead([]);
    const run = (id: string, at_ms: number) => ({ id, at_ms, href: "/p/lantern/run/" + id + "?v=3" });
    const latest = run("RUN-21", 31000);
    const feature = { id: "FEA-8", name: "Plan a shelf", href: "/p/lantern/f/FEA-8?v=3" };
    queue.thrashing = {
      problem: true, reason: "Two passes left three Tasks open.", cause: "The last attempt timed out.",
      idle_sessions: 2, idle_runs: [latest, { ...run("RUN-20", 29000), result: "Agent stopped responding" }],
      features: [{ feature, open_tasks: 3, recent: [
        { id: "LOOP-3", at_ms: 23000, run: null, made: 2, left: null },
        { id: "LOOP-4", at_ms: 30000, run: latest, made: 3, left: 3 },
      ] }],
    };
    const data = { ...productPlace(), needs: queue };
    const crumbs = crumbsOf(data.frame, route);
    expect(crumbs.map(c => c.label)).toEqual(["Products", "Lantern", "Needs you", "Repeated work"]);
    expect(crumbs[2]?.href).toBe("/p/lantern?tab=needs&v=3");
    render(<Whole def={product} data={data} route={route} />, root);
    expect(text(".finding p")).toEqual([queue.thrashing.reason, queue.thrashing.cause]);
    expect(text(".repeatRuns [data-name=Run]")).toEqual(["RUN-21 ›", "RUN-20 ›", "No Run recorded"]);
    expect(text(".repeatRuns [data-name=Result]")).toEqual(["3 Tasks added · 3 left open", "Agent stopped responding", "2 Tasks added"]);
    expect(root.querySelector(".repeatRuns [data-name=Scope] a")?.getAttribute("href")).toBe(feature.href);
    expect(root.querySelector(".repeatRuns [data-name=Run] a")?.getAttribute("href")).toBe(latest.href);
    expect([...root.querySelectorAll(".repeat .tools a")].map(link => link.getAttribute("href"))).toEqual(["/p/lantern?tab=needs&v=3", "/p/lantern?tab=runs&v=3"]);
    expect(text(".repeat .tools button")).toContain("Ask Provost Agent");
    // Both passes can happen in the same Run. Keep each count and one link to the Feature.
    queue.thrashing.features[0]!.recent[0]!.run = latest;
    render(<Whole def={product} data={data} route={route} />, root);
    expect(root.querySelectorAll(".repeatRuns [data-name=Scope] a")).toHaveLength(1);
    expect(text(".repeatRuns [data-name=Result]")[0]).toEqual("2 Tasks added → 3 Tasks added · 3 left open");
    queue.thrashing = { ...queue.thrashing, problem: false, reason: "No repeated work detected." };
    render(<Whole def={product} data={data} route={route} />, root);
    expect(text(".finding p")).toEqual(["No repeated work detected."]);
    expect(root.querySelector(".repeatRuns")).toBeNull();
  });

  it("keeps questions on their Product and links straight to the queue",()=>{
    const rows=[productsRow({asks:[ask(1,{holds:true,question:"Which cover?"})]})];
    render(<View data={glance(rows,1)} route={parse("/","")} again={()=>{}}/>,root);
    expect(root.querySelector(NEEDS)).toBeNull();
    expect(root.textContent).not.toContain("Which cover?");
    expect(root.querySelector(".project a.need")?.getAttribute("href")).toContain("needs");
    expect(root.querySelector("h1.verdict")).toBeNull();
  });

  it("marks a paused or halted Product from the banner's own hold where the kernel gives no more, and says the runs at work", () => {
    const paused = banner({ product: { id: "lantern", name: "Lantern", href: "/p/lantern", paused: true, halted: false, running: 1 } });
    render(<View data={glance([productsRow({ banner: paused, running: 1 })], 0, 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".project .stopmark")).toEqual(["paused"]);
    expect(root.textContent).not.toContain("1 running");
    const halted = banner({ product: { id: "lantern", name: "Lantern", href: "/p/lantern", paused: false, halted: true, running: 0 } });
    render(<View data={glance([productsRow({ banner: halted })], 0, 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".project .stopmark")).toEqual(["stopped"]);
    expect(root.querySelector(".strip .ql a.running")).toBeNull();
  });

  it("Needs you opens the queue and a budget hold has its own resolution", () => {
    const stopped = banner({ needs: { open: 4, holding: 2, href: "/p/lantern/needs", to_vet: "/p/lantern/brought" }, stopped: { what: "product_cap", thing: { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" }, since_ms: null } });
    render(<View data={glance([productsRow({ banner: stopped, bring: { state: "to_vet", since_ms: 0, href: "/p/lantern/brought" } })], 0)} route={parse("/", "")} again={() => {}} />, root);
    const cell = root.querySelector(".project a.need")!;
    expect(cell.getAttribute("href")).toBe("/p/lantern/needs");
    expect(cell.querySelector("b")?.textContent).toBe("5");
    expect(root.querySelector(".project .stopmark")?.getAttribute("href")).toBe("/p/lantern/r/REL-2#budget");
    // "1 to confirm" is said once: no second link beside the name repeats it.
    expect(root.querySelector(".project .bringline")).toBeNull();
    // A record that takes no change is the mark too, told at once; the calm record line is gone from the row.
    const lost = banner({ record: { ...banner().record, state: "cannot_reach" } });
    render(<View data={glance([productsRow({ banner: lost })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".project [role=alert] .stopmark")).toEqual(["record: unreachable"]);
    expect(root.querySelector(".strip .rec")).toBeNull();
  });

  it("says what \"~\" means on the \"~\" itself", () => {
    render(<View data={glance([productsRow({ banner: banner({ approx_why: "brought in, not yet confirmed" }) })], 0)} route={parse("/", "")} again={() => {}} />, root);
    const marks = [...root.querySelectorAll(".project abbr.approx")];
    expect(marks.length).toBeGreaterThan(0);
    for (const mark of marks) expect([mark.getAttribute("title"), mark.getAttribute("aria-label")]).toEqual(["about: brought in, not yet confirmed", "about: brought in, not yet confirmed"]);
  });

  it("draws one row for each Product with the figures it was given, and drawings as SVG", () => {
    render(<View data={glance([productsRow(), quill()], 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".portfolio h1")).toEqual(["Your Products"]);
    const rows = [...root.querySelectorAll(".rows > .project")];
    expect(rows.length).toBe(2);

    const lantern = rows[0]!;
    expect(lantern.querySelector(".identity")?.getAttribute("href")).toBe("/p/lantern");
    expect([...lantern.querySelectorAll(".metric>small")].map(e=>e.textContent)).toEqual(["Velocity","Pace","Estimate","Needs you"]);
    expect([...lantern.querySelectorAll(".metric>b")].map(e=>e.textContent?.trim())).toEqual(["+0.116 ~ behind","55 min","Mar 26 ~","2"]);
    expect(lantern.textContent).toContain("3 Features left");
    expect(lantern.querySelectorAll("svg polyline").length).toBe(1);
    expect(lantern.querySelectorAll("svg polygon").length).toBe(1);
    expect(lantern.querySelectorAll("svg rect").length).toBe(4);
    expect(lantern.querySelectorAll("a.need")).toHaveLength(1);
    expect(lantern.querySelector("a.need")?.getAttribute("href")).toBe("/p/lantern/needs");
    const other = rows[1]!;
    expect([...other.querySelectorAll(".metric>b")].map(e=>e.textContent?.trim())).toEqual(["—","—","—","0"]);
    expect(other.querySelectorAll("svg")).toHaveLength(0);
    expect(other.querySelectorAll("a")).toHaveLength(5);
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
    expect(text(".portfolio h1")).toEqual(["Your Products"]);
    expect(text(".strip.shut .name")).toEqual(["Quill"]);
    expect(text(".strip.shut .rec.loud")).toEqual(["Not found: its record is not on this machine."]);
    expect(text(".strip.shut .mw")[0]).toContain("Press Bring in a Product and name its remote again: /srv/git/quill.git");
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
