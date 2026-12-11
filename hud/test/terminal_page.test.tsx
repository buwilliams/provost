// The terminal's page: the kernel's screen first and then its size, keys to the session and nowhere else,
// the top line in plain words, how it ended, and nothing of the session's bytes or names ever drawn as HTML.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { render } from "preact";
import type { ComponentChildren } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as terminalPage } from "../src/pages/Terminal";
import { page as terminalsPage } from "../src/pages/Terminals";
import { parse } from "../src/router";
import { fromBase64 } from "../src/terminal/stream";
import { screens } from "../src/terminal/screen";
import { taking } from "./figures_made_up";
import { PRODUCTS, frame } from "./frame_made_up";
import { ended } from "./runs_made_up";
import { FakeEvents, FakeScreen, terminal, terminalRead, top } from "./terminal_made_up";

const realMake = screens.make;
let root: HTMLElement;
let screen: FakeScreen;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  FakeEvents.made = [];
  vi.stubGlobal("EventSource", FakeEvents);
  screens.make = () => (screen = new FakeScreen());
  window.history.pushState(null, "", "/p/lantern/terminal/RUN-12");
});
afterEach(() => {
  render(null, root);
  root.remove();
  screens.make = realMake;
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

const AT = parse("/p/lantern/terminal/RUN-12", "");
const OK = () => ({ status: 200, body: { ok: true } });
const tick = () => new Promise((done) => setTimeout(done, 0));
const text = (selector: string) => (root.querySelector(selector)?.textContent ?? "").replace(/\s+/g, " ").trim();
const typedOf = (body: unknown) => new TextDecoder().decode(fromBase64((body as { keys: string }).keys));

async function draw(again = vi.fn(), data = terminalRead()) {
  render(<terminalPage.View data={data} route={AT} again={again} />, root);
  // The stream is opened once the page is drawn; a run that is no terminal opens none.
  if (data.run.kind === "terminal") await vi.waitFor(() => expect(FakeEvents.made.length).toBe(1));
  else await tick();
  return FakeEvents.made[0]!;
}

describe("the terminal's page", () => {
  it("reads the row of its run, and opens one stream at the run's address", async () => {
    const k = taking(() => ({ status: 200, body: terminalRead() }));
    vi.stubGlobal("fetch", k.fetch);
    await terminalPage.read(AT);
    expect(k.calls[0]!.url).toBe("/api/run?product=lantern&run=RUN-12&limit=1");
    await draw();
    expect(FakeEvents.made.map((source) => source.url)).toEqual(["/terminal/RUN-12/stream?product=lantern"]);
    expect(text(".hd h1")).toBe("RUN-12FEA-9 Invite a reader by name");
    // The head holds End alone: no "back" link, the breadcrumb goes back.
    expect(root.querySelector(".hd a.back")).toBeNull();
    expect([...root.querySelectorAll(".hd-r > *")].map((part) => part.textContent)).toEqual(["End"]);
    expect(text(".termfoot .lv")).toBe("not live");
  });

  it("on `screen` clears, takes the kernel's size, writes the bytes, and only then sends its own size, once", async () => {
    const k = taking(OK);
    vi.stubGlobal("fetch", k.fetch);
    const stream = await draw();
    expect(k.calls.length).toBe(0);
    stream.screen("held ❯ ", { cols: 100, rows: 30 });
    await tick();
    expect(screen.did).toEqual(["reset", "resize 100x30", "write 9", "fit"]);
    expect(screen.written[0]).toBeInstanceOf(Uint8Array);
    expect(k.calls.length).toBe(1);
    expect([k.calls[0]!.method, k.calls[0]!.url]).toEqual(["POST", "/api/terminal/type"]);
    expect(k.calls[0]!.body).toEqual({ product: "lantern", run: "RUN-12", cols: 120, rows: 40 });
    expect(text(".termfoot .lv")).toBe("live");
  });

  it("sends the new size when his window is resized, once it holds still", async () => {
    const k = taking(OK);
    vi.stubGlobal("fetch", k.fetch);
    const stream = await draw();
    stream.screen("");
    await tick();
    vi.useFakeTimers();
    screen.size = { cols: 90, rows: 20 };
    window.dispatchEvent(new Event("resize"));
    window.dispatchEvent(new Event("resize"));
    window.dispatchEvent(new Event("resize"));
    await vi.advanceTimersByTimeAsync(100);
    expect(k.calls.length).toBe(1);
    await vi.advanceTimersByTimeAsync(200);
    expect(k.calls.length).toBe(2);
    expect(k.calls[1]!.body).toEqual({ product: "lantern", run: "RUN-12", cols: 90, rows: 20 });
  });

  it("sends what he types as bytes to terminal/type, with a fresh key, and gives `out` to xterm's write", async () => {
    const k = taking(OK);
    vi.stubGlobal("fetch", k.fetch);
    const stream = await draw();
    stream.screen("");
    await tick();
    screen.typed("ls é\r");
    await tick();
    expect(k.calls.length).toBe(2);
    expect(typedOf(k.calls[1]!.body)).toBe("ls é\r");
    expect(k.calls[1]!.body).toMatchObject({ product: "lantern", run: "RUN-12" });
    expect(k.calls[1]!.headers["Idempotency-Key"]).not.toBe(k.calls[0]!.headers["Idempotency-Key"]);
    stream.out("ls é\r\n");
    expect(screen.text()).toBe("ls é\r\n");
  });

  it("keeps nothing he typed: no storage is written", async () => {
    vi.stubGlobal("fetch", taking(OK).fetch);
    const stream = await draw();
    stream.screen("");
    await tick();
    screen.typed("a made-up secret word");
    await tick();
    expect(JSON.stringify({ ...window.localStorage }) + JSON.stringify({ ...window.sessionStorage })).not.toContain("made-up secret");
    expect(root.innerHTML).not.toContain("made-up secret");
  });

  it("on `end` says how it ended, reads its row again, and types nothing more", async () => {
    const k = taking(OK);
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    const stream = await draw(again);
    stream.screen("");
    await tick();
    stream.say("end", { how: "idle" });
    await tick();
    expect(text(".termfoot .ended")).toBe("This session has ended. It was closed after sitting idle. Nothing more is typed into it.");
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelector("button.end")).toBeNull();
    expect(root.querySelector(".hd-r")).toBeNull();
    const before = k.calls.length;
    screen.typed("more");
    window.dispatchEvent(new Event("resize"));
    await new Promise((done) => setTimeout(done, 250));
    expect(k.calls.length).toBe(before);
    expect(stream.readyState).toBe(2);
  });

  it("offers `Open it again` when the kernel says the session can be opened, and goes to the terminal it answers", async () => {
    const opened = terminal(13);
    const k = taking((call) => (call.url === "/api/terminal/open" ? { status: 200, body: { terminal: opened, existing: false } } : OK()));
    vi.stubGlobal("fetch", k.fetch);
    const row = terminal(12, { state: "ended", end: { how: "halted", turn: null, note: null }, can: { halt: false, open_session: true, open_session_why: null } });
    const stream = await draw(vi.fn(), terminalRead(row));
    stream.screen("as it was left", { ended: true });
    await tick();
    expect(text(".termfoot .ended")).toBe("This session has ended. You ended it. Nothing more is typed into it. Open it again");
    expect(k.calls.length).toBe(0);
    root.querySelector<HTMLButtonElement>("button.openagain")!.click();
    await vi.waitFor(() => expect(window.location.pathname).toBe("/p/lantern/terminal/RUN-13"));
    expect(k.calls[0]!.body).toMatchObject({ product: "lantern", run: "RUN-12" });
  });

  it("says `not live` when the stream drops, and draws the kernel's screen afresh when it is back", async () => {
    vi.stubGlobal("fetch", taking(OK).fetch);
    const stream = await draw();
    stream.screen("one");
    await tick();
    stream.drop(false);
    await tick();
    expect(text(".termfoot .lv")).toBe("not live");
    stream.screen("two");
    await tick();
    expect(text(".termfoot .lv")).toBe("live");
    expect(screen.did.filter((did) => did === "reset").length).toBe(2);
  });

  it("says the top line in plain words: where it is, a run at work there, a copy of what was pushed, and always that it is not kept", async () => {
    vi.stubGlobal("fetch", taking(OK).fetch);
    const stream = await draw();
    expect(text(".termtop")).toBe("What you type here reaches this session only. It is not kept as your words; to make it stand, tell Provost.");
    stream.screen("", { top: top({ runs_at_work: ["RUN-7", "RUN-9"], idle_minutes: 45 }) });
    await tick();
    expect(text(".termtop .where")).toBe("In /srv/provost/work/lantern/line-1, line 1, branch main.");
    expect(text(".termtop .atwork")).toBe("A run is at work here: RUN-7, RUN-9.");
    expect([...root.querySelectorAll(".termtop .atwork a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/run/RUN-7", "/p/lantern/run/RUN-9"]);
    expect(root.querySelector(".termtop .pushed")).toBeNull();
    expect(text(".termtop .only")).toBe("What you type here reaches this session only. It is not kept as your words; to make it stand, tell Provost.");
    expect(text(".termtop .idle")).toBe("Ends after 45 idle minutes.");
    stream.say("top", top({ pushed_only: true, of_run: "RUN-5", line: 2, branch: "provost/line-2" }));
    await tick();
    expect(text(".termtop .pushed")).toBe("This is a copy of what that line has pushed.");
    expect(text(".termtop .of")).toBe("This is the session of RUN-5.");
    expect(root.querySelector(".termtop .atwork")).toBeNull();
    expect(text(".termtop .where")).toBe("In /srv/provost/work/lantern/line-1, line 2, branch provost/line-2.");
  });

  it("End halts this one run and reads the page again", async () => {
    const k = taking(() => ({ status: 200, body: { halted: [], terminals: ["RUN-12"], held: false, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    await draw(again);
    root.querySelector<HTMLButtonElement>(".hd-r button.end")!.click();
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/halt", { product: "lantern", run: "RUN-12" }]);
  });

  it("closes its stream and its screen when the page is left, and when it is hidden holds no connection", async () => {
    vi.stubGlobal("fetch", taking(OK).fetch);
    const stream = await draw();
    stream.screen("");
    await tick();
    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    expect(stream.readyState).toBe(2);
    Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    expect(FakeEvents.made.length).toBe(2);
    render(null, root);
    await vi.waitFor(() => expect(FakeEvents.made[1]!.readyState).toBe(2));
    expect(screen.disposed).toBe(true);
  });

  it("says so at an address that names a run which is no terminal, and opens no stream", async () => {
    await draw(vi.fn(), terminalRead(ended(5, "finished")));
    expect(text(".notterm")).toBe("RUN-5 is not a terminal of yours. Open its page");
    expect(FakeEvents.made.length).toBe(0);
  });
});

describe("nothing an agent or a program wrote is drawn as HTML on the terminal's page", () => {
  const SCRIPT = '<script>window.broken = 1</script><img src=x onerror="window.broken = 1">';

  it("gives the session's bytes to xterm's write only: they are never in the page's own markup", async () => {
    vi.stubGlobal("fetch", taking(OK).fetch);
    const stream = await draw();
    stream.screen(SCRIPT);
    stream.out(SCRIPT);
    await tick();
    expect(screen.text()).toBe(SCRIPT + SCRIPT);
    expect(root.innerHTML).not.toContain("window.broken");
    expect(root.querySelector("script, img")).toBeNull();
  });

  it("keeps a script tag in the working copy, the branch, a run's number, the window's title and the names as text", async () => {
    vi.stubGlobal("fetch", taking(OK).fetch);
    const row = terminal(12, { at: { id: "FEA-9", name: SCRIPT, href: "/p/lantern/f/FEA-9" }, product: { id: "lantern", name: SCRIPT, href: "/p/lantern" } });
    const stream = await draw(vi.fn(), terminalRead(row));
    stream.screen("", { top: top({ working_copy: SCRIPT, branch: SCRIPT, runs_at_work: [SCRIPT], of_run: SCRIPT }) });
    await tick();
    screen.titled(SCRIPT);
    await tick();
    expect(root.querySelector("script, img")).toBeNull();
    expect((window as unknown as { broken?: number }).broken).toBeUndefined();
    expect(text(".termtop .where")).toContain(SCRIPT);
    expect(text(".hd h1")).toContain(SCRIPT);
    expect(text(".termfoot .title")).toBe(SCRIPT.slice(0, 120));
    for (const link of root.querySelectorAll(".termtop a")) expect(link.getAttribute("href")!.startsWith("/p/lantern/run/")).toBe(true);
  });

  it("has no line of code in the terminal's files that sets HTML", () => {
    const src = join(__dirname, "..", "src");
    const files = [...readdirSync(join(src, "terminal")).map((name) => join(src, "terminal", name)), join(src, "pages", "Terminal.tsx"), join(src, "pages", "Terminals.tsx"), join(src, "parts", "OpenClaude.tsx")];
    expect(files.length).toBeGreaterThanOrEqual(6);
    for (const file of files) expect(readFileSync(file, "utf8"), file).not.toMatch(/innerHTML|outerHTML|insertAdjacentHTML|dangerouslySetInnerHTML|document\.write/);
  });
});

describe("the open sessions: Halt everything is in the Menu", () => {
  const LIST = parse("/terminals", "");
  const read = (rows = [terminal(12)]) => ({ frame: frame([PRODUCTS]), runs: rows, more: false });
  const all = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
  function inMenu(at: { again: () => void; close: () => void }, data = read()): void {
    render(
      <div id="menu" role="menu">
        {terminalsPage.menu!(data, LIST, at) as ComponentChildren}
      </div>,
      root,
    );
  }

  it("is not on the page, where each session keeps its own End", () => {
    render(<terminalsPage.View data={read()} route={LIST} again={() => {}} />, root);
    expect(root.querySelector("button.haltmany")).toBeNull();
    expect(root.querySelector("p.everything")).toBeNull();
    expect(all("button.end")).toEqual(["End"]);
  });

  it("is the Menu's entry while a session is open, and none when none is", () => {
    inMenu({ again: () => {}, close: () => {} });
    expect(all("#menu button")).toEqual(["Halt everything"]);
    expect(root.querySelector("#menu button.haltmany")?.getAttribute("title")).toContain("End every session here, and stop every agent of every Product");
    expect(terminalsPage.menu!(read([]), LIST, { again: () => {}, close: () => {} })).toBeNull();
  });

  it("posts halt with nothing named, reads the list again and closes the Menu", async () => {
    const k = taking(() => ({ status: 200, body: { halted: ["RUN-7"], terminals: ["RUN-12"], held: true, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const [again, close] = [vi.fn(), vi.fn()];
    inMenu({ again, close });
    root.querySelector<HTMLButtonElement>("#menu button.haltmany")!.click();
    await vi.waitFor(() => expect(close).toHaveBeenCalledTimes(1));
    expect(again).toHaveBeenCalledTimes(1);
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/halt", {}]);
  });

  it("a refusal stays under the entry in the kernel's words, and the Menu stays open", async () => {
    vi.stubGlobal("fetch", taking(() => ({ status: 400, body: { error: { code: "invalid", message: "The record is read-only, so nothing can be halted from here.", detail: {} } } })).fetch);
    const [again, close] = [vi.fn(), vi.fn()];
    inMenu({ again, close });
    root.querySelector<HTMLButtonElement>("#menu button.haltmany")!.click();
    await vi.waitFor(() => expect(all("#menu .err[role=alert]")).toEqual(["The record is read-only, so nothing can be halted from here."]));
    expect([again.mock.calls.length, close.mock.calls.length]).toEqual([0, 0]);
    expect(all("#menu button")).toEqual(["Halt everything"]);
  });
});
