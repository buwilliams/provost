import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { everySectionOpen } from "./open_support";
import { page as costPage } from "../src/pages/Cost";
import { page as measuresPage } from "../src/pages/Measures";
import { page as reportPage, textOf } from "../src/pages/Report";
import { page as tokensPage } from "../src/pages/Tokens";
import { parse } from "../src/router";
import { glance, productsRow, velocity } from "./frame_made_up";
import { costRead, figure, measuresRead, reportRead, token } from "./figures_made_up";

// Whatever the record holds is drawn as text. These words would run, or load, if they were ever drawn as HTML.
const SCRIPT = "<script>window.struck = true</script>";
const IMG = '<img src=x onerror="window.struck = true">';
const EVIL = SCRIPT + IMG;

let root: HTMLElement;
beforeEach(() => {
  everySectionOpen();
  root = document.createElement("div");
  document.body.appendChild(root);
  delete (window as unknown as { struck?: boolean }).struck;
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const nothing = () => {};

/** The words are on the page as they were written, and made no element. */
function drawnAsText(times: number) {
  expect(root.querySelectorAll("script, img, iframe, [onerror]").length).toBe(0);
  expect((window as unknown as { struck?: boolean }).struck).toBeUndefined();
  expect(root.textContent!.split(SCRIPT).length - 1).toBeGreaterThanOrEqual(times);
  expect(root.querySelectorAll("[style]").length).toBe(0);
}

describe("words from the record are drawn as text on the pages of figures", () => {
  it("a part's label, on the cost page", () => {
    const Cost = costPage.View;
    const data = costRead({ figures: [figure(2, { parts: [{ label: EVIL, kind: "model", cents: 100 }] })], caps: [{ release: "REL-2", name: EVIL, cap_cents: 100000, spent_at_start_cents: 0, room_cents: 100, nearest: true }] });
    // The part's label on the first tab, the Release's name among the budgets.
    render(<Cost data={data} route={parse("/p/lantern/cost", "")} again={nothing} />, root);
    drawnAsText(1);
    render(<Cost data={data} route={parse("/p/lantern/cost", "?tab=budgets")} again={nothing} />, root);
    drawnAsText(1);
  });

  it("a token's name and its secret, on the tokens page", async () => {
    vi.stubGlobal("fetch", async () => new Response(JSON.stringify({ token: token(9, { name: EVIL }), secret: EVIL }), { status: 200 }));
    const Tokens = tokensPage.View;
    const data = { tokens: [token(1, { name: EVIL })], glance: glance([productsRow({ name: EVIL })], 0) };
    render(<Tokens data={data} route={parse("/tokens", "")} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>(".secr button.make")!.click();
    await new Promise((done) => setTimeout(done, 0));
    // The name in the list, and the Product's name in the list and in the choice.
    drawnAsText(3);
    const box = root.querySelector<HTMLInputElement>("form.tk input.in")!;
    box.value = "x";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await new Promise((done) => setTimeout(done, 0));
    root.querySelector<HTMLFormElement>("form.tk")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await new Promise((done) => setTimeout(done, 0));
    await new Promise((done) => setTimeout(done, 0));
    expect(root.querySelector("code.secret")?.textContent).toBe(EVIL);
    drawnAsText(5);
  });

  it("a Release's name, on the measures page and in the report and its copied text", () => {
    const Measures = measuresPage.View;
    const named = velocity({ of: { kind: "release", id: "REL-2", name: EVIL } });
    render(<Measures data={measuresRead({ velocities: [velocity(), named], outside: [{ id: "REL-3", name: EVIL, href: "/p/lantern/r/REL-3", features: 2 }] })} route={parse("/p/lantern/measures", "")} again={nothing} />, root);
    // The Release's name in the Velocity table, and among what stands outside the estimate.
    drawnAsText(1);
    render(<Measures data={measuresRead({ velocities: [velocity(), named], outside: [{ id: "REL-3", name: EVIL, href: "/p/lantern/r/REL-3", features: 2 }] })} route={parse("/p/lantern/measures", "?tab=estimate")} again={nothing} />, root);
    drawnAsText(1);
    render(null, root);

    const Report = reportPage.View;
    const data = reportRead({ outside: [{ id: "REL-3", name: EVIL, features: 2 }] });
    data.progress.releases[0]!.name = EVIL;
    render(<Report data={data} route={parse("/p/lantern/report", "")} again={nothing} />, root);
    drawnAsText(2);
    // The copied text is plain text: the words are in it as they were written.
    expect(textOf(data).split(SCRIPT).length - 1).toBe(2);
  });
});
