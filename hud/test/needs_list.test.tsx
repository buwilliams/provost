// What needs him, the list: its three Sections on the first tab (the first open, the rest closed until he opens
// them), "Yours to confirm" on a tab of its own and not counted, the tabs in the navigation bar, and a row opening
// its detail.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Banner } from "../src/frame/Banner";
import { page as needsPage } from "../src/pages/Needs";
import { pageFile, parse } from "../src/router";
import { ask, needsRead } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";
import { Whole, expectOneFirst, openSections, sections } from "./draw_support";
import { foldTo, openAll } from "./open_support";

let root: HTMLElement;
beforeEach(() => {
  window.localStorage.clear();
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
/** The page as the frame draws it: the navigation bar its `nav` gives, then its View. */
const Needs = (props: { data: ReturnType<typeof made>; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={needsPage} data={props.data} route={props.route} again={props.again} />;
const at = parse("/p/lantern/needs", "");
const atVet = parse("/p/lantern/needs", "?tab=vet");
const REL3 = { kind: "release", id: "REL-3", name: "Later", href: "/p/lantern/r/REL-3" };

/** Made-up asks: one that holds the work, two that hold nothing up, one parked; and two choices that ran on a default. */
function made() {
  const data = needsRead([
    ask(1, { holds: true, his_alone: true, kind: "dates", gives: "date", question: "When is the second Release due?", thing: REL3 }),
    ask(4, { question: "A key for the made-up mail sender", kind: "secrets", gives: "secret", secret_name: "MAIL_KEY" }),
    ask(5, { question: "A new cost figure", kind: "figure", gives: "figure", thing: null }),
    ask(3, { state: "parked" }),
  ]);
  data.vet = {
    defaults: [ask(2, { question: "Sort by title or by date added?", default: "By date added", ran_on_default: true }), ask(6, { question: "Show the cover?", default: "Yes", ran_on_default: true, thing: null })],
    changes: { not_seen: 3, not_vetted: 5, href: "/p/lantern/changed" },
    variations: [],
    brought: null,
  };
  return data;
}

describe("what needs him: the list", () => {
  it("draws 'Pauses work', 'Pauses nothing' and 'For later', numbered through, on the first tab, with 'Yours to confirm' a tab beside it", async () => {
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    expect(text("section.sec .sech")).toEqual(["▸Pauses work · 1", "▸Pauses nothing · 2", "▸For later · 1"].map((words, i) => (i === 0 ? words.replace("▸", "▾") : words)));
    expect(text("#navbar .tabs a")).toEqual(["Needs you", "Yours to confirm"]);
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern/needs", "/p/lantern/needs?tab=vet"]);
    expect(text("#navbar .tabs a.on")).toEqual(["Needs you"]);
    expect(root.querySelector(".tovet")).toBeNull();
    // No heading and no sentence float over the first Section: the bar and the breadcrumb name the page.
    expect(root.querySelector(".ph")).toBeNull();
    expect(root.querySelector(".seg.tabs")).toBeNull();
    // On arriving the first Section is open and the rest are closed: only its row is drawn.
    expectOneFirst(root);
    expect(sections(root)).toEqual(["pauses-work", "pauses-nothing", "for-later"]);
    expect(openSections(root)).toEqual(["pauses-work"]);
    expect(text("a.nr .n")).toEqual(["1"]);
    await openAll(root);
    expect(text("a.nr .n")).toEqual(["1", "2", "3", "4"]);
    expect(text("a.nr .w > b")).toEqual(["When is the second Release due?", "A key for the made-up mail sender", "A new cost figure", "Question 3?"]);
    expect(root.querySelectorAll("a.nr.hold").length).toBe(1);
    expect(text("section.sec .f.loud")).toEqual(["· 1"]);
    expect(root.querySelector('section.sec[data-section="pauses-work"] .f.loud')).not.toBeNull();
    expect(root.textContent).not.toContain("later step");
  });

  it("a row opens its detail: its link is the row's own address, which is the page of one ask", async () => {
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    await openAll(root);
    expect(hrefs("a.nr")).toEqual(["/p/lantern/needs/ASK-1", "/p/lantern/needs/ASK-4", "/p/lantern/needs/ASK-5", "/p/lantern/needs/ASK-3"]);
    const route = parse("/p/lantern/needs/ASK-1", "");
    expect([route.name, route.product, route.thing]).toEqual(["need", "lantern", "ASK-1"]);
    expect(pageFile(route.name)).toBe("Need");
    expect(parse("/p/lantern/needs/FEA-1", "").name).toBe("notfound");
  });

  it("the tab 'Yours to confirm' draws that list alone under the same head; the line in view is kept by the tabs; an unknown tab opens the first", async () => {
    render(<Needs data={made()} route={atVet} again={() => {}} />, root);
    expect(root.querySelector(".ph")).toBeNull();
    expect(text("#navbar .tabs a.on")).toEqual(["Yours to confirm"]);
    expect(root.querySelectorAll("a.nr").length).toBe(0);
    expect(root.querySelectorAll(".tovet").length).toBe(1);
    // One list: its Section has a header line and no fold.
    expect(sections(root)).toEqual(["yours-to-confirm"]);
    expect([...root.querySelectorAll("section.sec button.secw")].map((b) => b.getAttribute("aria-expanded"))).toEqual(["true"]);
    expectOneFirst(root);
    render(<Needs data={made()} route={parse("/p/lantern/needs", "?v=2&tab=vet")} again={() => {}} />, root);
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern/needs?v=2", "/p/lantern/needs?v=2&tab=vet"]);
    render(<Needs data={made()} route={parse("/p/lantern/needs", "?tab=nothing")} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["Needs you"]);
    await openAll(root);
    expect(root.querySelectorAll("a.nr").length).toBe(4);
  });

  it("says so on the first tab when nothing is in its list, and names the other tab", () => {
    const data = made();
    data.asks = [];
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(text(".needs .fine")).toEqual(["Nothing is in this list. What ran on a default, and what changed, is under Yours to confirm."]);
    expect(hrefs(".needs .fine a")).toEqual(["/p/lantern/needs?tab=vet"]);
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    expect(root.querySelector(".needs .fine")).toBeNull();
  });

  it("lists under 'Yours to confirm' each choice that ran on a default, with its default, and the changes he has not seen", () => {
    render(<Needs data={made()} route={atVet} again={() => {}} />, root);
    expect(text("section.sec .sech")).toEqual(["▾Yours to confirm · 2 choices ran on a default"]);
    expect(text(".vr.pick > b")).toEqual(["ASK-2", "ASK-6"]);
    expect(text(".vr.pick .qn")).toEqual(["Sort by title or by date added?", "Show the cover?"]);
    expect(text(".vr.pick .df")).toEqual(["Default: By date added", "Default: Yes"]);
    expect(text(".vr.pick .fe")).toEqual(["FEA-9", ""]);
    expect(text(".vr.pick .acts button")).toEqual(["Keep", "Keep"]);
    expect(hrefs(".vr.pick .acts a")).toEqual(["/p/lantern/needs/ASK-2", "/p/lantern/needs/ASK-6"]);
    expect(text("a.vr .qn")).toEqual(["3 changes you have not seen"]);
    expect(text("a.vr .df")).toEqual(["5 not confirmed by you"]);
    expect(hrefs("a.vr")).toEqual(["/p/lantern/changed"]);
  });

  it("never counts what is his to confirm: the Sections and the banner's number hold whatever is listed there", async () => {
    const data = made();
    const drawn = async () => {
      render(
        <>
          <Banner banner={data.frame.banner!} zone={data.frame.zone} />
          <Needs data={data} route={at} again={() => {}} />
        </>,
        root,
      );
      await openAll(root);
      return [text("#banner .need .mv")[0], text("#banner .need .mw")[0], text("section.sec .sech").join(" | "), text("a.nr .n").length];
    };
    const vetTab = () => render(<Needs data={data} route={atVet} again={() => {}} />, root);
    data.frame.banner!.needs = { open: 3, holding: 1, href: "/p/lantern/needs" };
    const withVet = await drawn();
    expect(withVet).toEqual(["3", "1 pauses work", "▾Pauses work · 1 | ▾Pauses nothing · 2 | ▾For later · 1", 4]);
    data.vet = { defaults: [], changes: { not_seen: 0, not_vetted: 0, href: "/p/lantern/changed" }, variations: [], brought: null };
    expect(await drawn()).toEqual(withVet);
    vetTab();
    expect(text("section.sec .sech")).toEqual(["▾Yours to confirm · no choice is left to confirm"]);
    expect(text("a.vr .qn")).toEqual(["No change you have not seen"]);
  });

  it("'Keep' marks the choice vetted by him and reads the list again", async () => {
    const calls = kernelOf({ "POST /api/vetted": () => ({ marked: ["ASK-2"], counts: { total: 0, not_seen: 0, not_vetted: 0 }, change: 150 }) });
    const again = vi.fn();
    render(<Needs data={made()} route={atVet} again={again} />, root);
    root.querySelector<HTMLButtonElement>(".vr.pick .acts button")!.click();
    await until("the page reads again", () => again.mock.calls.length === 1);
    expect(calls.map((call) => [call.method, call.path, call.body])).toEqual([["POST", "/api/vetted", { product: "lantern", ask: "ASK-2" }]]);
    expect(calls[0]!.key).toMatch(/[0-9a-f-]{36}/);
    expect(root.querySelector(".err")).toBeNull();
  });

  it("shows a refusal of 'Keep' as the kernel's own words", async () => {
    kernelOf({ "POST /api/vetted": () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } }) });
    render(<Needs data={made()} route={atVet} again={() => {}} />, root);
    root.querySelector<HTMLButtonElement>(".vr.pick .acts button")!.click();
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: This Product can only be read here."]);
  });

  it("a Section he opens stays open on his next visit, and one he closes stays closed", async () => {
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    await foldTo(root, "pauses-nothing", true);
    await foldTo(root, "pauses-work", false);
    expect(openSections(root)).toEqual(["pauses-nothing"]);
    render(null, root);
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    expect(openSections(root)).toEqual(["pauses-nothing"]);
    expect(text("a.nr .n")).toEqual(["2", "3"]);
    expect(root.querySelector('section.sec[data-section="pauses-nothing"] button.secw')?.getAttribute("aria-expanded")).toBe("true");
  });

  it("a group with no row is not drawn, and the first one drawn is the one open", () => {
    const data = made();
    data.asks = data.asks.filter((row) => !(row.state === "open" && row.holds));
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(sections(root)).toEqual(["pauses-nothing", "for-later"]);
    expectOneFirst(root);
    expect(openSections(root)).toEqual(["pauses-nothing"]);
  });

  it("says a record that takes no change in one line at the head of what needs him, with the way to its history; nothing while it is kept", () => {
    const data = made();
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(root.querySelector(".recalert")).toBeNull();
    data.frame.banner!.record = { ...data.frame.banner!.record, state: "cannot_reach", reason: null };
    render(<Needs data={data} route={at} again={() => {}} />, root);
    const alert = root.querySelector(".needs > .recalert");
    expect(alert?.getAttribute("role")).toBe("alert");
    expect(alert?.textContent).toContain("The remote cannot be reached.");
    expect(hrefs(".recalert a")).toEqual(["/p/lantern/history"]);
    expect(alert?.nextElementSibling?.matches("section.sec")).toBe(true);
    data.frame.banner!.record = { ...data.frame.banner!.record, state: "remote_moved" };
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(text(".recalert a")).toEqual(["See both ends and rule which stands"]);
    render(<Needs data={data} route={atVet} again={() => {}} />, root);
    expect(root.querySelector(".recalert")).toBeNull();
  });

  it("draws no style attribute, and an agent's words as text", () => {
    const evil = '<img src=x onerror="window.struck=true"><script>window.struck=true</script>';
    const data = made();
    data.vet.defaults = [ask(2, { question: evil, default: evil, ran_on_default: true })];
    render(<Needs data={data} route={atVet} again={() => {}} />, root);
    expect(root.querySelectorAll("[style], script, img").length).toBe(0);
    expect(text(".vr.pick .qn")).toEqual([evil]);
  });
});
