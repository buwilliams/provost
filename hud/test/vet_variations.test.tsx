// Variations link directly to their comparison pages from Needs you.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ChangeRow, LineDev, Needs as NeedsRead } from "../src/api";
import { Rail } from "../src/frame/Rail";
import { TopBar } from "../src/frame/TopBar";
import { crumbsOf } from "../src/frame/crumbs";
import { page as changedPage } from "../src/pages/Changed";
import { needsPage } from "./draw_support";
import { SeeOnDev, variationWords } from "../src/parts/changes";
import { parse } from "../src/router";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, TSK6, frame } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, NOT_ON_DEV, OUT3_THING, mainLine, variation } from "./lines_made_up";
import { ask, needsRead } from "./pages_made_up";
import { kernelOf } from "./speak_made_up";
import { BEHIND, FEA9_LINK, changedRead, commit, managed } from "./vet_made_up";
import { Whole } from "./draw_support";
import type { Changed as ChangedRead } from "../src/api";
import type { Route } from "../src/router";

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
  vi.restoreAllMocks();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const Needs = needsPage.View;
/** What changed as the frame draws it: the navigation bar its `nav` gives, then its View. */
const Changed = (props: { data: ChangedRead; route: Route; again: () => void }) => <Whole def={changedPage} data={props.data} route={props.route} again={props.again} />;
const UP: LineDev = { ...NOT_ON_DEV, state: "on_dev", address: "http://dev.test:8797", form: "small, sample data", since_ms: 1 };
const A_UP = variation(4, "A", FEA9_THING, "Fold each list to one line", { dev: UP });
const B_OFF = variation(5, "B", FEA9_THING, "One table for the whole list");

function needs(variations: NeedsRead["vet"]["variations"]): NeedsRead {
  const data = needsRead([ask(1, { holds: true })]);
  data.vet = { defaults: [], changes: { not_seen: 0, not_vetted: 0, href: "/p/lantern/changed" }, variations, brought: null };
  return data;
}

describe("yours to confirm: variations ready for him to check", () => {
  it("lists each one by its thing and letter, linking to its Variations table, and says so where it is not on DEV", async () => {
    const outA = variation(3, "A", OUT3_THING, "Try keeping the whole shelf offline, not page by page.");
    const productA = variation(2, "A", LANTERN_THING, "Try the reading list as a week planner.", { dev: { ...UP, state: "behind" } });
    const data = needs([
      { line: A_UP, thing: FEA9_THING, href: A_UP.compare_href, ready_ms: 1 },
      { line: outA, thing: OUT3_THING, href: outA.compare_href, ready_ms: 2 },
      { line: productA, thing: LANTERN_THING, href: productA.compare_href, ready_ms: 3 },
      { line: { ...B_OFF, dev: { ...NOT_ON_DEV, state: "putting" } }, thing: FEA9_THING, href: B_OFF.compare_href, ready_ms: 4 },
    ]);
    render(<Needs data={data} route={parse("/p/lantern", "?tab=needs")} again={() => {}} />, root);
    expect(text("tbody td:first-child")).toEqual(["ASK-1","Variation A","Variation A","Variation A","Variation B"]);
    expect(text("tbody td:last-child")).toEqual(["Holding up work", ...Array(4).fill("To confirm")]);
    expect(text("tbody td:nth-child(3)").slice(1)).toEqual(["FEA-9 · Invite a reader by name","OUT-3 · Offline","Lantern","FEA-9 · Invite a reader by name"]);
    expect(text("td[data-name=Question]")[1]).toContain("Fold each list to one line");
    expect(text("td[data-name=Question]").map(q=>q!.includes("Not on DEV"))).toEqual([false,false,true,false,true]);
    expect([...root.querySelectorAll("tbody td:first-child a")].slice(1).map(a=>a.getAttribute("href"))).toEqual(["/p/lantern/variations?of=FEA-9","/p/lantern/variations?of=OUT-3","/p/lantern/variations","/p/lantern/variations?of=FEA-9"]);
    render(<Needs data={needs([])} route={parse("/p/lantern", "?tab=needs")} again={() => {}} />, root);
    expect(text("tbody td:first-child")).toEqual(["ASK-1"]);
  });
});

describe("what changed: the variation named on a change", () => {
  const acted = (id: string, letter: string | null, act: NonNullable<ChangeRow["variation"]>["act"]) => managed(id, { thing: FEA9_LINK, title: "Invite a reader by name", moved: [], variation: { n: 4, letter, act } });

  it("says each act in the page's fixed words, and 'landed variation A' on the commit that landed it", () => {
    expect((["started", "chosen", "landed", "set_aside", "brought_back", "dev_asked", "dev_off", "deleted"] as const).map((act) => variationWords(acted("e-1", "A", act)))).toEqual([
      "variation A started",
      "variation A chosen",
      "variation A landed",
      "variation A set aside",
      "variation A brought back",
      "variation A asked onto DEV",
      "variation A taken off DEV",
      "variation A deleted",
    ]);
    expect(variationWords(commit("4c1e9a7d2b60", { variation: { n: 6, letter: "A", act: "landed" } }))).toBe("landed variation A");
    expect(variationWords(acted("e-2", null, "set_aside"))).toBe("the earlier main line set aside");
    expect(variationWords(managed("e-138"))).toBeNull();
  });

  it("draws it beside the row's title, on those rows only, and a landing commit stays his to vet like any commit", async () => {
    const landing = commit("4c1e9a7d2b60", { title: "Land variation A of FEA-9", features: [FEA9_LINK], tasks: [], variation: { n: 4, letter: "A", act: "landed" } });
    const data = changedRead([landing, commit("9b1d3e5a0c11")], [acted("e-150", "A", "dev_asked"), acted("e-151", "B", "started"), managed("e-138")]);
    const calls = kernelOf({ "POST /api/vetted": () => ({ marked: [landing.id], counts: data.counts, change: 143 }) });
    const tagged = () => [...root.querySelectorAll("ul.cl li[data-change]")].map((li) => [li.getAttribute("data-change"), li.querySelector(".vn")?.textContent ?? null]);
    render(<Changed data={data} route={parse("/p/lantern/changed", "?tab=management")} again={() => {}} />, root);
    // What he did with a variation says so in the row's own words; the tag is for commits.
    expect(tagged()).toEqual([
      ["e-150", null],
      ["e-151", null],
      ["e-138", null],
    ]);
    expect(text('li[data-change="e-150"] .t')[0]).toContain("Variation A of FEA-9 put on DEV at your word");
    render(null, root);
    render(<Changed data={data} route={parse("/p/lantern/changed", "")} again={() => {}} />, root);
    expect(tagged()).toEqual([
      ["c-4c1e9a7d2b60", "landed variation A"],
      ["c-9b1d3e5a0c11", null],
    ]);
    expect(root.querySelector(".ph")).toBeNull();
    root.querySelector<HTMLButtonElement>('li[data-change="c-4c1e9a7d2b60"] button.vet')!.click();
    await vi.waitFor(() => expect(calls.length).toBe(1));
    expect(calls[0]!.body).toEqual({ product: "lantern", change: "c-4c1e9a7d2b60" });
  });

  it("links back to the active variation from the Change details breadcrumb", () => {
    function show(view: typeof A_UP) {
      const at = frame([PRODUCTS, LANTERN], { line: view.n, in_view: view });
      const route = parse("/p/lantern/changed", "?v=" + view.n);
      const data = changedRead([], [], { frame: at, line: view.n });
      render(<>
        <TopBar live frame={at} route={route} crumbs={crumbsOf(at, route)} />
        <Changed data={data} route={route} again={() => {}} />
      </>, root);
      expect(root.querySelector("#navbar .lines, .ph")).toBeNull();
    }
    show({ ...A_UP, in_view: true });
    expect(text(".crumbStep > a")).toEqual(["Products", "Lantern", "FEA-9 · A", "Change details"]);
    expect(root.querySelector('.crumbStep > a[href="/p/lantern/f/FEA-9?v=4"]')).not.toBeNull();
    show(variation(2, "A", LANTERN_THING, "Try the reading list as a week planner.", { in_view: true }));
    expect(text(".crumbStep > a")).toEqual(["Products", "Lantern · A", "Change details"]);
    expect(root.querySelector('.crumbStep > a[href="/p/lantern?v=2"]')).not.toBeNull();
  });
});

describe("a page's button to DEV shows only when what is in view is on DEV", () => {
  it("is not drawn for a variation that is not on DEV: one quiet line says so, with the way to the confirm", () => {
    // The line it was made from has a DEV; the variation's own is what decides.
    render(<SeeOnDev product="lantern" line={5} dev={BEHIND} view={{ ...B_OFF, in_view: true }} />, root);
    expect(root.querySelector("button.seedev")).toBeNull();
    expect(text(".seedev-off")).toEqual(["not on DEV · Put it on DEV…"]);
    expect(root.querySelector(".seedev-off a")?.getAttribute("href")).toBe("/p/lantern/f/FEA-9?v=5&put=5");
  });

  it("says where it stands while agents put it there or take it off, with nothing to press", () => {
    render(<SeeOnDev product="lantern" line={5} dev={BEHIND} view={{ ...B_OFF, dev: { ...NOT_ON_DEV, state: "putting" } }} />, root);
    expect(text(".seedev-off")).toEqual(["being put on DEV, at your word"]);
    expect(root.querySelector(".seedev-off a")).toBeNull();
    render(null, root);
    render(<SeeOnDev product="lantern" line={5} dev={BEHIND} view={{ ...B_OFF, dev: { ...UP, state: "stopping" } }} />, root);
    expect(text(".seedev-off")).toEqual(["coming off DEV"]);
    expect(root.querySelector("button.seedev")).toBeNull();
  });

  it("is drawn for a variation that is on DEV, and on the main line where the line has a DEV address, as before", () => {
    render(<SeeOnDev product="lantern" line={4} dev={null} view={{ ...A_UP, in_view: true }} />, root);
    expect(text("button.seedev")).toEqual(["Show on DEV"]);
    render(null, root);
    render(<SeeOnDev product="lantern" line={null} dev={BEHIND} view={mainLine()} />, root);
    expect(text("button.seedev")).toEqual(["Show on DEV"]);
    render(null, root);
    render(<SeeOnDev product="lantern" line={null} dev={null} view={mainLine()} />, root);
    expect(root.textContent).toBe("");
  });

  it("the rail's 'Screen on DEV' stop opens nothing for a variation not on DEV: it says so and leads to the confirm", () => {
    const path = [PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6];
    render(<Rail frame={frame(path, { dev: BEHIND, line: 5, in_view: { ...B_OFF, in_view: true } })} out="/p/lantern/f/FEA-8" into={null} />, root);
    expect(root.querySelector("#stops button")).toBeNull();
    const stop = root.querySelector<HTMLAnchorElement>("#stops li:last-child a.s")!;
    expect([stop.textContent, stop.getAttribute("href")]).toEqual(["Screen on DEVnot on DEV", "/p/lantern/f/FEA-9?v=5&put=5"]);
    // Zoom in from a Task goes nowhere then: there is no screen to open.
    expect(root.querySelector("button#zin")).toBeNull();
    render(null, root);
    render(<Rail frame={frame(path, { dev: null, line: 4, in_view: { ...A_UP, in_view: true } })} out="/p/lantern/f/FEA-8" into={null} />, root);
    expect(root.querySelector("#stops li:last-child button.s")?.textContent).toBe("Screen on DEVopen it");
  });
});
