import { render } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Place, Session } from "../src/api";
import { Commands, openCommands } from "../src/frame/Commands";
import { sessionChoices, workspaceChoices } from "../src/frame/commandChoices";
import { searchChoices } from "../src/frame/commandSearch";
import { parse } from "../src/router";
import { banner, frame, glance, LANTERN, PRODUCTS, productsRow } from "./frame_made_up";
import { token } from "./figures_made_up";
import { feature, featurePlace, releasePlace, task, taskPlace, outcomePlace } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";

const current = frame([PRODUCTS, LANTERN], { sessions: true });
const other = { id: "grove", name: "Grove", href: "/p/grove" };
const portfolio = glance([productsRow(), productsRow({ ...other, banner: banner({ product: { ...banner().product, ...other } }) })], 0).page;
const route = parse("/p/lantern", "?v=3");
const agent: Session = {
  id: "first", product: "grove", kind: "agent", state: "idle", live: true, title: "Garden calendar",
  conversation_title: "Weekly harvest", run: "RUN-21", line: 2, thing: "FEA-1", updated_ms: 100,
};
const sessions: Session[] = [agent,
  { ...agent, id: "second", kind: "work", title: "Seed index", product: "lantern", state: "running" },
  { ...agent, id: "third", live: false, conversation_title: "Saved" },
];
const choose = vi.fn();
const navigate = vi.fn();
const start = vi.fn();
const actions = [{ title: "New session", run: start, quick: true }, { title: "Walnut", detail: "Theme", run: vi.fn() }];
let app: HTMLElement;
let area: HTMLElement;

const input = () => app.querySelector<HTMLInputElement>('[role="combobox"]')!;
const options = () => [...app.querySelectorAll<HTMLElement>('[role="option"]')];
const active = () => app.querySelector<HTMLElement>('[aria-selected="true"]')?.textContent;
function press(node: HTMLElement, key: string, options: KeyboardEventInit = {}) {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...options });
  act(() => { node.dispatchEvent(event); });
  return event;
}
function search(value: string) {
  act(() => {
    input().value = value;
    input().dispatchEvent(new Event("input", { bubbles: true }));
  });
}
function draw(at = route, data?: Place) {
  act(() => render(<Commands frame={data?.frame ?? current} data={data} route={at} portfolio={portfolio} sessions={sessions}
    choose={choose} navigate={navigate} actions={actions} details={{ current: area }} />, app));
}
beforeEach(() => {
  app = document.createElement("div");
  area = document.createElement("div");
  document.body.append(app, area);
  kernelOf({});
});
afterEach(() => {
  render(null, app);
  app.remove();
  area.remove();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
});

describe("fuzzy command search", () => {
  it("ranks exact names, initials, skipped letters and typos across Products and paths", () => {
    const find = searchChoices([...sessionChoices(sessions, portfolio, "lantern", choose), ...actions,
      ...workspaceChoices(current, portfolio, route, navigate)]);
    expect(find("wklyhrv")[0]?.title).toBe("Weekly harvest");
    expect(find("wh")[0]?.title).toBe("Weekly harvest");
    expect(find("sessions")[0]?.status).toBe("Working");
    expect(find("ready")[0]?.status).toBe("Ready");
    expect(find("new session")[0]?.title).toBe("New session");
    expect(find("sttngs")[0]?.href).toBe("/p/lantern?v=3&tab=settings");
    expect(find("setitngs")[0]?.href).toBe("/p/lantern?v=3&tab=settings");
    expect(find("grove sttngs")[0]?.href).toBe("/p/grove?tab=settings");
    expect(find("grv sttngs")[0]?.href).toBe("/p/grove?tab=settings");
    expect(find("variations")[0]?.title).toBe("Variations");
    expect(find("Provost settings")[0]?.href).toBe("/?rail=workspace");
    expect(find("Products")[0]?.href).toBe("/?rail=summaries");
    expect(find("new input")[0]?.href).toBe("/p/lantern/outside?say=new&v=3");
    expect(find("copy report")[0]?.href).toBe("/p/lantern/report?v=3");
    expect(find("product record")[0]?.href).toBe("/p/lantern/leaving?work=record&v=3");
    expect(find("machnes")[0]?.href).toBe("/machines");
    expect(find("shutdown")[0]?.href).toBe("/emergency-stop");
    expect(find("theme")[0]?.title).toBe("Walnut");
    expect(find("zqxzzvvqqqqx")).toHaveLength(0);
    expect(find("RUN-2").some(item => item.status)).toBe(false);
  });
  it("keeps the current record for Product views without carrying it to another Product", () => {
    const choices = workspaceChoices(current, portfolio, parse("/p/lantern/f/FEA-8", "?v=3"), navigate);
    const href = (title: string, product = "lantern") => choices.find(c => c.product === product && c.title === title)?.href;
    expect(href("Variations")).toBe("/p/lantern/variations?at=FEA-8&v=3");
    expect(href("Velocity")).toBe("/p/lantern?v=3&tab=velocity&at=FEA-8");
    expect(href("Pace")).toBe("/p/lantern?v=3&tab=pace&at=FEA-8");
    expect(href("Variations", "grove")).toBe("/p/grove/variations");
  });
  it("opens a token for review without striking it or reading tokens elsewhere", () => {
    const calls = kernelOf({});
    const installation = { tokens: [token(11, { name: "Writer" })] };
    const find = searchChoices(workspaceChoices(current, portfolio, parse("/tokens", ""), navigate, installation));
    find("strike writer")[0]?.run();
    expect(navigate).toHaveBeenCalledWith("/tokens?token=tok-11", undefined);
    expect(workspaceChoices(current, portfolio, route, navigate, installation).some(choice => choice.title === "Writer")).toBe(false);
    expect(calls).toHaveLength(0);
  });
  it("opens ahead of the focused terminal, lists open sessions globally, and restores focus", () => {
    const calls = kernelOf({});
    const terminal = document.createElement("textarea");
    area.append(terminal);
    const listener = vi.fn();
    terminal.addEventListener("keydown", listener);
    draw();
    terminal.focus();
    expect(press(terminal, "k", { ctrlKey: true }).defaultPrevented).toBe(true);
    expect(listener).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(input());
    expect(options()).toHaveLength(3);
    expect(active()).toContain("Weekly harvest");
    expect(active()).toContain("Grove");
    expect(app.textContent).not.toContain("Saved");
    press(input(), "ArrowUp");
    expect(active()).toContain("New session");
    expect(input().getAttribute("aria-activedescendant")).toBe(options()[2]!.id);
    press(input(), "ArrowDown");
    expect(active()).toContain("Ready");
    press(input(), "Escape");
    expect(input()).toBeNull();
    expect(document.activeElement).toBe(terminal);
    expect(calls).toHaveLength(0);
    press(terminal, "k", { metaKey: true });
    search("wklyhrv");
    press(input(), "Enter");
    expect(choose).toHaveBeenCalledWith(agent);
    expect(navigate).not.toHaveBeenCalled();
  });
  it("never fires a command on typing or on Enter with no match", () => {
    draw();
    act(openCommands);
    search("zqxzzvvqqqqx");
    expect(input().hasAttribute("aria-activedescendant")).toBe(false);
    press(input(), "Enter");
    expect(start).not.toHaveBeenCalled();
    expect(choose).not.toHaveBeenCalled();
    search("new sessn");
    expect(start).not.toHaveBeenCalled();
    act(() => options()[0]!.click());
    expect(start).toHaveBeenCalledTimes(1);
    expect(input()).toBeNull();
  });
  it("can open record IDs without a second read, including a Run on a Variation", () => {
    draw();
    act(openCommands);
    search("fea8");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith("/p/lantern/f/FEA-8?v=3");
    act(openCommands);
    search("RUN-42 trace");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith("/p/lantern/run/RUN-42?v=3&tab=commands");
  });
  it("keeps a keyboard-selected session as other sessions arrive", () => {
    draw();
    act(openCommands);
    press(input(), "ArrowDown");
    const arrivals = [{ ...agent, id: "new", conversation_title: "Reader notes" }, ...sessions];
    act(() => render(<Commands frame={current} route={route} portfolio={portfolio} sessions={arrivals}
      choose={choose} navigate={navigate} actions={actions} />, app));
    expect(active()).toContain("Seed index");
    press(input(), "Enter");
    expect(choose).toHaveBeenCalledWith(sessions[1]);
  });
  it("reads records once per scope on demand and takes edits to the correct Variation", async () => {
    const calls = kernelOf({ "GET /api/configure": () => ({
      product: current.banner!.product, frame: current, outcomes: [], tasks: [], releases: [],
      features: [feature(8, { name: "Find a friend" })],
    }) });
    draw();
    act(openCommands);
    search("faf");
    await until("record label", () => !!active()?.includes("Find a friend"));
    search("edit friend");
    expect(active()).toContain("Change Feature");
    expect(active()).toContain("FEA-8");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith("/p/lantern/configure?v=3&tab=features&record=FEA-8");
    expect(calls).toHaveLength(1);
    expect(calls[0]?.query.get("product")).toBe("lantern");
    expect(calls[0]?.query.get("line")).toBe("3");
  });
  it("prioritizes the current record immediately and only focuses its work button", () => {
    const data = featurePlace({ control: { paused: false, inherited: null } });
    const path = data.page.thing.href;
    draw(parse(path, "?v=3"), data);
    act(openCommands);
    search("pause work");
    expect(active()).toContain("FEA-8");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith(path + "?v=3&rail=actions");
    area.innerHTML = '<div class="detailActions"><div class="scopeControl"><button>Pause</button></div></div>';
    const pause = area.querySelector("button")!;
    pause.onclick = vi.fn();
    draw(parse(path, "?v=3&rail=actions"), data);
    expect(document.activeElement).toBe(pause);
    expect(pause.onclick).not.toHaveBeenCalled();
    act(openCommands);
    search("add task");
    press(input(), "Enter");
    expect(navigate).toHaveBeenLastCalledWith(path + "?v=3&tab=tasks");
  });
  it.each([
    ["checks", featurePlace(), "rail=checks"],
    ["attempts", featurePlace(), "rail=attempts"],
    ["specification", outcomePlace(), "tab=spec"],
    ["acceptance", outcomePlace(), "rail=evidence"],
    ["budget", releasePlace(), "rail=budget"],
    ["velocity", releasePlace(), "rail=velocity"],
    ["runs", taskPlace(), "tab=runs"],
    ["actions", taskPlace(), "rail=actions"],
  ] as const)("reaches %s on the record and its Variation", (query, data, parameter) => {
    const path = data.page.thing.href;
    draw(parse(path, "?v=3"), data);
    act(openCommands);
    search(query);
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith(path + "?v=3&" + parameter);
  });
  it("retains the originating Feature on a Task", () => {
    const data = taskPlace();
    const path = data.page.thing.href;
    draw(parse(path, "?f=FEA-8&v=3&tab=runs"), data);
    act(openCommands);
    search("record actions");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith(path + "?f=FEA-8&v=3&rail=actions");
  });
  it("keeps the current Outcome's acceptance command ahead of later partial Task names", async () => {
    const data = outcomePlace();
    kernelOf({ "GET /api/configure": () => ({
      product: data.frame.banner!.product, frame: data.frame, outcomes: [data.page.thing], releases: [], features: [],
      tasks: [task(2, { name: "Check the sort against the acceptance steps" })],
    }) });
    draw(parse(data.page.thing.href, "?v=3"), data);
    act(openCommands);
    search("acceptance");
    expect(active()).toContain("Intent and evidence");
    await until("Task arrived", () => !!app.textContent?.includes("Check the sort"));
    expect(active()).toContain("Intent and evidence");
    expect(options().filter(option => option.textContent?.includes("Intent and evidence"))).toHaveLength(1);
  });
  it("opens a draft request for evidence only on the selected Outcome", () => {
    const data = outcomePlace();
    const path = data.page.thing.href;
    draw(parse(path, "?v=3"), data);
    act(openCommands);
    search("add evidence");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith(path + "?v=3&rail=evidence");
    area.innerHTML = '<div class="detailActions"><button class="addEvidence">Add evidence</button><button>Send</button></div>';
    const draft = vi.fn(), send = vi.fn();
    area.querySelector("button")!.onclick = draft;
    area.querySelectorAll("button")[1]!.onclick = send;
    draw(parse(path, "?v=3&rail=evidence"), data);
    expect(draft).toHaveBeenCalledTimes(1);
    expect(send).not.toHaveBeenCalled();
  });
  it("waits for Add Task's own page to render and only opens the form", () => {
    draw();
    act(openCommands);
    search("add task");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith("/p/lantern?v=3&tab=tasks");
    area.innerHTML = '<button class="add" aria-expanded="false">Add Task</button><button type="submit">Save</button>';
    const add = vi.fn(), save = vi.fn();
    area.querySelector("button")!.onclick = add;
    area.querySelectorAll("button")[1]!.onclick = save;
    draw(parse("/p/lantern", "?v=3&tab=tasks"));
    expect(add).toHaveBeenCalledTimes(1);
    expect(save).not.toHaveBeenCalled();
  });
  it("uses the named Product's main line and omits read-only actions", async () => {
    const calls = kernelOf({ "GET /api/configure": () => ({
      product: other, frame: { banner: { record: { read_only: true } } }, outcomes: [], tasks: [], releases: [],
      features: [feature(8, { name: "Garden map", href: "/p/grove/f/FEA-8" })],
    }) });
    draw();
    act(openCommands);
    search("grove garden map");
    await until("other Product", () => !!active()?.includes("Garden map"));
    search("grove edit garden map");
    expect(options()).toHaveLength(0);
    search("grove garden map");
    press(input(), "Enter");
    expect(navigate).toHaveBeenCalledWith("/p/grove/f/FEA-8");
    expect(calls[0]?.query.get("product")).toBe("grove");
    expect(calls[0]?.query.has("line")).toBe(false);
  });
  it("can reveal a context-specific action without submitting a confirmation", async () => {
    area.innerHTML = '<button type="submit">Approve request</button><button disabled>Not enabled</button>';
    const approve = area.querySelector("button")!;
    const submit = vi.fn();
    approve.onclick = submit;
    draw();
    act(openCommands);
    search("not enabled");
    expect(options()).toHaveLength(0);
    search("approve request");
    press(input(), "Enter");
    await until("approval focused", () => document.activeElement === approve);
    expect(submit).not.toHaveBeenCalled();
  });
});
