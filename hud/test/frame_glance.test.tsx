import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as products } from "../src/pages/Products";
import { parse } from "../src/router";
import { ask } from "./pages_made_up";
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
    expect(text("h1.verdict")).toEqual([]);
    expect(root.querySelector("h1.verdict .a")).toBeNull();

    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits", { thrashing: true }) }), thimble({ leaving: { ...leaving("runs_without_limit", { unbounded: true }), href: "/p/thimble/leaving" } })], 0, 2)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Work has no limit set · Thimble Thrashing: Lantern."]);
    // No limit set is said plainly and quietly (a Product may have none); only thrashing alone is loud.
    expect(root.querySelector("h1.verdict .a")).toBeNull();
    expect([...root.querySelectorAll("h1.verdict a")].map((link) => link.getAttribute("href"))).toEqual(["/p/thimble/leaving", "/p/x/leaving"]);
    render(<View data={glance([productsRow({ leaving: leaving("runs_within_limits", { thrashing: true }) })], 0, 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text("h1.verdict")).toEqual(["Agents are thrashing · Lantern"]);
  });

  it("keeps questions on their Product and links straight to the queue",()=>{
    const rows=[productsRow({asks:[ask(1,{holds:true,question:"Which cover?"})]})];
    render(<View data={glance(rows,1)} route={parse("/","")} again={()=>{}}/>,root);
    expect(root.querySelector(NEEDS)).toBeNull();
    expect(root.textContent).not.toContain("Which cover?");
    expect(root.querySelector(".strip .need a.mv")?.getAttribute("href")).toContain("needs");
    expect(root.querySelector("h1.verdict")).toBeNull();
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
