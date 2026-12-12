// Whatever an agent wrote (a command, a result, a note, an agent package, a diff, a commit's subject, a role) is drawn as text.
// These words would run, or load, if they were ever drawn as HTML.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { RunEvent, RunRow } from "../src/api";
import { page as featurePage } from "../src/pages/Feature";
import { page as productPage } from "../src/pages/Product";
import { page as runPage } from "../src/pages/Run";
import { parse } from "../src/router";
import { feature, featurePlace, kernel, productPlace } from "./pages_made_up";
import { agentPackage, commit, event, run, runRead, work } from "./runs_made_up";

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

const nothing = () => {};

/** The words are on the page as they were written, at least `times` times, and made no element. */
function drawnAsText(times: number) {
  expect(root.querySelectorAll("script, img, iframe, [onerror]").length).toBe(0);
  expect((window as unknown as { struck?: boolean }).struck).toBeUndefined();
  expect(root.textContent!.split(EVIL).length - 1).toBeGreaterThanOrEqual(times);
}

/** A run with the words in every field of its row that holds text. */
function evilRun(over: Partial<RunRow> = {}): RunRow {
  return run(7, {
    id: "RUN-7",
    product: { id: "lantern", name: EVIL, href: "/p/lantern" },
    task: { id: EVIL, name: EVIL, href: "/p/lantern/t/TSK-8" },
    at: { id: EVIL, name: EVIL, href: "/p/lantern/f/FEA-9" },
    role: EVIL,
    machine: { id: "mac-2", name: EVIL, here: false },
    in_flight: EVIL,
    woke: EVIL,
    end: { how: "finished", turn: null, note: EVIL },
    session: EVIL,
    held_by: EVIL,
    of_run: EVIL,
    attempts: 2,
    ...over,
  });
}

describe("a run's row is drawn as text, every field of it", () => {
  it("in the Product Runs list, working, ended and coordinating, excluding terminals", () => {
    const rows = [evilRun(), evilRun({ id: "RUN-6", state: "ended", ended_ms: 1 }), evilRun({ id: "RUN-5", kind: "coordinating", task: null, at: null }), evilRun({ id: "RUN-4", kind: "terminal", task: null })];
    const data = productPlace({ runs: rows, work: work({ machine: { id: "mac-2", name: EVIL, here: false, state: "lost" } }) });
    render(<productPage.View data={data} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    // Each row: the Task's id and name (or the thing a terminal was opened at), its role, its machine, its command or note, who holds it.
    expect([...root.querySelectorAll("table.runs td.id")].map(cell=>cell.textContent)).toEqual(["RUN-7","RUN-6","RUN-5"]);
    drawnAsText(3 * 5);
    // The machine the line works on, in the strip of what stands above the rows.
    expect(root.querySelector('.workstrip .wf[data-figure="machine"]')?.textContent).toContain(EVIL);
  });

  it("in a Feature's Runs section: its fact is a count and holds no word of the run; the pass it names is drawn as text", () => {
    vi.stubGlobal("fetch", kernel(() => ({ runs: [], more: false })).fetch);
    render(<featurePage.View data={featurePlace({ thing: feature(8, { status: "building" }), runs: [evilRun()] })} route={parse("/p/lantern/f/FEA-8", "?tab=runs")} again={nothing} />, root);
    // The fact is how many are at work: what a run is doing (its command, which an agent wrote) is its row's to say.
    expect(root.querySelector("section.sec[data-section=runs] .f")?.textContent).toBe("\u00b7 1 at work");
    drawnAsText(0);
  });

  it("at the head of its own page, with its note, what woke it and its session", () => {
    render(<runPage.View data={runRead({ run: evilRun({ state: "ended", ended_ms: 1 }) })} route={parse("/p/lantern/run/RUN-7", "")} again={nothing} />, root);
    // The Task in the title and in the facts, its role, its machine, what woke it, its note, its session, who holds it.
    drawnAsText(8);
    render(null, root);
    render(<runPage.View data={runRead({ run: evilRun() })} route={parse("/p/lantern/run/RUN-7", "")} again={nothing} />, root);
    expect(root.querySelector(".hd .state")?.textContent).toContain("running: " + EVIL);
    drawnAsText(8);
  });
});

describe("what a run was told, ran and committed is drawn as text", () => {
  // "What it committed" is a Section of the Run tab, closed on arriving: here he has opened it on an earlier visit.
  beforeEach(() => window.localStorage.setItem("provost.section.run.committed", "open"));
  afterEach(() => window.localStorage.removeItem("provost.section.run.committed"));

  it("every field of an event, short or folded, of every kind", () => {
    const kinds: RunEvent["kind"][] = ["start", "says", "command", "result", "provost", "error", "end", "other"];
    const events = [
      ...kinds.map((kind, i) => event(i + 1, { kind, tool: EVIL, text: EVIL })),
      event(9, { tool: null, text: EVIL + "\n" + EVIL.repeat(40), cut: true }),
    ];
    render(<runPage.View data={runRead({ events, events_total: 9 })} route={parse("/p/lantern/run/RUN-7", "?tab=commands")} again={nothing} />, root);
    // Each short event twice (its tool and its text), but the result, which is joined to its command's row
    // and gives its text alone; the long one in its first line and whole.
    drawnAsText(8 * 2 - 1 + 1 + 41);
    expect(root.querySelectorAll("[data-section=commands] table.evts tr").length).toBe(8);
  });

  it("the agent package, the names of its documents, his words in it, and the ids", () => {
    const told = agentPackage({ text: EVIL + "\n# A heading\n" + EVIL, made_of: { task: EVIL, docs: [{ name: EVIL, revision: 1, bytes: 9, whole: true }], words: [{ id: EVIL, text: EVIL }], on_dev: true } });
    render(<runPage.View data={runRead({ package: told })} route={parse("/p/lantern/run/RUN-7", "?tab=package")} again={nothing} />, root);
    expect(root.querySelector("[data-section=package]")!.textContent!.split(EVIL).length - 1).toBe(6);
    expect(root.querySelector("pre.told")?.textContent).toBe(told.text);
    expect(root.querySelector("pre.told")?.children.length).toBe(0);
    drawnAsText(6);
  });

  it("a commit's row and its diff", async () => {
    const hash = commit(1).commit;
    const patch = "diff --git a/x b/x\n+" + EVIL + "\n+<b>bold</b>\n";
    const k = kernel(() => runRead({ diff: { commit: hash, text: patch, cut: false } }));
    vi.stubGlobal("fetch", k.fetch);
    render(<runPage.View data={runRead({ commits: [commit(1, { short: EVIL, subject: EVIL, branch: EVIL })] })} route={parse("/p/lantern/run/RUN-7", "")} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>("button.diffb")!.click();
    await vi.waitFor(() => expect(root.querySelector("pre.diff")?.textContent).toBe(patch));
    expect(root.querySelector("pre.diff")?.children.length).toBe(0);
    expect(root.querySelectorAll("#committed b").length).toBe(0); // nothing from the diff is drawn as markup
    drawnAsText(4);
  });

  it("a refusal's words when a halt or a read fails", async () => {
    vi.stubGlobal("fetch", (async () => new Response(JSON.stringify({ error: { code: "invalid", message: EVIL, detail: {} } }), { status: 400 })) as typeof fetch);
    render(<runPage.View data={runRead({ commits: [commit(1)] })} route={parse("/p/lantern/run/RUN-7", "")} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>("button.halt")!.click();
    root.querySelector<HTMLButtonElement>("button.diffb")!.click();
    await vi.waitFor(() => expect(root.querySelectorAll(".err").length).toBe(2));
    drawnAsText(2);
  });
});

it("keeps one shared report and links to each Feature after the Run ends", () => {
  const data = runRead({
    run: run(7, { kind: "coordinating", task: null, state: "ended", ended_ms: 1, report: EVIL }),
    work: [feature(8, { status: "done", check: "passed" }), feature(9, { status: "building", check: "failed" })],
  });
  render(<runPage.View data={data} route={parse("/p/lantern/run/RUN-7", "")} again={nothing} />, root);
  drawnAsText(1);
  expect(root.querySelector(".runfacts")?.textContent).toContain("done · check passed");
  expect(root.querySelector(".runfacts")?.textContent).toContain("building · check failed");
  for (const row of data.work!) expect(root.querySelector(`.runfacts a[href="${row.href}"]`)).toBeTruthy();
});
