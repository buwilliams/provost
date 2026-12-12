// "Open Claude Code here" and "Open its session": what is posted, where it goes, each refusal in its own words,
// and the list of the sessions that are open.

import { render } from "preact";
import type { ComponentChildren } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TopBar } from "../src/frame/TopBar";
import type { PageDef } from "../src/frame/page";
import { page as featurePage } from "../src/pages/Feature";
import { page as productPage } from "../src/pages/Product";
import { page as runPage } from "../src/pages/Run";
import { page as taskPage } from "../src/pages/Task";
import { page as terminalsPage } from "../src/pages/Terminals";
import { AgentInView, OpenSession } from "../src/parts/OpenClaude";
import type { AgentShown } from "../src/api";
import { parse } from "../src/router";
import { taking } from "./figures_made_up";
import { LANTERN, PRODUCTS, frame } from "./frame_made_up";
import { featurePlace, productPlace, taskPlace } from "./pages_made_up";
import { ended, run, runRead } from "./runs_made_up";
import { terminal } from "./terminal_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.pushState(null, "", "/p/lantern");
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((found) => (found.textContent ?? "").replace(/\s+/g, " ").trim());
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const opening = (row = terminal(12)) => taking(() => ({ status: 200, body: { terminal: row, existing: false } }));
const nothing = () => {};
/** A page's own entries of the Menu, drawn the way the frame draws them: inside `#menu`. */
const menu = <T,>(def: PageDef<T>, data: T, path: string, search = "") => render(<AgentInView.Provider value={(data as { frame?: { agent?: AgentShown | null } }).frame?.agent ?? null}><div id="menu">{def.menu?.(data, parse(path, search), { again: nothing, close: nothing }) as ComponentChildren}</div></AgentInView.Provider>, root);

describe("Open Claude Code from Runs and Record actions", () => {
  it("at a Product posts terminal/open with the Product and a size worked from the page, and goes to the terminal", async () => {
    const k = opening();
    vi.stubGlobal("fetch", k.fetch);
    render(<productPage.View data={productPlace()} route={parse("/p/lantern", "")} again={nothing} />, root);
    expect(root.querySelector("button.openclaude")).toBeNull();
    render(null, root);
    render(<AgentInView.Provider value={productPlace().frame.agent ?? null}><productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=runs")} again={nothing} /></AgentInView.Provider>, root);
    expect(text("button.openclaude")).toEqual(["Open Claude Code here"]);
    root.querySelector<HTMLButtonElement>("button.openclaude")!.click();
    await vi.waitFor(() => expect(window.location.pathname).toBe("/p/lantern/terminal/RUN-12"));
    expect(k.calls.length).toBe(1);
    expect([k.calls[0]!.method, k.calls[0]!.url]).toEqual(["POST", "/api/terminal/open"]);
    const body = k.calls[0]!.body as Record<string, unknown>;
    expect(Object.keys(body).sort()).toEqual(["cols", "product", "rows"]);
    expect(body.product).toBe("lantern");
    expect(Number.isInteger(body.cols) && (body.cols as number) >= 20).toBe(true);
    expect(Number.isInteger(body.rows) && (body.rows as number) >= 5).toBe(true);
    expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
  });

  it("at a Feature and at a Task names the thing in view, and the line when one is in view", async () => {
    const k = opening();
    vi.stubGlobal("fetch", k.fetch);
    menu(featurePage, featurePlace(), "/p/lantern/f/FEA-8", "?v=2");
    root.querySelector<HTMLButtonElement>("button.openclaude")!.click();
    await vi.waitFor(() => expect(k.calls.length).toBe(1));
    expect(k.calls[0]!.body).toMatchObject({ product: "lantern", at: "FEA-8", line: 2 });
    render(null, root);
    menu(taskPage, taskPlace(), "/p/lantern/t/TSK-6", "?f=FEA-8");
    root.querySelector<HTMLButtonElement>("button.openclaude")!.click();
    await vi.waitFor(() => expect(k.calls.length).toBe(2));
    expect(k.calls[1]!.body).toMatchObject({ product: "lantern", at: "TSK-6" });
    expect("line" in (k.calls[1]!.body as object)).toBe(false);
  });

  it("shows any other refusal in the kernel's own words, as text", async () => {
    const said = 'Only you may open a terminal. <script>window.broken = 1</script>';
    vi.stubGlobal("fetch", taking(() => ({ status: 403, body: { error: { code: "not_allowed", message: said, detail: {} } } })).fetch);
    render(<AgentInView.Provider value={productPlace().frame.agent ?? null}><productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=runs")} again={nothing} /></AgentInView.Provider>, root);
    root.querySelector<HTMLButtonElement>("button.openclaude")!.click();
    await vi.waitFor(() => expect(text(".oc .err")).toEqual([said]));
    expect(root.querySelector("script")).toBeNull();
  });
});

describe("Open its session, on a run's page", () => {
  it("is a button when the kernel says the session can be opened: it posts the run and goes to the terminal", async () => {
    const k = opening(terminal(13, { of_run: "RUN-5" }));
    vi.stubGlobal("fetch", k.fetch);
    render(<runPage.View data={runRead({ run: ended(5, "finished") })} route={parse("/p/lantern/run/RUN-5", "")} again={nothing} />, root);
    expect(text(".hd-r button.openclaude")).toEqual(["Open its session"]);
    root.querySelector<HTMLButtonElement>(".hd-r button.openclaude")!.click();
    await vi.waitFor(() => expect(window.location.pathname).toBe("/p/lantern/terminal/RUN-13"));
    const body = k.calls[0]!.body as Record<string, unknown>;
    expect(Object.keys(body).sort()).toEqual(["cols", "product", "rows", "run"]);
    expect([body.product, body.run]).toEqual(["lantern", "RUN-5"]);
  });

  it("a run at work: no button; the words to halt it first, with Halt beside them", () => {
    render(<runPage.View data={runRead()} route={parse("/p/lantern/run/RUN-7", "")} again={nothing} />, root);
    expect(root.querySelector("button.openclaude")).toBeNull();
    expect(text(".hd-r .oc.why")).toEqual(["It is at work. Halt it, then open it."]);
    expect(root.querySelectorAll(".hd-r .oc.why + button.halt").length).toBe(1);
  });

  it("a run stopped where it was (a budget reached) is not said to be at work", () => {
    render(<OpenSession run={run(7, { state: "waiting", waiting_for: "product_cap", can: { halt: true, open_session: false, open_session_why: "live" } })} />, root);
    expect(text(".oc.why")).toEqual(["It is stopped where it was, and has not ended. Halt it, then open it."]);
  });

  it("a run that worked on another machine: its session is there", () => {
    render(<OpenSession run={ended(5, "finished", { machine: { id: "m-2", name: "the loft", here: false }, can: { halt: false, open_session: false, open_session_why: "elsewhere" } })} />, root);
    expect(root.querySelector("button")).toBeNull();
    expect(text(".oc.why")).toEqual(["It worked on another machine; its session is there."]);
  });

  it("a session a terminal of his holds: a link to that terminal", () => {
    render(<OpenSession run={ended(5, "parked", { held_by: "RUN-13", can: { halt: false, open_session: false, open_session_why: "held" } })} />, root);
    expect(root.querySelector("button")).toBeNull();
    expect(text(".oc.why")).toEqual(["Its session is open in your terminal RUN-13"]);
    expect(root.querySelector(".oc.why a")!.getAttribute("href")).toBe("/p/lantern/terminal/RUN-13");
  });

  it("a run that never started has no session, and says so", () => {
    render(<OpenSession run={run(8, { state: "waiting", started_ms: null, can: { halt: true, open_session: false, open_session_why: "never_started" } })} />, root);
    expect(text(".oc.why")).toEqual(["It never started, so it has no session."]);
  });

  it("the kernel's refusal to open one (it went live meanwhile) is shown in its words", async () => {
    vi.stubGlobal("fetch", taking(() => ({ status: 400, body: { error: { code: "invalid", message: "RUN-5 is still going. Halt it first, then open its session.", detail: { reason: "live" } } } })).fetch);
    render(<OpenSession run={ended(5, "finished")} />, root);
    root.querySelector<HTMLButtonElement>("button.openclaude")!.click();
    await vi.waitFor(() => expect(text(".oc .err")).toEqual(["RUN-5 is still going. Halt it first, then open its session."]));
  });
});

describe("the sessions that are open", () => {
  const read = (rows = [terminal(12), terminal(10, { product: { id: "quill", name: "Quill", href: "/p/quill" }, href: "/p/quill/terminal/RUN-10", at: null, of_run: "RUN-4", line: 2, machine: { id: "m-2", name: "the loft", here: false } })]) => ({ frame: frame([PRODUCTS]), runs: rows, more: false });

  it("reads the live terminals of every Product", async () => {
    const k = taking(() => ({ status: 200, body: read() }));
    vi.stubGlobal("fetch", k.fetch);
    await terminalsPage.read(parse("/terminals", ""));
    expect(k.calls[0]!.url).toBe("/api/runs?kind=terminal&state=live&limit=200");
  });

  it("lists each with where it was opened, since when, and a link to it", () => {
    render(<terminalsPage.View data={read()} route={parse("/terminals", "")} again={nothing} />, root);
    expect(text("h1")).toEqual(["Coding agent sessions"]);
    expect(text("section.sec .sech")).toEqual(["Open coding agent sessions · 2"]);
    expect([...root.querySelectorAll("table.sessions td.id a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/terminal/RUN-12", "/p/quill/terminal/RUN-10"]);
    expect(text("table.sessions td.wh")).toEqual(["FEA-9 Invite a reader by nameLantern · line 1", "Quill, on the session of RUN-4Quill · line 2 · on the loft"]);
    expect(text("table.sessions td.st2")).toEqual(["03-21 11:56open, 4 min", "03-21 11:56open, 4 min"]);
  });

  it("End halts that one session, in its own Product, and reads the list again", async () => {
    const k = taking(() => ({ status: 200, body: { halted: [], terminals: ["RUN-10"], held: false, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<terminalsPage.View data={read()} route={parse("/terminals", "")} again={again} />, root);
    root.querySelectorAll<HTMLButtonElement>("button.end")[1]!.click();
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/halt", { product: "quill", run: "RUN-10" }]);
    expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
  });

  it("says how to open one when none is open", () => {
    render(<terminalsPage.View data={read([])} route={parse("/terminals", "")} again={nothing} />, root);
    // The list is one Section with a header line and no fold; its fact says none is open.
    expect(text("section.sec .sech")).toEqual(["Open coding agent sessions · none"]);
    expect(root.querySelector("section.sec button.secw")).toBeNull();
    expect(root.querySelector("table")).toBeNull();
    expect(text(".card .fine")[0]).toContain("Start a session from a Product’s Runs tab");
  });

  it("are on the Product's Runs tab too, when it has any", async () => {
    render(<productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    const sessions = 'section.sec[data-section="sessions"]';
    expect(root.querySelector(sessions)).toBeNull();
    render(null, root);
    render(<productPage.View data={productPlace({ terminals: [terminal(12)] })} route={parse("/p/lantern", "")} again={nothing} />, root);
    expect(root.querySelector(sessions)).toBeNull();
    render(null, root);
    render(<productPage.View data={productPlace({ terminals: [terminal(12)] })} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    // The header counts the sessions on Runs.
    expect(text(sessions + " .secw .t")).toEqual(["Open Claude Code sessions"]);
    // One short fact, how many; whose they are and how they are counted is its hover.
    expect(text(sessions + " .secw .f")).toEqual(["\u00b7 1"]);
    expect(root.querySelector(sessions + " .secw .f span[title]")!.getAttribute("title")).toBe("Yours; their cost is not counted by run");

    await vi.waitFor(() => expect(root.querySelector(sessions + " td.id a")).not.toBeNull());
    expect([...root.querySelectorAll(sessions + " td.id a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/terminal/RUN-12"]);
    expect(root.querySelectorAll(sessions + " button.end").length).toBe(1);
  });

  it("links to all coding agent sessions from the Products breadcrumb", async () => {
    for (const path of [[PRODUCTS], [PRODUCTS, LANTERN]]) {
      render(<TopBar frame={frame(path)} live />, root);
      root.querySelector<HTMLElement>('.jump summary')!.click();
      await vi.waitFor(() => expect(text('.jump a[href="/terminals"]')).toEqual(["Coding agent sessions"]));
      render(null, root);
    }
  });

  it("keep a script tag in a name as text", () => {
    const SCRIPT = "<script>window.broken = 1</script>";
    render(<terminalsPage.View data={read([terminal(12, { at: { id: "FEA-9", name: SCRIPT, href: "/p/lantern/f/FEA-9" }, of_run: SCRIPT, machine: { id: "m", name: SCRIPT, here: false } })])} route={parse("/terminals", "")} again={nothing} />, root);
    expect(root.querySelector("script")).toBeNull();
    expect(text("td.wh")[0]).toContain(SCRIPT);
  });
});
