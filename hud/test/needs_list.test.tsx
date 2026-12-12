// What needs him, the list, as the Product's tab "Needs you" draws it (item 273): its three Sections (the first
// open, the rest closed until he opens them), "Decisions and variations" a Section at the foot, folded and not counted, and
// a row opening its detail. The tab in the Product's bar is in level_tabs.test.tsx.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Banner } from "../src/frame/Banner";
import { needsPage } from "./draw_support";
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
/** The tab's body, as the Product draws it under its bar. */
const Needs = (props: { data: ReturnType<typeof made>; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={needsPage} data={props.data} route={props.route} again={props.again} />;
const at = parse("/p/lantern/needs", "");
const VET = "yours-to-confirm";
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
  it("keeps what he dismissed in a group of its own, after the others and folded, each row opening its question (items 276, 277)", async () => {
    const data = made();
    data.asks.push(ask(7, { state: "dismissed", holds: true, question: "Which of two layouts?" }));
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(text("section.sec .sech")).toEqual(["▸For later · 1", "▸Dismissed · 1", "▸Decisions and variations · 2 choices ran on a default"]);
    // Dismissed, it is never drawn as pausing work, wherever it was raised.
    const data2 = made();
    data2.asks = [ask(7, { state: "dismissed", holds: true, question: "Which of two layouts?" })];
    render(null, root);
    render(<Needs data={data2} route={at} again={() => {}} />, root);
    expect(text("section.sec .sech")[0]).toBe("▾Dismissed · 1");
    expect(hrefs("a.nr")).toEqual(["/p/lantern/needs/ASK-7"]);
    expect(root.querySelector("a.nr.hold")).toBeNull();
    // With nothing waiting, the list says so above it.
    expect(text(".needs .fine.none").length).toBe(1);
  });

  it("leads with blocking work, keeps deferred answers separate and filters by impact",async()=>{
    render(<Needs data={made()} route={at} again={()=>{}}/>,root);
    expect(text("tbody td:first-child")).toEqual(["ASK-1","ASK-4","ASK-5"]);
    expect(text("tbody td:last-child")).toEqual(["Holding up work","Can wait","Can wait"]);
    expect(sections(root)).toEqual(["for-later",VET]);
    const input=root.querySelector<HTMLInputElement>('input[aria-label$=Impact]')!;
    input.value="Can wait";input.dispatchEvent(new Event("input",{bubbles:true}));
    await Promise.resolve();
    expect(text("tbody td:first-child")).toEqual(["ASK-4","ASK-5"]);
    await foldTo(root,"for-later",true);
    expect(text("a.nr .w > b")).toEqual(["Question 3?"]);
  });

  it("a row opens its detail: its link is the row's own address, which is the page of one ask", async () => {
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    await openAll(root);
    expect(hrefs("tbody td:first-child a,a.nr")).toEqual(["/p/lantern/needs/ASK-1", "/p/lantern/needs/ASK-4", "/p/lantern/needs/ASK-5", "/p/lantern/needs/ASK-3"]);
    const route = parse("/p/lantern/needs/ASK-1", "");
    expect([route.name, route.product, route.thing]).toEqual(["need", "lantern", "ASK-1"]);
    expect(pageFile(route.name)).toBe("Need");
    expect(parse("/p/lantern/needs/FEA-1", "").name).toBe("notfound");
  });

  it("'Decisions and variations' is one Section under the list, folded on arriving and opened by its header; it is the first, and open, only where nothing else is drawn", async () => {
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    expect(root.querySelector(".ph")).toBeNull();
    expect(root.querySelectorAll(".tovet").length).toBe(0);
    await foldTo(root, VET, true);
    expect(root.querySelectorAll(".tovet").length).toBe(1);
    expect(root.querySelector('section.sec[data-section="' + VET + '"] button.secw')?.getAttribute("aria-expanded")).toBe("true");
    // The old address of its tab asks for nothing here: the same Sections, the same one open.
    render(null, root);
    window.localStorage.clear();
    render(<Needs data={made()} route={parse("/p/lantern", "?v=2&tab=needs")} again={() => {}} />, root);
    expect(openSections(root)).toEqual([]);
    await openAll(root);
    expect(root.querySelectorAll("tbody tr,a.nr").length).toBe(4);
    // With no ask at all it is the only Section, and so the one open.
    render(null, root);
    window.localStorage.clear();
    const data = made();
    data.asks = [];
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(sections(root)).toEqual([VET]);
    expectOneFirst(root);
    expect(openSections(root)).toEqual([VET]);
  });

  it("says so when nothing is in its list, and names the Section under it", () => {
    const data = made();
    data.asks = [];
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(text(".needs .fine")).toEqual(["Nothing pending."]);
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    expect(root.querySelector(".needs .fine")).toBeNull();
  });

  it("lists under 'Decisions and variations' each choice that ran on a default, with its default, and the changes he has not seen", async () => {
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    await foldTo(root, VET, true);
    expect(text('section.sec[data-section="' + VET + '"] .sech')).toEqual(["▾Decisions and variations · 2 choices ran on a default"]);
    expect(text(".vr.pick > b")).toEqual(["ASK-2", "ASK-6"]);
    expect(text(".vr.pick .qn")).toEqual(["Sort by title or by date added?", "Show the cover?"]);
    expect(text(".vr.pick .df")).toEqual(["Default: By date added", "Default: Yes"]);
    expect(text(".vr.pick .fe")).toEqual(["FEA-9", ""]);
    expect(text(".vr.pick .acts button")).toEqual(["Keep", "Keep"]);
    expect(hrefs(".vr.pick .acts a")).toEqual(["/p/lantern/needs/ASK-2", "/p/lantern/needs/ASK-6"]);
    expect(hrefs("a.vr")).toEqual([]);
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
      return [text("#banner .need .mv")[0], text("#banner .need .mw")[0], text("section.sec .sech").join(" | "), text("tbody tr,a.nr").length];
    };
    data.frame.banner!.needs = { open: 3, holding: 1, href: "/p/lantern/needs" };
    const withVet = await drawn();
    expect(withVet).toEqual(["3", "1 pauses work", "▾For later · 1 | ▾Decisions and variations · 2 choices ran on a default", 4]);
    data.vet = { defaults: [], changes: { not_seen: 0, not_vetted: 0, href: "/p/lantern/changed" }, variations: [], brought: null };
    expect(await drawn()).toEqual(["3", "1 pauses work", "▾For later · 1 | ▾Decisions and variations · no choice is left to confirm", 4]);
    expect(text("a.vr .qn")).toEqual([]);
  });

  it("'Keep' marks the choice vetted by him and reads the list again", async () => {
    const calls = kernelOf({ "POST /api/vetted": () => ({ marked: ["ASK-2"], counts: { total: 0, not_seen: 0, not_vetted: 0 }, change: 150 }) });
    const again = vi.fn();
    render(<Needs data={made()} route={at} again={again} />, root);
    await foldTo(root, VET, true);
    root.querySelector<HTMLButtonElement>(".vr.pick .acts button")!.click();
    await until("the page reads again", () => again.mock.calls.length === 1);
    expect(calls.map((call) => [call.method, call.path, call.body])).toEqual([["POST", "/api/vetted", { product: "lantern", ask: "ASK-2" }]]);
    expect(calls[0]!.key).toMatch(/[0-9a-f-]{36}/);
    expect(root.querySelector(".err")).toBeNull();
  });

  it("shows a refusal of 'Keep' as the kernel's own words", async () => {
    kernelOf({ "POST /api/vetted": () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } }) });
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    await foldTo(root, VET, true);
    root.querySelector<HTMLButtonElement>(".vr.pick .acts button")!.click();
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: This Product can only be read here."]);
  });

  it("a Section he opens stays open on his next visit, and one he closes stays closed", async () => {
    render(<Needs data={made()} route={at} again={() => {}} />, root);
    await foldTo(root,"for-later",true);
    render(null,root);
    render(<Needs data={made()} route={at} again={()=>{}}/>,root);
    expect(openSections(root)).toEqual(["for-later"]);
    expect(text("a.nr .n")).toEqual(["4"]);
  });

  it("a group with no row is not drawn, and the first one drawn is the one open", () => {
    const data = made();
    data.asks = data.asks.filter((row) => !(row.state === "open" && row.holds));
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(sections(root)).toEqual(["for-later",VET]);
    expect(text("tbody td:last-child")).toEqual(["Can wait","Can wait"]);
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
    expect(alert?.previousElementSibling?.matches(".overviewHead")).toBe(true);
    data.frame.banner!.record = { ...data.frame.banner!.record, state: "remote_moved" };
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(text(".recalert a")).toEqual(["See both ends and rule which stands"]);
    // Said once, at the head: not again inside "Decisions and variations".
    expect(root.querySelectorAll(".recalert").length).toBe(1);
  });

  it("draws no style attribute, and an agent's words as text", async () => {
    const evil = '<img src=x onerror="window.struck=true"><script>window.struck=true</script>';
    const data = made();
    data.vet.defaults = [ask(2, { question: evil, default: evil, ran_on_default: true })];
    render(<Needs data={data} route={at} again={() => {}} />, root);
    await foldTo(root, VET, true);
    expect(root.querySelectorAll("[style], script, img").length).toBe(0);
    expect(text(".vr.pick .qn")).toEqual([evil]);
  });
});
