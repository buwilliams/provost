// The last pass, put together: what the HUD draws from fields the kernel now gives. The record's own card on history
// (what was noticed, both ends of a branch moved by another hand, his ruling), what a delete would remove as the
// kernel's preview says it, a file given with his words, the kernel's own word for work that waits to be woken, a
// run's model and a sign-in that ran out, a Task marked running with no run, and spend that nothing bounds.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { sectionsOpenHere } from "./open_support";
import type { RecordSaid } from "../src/api";
import { FILE_MOST, takeFile } from "../src/frame/Talk";
import { RecordCard } from "../src/pages/History";
import { page as leavingPage } from "../src/pages/Leaving";
import { DeleteProduct, previewWords, thingPreviewWords } from "../src/parts/Delete";
import type { ProductDeletePreview } from "../src/parts/Delete";
import { TaskTable } from "../src/parts/rows";
import { RunTable, endWords, loud } from "../src/parts/runs";
import { givenHref } from "../src/parts/says";
import { WorkStrip, workLoud } from "../src/parts/work";
import { parse } from "../src/router";
import { T0 } from "./frame_made_up";
import { leavingRead } from "./leaving_made_up";
import { task } from "./pages_made_up";
import { ended, run, work } from "./runs_made_up";
import { kernelOf, until } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string, within: ParentNode = root) => [...within.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const tick = () => new Promise((done) => setTimeout(done, 0));
function press(label: string): void {
  const button = [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label);
  if (button === undefined) throw new Error("no button reads " + label);
  button.click();
}

const SAID = [
  { at_ms: T0 - 3600000, text: "1 entry was found written and not committed at the start; it is committed now." },
  { at_ms: T0, text: "A file was put back from the last commit." },
];
const MOVED: RecordSaid["moved"] = { ours: { change: 212, commit: "9b1d3e5a", at_ms: T0 }, theirs: { change: 210, commit: "4f2a91c0", at_ms: T0 + 60000 }, ours_only: 2, theirs_only: 1 };

describe("the record's own card at the head of history", () => {
  it("lists what Provost did or found unasked, newest first, and is not drawn with nothing to say", async () => {
    window.localStorage.clear();
    render(<RecordCard record={{ said: SAID, said_before: 4, moved: null }} product="lantern" name="Lantern" zone="UTC" again={() => {}} />, root);
    // A Section of its own, closed until he opens it: its header line says how many.
    expect(text("section.sec .sech")).toEqual(["▸What Provost noticed · 2"]);
    expect(root.querySelector("ul.noticed")).toBeNull();
    root.querySelector<HTMLButtonElement>("section.sec button.secw")!.click();
    await until("it opens", () => root.querySelector("ul.noticed") !== null);
    expect(text(".recsaid p.fine")).toEqual(["What Provost did or found about this record, unasked, since it last started; newest first; 4 earlier not shown."]);
    expect(text(".recsaid ul.noticed li")).toEqual(["03-21 12:00 A file was put back from the last commit.", "03-21 11:00 1 entry was found written and not committed at the start; it is committed now."]);
    expect(root.querySelector(".ends")).toBeNull();
    render(<RecordCard record={{ said: [], said_before: 0, moved: null }} product="lantern" name="Lantern" zone="UTC" again={() => {}} />, root);
    expect(root.querySelector(".recsaid")).toBeNull();
    expect(root.querySelector("section.sec")).toBeNull();
  });

  it("shows both ends of a branch moved by another hand, and sends his ruling only after he confirms what is lost", async () => {
    const calls = kernelOf({ "POST /api/change": () => ({ kind: "product", id: "lantern", ruled: "theirs", over: null, dropped: 2, change: 211, record: {} }) });
    const again = vi.fn();
    window.localStorage.clear();
    render(<RecordCard record={{ said: [], said_before: 0, moved: MOVED }} product="lantern" name="Lantern" zone="UTC" again={again} />, root);
    // While it stands moved, "The record" is the first Section, open and loud.
    expect(text("section.sec.open .sech")).toEqual(["▾The record · moved by another hand"]);
    expect(root.querySelector('section.sec[data-first="true"] .f.loud')).not.toBeNull();
    expect(text(".ends dd.ours")).toEqual(["change 212, commit 9b1d3e5a, 03-21 12:00. 2 changes are here and not on the remote."]);
    expect(text(".ends dd.theirs")).toEqual(["change 210, commit 4f2a91c0, 03-21 12:01. 1 change is there and not here."]);
    press("Keep this machine's…");
    await tick();
    expect(text(".ends .delask")[0]).toContain("This machine's record is pushed over what is on the remote, and the 1 change there only is gone from the branch.");
    press("No");
    await tick();
    press("Keep the remote's…");
    await tick();
    expect(text(".ends .delask")[0]).toContain("This machine's record is replaced by the remote's, and the 2 changes written here only are gone.");
    expect(calls).toEqual([]);
    press("Yes, the remote's stands");
    await until("the ruling", () => calls.length === 1);
    expect(calls[0]!.body).toEqual({ product: "lantern", thing: "lantern", record: "theirs" });
    await until("read again", () => again.mock.calls.length === 1);
    expect(text(".ruled")).toEqual(["The remote's record stands here now; 2 changes written here only were dropped."]);
  });

  it("says a refusal and changes nothing", async () => {
    kernelOf({ "POST /api/change": () => ({ status: 400, body: { error: { code: "invalid", message: "the remote moved again since it was shown", detail: { field: "record" } } } }) });
    render(<RecordCard record={{ said: [], said_before: 0, moved: { ...MOVED!, theirs: { change: null, commit: null, at_ms: null }, theirs_only: null } }} product="lantern" name="Lantern" zone="UTC" again={() => {}} />, root);
    expect(text(".ends dd.theirs")).toEqual(["could not be read. How many changes it holds that this machine does not is not known."]);
    press("Keep this machine's…");
    await tick();
    press("Yes, this machine's stands");
    await until("the refusal", () => root.querySelector(".recsaid .err") !== null);
    expect(text(".recsaid .err")).toEqual(["Nothing was changed: the remote moved again since it was shown"]);
  });
});

describe("what a delete would remove, as the kernel's preview says it", () => {
  const preview = (over: Partial<ProductDeletePreview["removes"]> = {}, keeps: Partial<ProductDeletePreview["keeps"]> = {}): ProductDeletePreview => ({
    preview: true,
    name: "Lantern",
    removes: { record_here: true, remote_branch: "removed", code_here: false, work_folders: true, tokens: 2, secrets: 1, runs_ended: 1, unpushed: 0, work_branch: null, ...over },
    keeps: { code: true, remote: "git@host.test:made-up/lantern.git", devs_up: [], machines_up: [], ...keeps },
  });

  it("says the code stays, what else goes, and loud what goes on costing", () => {
    const said = previewWords(preview({ unpushed: 3 }, { devs_up: [{ line: 4, letter: "B", address: "http://dev-b.test" }], machines_up: ["build-1"] }));
    expect(said.map((row) => row.text)).toEqual([
      "All that Provost keeps of it on this machine: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.",
      "Its code is not touched: it stays at git@host.test:made-up/lantern.git.",
      "Provost's own branch on its remote is removed. The Product's code there, and its other branches, are not touched.",
      "3 changes written here are not on the remote yet, and are lost.",
      "Also removed: 2 tokens, 1 secret you gave, the working copies and folders Provost made for it.",
      "The 1 run at work for it is ended.",
      "Not stopped by this: 1 DEV that is up (http://dev-b.test). It goes on costing until it is taken down on its host.",
      "Not stopped by this: its machine build-1, recorded as up. It goes on costing until stopped on the host.",
    ]);
    expect(said.filter((row) => row.loud).length).toBe(3);
    const two = previewWords(preview({}, { devs_up: [{ line: 4, letter: "B", address: null }, { line: 5, letter: null, address: null }] }));
    expect(two.at(-1)!.text).toBe("Not stopped by this: 2 DEVs that are up (variation B's, line 5's). They go on costing until they are taken down on their host.");
    const alone = previewWords(preview({ remote_branch: "no_remote", code_here: true, tokens: 0, secrets: 0, work_folders: false, runs_ended: 0 }, { code: false, remote: null }));
    expect(alone.map((row) => [row.text, row.loud])[1]).toEqual(["Its code is on this machine only, in a repository Provost made, and goes too: it is gone for good.", true]);
    expect(alone.at(-1)!.text).toBe("Nothing runs for it now.");
    // A Product brought in on a work branch Provost made: what becomes of that branch is said after Provost's own.
    const branch = (fate: "removed" | "left_with_work" | "not_there" | "not_known") => previewWords(preview({ work_branch: { name: "agents-work", fate } }))[3]!.text;
    expect(branch("removed")).toBe("The branch agents-work, which Provost made there and nothing was landed on, is removed too.");
    expect(branch("left_with_work")).toBe("The branch agents-work, which Provost made there, holds work now and is left.");
    expect(branch("not_known")).toBe("The branch agents-work, which Provost made there, is removed only if nothing was landed on it: the remote could not be asked just now.");
    expect(branch("not_there")).toBe("Also removed: 2 tokens, 1 secret you gave, the working copies and folders Provost made for it.");
  });

  it("is asked for when he presses Delete, written nowhere, and drawn in place of the page's own words", async () => {
    const calls = kernelOf({ "POST /api/delete": () => preview() });
    render(<DeleteProduct product="lantern" name="Lantern" remote={true} running={1} />, root);
    press("Delete Lantern…");
    await until("the preview", () => root.querySelector("ul.delwhat.told") !== null);
    expect(calls.map((call) => call.body)).toEqual([{ product: "lantern", preview: true }]);
    expect(text("ul.delwhat.told li")[1]).toBe("Its code is not touched: it stays at git@host.test:made-up/lantern.git.");
  });

  it("adds, for one thing, the asks that lapse, what still names it and the runs it does not end", () => {
    expect(thingPreviewWords({ preview: true, id: "FEA-9", removes: { thing: true, asks_lapsed: ["ASK-3"] }, keeps: { history: true, named_by: [{ kind: "task", id: "TSK-14", name: "Draw it" }], runs_live: ["RUN-7"] } })).toBe(
      "Lapses: ASK-3. Still names it: TSK-14. A run is at work on it and is not ended by this: RUN-7.",
    );
    expect(thingPreviewWords({ preview: true, id: "FEA-9", removes: { thing: true, asks_lapsed: [] }, keeps: { history: true, named_by: [], runs_live: [] } })).toBe("");
  });
});

describe("a file given with his words", () => {
  const picked = (name: string, body: string) => ({ name, text: async () => body });

  it("is taken as text, whole; one that is not text, is empty or is too long is refused in a sentence", async () => {
    const keep = vi.fn();
    const refuse = vi.fn();
    await takeFile(picked("notes.md", "# Notes\n"), keep, refuse);
    expect(keep.mock.calls).toEqual([[{ name: "notes.md", text: "# Notes\n" }]]);
    await takeFile(picked("photo.png", "\u0000PNG"), keep, refuse);
    await takeFile(picked("none.txt", ""), keep, refuse);
    await takeFile(picked("long.txt", "x".repeat(FILE_MOST + 1)), keep, refuse);
    expect(keep.mock.calls.length).toBe(1);
    expect(refuse.mock.calls.map((call) => call[0])).toEqual([
      "photo.png is not a text file. A file given with your words is text; nothing was taken.",
      "none.txt is empty; nothing was taken.",
      "long.txt is longer than 200,000 characters, the most a file given with words may hold; nothing was taken.",
    ]);
  });

  it("is read among the documents of the line his words were said on", () => {
    expect(givenHref("/p/lantern/history")).toBe("/p/lantern/configure?tab=documents");
    expect(givenHref("/p/lantern/history?v=3")).toBe("/p/lantern/configure?tab=documents&v=3");
    expect(givenHref(null)).toBeNull();
  });
});

describe("work that is owed", () => {
  /** The strip's figures as he reads them: "Label: value", in order. */
  const figures = (w: ReturnType<typeof work>) => {
    render(null, root);
    render(<WorkStrip product="lantern" productHref="/p/lantern" work={w} zone="UTC" again={() => {}} />, root);
    return [...root.querySelectorAll("dl.workstrip .wf")].map((f) => (f.querySelector("dt")!.textContent ?? "").trim() + ": " + (f.querySelector("dd")!.textContent ?? "").replace(/\s+/g, " ").trim());
  };

  it("is said as figures: what is ready, when Provost starts the next session, and what waits on him or on a date", () => {
    const owed = { ready: 2, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null };
    expect(figures(work({ owed }))).toEqual(["Running: 0", "Features ready: 2"]);
    // Sessions that settled nothing wait longer each time: the time of the next is said, and it is loud.
    const braked = work({ owed: { ...owed, idle_sessions: 2 }, again_at_ms: Date.UTC(2026, 2, 21, 14, 2) });
    expect(figures(braked)).toEqual(["Running: 0", "Features ready: 2", "Next session: 14:02", "Settled nothing: the last 2 sessions"]);
    expect([workLoud(braked), workLoud(work({ owed }))]).toEqual([true, false]);
    // What is his holds only the Feature it names; a Release past its due date holds its own Features.
    expect(figures(work({ owed: { ...owed, his: 1 } }))).toContain("Need your answer: 1 Feature");
    expect(figures(work({ owed: { ...owed, stopped: 3 } }))).toContain("Wait on a due date: 3 Features");
  });

  it("where a budget, his limit or a date is reached, the first figure says what is reached", () => {
    const owed = { ready: 1, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null };
    const release = { id: "REL-1", name: "First throw", href: "/p/lantern/r/REL-1" };
    expect(figures(work({ owed, short: { what: "product_cap", release } }))[0]).toBe("Stopped: budget of First throw reached");
    expect(figures(work({ owed, short: { what: "stretch_limit", release: null } }))[0]).toBe("Stopped: your limit for this stretch reached");
    expect(figures(work({ owed: { ...owed, ready: 0, stopped: 2 }, short: { what: "due", release } }))[0]).toBe("Stopped: due date of First throw reached");
  });

  it("names the Features the agents parked, which nothing starts again by itself", () => {
    const parked = [{ id: "FEA-4", name: "Count the skips", href: "/p/lantern/f/FEA-4" }];
    expect(figures(work({ parked_features: 1, parked, features_left: 1 }))).toEqual(["Running: 0", "Parked by the agents: 1: FEA-4"]);
    expect(figures(work({ parked_features: 7, parked, features_left: 3 }))).toEqual(["Running: 0", "Parked by the agents: 7: FEA-4 and more"]);
  });

  it("shows under the line's session the Features its agents are at: who works what", () => {
    const features = [{ id: "FEA-14", name: "Keep a page", href: "/p/lantern/f/FEA-14" }, { id: "FEA-15", name: "Say what is kept", href: "/p/lantern/f/FEA-15" }];
    render(<RunTable rows={[run(7, { kind: "coordinating", task: null, features }), run(8, { kind: "coordinating", task: null })]} now={T0} zone="UTC" again={() => {}} />, root);
    expect(text("tbody tr:first-child td.wh")[0]).toContain("The line\u2019s session, with an agent at each of: FEA-14, FEA-15");
    expect([...root.querySelectorAll("tbody tr:first-child td.wh a")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([["FEA-14", "/p/lantern/f/FEA-14"], ["FEA-15", "/p/lantern/f/FEA-15"]]);
    expect(text("tbody tr:nth-child(2) td.wh")[0]).toContain("The line\u2019s session");
  });

  it("says a sign-in that ran out as that, loud, and not as a crash", () => {
    expect(endWords("not_signed_in", null)).toBe("ended: the agent tool is not signed in on this machine");
    expect(loud(ended(4, "not_signed_in"))).toBe(true);
  });

  it("shows a Task in his three words: one kept as ready, running or parked before agents worked Features is open", () => {
    const rows = [task(13, { state: "finished" }), task(14, { state: "running", open: true }), task(15, { state: "parked", open: true, result: "it cannot be done here" }), task(16, { state: "ready", open: true, loop: null }), task(17, { state: "dropped" })];
    render(<TaskTable rows={rows} label="loop" by={null} />, root);
    // Open first, then what is closed.
    expect([...root.querySelectorAll("tbody tr")].map((row) => [row.querySelector("td.id")!.textContent, row.querySelector("td.stt")!.textContent])).toEqual([
      ["TSK-14", "open"],
      ["TSK-15", "open"],
      ["TSK-16", "open"],
      ["TSK-13", "finished"],
      ["TSK-17", "dropped"],
    ]);
    expect(text("thead th")).toEqual(["Task", "State", "What", "Made in loop", "How it closed", ""]);
    expect(text("tbody tr:nth-child(2)")[0]).toContain("it cannot be done here");
    expect(root.textContent).not.toMatch(/paused|parked|running/);
  });
});

describe("leaving, where nothing bounds the spend", () => {
  it("says so, loud, and names the Product's machines that are up", () => {
    sectionsOpenHere();
    const Leaving = leavingPage.View;
    render(<Leaving data={leavingRead({ unbounded: true, machines_up: ["build-1", "preview-1"] })} route={parse("/p/lantern/leaving", "")} again={() => {}} />, root);
    expect(text(".bill-card .unbounded")).toEqual(["No limit is set: Lantern has no budget of its own, no open Release has one, and you have set no limit for this stretch."]);
    expect(text(".bill-card .machsup")[0]).toContain("Its machines build-1, preview-1 are recorded as up; they cost by the hour whether or not anything runs.");
    render(<Leaving data={leavingRead()} route={parse("/p/lantern/leaving", "")} again={() => {}} />, root);
    expect(root.querySelector(".bill-card .unbounded")).toBeNull();
    expect(root.querySelector(".bill-card .machsup")).toBeNull();
  });
});
