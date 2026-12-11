// What was done, as Sections (item 262): a run's page and the history. On arriving in a clean browser the first
// Section of each screen is open and the rest are closed; one he opens stays open on his next visit; an address
// ending "#<part>" opens that part. The tabs are in the navigation bar, and nothing floats over the first Section.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { History, RecordSaid } from "../src/api";
import { page as historyPage } from "../src/pages/History";
import { page as runPage } from "../src/pages/Run";
import { page as terminalsPage } from "../src/pages/Terminals";
import { parse } from "../src/router";
import { Whole, expectOneFirst, openSections, sections } from "./draw_support";
import { PRODUCTS, T0, frame } from "./frame_made_up";
import { foldTo } from "./open_support";
import { check, entry, historyRead } from "./pages_made_up";
import { commit, ended, runRead } from "./runs_made_up";

let root: HTMLElement;
beforeEach(() => {
  window.localStorage.clear();
  window.history.replaceState(null, "", "/p/lantern/run/RUN-7");
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const heads = () => text("section.sec .sech");

describe("a run's page, as Sections", () => {
  const data = () => runRead({ commits: [commit(1), commit(2)], checks: [check(8), check(9, { passed: false })] });
  const draw = (query: string) => render(<Whole def={runPage} data={data()} route={parse("/p/lantern/run/RUN-7", query)} />, root);

  it("the Run tab: the run's facts are open, and what it committed, the checks and DEV are closed, each with one short fact", () => {
    draw("");
    expect(text("#navbar .tabs a")).toEqual(["Run", "Package", "Commands"]);
    expect(sections(root)).toEqual(["run", "committed", "checks", "dev"]);
    expectOneFirst(root);
    expect(openSections(root)).toEqual(["run"]);
    expect(heads()).toEqual(["▾The run · started 11:56", "▸What it committed · 2 commits", "▸What the checks said · 1 passed, 1 failed", "▸What DEV serves · not known yet"]);
    // A failed check is said loud in the header line, open or closed.
    expect(text("section.sec .f.loud")).toEqual(["· 1 passed, 1 failed"]);
    expect(root.querySelector("dl.runfacts")).not.toBeNull();
    expect(root.querySelector("table.commits")).toBeNull();
    // The head stands over the Sections and nothing else does: no tabs in the content.
    expect(root.querySelector(".seg.tabs")).toBeNull();
    expect(root.querySelector(".hd")?.nextElementSibling?.matches("section.sec")).toBe(true);
    // Each control is a real button that says whether its Section is open.
    expect([...root.querySelectorAll("section.sec button.secw")].map((button) => button.getAttribute("aria-expanded"))).toEqual(["true", "false", "false", "false"]);
  });

  it("a Section he opens stays open on his next visit, and one he closes stays closed", async () => {
    draw("");
    await foldTo(root, "committed", true);
    expect(root.querySelector("table.commits")).not.toBeNull();
    await foldTo(root, "run", false);
    render(null, root);
    draw("");
    expect(openSections(root)).toEqual(["committed"]);
    expect(root.querySelector("dl.runfacts")).toBeNull();
  });

  it("an address ending in #checks opens that part, whatever is remembered", async () => {
    window.localStorage.setItem("provost.section.run.checks", "closed");
    window.history.replaceState(null, "", "/p/lantern/run/RUN-7#checks");
    draw("");
    await vi.waitFor(() => expect(openSections(root)).toEqual(["run", "checks"]));
    expect(root.querySelector("#checks li")).not.toBeNull();
  });

  it("an ended run's fact says when it ended and what it cost; \"~\" says what it means on itself", () => {
    render(<Whole def={runPage} data={runRead({ run: ended(7, "finished", { cost_cents: 37, cost_counted: false }) })} route={parse("/p/lantern/run/RUN-7", "")} />, root);
    expect(heads()[0]).toMatch(/^▾The run · ended \d\d:\d\d · \$0\.37 ~$/);
    const marks = [...root.querySelectorAll("abbr.approx")];
    expect(marks.length).toBe(2); // in the header line, and beside the figure among the facts
    expect(marks.map((mark) => mark.getAttribute("title"))).toEqual(["about: not counted yet by the agent tool", "about: not counted yet by the agent tool"]);
    expect(marks[0]!.getAttribute("aria-label")).toBe("about: not counted yet by the agent tool");
    // A counted figure carries no mark.
    render(null, root);
    render(<Whole def={runPage} data={runRead({ run: ended(7, "finished", { cost_cents: 37, cost_counted: true }) })} route={parse("/p/lantern/run/RUN-7", "")} />, root);
    expect(root.querySelector("abbr.approx")).toBeNull();
  });

  it("Package is one Section, open; Commands is one live list with a header line and no fold", () => {
    draw("?tab=package");
    expect(sections(root)).toEqual(["package"]);
    expectOneFirst(root);
    expect(openSections(root)).toEqual(["package"]);
    render(null, root);
    draw("?tab=commands");
    expect(sections(root)).toEqual(["commands"]);
    expectOneFirst(root);
    expect(root.querySelector("section.sec button.secw")!.getAttribute("aria-expanded")).toBe("true");
    expect(heads()).toEqual(["▾What it ran · 3 events · live"]);
  });

  it("an old address ending in #told opens Package, in the bar as on the page", () => {
    window.history.replaceState(null, "", "/p/lantern/run/RUN-7#told");
    draw("");
    expect(text("#navbar .tabs a.on")).toEqual(["Package"]);
    expect(sections(root)).toEqual(["package"]);
    expect([...root.querySelectorAll("#navbar .tabs a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/run/RUN-7", "/p/lantern/run/RUN-7?tab=package", "/p/lantern/run/RUN-7?tab=commands"]);
  });
});

describe("history, as Sections", () => {
  const SAID = [{ at_ms: T0, text: "A file was put back from the last commit." }];
  const MOVED: RecordSaid["moved"] = { ours: { change: 212, commit: "9b1d3e5a", at_ms: T0 }, theirs: { change: 210, commit: "4f2a91c0", at_ms: T0 + 60000 }, ours_only: 2, theirs_only: 1 };
  const read = (record?: RecordSaid): History => ({ ...historyRead([entry(142), entry(141)]), ...(record !== undefined ? { record } : {}) });
  const draw = (data: History, query = "") => render(<Whole def={historyPage} data={data} route={parse("/p/lantern/history", query)} />, root);

  it("with nothing about the record to say, History is the one Section, open, under the page's head", () => {
    draw(read());
    expect(text("#navbar .tabs a.on")).toEqual(["History"]);
    expect(sections(root)).toEqual(["history"]);
    expectOneFirst(root);
    expect(heads()).toEqual(["▾History · newest: change 142"]);
    expect(text("table.hist tbody td.id")).toEqual(["142", "141"]);
    expect(root.querySelector(".hd")?.nextElementSibling?.matches("section.sec")).toBe(true);
  });

  it("what Provost noticed is a Section under it, closed until he opens it, and it stays open on his next visit", async () => {
    draw(read({ said: SAID, said_before: 0, moved: null }));
    expect(sections(root)).toEqual(["history", "noticed"]);
    expectOneFirst(root);
    expect(openSections(root)).toEqual(["history"]);
    expect(heads()[1]).toBe("▸What Provost noticed · 1");
    await foldTo(root, "noticed", true);
    expect(text("ul.noticed li")).toEqual(["03-21 12:00 A file was put back from the last commit."]);
    render(null, root);
    draw(read({ said: SAID, said_before: 0, moved: null }));
    expect(openSections(root)).toEqual(["history", "noticed"]);
  });

  it("while the remote stands moved by another hand, the record is the first Section, open and loud, and History is closed under it", () => {
    draw(read({ said: SAID, said_before: 0, moved: MOVED }));
    expect(sections(root)).toEqual(["record", "history", "noticed"]);
    expectOneFirst(root);
    expect(openSections(root)).toEqual(["record"]);
    expect(heads()[0]).toBe("▾The record · moved by another hand");
    expect(root.querySelector('section.sec[data-section="record"] .f.loud')).not.toBeNull();
    expect(root.querySelector("#record .ends")?.getAttribute("role")).toBe("alert");
    expect(text("#record .btns button")).toEqual(["Keep this machine's…", "Keep the remote's…"]);
  });

  it("one thing's history says how many changes, links the whole Product's at the header's right, and draws nothing of the record", () => {
    const data = { ...read({ said: SAID, said_before: 0, moved: MOVED }), frame: frame([PRODUCTS, { stop: "product", id: "lantern", name: "Lantern", href: "/p/lantern" }]) };
    draw(data, "?thing=FEA-8");
    expect(sections(root)).toEqual(["history"]);
    expect(heads()).toEqual(["▾History · 2 changes"]);
    expect(text("section.sec .secr a")).toEqual(["The whole Product's history"]);
    expect(root.querySelector("section.sec .secr a")?.getAttribute("href")).toBe("/p/lantern/history");
  });
});

describe("the open sessions, as one list", () => {
  it("has a header line with no fold, and it is the screen's first", () => {
    render(<terminalsPage.View data={{ frame: frame([PRODUCTS]), runs: [], more: false }} route={parse("/terminals", "")} again={() => {}} />, root);
    expect(sections(root)).toEqual(["sessions"]);
    expectOneFirst(root);
    expect(heads()).toEqual(["▾Open coding agent sessions · none"]);
    expect(root.querySelector("section.sec button.secw")!.getAttribute("aria-expanded")).toBe("true");
    // No bar: this page belongs to no Product and has no tabs.
    expect(terminalsPage.nav).toBeUndefined();
  });
});
