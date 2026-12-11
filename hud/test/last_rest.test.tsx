// The last pass, the rest of the HUD: a token for a line other than the main one; one rule for a variation with no
// figures of its own; "+ New Release" as it is made; the Product's machines where its cost is shown; a change's link
// that opens what it names; the record's notices and his ruling on the record's line; and the notes (the banner's
// "1 to confirm", the report given again, no empty strip under the page).

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { sectionsOpenHere, titles } from "./open_support";
import type { Banner as BannerData, Tokens as TokensRead } from "../src/api";
import { estimateWords } from "../src/format";
import { Banner } from "../src/frame/Banner";
import { Shell } from "../src/frame/Shell";
import { page as changedPage, opensIt } from "../src/pages/Changed";
import { page as costPage } from "../src/pages/Cost";
import { noFiguresYet } from "../src/pages/Measures";
import { measuresPage } from "./draw_support";
import { atOf, page as reportPage } from "../src/pages/Report";
import { lineChoices, page as tokensPage } from "../src/pages/Tokens";
import { NewThing } from "../src/parts/NewThing";
import { parse } from "../src/router";
import { costRead, estimate, measuresRead, reportRead, token } from "./figures_made_up";
import { LANTERN, PRODUCTS, T0, banner, frame, glance, productsRow, velocity } from "./frame_made_up";
import { kernelOf, until } from "./speak_made_up";
import { changedRead, commit } from "./vet_made_up";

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

const text = (selector: string, within: ParentNode = root) => [...within.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const tick = () => new Promise((done) => setTimeout(done, 0));

/** A Product's variation that has landed no loop of its own, as the kernel's banner gives it. */
function variationBanner(over: Partial<BannerData> = {}): BannerData {
  const b = banner();
  return banner({ velocity: velocity({ value: null, standing: "none" }), pace: { ...b.pace, last: null, loops: [] }, estimate: estimate({ date: null, reason: "no_rate" }), of_line: { n: 2, main: false, letter: "A" }, ...over });
}

describe("a token for a line other than the main one", () => {
  // As the kernel's `tokens` read gives them: each Product's live lines, the main line first.
  const listed: TokensRead = {
    tokens: [],
    lines: [
      { product: "lantern", name: "Lantern", lines: [{ n: 1, main: true, letter: null, of: null, words: null }, { n: 2, main: false, letter: "A", of: { kind: "product", id: "lantern" }, words: "Try it darker." }, { n: 4, main: false, letter: "B", of: { kind: "feature", id: "FEA-9" }, words: null }] },
      { product: "quill", name: "Quill", lines: [{ n: 1, main: true, letter: null, of: null, words: null }] },
    ],
    setup_links: [],
  };
  const TWO = glance([productsRow(), productsRow({ id: "quill", name: "Quill", href: "/p/quill" })], 0);

  it("takes each Product's live lines from the tokens' own read, the main line first, each by the name he knows it by", () => {
    expect(lineChoices(listed).filter((row) => row.product === "lantern")).toEqual([
      { product: "lantern", line: 1, main: true, named: "the main line" },
      { product: "lantern", line: 2, main: false, named: "variation A (line 2)" },
      { product: "lantern", line: 4, main: false, named: "variation B of FEA-9 (line 4)" },
    ]);
    expect(lineChoices({ tokens: [] })).toEqual([]);
  });

  it("reads the lines with the tokens in one read", async () => {
    const calls = kernelOf({ "GET /api/tokens": () => listed, "GET /api/place": () => TWO });
    const data = await tokensPage.read(parse("/tokens", ""));
    expect(calls.map((call) => call.path).sort()).toEqual(["/api/place", "/api/tokens"]);
    expect(data.lines!.length).toBe(4);
  });

  it("says when a setup link was made after the password, and loud when one was used", () => {
    sectionsOpenHere();
    const Tokens = tokensPage.View;
    render(<Tokens data={{ tokens: [], glance: TWO, lines: [], setup_links: [{ made_ms: T0, used_ms: T0 + 60000, good_until_ms: null }, { made_ms: T0 - 3600000, used_ms: null, good_until_ms: null }] }} route={parse("/tokens", "")} again={() => {}} />, root);
    expect(text(".card.setuplinks li")).toEqual(["Made 03-21 12:00: used 03-21 12:01; the password was replaced then.", "Made 03-21 11:00: not used; no longer good."]);
    expect(text(".card.setuplinks li.loud").length).toBe(1);
    render(<Tokens data={{ tokens: [], glance: TWO, lines: [] }} route={parse("/tokens", "")} again={() => {}} />, root);
    expect(root.querySelector(".card.setuplinks")).toBeNull();
  });

  it("offers the Product's lines, sends the one he picks as `line`, and sends none for the main line", async () => {
    sectionsOpenHere();
    const made = { token: token(3, { name: "on A", line: 4 }), secret: "made-up-secret-9" };
    const calls = kernelOf({ "POST /api/token": () => made });
    const Tokens = tokensPage.View;
    render(<Tokens data={{ tokens: [], glance: TWO, lines: lineChoices(listed) }} route={parse("/tokens", "")} again={() => {}} />, root);
    root.querySelector<HTMLButtonElement>(".secr button.make")!.click();
    await tick();
    expect(text("form.tk .h")).toEqual(["For one agent, at one Product, on one line: its main line unless you pick another."]);
    expect(text('select[aria-label="Line"] option')).toEqual(["the main line", "variation A (line 2)", "variation B of FEA-9 (line 4)"]);
    const pick = root.querySelector<HTMLSelectElement>('select[aria-label="Line"]')!;
    pick.value = "4";
    pick.dispatchEvent(new Event("change", { bubbles: true }));
    const name = root.querySelector<HTMLInputElement>('input[aria-label="Name"]')!;
    name.value = "on A";
    name.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    root.querySelector<HTMLFormElement>("form.tk")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the call", () => calls.length === 1);
    expect(calls[0]!.body).toEqual({ act: "make", kind: "agent", product: "lantern", line: 4, name: "on A" });

    // Another Product: its own lines, and the pick falls back to the main line.
    const product = root.querySelector<HTMLSelectElement>('select[aria-label="Product"]')!;
    product.value = "quill";
    product.dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    expect(root.querySelector('select[aria-label="Line"]')).toBeNull();
    expect(text("form.tk dd .q")).toEqual(["the main line; it has no variation now"]);
    name.value = "on Quill";
    name.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    root.querySelector<HTMLFormElement>("form.tk")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the second call", () => calls.length === 2);
    expect(calls[1]!.body).toEqual({ act: "make", kind: "agent", product: "quill", name: "on Quill" });
  });
});

describe("one rule for a variation that has no figures of its own", () => {
  it("the banner's estimate says 'no figures yet' where its Velocity and Pace do, and not on the main line", () => {
    render(<Banner banner={variationBanner()} zone="UTC" />, root);
    expect(text("#banner .m.dim .mv")).toEqual(["no figures yet", "no figures yet", "no figures yet"]);
    render(<Banner banner={banner({ estimate: estimate({ date: null, reason: "no_rate" }) })} zone="UTC" />, root);
    expect(text("#banner .m.dim .mv")).toEqual(["no date at this rate"]);
  });

  it("a reason for no date that this HUD does not know is drawn as no figures, never as a made-up date", () => {
    expect(estimateWords({ ...estimate(), date: null, reason: "something_new" as "ok" })).toEqual({ figure: null, approx: false, words: "no figures yet" });
  });

  it("the measures page says so too, and heads figures the read still carries as the line's it was made from", () => {
    sectionsOpenHere();
    const Measures = measuresPage.View;
    const at = parse("/p/lantern/measures", "?v=2");
    const carried = measuresRead({ frame: frame([PRODUCTS, LANTERN], { banner: variationBanner() }) });
    expect(noFiguresYet(carried)).toEqual({ line: "variation A", others: true });
    render(<Measures data={carried} route={at} again={() => {}} />, root);
    expect(text("p.nofigures")).toEqual(["No figures yet for variation A: it has landed no loop of its own since it began. What is below is the line it was made from, not variation A."]);
    expect(titles(root)).toEqual(["Velocity · of the line it was made from"]);

    const emptied = measuresRead({ frame: carried.frame, velocities: [velocity({ value: null, standing: "none" })], trend: [], pace: { ...banner().pace, last: null, loops: [] }, estimate: estimate({ date: null, reason: "no_rate" }) });
    expect(noFiguresYet(emptied)).toEqual({ line: "variation A", others: false });
    render(<Measures data={emptied} route={at} again={() => {}} />, root);
    expect(text("p.nofigures")).toEqual(["No figures yet for variation A: it has landed no loop of its own since it began."]);
    expect(titles(root)).toEqual(["Velocity"]);
    expect(root.querySelector('section.sec[data-section="velocity"] .f')?.textContent).toContain("no figures yet");

    // The main line, and a variation with figures of its own, are left as they are.
    expect(noFiguresYet(measuresRead())).toBeNull();
    expect(noFiguresYet(measuresRead({ frame: frame([PRODUCTS, LANTERN], { banner: banner({ of_line: { n: 2, main: false, letter: "A" } }) }) }))).toBeNull();
  });
});

describe("'+ New Release', as it is made", () => {
  it("says the Release starts undated and with no cap, and where the date and cap are set", () => {
    render(<NewThing product="lantern" productName="Lantern" kind="release" close={() => {}} made={() => {}} />, root);
    expect(text("p.then")).toEqual([
      "It is numbered and joins this list at once. Your words are kept with it, word for word. It starts undated and with no budget: this box sets neither. Provost reads your words and may offer a date or a budget in the Provost Agent, for you to press; or set them yourself in Budget and dates.",
    ]);
    expect(root.querySelector("p.then a")!.getAttribute("href")).toBe("/p/lantern/configure");
    render(<NewThing product="lantern" productName="Lantern" kind="outcome" close={() => {}} made={() => {}} />, root);
    expect(text("p.then")).toEqual(["It is numbered and joins this list at once. Your words are kept with it, word for word."]);
  });
});

describe("the Product's machines, where its cost is shown", () => {
  const Cost = costPage.View;
  // The machines were a tab of the cost figure's page. They are a Section of the Product's Deploy tab now
  // (deploy_tab.test.tsx draws them there); the address is kept and leads to it, and Cost keeps their money in Spent.
  const at = parse("/p/lantern/cost", "?tab=machines");
  it("lists none itself, and goes to the Deploy tab from the address the machines had", async () => {
    sectionsOpenHere();
    window.history.replaceState(null, "", "/p/lantern/cost?tab=machines");
    render(<Cost data={costRead({ machines: [{ name: "build-1", what: "builds and runs the full check", hour_cents: 42, from_ms: null, to_ms: null, cents: 252, claimed: true }] })} route={at} again={() => {}} />, root);
    await vi.waitFor(() => expect(window.location.pathname + window.location.search + window.location.hash).toBe("/p/lantern?tab=deploy#machines"));
    expect(titles(root)).toEqual([]);
    expect(root.querySelector("table.pmach")).toBeNull();
    window.history.replaceState(null, "", "/");
    expect(costPage.nav!(costRead({ machines: [] }), at)!.tabs.map((tab) => tab.label)).toEqual(["Last figure", "What it comes to", "Budgets"]);
    // What they cost is still said here: hosting, in what it comes to.
    render(<Cost data={costRead()} route={parse("/p/lantern/cost", "?tab=comes")} again={() => {}} />, root);
    expect(root.querySelector("dd.since")!.textContent).toContain("hosting $6.00");
  });
});

describe("a change's link opens what it names", () => {
  it("a thing whose address is the Product's, not its own, is named and not linked", () => {
    expect(opensIt({ id: "TSK-16", href: "/p/lantern/t/TSK-16?v=6" })).toBe(true);
    expect(opensIt({ id: "TSK-16", href: "/p/lantern" })).toBe(false);
    expect(opensIt({ id: "TSK-1", href: "/p/lantern/t/TSK-16" })).toBe(false);
    const Changed = changedPage.View;
    const row = commit("4f2a91c07b3e", {
      tasks: [{ kind: "task", id: "TSK-16", name: "Stand-in work", href: "/p/lantern" }],
      features: [{ kind: "feature", id: "FEA-8", name: "Comments on a shared book", href: "/p/lantern/f/FEA-8" }],
    });
    render(<Changed data={changedRead([row], [])} route={parse("/p/lantern/changed", "")} again={() => {}} />, root);
    const ids = root.querySelector('li[data-change="' + row.id + '"] .t > .ids')!;
    expect([...ids.querySelectorAll("a")].map((a) => [a.textContent?.trim(), a.getAttribute("href")])).toEqual([["FEA-8", "/p/lantern/f/FEA-8"]]);
    expect(text(".nolink", ids)).toEqual(["TSK-16"]);
    expect(ids.querySelector(".nolink")!.getAttribute("title")).toContain("not on the line in view");
  });
});

describe("the record, with no line under the banner (item 263)", () => {
  it("when the branch was moved by another hand, the banner's mark says so and leads to history, where both ends are shown and he rules", () => {
    const moved = { ...banner().record, state: "remote_moved" as const, read_only: true, reason: "the remote is at 4f2a91c, this machine pushed 9b1d3e5" };
    render(<Banner banner={banner({ record: moved })} zone="UTC" />, root);
    expect(root.querySelector("#banner .rec")).toBeNull();
    const mark = root.querySelector("#banner .m.need .stopmark")!;
    expect([mark.textContent?.trim(), mark.getAttribute("href")]).toEqual(["record: moved", "/p/lantern/history#record"]);
    expect(mark.getAttribute("title")).toContain("The record on the remote moved on without this machine.");
    expect(mark.getAttribute("title")).toContain("See both ends and rule which stands.");
    render(<Banner banner={banner()} zone="UTC" />, root);
    expect(root.querySelector("#banner .stopmark")).toBeNull();
  });

  it("says why the figures carry ~ on the ~ itself while what they rest on is not confirmed, and that it is an estimate otherwise", () => {
    render(<Banner banner={banner({ approx_why: "brought in, not yet confirmed" })} zone="UTC" />, root);
    expect(root.querySelector("#banner .rec, #banner .why")).toBeNull();
    const first = root.querySelector("#banner abbr.approx")!;
    expect([first.textContent, first.getAttribute("title"), first.getAttribute("aria-label")]).toEqual(["~", "about: brought in, not yet confirmed", "about: brought in, not yet confirmed"]);
    render(<Banner banner={banner()} zone="UTC" />, root);
    expect(root.querySelector("#banner abbr.approx")!.getAttribute("title")).toBe("about: an estimate");
  });
});

describe("the notes", () => {
  it("the banner's Needs you says '1 to confirm' first, so it is never the part cut off", () => {
    render(<Banner banner={banner({ needs: { open: 1, holding: 0, href: "/p/lantern/needs", to_vet: "/p/lantern/brought" } })} zone="UTC" />, root);
    expect(text("#banner .m.need .mw")).toEqual(["1 to confirm · none pauses work"]);
    // It is a link of its own, to what Provost made of the Product; the words beside it open the list.
    expect([...root.querySelectorAll("#banner .m.need .mw a")].map((a) => [a.textContent?.trim(), a.getAttribute("href"), a.getAttribute("title")])).toEqual([
      ["1 to confirm", "/p/lantern/brought", "Confirm what Provost made of Lantern"],
      ["none pauses work", "/p/lantern?tab=needs", "none pauses work"],
    ]);
    render(<Banner banner={banner({ needs: { open: 0, holding: 0, href: "/p/lantern/needs", to_vet: "/p/lantern/brought" } })} zone="UTC" />, root);
    expect(text("#banner .m.need .mw")).toEqual(["1 to confirm"]);
  });

  it("the frame has no empty strip under the page", () => {
    render(
      <Shell frame={null} live out={null} into={null}>
        <p>page</p>
      </Shell>,
      root,
    );
    expect(root.querySelector("footer")).toBeNull();
  });

  it("the report can be given again as it was: its address carries the change, and the read asks the kernel at it", async () => {
    sectionsOpenHere();
    expect([atOf("/p/lantern/report"), atOf("/p/lantern/report?at=142"), atOf("/p/lantern/report?at=x")]).toEqual([null, 142, null]);
    const calls = kernelOf({ "GET /api/report": () => reportRead() });
    await reportPage.read(parse("/p/lantern/report", "?at=120"));
    await reportPage.read(parse("/p/lantern/report", ""));
    expect(calls.map((call) => call.query.toString())).toEqual(["product=lantern&at=120", "product=lantern"]);

    const Report = reportPage.View;
    const now = reportRead();
    render(<Report data={now} route={parse("/p/lantern/report", "")} again={() => {}} />, root);
    expect(text("dd.record")[0]).toContain("at change " + now.change + ". No copy of a report is kept: the record keeps every fact behind it, so this address gives it again as it was.");
    expect(root.querySelector("dd.record a.again")!.getAttribute("href")).toBe("/p/lantern/report?at=" + now.change);
    expect(root.querySelector("dd.record a.now")).toBeNull();
    render(<Report data={reportRead({ change: 120 })} route={parse("/p/lantern/report", "?at=120")} again={() => {}} />, root);
    expect(text("dd.record")[0]).toContain("This is an earlier report. The report as it stands now");
    expect(root.querySelector("dd.record a.now")!.getAttribute("href")).toBe("/p/lantern/report");
  });
});
