import { createRef, render, type ComponentChildren } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { InDetailsRail } from "../src/frame/detailContext";
import { RailFiles } from "../src/frame/RailFiles";
import { sourceAddress } from "../src/frame/Talk";
import { Uploads } from "../src/frame/Uploads";
import { Assignments, NeedsTab } from "../src/pages/Needs";
import { page as need } from "../src/pages/Need";
import { page as product } from "../src/pages/Product";
import { page as variations } from "../src/pages/Variations";
import { Collection } from "../src/parts/Collection";
import { FeatureTable, TaskTable } from "../src/parts/rows";
import { RunTable } from "../src/parts/runs";
import { SourceTable } from "../src/parts/SourceTables";
import { Sources } from "../src/parts/Sources";
import { SourceDetail } from "../src/parts/SourceReview";
import type { Source } from "../src/parts/sourceData";
import { parse } from "../src/router";
import { lanternDeploy } from "./deploy_made_up";
import { glance, T0 } from "./frame_made_up";
import { ask, feature, featurePlace, needsRead, outcome, productPlace, task } from "./pages_made_up";
import { run } from "./runs_made_up";
import { kernelOf, until } from "./speak_made_up";
import { devPreview, feaB, featureCompare, productCompare } from "./variations_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  vi.stubGlobal("fetch", vi.fn());
});
afterEach(() => {
  render(null, root);
  root.remove();
  history.replaceState(null, "", "/");
  vi.unstubAllGlobals();
});

function show(view: ComponentChildren) {
  act(() => render(<InDetailsRail.Provider value>{view}</InDetailsRail.Provider>, root));
}
const links = (selector = ".detailItems a.detailRow") => Array.from(root.querySelectorAll(selector), node => node.getAttribute("href"));
const button = (name: string) => [...root.querySelectorAll("button")].find(node => node.textContent?.trim() === name)!;
function select(label: string, value: string) {
  const node = [...root.querySelectorAll("select")].find(node =>
    node.getAttribute("aria-label") === label || node.parentElement?.textContent?.startsWith(label))!;
  act(() => {
    node.value = value;
    node.dispatchEvent(new Event("change", { bubbles: true }));
  });
}

describe("Workspace record lists", () => {
  it.each(["outcomes", "features", "releases"] as const)("gives each %s row a single native destination", tab => {
    const data = productPlace({ outcomes: [outcome(1, { variations: 3, control: { paused: true, inherited: null } }), outcome(2)] });
    show(<product.View data={data} route={parse("/p/lantern", "?tab=" + tab)} again={vi.fn()} />);
    expect(links()).toEqual(data.page[tab].map(row => row.href));
    expect(root.querySelectorAll(".detailItems a > svg")).toHaveLength(data.page[tab].length);
    expect(root.querySelector(".detailItems")!.querySelector("table,details,button,input,select,a a")).toBeNull();
    expect(root.querySelector(".detailItems small")?.textContent).toContain(data.page[tab][0]!.id);
  });

  it("sorts grouped Features without adding actions, and preserves the originating Feature on Tasks", () => {
    const rows = [feature(1, { attempts: { day: 4, week: 5, month: 9 } }), feature(2, { attempts: { day: 1, week: 7, month: 8 } })];
    show(<FeatureTable rows={rows} zone="UTC" show={{ release: true }} needsHref="/needs" />);
    expect(links()).toEqual(rows.map(row => row.href));
    select("Sort by", "descending");
    expect(links()).toEqual(rows.map(row => row.href).reverse());
    expect(root.querySelector(".detailItems small")?.textContent).toContain("7 attempts in 7d");
    select("Attempt window", "day");
    expect(links()).toEqual(rows.map(row => row.href));
    expect(root.querySelector(".detailItems small")?.textContent).toContain("4 attempts in 24h");
    show(<TaskTable rows={[task(8), task(2, { open: true, state: "ready", href: "/p/lantern/t/TSK-2?v=3" })]} label="loop" by="FEA-3" />);
    expect(links()).toEqual(["/p/lantern/t/TSK-2?v=3&f=FEA-3", "/p/lantern/t/TSK-8?f=FEA-3"]);
    expect(root.querySelector("details")).toBeNull();
  });

  it("keeps a parent filter accessible with zero results", () => {
    show(<Collection rows={[]} name="Tasks" href={String} columns={[{ title: "Task", value: String, preview: "title" }]}
      controls={<input type="checkbox" aria-label="Include finished Tasks" />} empty="No open Tasks." />);
    expect(root.querySelector(".detailFilters input")).toBeTruthy();
    expect(root.querySelector('[role="status"]')?.textContent).toBe("No open Tasks.");
  });

  it("opens only the Run even when there are several related Features", () => {
    const row = run(3, { features: [feature(1), feature(2)] });
    show(<RunTable rows={[row]} named again={vi.fn()} now={T0} zone="UTC" />);
    expect(links("a")).toEqual([row.href]);
    expect(root.textContent).toContain("RUN-3 · Lantern · Running");
  });
});

describe("Workspace decisions", () => {
  const thing = { kind: "release", id: "REL-3", name: "Later", href: "/p/lantern/r/REL-3" };
  const question = ask(1, { kind: "dates", gives: "date", thing });
  const parked = ask(2, { state: "parked" });
  it("separates open assignments, optional reviews and individual answers", () => {
    const data = needsRead([question, parked]);
    data.assignments = [{ assignee: "user", key: question.id, action: question.question, state: "holding",
      links: [thing], href: question.href, scope: thing.id }];
    data.vet.variations = [{ line: feaB(), thing: parked.thing!, href: "/p/lantern/variations?of=FEA-9", ready_ms: T0 }];
    const view = (extra = "") => show(<NeedsTab data={data} route={parse("/p/lantern", "?v=1&tab=needs" + extra)} again={vi.fn()} />);
    view();
    expect(links("a.detailRow")).toEqual([question.href, "/p/lantern?v=1&tab=needs&review=earlier"]);
    expect(root.querySelector("button,details")).toBeNull();
    view("&review=earlier");
    expect(links()).toEqual(["/p/lantern/variations?of=FEA-9&variation=5", parked.href]);
    view("&review=confirm");
    expect(links()).toEqual(["/p/lantern/variations?of=FEA-9&variation=5"]);
    const detail = { ask: question, says: [], touches: [thing], raised: { by: "agent", at_ms: T0, run_href: "/p/lantern/run/RUN-7" } };
    show(<need.View data={{ ...data, detail }} route={parse(question.href, "")} again={vi.fn()} />);
    expect(links("a.detailRow")).toEqual([thing.href, detail.raised.run_href]);
    expect(root.querySelector('table,a:not(.detailRow)')).toBeNull();
    expect(root.querySelectorAll('input[type="date"]')).toHaveLength(2);
    expect(button("Save dates")).toBeTruthy();
    expect(fetch).not.toHaveBeenCalled();
  });

  it("keeps task filters together and recovers from an empty result", () => {
    const data = needsRead([]);
    data.assignments = [{ assignee: "agent", key: "TSK-9", action: "Check delivery", state: "finished",
      links: [thing], href: "/p/lantern/t/TSK-9", scope: thing.id }];
    show(<Assignments data={data} />);
    expect(links()).toEqual([]);
    const include = root.querySelector<HTMLInputElement>('.detailFilters input[type="checkbox"]')!;
    act(() => include.click());
    expect(links()).toEqual(["/p/lantern/t/TSK-9"]);
    select("Linked level", "outcome");
    expect(links()).toEqual([]);
    select("Linked level", "release");
    expect(links()).toEqual(["/p/lantern/t/TSK-9"]);
    expect(root.querySelector(".detailItems button,.detailItems input,.detailItems select")).toBeNull();
  });

  it("opens each Run once when the review evidence spans multiple passes", () => {
    const data = needsRead([]);
    const run = { id: "RUN-1", href: "/p/lantern/run/RUN-1" };
    data.thrashing = { problem: true, cause: null, reason: "Still open", idle_runs: [], idle_sessions: 0,
      features: [{ feature: parked.thing!, reason: "Needs review", open_tasks: 2,
        recent: [1, 2].map(n => ({ id: "LOOP-" + n, run, at_ms: T0, made: 3, left: 2 })) }] };
    show(<NeedsTab data={data} route={parse("/p/lantern", "?v=2&tab=needs&review=runs")} again={vi.fn()} />);
    expect(links("a.detailRow")).toEqual([parked.thing!.href, run.href, "/p/lantern?v=2&tab=runs"]);
    expect(root.querySelector("table,a:not(.detailRow)")).toBeNull();
  });
});

describe("Workspace Sources", () => {
  const source: Source = { id: "SRC-1", kind: "text", name: "Plan.md", preview: "Less clutter", size: 24,
    warning: null, created_ms: T0, links: [], href: "/api/source/file?id=SRC-1", status: "saved", url: null };
  const library = { sources: [source], plans: [], products: [] };
  const address = "/p/lantern/f/FEA-2?v=3&sources=here";
  it.each([
    ["/", "?sources=add", glance([], 0)],
    ["/p/lantern", "?tab=sources&sources=add", productPlace()],
    ["/p/lantern/f/FEA-8", "?v=2&sources=add", featurePlace()],
  ] as const)("offers a single footer picker at %s and stages pasted files for review", (path, query, data) => {
    const route = parse(path, query);
    const intake = sourceAddress(route, data.frame.banner?.product, route.thing);
    const picker = createRef<HTMLInputElement>();
    history.replaceState(null, "", path + query);
    const view = <Uploads embedded>
      <Sources data={data} route={route} again={vi.fn()} />
      <RailFiles address={intake} input={picker} frame={data.frame} route={route}>{null}</RailFiles>
    </Uploads>;
    if (data.stop === "products") {
      data.frame.sessions = true;
      act(() => { render(view, root); });
    } else show(view);
    expect(root.querySelectorAll('input[type="file"]')).toHaveLength(1);
    const clicked = vi.spyOn(picker.current!, "click").mockImplementation(() => {});
    act(() => button("Add files").click());
    expect(clicked).toHaveBeenCalledOnce();
    const paste = new Event("paste", { bubbles: true, cancelable: true });
    Object.defineProperty(paste, "clipboardData", { value: { files: [new File(["test"], "draft.txt")] } });
    act(() => { root.querySelector("textarea")!.dispatchEvent(paste); });
    expect(root.querySelector('[aria-label="Remove draft.txt"]')).toBeTruthy();
    expect(root.querySelector(".srcComposer .detailActions")?.textContent).toContain("Organize with Agent");
    expect(button("Organize with Agent").disabled).toBe(false);
    expect(fetch).not.toHaveBeenCalled();
  });
  it("keeps a recorded voice note local until submitted", async () => {
    const stop = vi.fn();
    vi.stubGlobal("navigator", { mediaDevices: { getUserMedia: async () => ({ getTracks: () => [{ stop }] }) } });
    vi.stubGlobal("MediaRecorder", class {
      mimeType = "audio/ogg";
      ondataavailable!: (event: { data: Blob }) => void;
      onstop!: () => void;
      constructor(public stream: MediaStream) {}
      start() {}
      stop() {
        this.ondataavailable({ data: new Blob(["voice"]) });
        this.onstop();
      }
    });
    show(<Sources data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "?sources=add")} again={vi.fn()} />);
    act(() => button("Record audio").click());
    await until("microphone ready", () => !!button("Stop recording"));
    act(() => button("Stop recording").click());
    expect(stop).toHaveBeenCalledOnce();
    expect(root.querySelector('[aria-label^="Remove Voice note"]')).toBeTruthy();
    expect(button("Organize with Agent").disabled).toBe(false);
    expect(fetch).not.toHaveBeenCalled();
  });
  it("keeps opening and multi-selection separate and carries the selected line to the composer", () => {
    const toggle = vi.fn();
    const table = (selected: Source[]) => <SourceTable address={address} selected={selected} library={library} zone="UTC"
      toggle={toggle} locked={false} view="here" />;
    show(table([]));
    expect(links()).toEqual(["/p/lantern/f/FEA-2?v=3&sources=SRC-1"]);
    expect(root.querySelector('input[type="checkbox"]')).toBeNull();
    act(() => button("Select Sources").click());
    expect(links()).toEqual([]);
    act(() => root.querySelector<HTMLInputElement>('.sourceChoice input')!.click());
    expect(toggle).toHaveBeenCalledWith(source);
    show(table([source]));
    expect(links("a")).toEqual(["/p/lantern/f/FEA-2?v=3&sources=add"]);
    act(() => button("Done selecting").click());
    expect(links()).toHaveLength(1);
    expect(fetch).not.toHaveBeenCalled();
  });
  it("shows a single download destination and no write controls on a read-only Source", () => {
    show(<SourceDetail source={source} context={{ product: "lantern" }} address={address} at="" library={library}
      selected={[]} toggle={vi.fn()} zone="UTC" locked busy={false} run={vi.fn()} />);
    expect(links("a.detailRow[download]")).toEqual([source.href]);
    expect(root.querySelector("button,details")).toBeNull();
  });
  it("distinguishes quotations from interpretation while grouping repeated citations", () => {
    const href = "/p/lantern/f/FEA-2?v=3";
    const work = { kind: "feature", thing: "FEA-2", name: "Invite a reader", product: "lantern", line: 3, source: source.id, href,
      relation: "evidence" as const, locator: "p1", quote: "We want this", note: "", interpretation: "Confirm an invitation." };
    show(<SourceDetail source={{ ...source, links: [work, { ...work, locator: "p2" }] }} context={{ product: "lantern" }}
      address={address} at="" library={library} selected={[]} toggle={vi.fn()} zone="UTC" locked busy={false} run={vi.fn()} />);
    expect(links("a.detailRow")).toEqual([source.href, href]);
    expect(root.querySelectorAll("blockquote")).toHaveLength(2);
    expect(root.textContent).toContain("Interpretation · Confirm an invitation.");
  });
});

describe("Workspace Variations and environments", () => {
  it("shows only the requested DEV preview and sends no deployment on navigation", async () => {
    const calls = kernelOf({ "POST /api/dev": () => devPreview(feaB()) });
    const path = "/p/lantern/variations";
    const search = "?of=FEA-9&variation=5&put=5";
    history.replaceState(null, "", path + search);
    show(<variations.View route={parse(path, search)} data={featureCompare()} again={vi.fn()} />);
    await until("DEV sizes", () => root.querySelectorAll(".vdp input").length === 2);
    expect(root.querySelector(".choose,.delete,.takeoff,.newvar,input:checked")).toBeNull();
    expect(calls.map(call => call.body)).toEqual([{ product: "lantern", variation: 5, preview: true }]);
    expect(root.querySelectorAll(".vdp .detailActions button")).toHaveLength(2);
    expect(root.querySelector("a.notnow")).toBeNull();
    act(() => button("Not now").click());
    expect(location.pathname + location.search).toBe(path + "?of=FEA-9&variation=5");
    expect(calls).toHaveLength(1);
  });
  it("keeps line-specific decisions off the comparison list", () => {
    const data = featureCompare();
    const view = (search: string) => {
      history.replaceState(null, "", "/p/lantern/variations" + search);
      show(<variations.View route={parse("/p/lantern/variations", search)} data={data} again={vi.fn()} />);
    };
    const query = "?of=FEA-9&v=1";
    view(query);
    expect(links()).toEqual(data.compare.columns.map(row => "/p/lantern/variations" + query + "&variation=" + row.line.n));
    expect(root.querySelector(".choose,.takeoff,.put,.delete,.detailItems details")).toBeNull();
    view(query + "&variation=4");
    expect(links("a.detailRow")).toContain("/p/lantern/t/TSK-8?v=4");
    expect(root.querySelectorAll(".detailActions .choose")).toHaveLength(1);
    expect(root.querySelector(".takeoff")).toBeTruthy();
    view(query + "&variation=5");
    expect(root.querySelector(".takeoff")).toBeNull();
    expect(links("a.detailRow")).toContain("/p/lantern/variations" + query + "&variation=5&put=5");
    data.frame.banner!.record.read_only = true;
    view(query + "&variation=5");
    expect(root.querySelector('button,a[href*="put="]')).toBeNull();
    expect(fetch).not.toHaveBeenCalled();
  });

  it("offers one destination per deployment bar, separate from machine facts and variation actions", () => {
    const data = productPlace({ deploy: lanternDeploy(), lines: productCompare().compare.columns.map(column => column.line) });
    const view = (query = "") => show(<product.View route={parse("/p/lantern", "?v=1&tab=deploy" + query)} data={data} again={vi.fn()} />);
    view();
    expect(links("a.detailRow")).toEqual(expect.arrayContaining(["main", "dev", "prod", "machines", "asks"]
      .map(key => "/p/lantern?v=1&tab=deploy&bar=" + key)));
    expect(links("a.detailRow")).toContain("/p/lantern/variations?v=1&variation=2");
    expect(root.querySelector(".choose,.vdp,table")).toBeNull();
    view("&bar=machines");
    expect(root.textContent).toContain("preview-1");
    expect(root.querySelector("table")).toBeNull();
    view("&bar=prod");
    expect(root.querySelectorAll(".bar")).toHaveLength(1);
    expect(links("a.detailRow")).toContain("/p/lantern/r/REL-2");
    expect(fetch).not.toHaveBeenCalled();
  });
});
