import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as featurePage } from "../src/pages/Feature";
import { page as historyPage } from "../src/pages/History";
import { needsPage } from "./draw_support";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { page as releasePage } from "../src/pages/Release";
import { page as taskPage } from "../src/pages/Task";
import { parse } from "../src/router";

import { ask, check, doc, entry, feature, featurePlace, historyRead, kernel, needsRead, outcome, outcomePlace, productPlace, release, releasePlace, task, taskPlace } from "./pages_made_up";

// Whatever the record holds is drawn as text. These words would run, or load, if they were ever drawn as HTML.
const SCRIPT = "<script>window.struck = true</script>";
const IMG = '<img src=x onerror="window.struck = true">';
const EVIL = SCRIPT + IMG;

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  delete (window as unknown as { struck?: boolean }).struck;
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const tick = () => new Promise((done) => setTimeout(done, 0));
const nothing = () => {};

/** The words are on the page as they were written, and made no element. */
function drawnAsText(times: number) {
  expect(root.querySelectorAll("script, img, iframe, [onerror]").length).toBe(0);
  expect((window as unknown as { struck?: boolean }).struck).toBeUndefined();
  expect(root.textContent!.split(SCRIPT).length - 1).toBeGreaterThanOrEqual(times);
}

describe("words from the record are drawn as text", () => {
  it("a name, at the Product: its own, its text, an Outcome's, a Release's, a Feature's", async () => {
    const data = productPlace({
      thing: { id: "lantern", name: EVIL, text: EVIL, remote: null, main_branch: "main" },
      outcomes: [outcome(1, { name: EVIL })],
      releases: [release(1, { name: EVIL })],
      features: [feature(1, { name: EVIL })],
    });
    // On every tab: its name and its text above the tabs. Then the names the tab lists.
    render(<productPage.View data={data} route={parse("/p/lantern", "")} again={nothing} />, root);
    drawnAsText(2);
    for (const tab of ["outcomes", "releases", "features"]) {
      render(<productPage.View data={data} route={parse("/p/lantern", "?tab=" + tab)} again={nothing} />, root);
      await tick();
      drawnAsText(1);
    }
  });

  it("shows incomplete evidence as unverified even when every Feature is done", () => {
    const data = outcomePlace({
      thing: outcome(2, { test: "none", achieved: false, features_total: 2, features_done: 2 }),
      intent: EVIL,
      acceptance: check(4, { kind: "acceptance", name: EVIL, by: EVIL, passed: false }),
    });
    render(<outcomePage.View data={data} route={parse("/p/lantern/o/OUT-2", "")} again={nothing} />, root);
    expect(root.textContent).toContain("not achieved yet · acceptance unverified");
    expect(root.textContent).not.toContain("undefined");
    expect(root.textContent).not.toContain("0 passed");
    drawnAsText(3);
  });

  it("a name, at the Outcome and the Release", () => {
    render(<outcomePage.View data={outcomePlace({ thing: outcome(2, { name: EVIL }), features: [feature(7, { name: EVIL })] })} route={parse("/p/lantern/o/OUT-2", "?tab=features")} again={nothing} />, root);
    drawnAsText(2);
    render(<releasePage.View data={releasePlace({ thing: release(2, { name: EVIL }), features: [feature(7, { name: EVIL })] })} route={parse("/p/lantern/r/REL-2", "?tab=features")} again={nothing} />, root);
    drawnAsText(2);
  });

  it("a Task's name and result and a check's name, at the Feature", () => {
    const data = featurePlace({
      thing: feature(8, { name: EVIL }),
      outcome: { id: "OUT-2", name: EVIL, href: "/p/lantern/o/OUT-2" },
      release: { id: "REL-2", name: EVIL, href: "/p/lantern/r/REL-2" },
      tasks: [task(6, { name: EVIL, result: EVIL, role: EVIL })],
      checks: [check(5, { name: EVIL, by: EVIL })],
    });
    // Its own name as words; its Outcome's and its Release's on the ids that lead to them. On the Feature tab, the check's name and who ran it.
    render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);
    drawnAsText(3);
    expect([...root.querySelectorAll(".in-of a")].map((a) => a.getAttribute("title"))).toEqual([EVIL, EVIL]);
    // On the Tasks tab, the Task's name and its result.
    render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", "?tab=tasks")} again={nothing} />, root);
    drawnAsText(3);
  });

  it("a Task's name, text and result, at the Task", () => {
    const data = taskPlace({
      thing: { ...task(6, { name: EVIL, result: EVIL }), text: EVIL },
      siblings: [task(6, { name: EVIL, result: EVIL }), task(7, { name: EVIL, result: EVIL })],
    });
    render(<taskPage.View data={data} route={parse("/p/lantern/t/TSK-6", "")} again={nothing} />, root);
    // Its name, what is owed and how it was finished; the Tasks beside it are not drawn at the Task.
    drawnAsText(3);
    expect(root.querySelector("p.asked")?.textContent).toBe(EVIL);
  });

  it("an ask's question and scope in the list", () => {
    const data = needsRead([ask(1, { holds: true, question: EVIL, default: EVIL, means: EVIL, raised_by: EVIL, thing: { kind: "product", id: "lantern", name: EVIL, href: "/p/lantern" } })]);
    render(<needsPage.View data={data} route={parse("/p/lantern/needs", "")} again={nothing} />, root);
    drawnAsText(2);
    expect(root.querySelector("tbody td:nth-child(2) a")?.firstChild?.textContent).toBe(EVIL);
  });

  it("a history row's cause, command, who, and what changed", () => {
    const row = entry(142, { cause: EVIL, command: EVIL, who: { kind: "agent", name: EVIL }, changed: [{ kind: "feature", id: "FEA-8", field: EVIL, from: EVIL, to: EVIL }] });
    render(<historyPage.View data={historyRead([row])} route={parse("/p/lantern/history", "?change=142")} again={nothing} />, root);
    drawnAsText(6);
    expect(root.querySelector("td .cause")?.textContent).toBe(EVIL);
  });

  it("a document is drawn as elements made from its text, never as HTML", async () => {
    const written = "# A heading\n\n" + EVIL + "\n<b>not bold</b>\n";
    vi.stubGlobal("fetch", kernel(() => ({ doc: doc("features/FEA-8.md"), text: written })).fetch);
    render(<featurePage.View data={featurePlace({ doc: doc("features/FEA-8.md") })} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);

    await tick();
    await tick();
    const block = root.querySelector(".doc.md");
    // The heading is a heading; what was written as HTML is the words it was, in a paragraph, and made no element.
    expect([...block!.children].map((child) => child.tagName)).toEqual(["H3", "P"]);
    expect(block!.querySelector("p")!.textContent).toBe(EVIL + "\n<b>not bold</b>");
    expect(block!.querySelectorAll("b, script, img, [onerror]").length).toBe(0);
    drawnAsText(1);
  });
});
