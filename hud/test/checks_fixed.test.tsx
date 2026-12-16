// What three checks of items 262 and 263 found, each with the test that holds its fix:
// sections remaining visible and drafts surviving a refresh,
// the breadcrumb for a variation that was set aside; the heading "Needs you" beside the mark; a thing with no document;
// what is his to confirm on the list Needs you opens; nothing floating over What changed; whose budget the
// Product's "Budget" names; a parked Feature said where he arrives; and "~" with its meaning wherever it is drawn.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ReleaseRow } from "../src/api";
import { Mark } from "../src/frame/Mark";
import { TopBar } from "../src/frame/TopBar";
import { placeKey } from "../src/frame/page";
import { page as changedPage } from "../src/pages/Changed";
import { page as featurePage } from "../src/pages/Feature";
import { needsPage } from "./draw_support";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { loudWords, page as productsPage } from "../src/pages/Products";
import { page as releasePage } from "../src/pages/Release";
import { approxWords, tilded } from "../src/parts/Approx";
import { budgetFact, reached } from "../src/parts/Budget";
import { DocSection } from "../src/parts/Doc";
import { docName, docsFact } from "../src/parts/Docs";
import { workDot, workFact, workLoud } from "../src/parts/work";
import { parse } from "../src/router";
import { Whole, expectSectionsVisible, sections } from "./draw_support";
import { LANTERN, PRODUCTS, banner, frame, glance, productsRow } from "./frame_made_up";
import { LANTERN_THING, mainLine, variation } from "./lines_made_up";
import { check, doc, feature, featurePlace, needsRead, outcomePlace, productPlace, release, releasePlace } from "./pages_made_up";
import { work } from "./runs_made_up";
import { kernelOf, until } from "./speak_made_up";
import { BEHIND, changedRead, commit } from "./vet_made_up";

let root: HTMLElement;
const nothing = () => {};
const clean = (words: string | null | undefined) => (words ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));

beforeEach(() => {
  window.localStorage.clear();
  window.history.replaceState(null, "", "/p/lantern");
  root = document.createElement("div");
  document.body.appendChild(root);
});

afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

describe("visible sections when moving between two things of one level", () => {
  /** The page as the frame mounts it: kept by `placeKey`, so another thing is another drawing. */
  const at = (data: ReturnType<typeof featurePlace>, path: string, search = "") => {
    const route = parse(path, search);
    render(<featurePage.View key={placeKey(route)} data={data} route={route} again={nothing} />, root);
  };
  const parked = () => featurePlace({ thing: feature(12, { status: "parked" }) });
  const plain = () => featurePlace({ thing: feature(8), checks: [check(1)] });

  it("another thing, or another line, is another drawing; a tab, an open change or a '#…' of the same place is not", () => {
    const key = (path: string, search = "") => placeKey(parse(path, search));
    expect(key("/p/lantern/variations", "?of=FEA-8")).not.toBe(key("/p/lantern/variations", "?of=OUT-2"));
    expect(key("/p/lantern/variations", "?of=FEA-8")).toBe(key("/p/lantern/variations", "?of=FEA-8&put=4"));
    expect(key("/p/lantern/f/FEA-8")).not.toBe(key("/p/lantern/f/FEA-12"));
    expect(key("/p/lantern")).not.toBe(key("/p/quill"));
    expect(key("/p/lantern")).not.toBe(key("/p/lantern", "?v=4"));
    expect(key("/p/lantern/f/FEA-8", "?tab=runs")).toBe(key("/p/lantern/f/FEA-8"));
    expect(key("/p/lantern/changed", "?tab=product&change=c-1")).toBe(key("/p/lantern/changed"));
    expect(key("/p/lantern", "?v=4&tab=runs")).toBe(key("/p/lantern", "?v=4"));
  });

  it("from a parked Feature to another, with nothing drawn away between: the first Section of the second is the one open", () => {
    at(parked(), "/p/lantern/f/FEA-12");
    expect(sections(root)).toEqual(["parked","checks","document"]);
    // The link is followed while the page stands: no `render(null)` between, as in the app.
    at(plain(), "/p/lantern/f/FEA-8");
    expect(sections(root)).toEqual(["checks", "document"]);
    expectSectionsVisible(root);
    // And back: one open, the parked one, not two.
    at(parked(), "/p/lantern/f/FEA-12");
    expect(sections(root)).toEqual(["parked","checks","document"]);
    expectSectionsVisible(root);
  });

  it("Budget and dates stays reachable from Settings without repeating the list of Releases", () => {
    window.localStorage.setItem("provost.section.product.budget", "closed");
    const draw = (path: string) => {
      const route = parse(path, "?tab=settings");
      render(<productPage.View key={placeKey(route)} data={productPlace()} route={route} again={nothing} />, root);
    };
    draw("/p/lantern");
    expect(root.querySelector(".settingsGrid a[href$='?tab=budget']")?.textContent).toBe("Budget and dates");
    expect(sections(root)).not.toContain("budget");
    window.history.replaceState(null, "", "/p/quill");
    draw("/p/quill");
    expect(root.querySelector(".settingsGrid a[href$='?tab=budget']")?.textContent).toBe("Budget and dates");
    expect(sections(root)).not.toContain("budget");
    expect(window.localStorage.getItem("provost.section.product.budget")).toBe("closed");
  });

  it("the same thing read again (after a change of his) keeps what he has open", async () => {
    at(plain(), "/p/lantern/f/FEA-8");

    await vi.waitFor(() => expect(sections(root)).toEqual(["checks", "document"]));
    at(plain(), "/p/lantern/f/FEA-8", "?tab=feature");
    expect(sections(root)).toEqual(["checks", "document"]);
  });
});

describe("documents stay editable", () => {
  it("preserves the draft on refresh without a section toggle", async () => {
    kernelOf({ "GET /api/spec/read": () => ({ doc: { ...doc("vision.md"), revision: 1 }, text: "As it stood.\n" }) });
    const draw = () => render(<DocSection page="made-up" name="vision" title="Vision" product="lantern" doc={{ ...doc("vision.md"), revision: 1 }} line={null} zone="UTC" edit again={nothing} />, root);
    draw();
    await until("the text", () => root.querySelector(".doc.md") !== null);
    root.querySelector<HTMLButtonElement>("button.docedit")!.click();
    await until("the box", () => root.querySelector("textarea.ta.doc") !== null);
    const box = root.querySelector<HTMLTextAreaElement>("textarea.ta.doc")!;
    box.value = "As he wants it.";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await until("his text", () => root.querySelector<HTMLTextAreaElement>("textarea.ta.doc")!.value === "As he wants it.");
    draw();
    expectSectionsVisible(root);
    expect(root.querySelector<HTMLTextAreaElement>("textarea.ta.doc")!.value).toBe("As he wants it.");
  });
});

describe("a thing with no document is not a blank screen", () => {
  it("an Outcome with no document and no variation: one Section, open, saying none is written yet", () => {
    render(<Whole def={outcomePage} data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "")} again={nothing} />, root);
    expect(sections(root)).toEqual(["document"]);
    expect(sections(root)).toEqual(["document"]);
    expect(text("section.sec .sech")).toEqual(["Specification · none written yet"]);
    expect(text("section.sec .secb")).toEqual(["No document is written for it yet."]);
    expectSectionsVisible(root);
  });

  it("the Outcome says where it stands in short words over its title, and no line under it", () => {
    render(<Whole def={outcomePage} data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "")} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual(["not achieved yet · no acceptance test yet"]);
    expect(root.querySelector(".hd p.one")).toBeNull();
  });
});

describe("the breadcrumb for a variation that is no longer live", () => {
  async function menu(selected: boolean) {
    const main = mainLine("/p/lantern", { in_view: !selected });
    const kept = variation(2, "A", LANTERN_THING, "Fold each list", { state: "set_aside", in_view: selected });
    const current = selected ? kept : main;
    const at = frame([PRODUCTS, LANTERN], { line: current.n, in_view: current });
    const route = parse("/p/lantern", selected ? "?v=2" : "");
    render(<TopBar live frame={at} route={route} lines={{ lines: [main, kept], of: null }} />, root);
    root.querySelector<HTMLElement>('.jump summary[aria-label="Jump from Lantern"]')!.click();
    await vi.waitFor(() => expect(root.querySelector(".jumpPanel")).not.toBeNull());
  }

  it("identifies a set-aside line opened directly and lets you return to main", async () => {
    await menu(true);
    expect(text(".jump .nearby a[aria-current]")).toEqual(["Variation A, set aside"]);
    expect(root.querySelector('.jump .nearby a[href="/p/lantern"]')?.textContent).toBe("Main line");
    expect(root.querySelector('.jumpPanel a[href="/p/lantern/variations?v=2"]')?.textContent).toBe("Variations");
  });

  it("keeps inactive lines out of the switcher while the full table is reachable", async () => {
    await menu(false);
    expect(root.querySelector('.jump .nearby a[href="/p/lantern?v=2"]')).toBeNull();
    expect(root.querySelector('.jumpPanel a[href="/p/lantern/variations"]')?.textContent).toBe("Variations");
  });
});

describe("the mark beside the heading 'Needs you'", () => {
  it("is drawn as its lead ('stopped: ') and its word, so a narrow cell can show the word alone; the whole is its hover", () => {
    render(<Mark banner={banner({ stopped: { what: "product_cap", thing: null, since_ms: null } })} zone="UTC" />, root);
    const mark = root.querySelector("a.stopmark")!;
    expect(mark.textContent).toBe("stopped: budget");
    expect(text("a.stopmark .pre")).toEqual(["stopped:"]);
    expect(mark.getAttribute("aria-label")).toMatch(/^stopped: budget\. Stopped: the budget/);
    expect(mark.classList.contains("long")).toBe(false);
    render(null, root);
    // A long one gives up its lead sooner.
    render(<Mark banner={banner({ stopped: { what: "stretch_limit", thing: null, since_ms: null } })} zone="UTC" />, root);
    expect(root.querySelector("a.stopmark")!.classList.contains("long")).toBe(true);
    render(null, root);
    // One word has no lead.
    render(<Mark banner={banner({ stopped: { what: "paused", thing: null, since_ms: null } })} zone="UTC" />, root);
    expect(root.querySelector("a.stopmark .pre")).toBeNull();
    expect(root.querySelector("a.stopmark")!.textContent).toBe("paused");
  });

  it("a record's hover is whole sentences: one that ends on a commit's name is closed before the next begins", () => {
    const record = { ...banner().record, state: "remote_moved" as const, read_only: true, reason: "this machine pushed 9b1d3e5a" };
    render(<Mark banner={banner({ record })} zone="UTC" />, root);
    const title = root.querySelector("a.stopmark")!.getAttribute("title")!;
    expect(title).toContain("this machine pushed 9b1d3e5a. See both ends and rule which stands.");
    expect(title).not.toContain("9b1d3e5a See");
  });
});

describe("what is his to confirm is on the list that Needs you opens", () => {
  const brought = () => {
    const data = needsRead([]);
    data.vet = { ...data.vet, brought: { href: "/p/lantern/brought" } } as typeof data.vet;
    return data;
  };

  it("with no ask open, the list is not 'Nothing is in this list': it holds the one thing to confirm, open", () => {
    render(<needsPage.View data={brought()} route={parse("/p/lantern/needs", "")} again={nothing} />, root);
    expect(root.querySelector("p.fine.none")).toBeNull();
    expect(text("td[data-name=Question]")).toEqual(["Confirm what Provost made of Lantern"]);
    expect(text("td[data-name=Impact]")).toEqual(["To confirm"]);
    expect(root.querySelector("td[data-name=Question] a")?.getAttribute("href")).toBe("/p/lantern/brought");
    render(<needsPage.View data={needsRead([])} route={parse("/p/lantern", "?tab=needs")} again={nothing} />, root);
    expect(root.querySelector("p.fine.none")).not.toBeNull();
    expect(root.querySelector("table.requests")).toBeNull();
  });
});

describe("What changed", () => {
  it("Change details has a page header and shows what DEV serves within the list", () => {
    render(<Whole def={changedPage} data={changedRead([commit("aaa")], [], { dev: BEHIND })} route={parse("/p/lantern/changed", "")} again={nothing} />, root);
    expect([...root.children].map((e) => e.id || e.tagName.toLowerCase() + "." + e.className.split(" ")[0])).toEqual(["navbar", "div.overviewHead", "section.sec"]);
    expect(root.querySelector("section.sec .secb .devline")).not.toBeNull();
    expect(root.querySelectorAll(".devline").length).toBe(1);
  });
});

describe("whose budget the Product's 'Budget' names", () => {
  const rel = (n: number, over: Partial<ReleaseRow>) => release(n, over);
  const own = (cap: number | null) => ({ name: "Lantern", cap: cap === null ? null : ({ cap_cents: cap, room_cents: cap - 60375, nearest: true } as never), spent_cents: 60375 });

  it("a Release's budget is named by the Release, never as if it were the Product's own; the one reached comes first", () => {
    const rows = [rel(2, { current: true, cap_cents: 100000, spent_whole_cents: 60375 }), rel(3, { cap_cents: 50000, spent_whole_cents: 60375 })];
    expect(budgetFact(own(null), rows)).toEqual({ fact: "REL-3: $603.75 spent of $500.00", loud: true });
    expect(budgetFact(own(null), [rows[0]!])).toEqual({ fact: "REL-2: $603.75 spent of $1,000.00", loud: false });
    // The Product's own, where it has one, is said bare: it is the Product's.
    expect(budgetFact(own(300000), rows).fact).toBe("$603.75 spent of $3,000.00");
    expect(budgetFact(own(null), [])).toEqual({ fact: "no budget", loud: false });
    expect(reached(rows[1]!)).toBe(true);
    expect(reached(rows[0]!)).toBe(false);
    expect(reached(rel(4, { state: "met", cap_cents: 100, spent_whole_cents: 200 }))).toBe(false);
  });

  it("the row whose budget is reached is the one marked, and each row says how much of it is done", () => {
    const releases = [rel(2, { current: true, cap_cents: 100000, spent_whole_cents: 60375 }), rel(3, { cap_cents: 50000, spent_whole_cents: 60375, features_done: 1, features_total: 2 })];
    render(<productPage.View data={productPlace({ releases })} route={parse("/p/lantern", "?tab=releases")} again={nothing} />, root);
    expect(text('td[data-name="State"]')).toEqual(["open", "open · budget reached"]);
    expect(text('td[data-name="Features completed"]')[1]).toContain("1 of 2");
  });

  it("a Release at its budget: the budget is the loud part of its fact, and its dates beside it stay quiet", () => {
    const data = releasePlace();
    data.page.thing = { ...data.page.thing, cap_cents: 50000, spent_whole_cents: 60375 };
    render(<releasePage.View data={data} route={parse("/p/lantern/r/REL-2", "")} again={nothing} />, root);
    const fact = root.querySelector("section.sec#budget .sech .f")!;
    expect(fact.classList.contains("loud")).toBe(false);
    expect(clean(fact.querySelector(".loudpart")!.textContent)).toBe("$603.75 spent of $500.00, reached");
    expect(clean(fact.textContent)).toMatch(/reached · 2026-03-11 to 03-30$/);
  });
});

describe("a Feature the agents parked is said where he arrives", () => {
  const parked = work({ parked_features: 1, parked: [{ id: "FEA-12", name: "Export a shelf", href: "/p/lantern/f/FEA-12" }] as never });

  it("the Product's Runs tab carries its dot, and the Runs fact counts it; neither is 'loud' work", () => {
    expect(workLoud(parked)).toBe(false);
    expect(workDot(parked)).toBe(true);
    expect(workDot(work())).toBe(false);
    expect(workFact(parked)).toBe("none running · 1 parked");
    render(<Whole def={productPage} data={productPlace({ work: parked })} route={parse("/p/lantern", "")} again={nothing} />, root);
    const runs = [...root.querySelectorAll(".productnav a")].find((a) => clean(a.textContent).startsWith("Runs"))!;
    expect(runs.querySelector(".dot")).toBeNull();
  });

  it("its Products row says how many, as a link to its Runs tab", () => {
    render(<productsPage.View data={glance([productsRow({ work: parked })], 0)} route={parse("/", "")} again={nothing} />, root);
    expect(text(".project .update a[href*=runs]")).toEqual(["1 parked"]);
    expect(root.querySelector(".project .update a[href*=runs]")!.getAttribute("href")).toBe("/p/lantern?tab=runs#work");
    render(null, root);
    render(<productsPage.View data={glance([productsRow()], 0)} route={parse("/", "")} again={nothing} />, root);
    expect(root.querySelector(".project .update a[href*=runs]")).toBeNull();
  });
});

describe("one loud thing for one trouble, on a Products row", () => {
  it("sessions that settled nothing are not said beside the mark that says the work is stopped", () => {
    const idle = work({ owed: { ready: 1, his: 0, stopped: 0, idle_sessions: 3, last_end_ms: null } });
    expect(loudWords(productsRow({ work: idle }))).toEqual([]);
    const stopped = banner({ stopped: { what: "product_cap", thing: null, since_ms: null } });
    render(<productsPage.View data={glance([productsRow({ banner: stopped, work: idle })], 0)} route={parse("/", "")} again={nothing} />, root);
    expect(text(".project .stopmark")).toEqual(["stopped: budget"]);
    expect(root.querySelector(".strip .state.work.loud")).toBeNull();
    // No red lead line over the list either: what needs him is a quiet fact of the second Section.
    expect(root.querySelector("p.lede .a, section.sec .f.loud")).toBeNull();
  });
});

describe("'~' says what it means wherever it is drawn", () => {
  it("a text that carries '~' is drawn with each as the mark that holds its meaning; one with none is left as it is", () => {
    expect(tilded("$699.50")).toBe("$699.50");
    render(<p>{tilded("about $24.00 a month ~ · about $0.03 an hour ~", "a price is an estimate")}</p>, root);
    const marks = [...root.querySelectorAll("abbr.approx")];
    expect(marks.length).toBe(2);
    for (const mark of marks) expect(mark.getAttribute("title")).toBe("about: a price is an estimate");
    expect(clean(root.textContent)).toBe("about $24.00 a month ~ · about $0.03 an hour ~");
    render(null, root);
    render(<p>{tilded("+0.121 ~")}</p>, root);
    expect(root.querySelector("abbr.approx")!.getAttribute("title")).toBe(approxWords());
    expect(root.querySelector("abbr.approx")!.getAttribute("aria-label")).toBe("about: an estimate");
  });

  it("a Release's Velocity, term by term: no '~' is bare", () => {
    render(<releasePage.View data={releasePlace()} route={parse("/p/lantern/r/REL-2", "")} again={nothing} />, root);
    const bare = [...root.querySelectorAll(".facts b")].filter((b) => b.textContent!.includes("~") && b.querySelector("abbr.approx") === null);
    expect(bare).toEqual([]);
    expect(root.querySelectorAll(".facts abbr.approx").length).toBeGreaterThan(0);
  });
});

describe("the names of the other documents", () => {
  it("the way of working is named as that, and a short list is said by its names", () => {
    expect(docName("way/working.md")).toBe("The way of working");
    const ref = (name: string) => ({ ...doc(name) });
    expect(docsFact([])).toBe("none");
    expect(docsFact([ref("way/working.md")])).toBe("The way of working");
    expect(docsFact([ref("way/working.md"), ref("spec.md"), ref("study.md")])).toBe("The way of working, Your spec, The study");
    expect(docsFact([ref("a.md"), ref("b.md"), ref("c.md"), ref("d.md")])).toBe("4");
  });
});
