// The last pass, documents and deleting: the list of a line's documents that opens in place, his plain edit of one
// (written at once with the revision shown; both texts when it moved under him), where the list stands (the Product,
// Configure, a brought-in Product's rows), and deleting a Product, a thing or a cost figure with what goes said first.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { sectionsOpenHere } from "./open_support";
import type { Configure, DocRef } from "../src/api";
import { page as broughtPage } from "../src/pages/Brought";
import { page as configurePage, tabOf } from "../src/pages/Configure";
import { page as costPage } from "../src/pages/Cost";
import { page as productPage } from "../src/pages/Product";
import { DeleteProduct, deleteThingWords } from "../src/parts/Delete";
import { Doc } from "../src/parts/Doc";
import { OtherDocs, docKind, docName, hasNoOtherPlace } from "../src/parts/Docs";
import { parse } from "../src/router";
import { bring, thimblePlace } from "./bring_made_up";
import { Whole, fold } from "./draw_support";
import { costRead } from "./figures_made_up";
import { LANTERN, PRODUCTS, T0, banner, frame } from "./frame_made_up";
import { feature, outcome, productPlace, release, task } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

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
// The preview that is asked before a delete writes nothing: it is told apart from the changes.
const isPreview = (call: Called) => (call.body as { preview?: boolean } | null)?.preview === true;
const posts = (calls: Called[]) => calls.filter((call) => call.method === "POST" && !isPreview(call)).map((call) => [call.path, call.body]);
function press(label: string, within: ParentNode = root): void {
  const found = [...within.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label);
  if (!found) throw new Error("no button says " + label);
  found.click();
}
function put(selector: string, value: string): void {
  const box = root.querySelector<HTMLInputElement | HTMLTextAreaElement>(selector);
  if (!box) throw new Error("no box at " + selector);
  box.value = value;
  box.dispatchEvent(new Event("input", { bubbles: true }));
}
/** Open (or close) a row of a list of documents, as he does: the row itself is the control. */
function openRow(name: string): void {
  root.querySelector<HTMLButtonElement>('.vd[data-doc="' + name + '"] button.vdw')!.click();
}

const ref = (name: string, revision = 1): DocRef => ({ name, revision, bytes: 40, changed_ms: T0 });
const LIST = [ref("vision.md", 2), ref("way/working.md"), ref("spec.md"), ref("features/FEA-8.md", 3), ref("outcomes/OUT-2.md")];
const TEXTS: Record<string, string> = { "way/working.md": "One loop is one hour or less.\n", "vision.md": "A reading list.\n" };

/** A kernel that lists and reads documents, and takes what the test lets it take. */
function docsKernel(more: Parameters<typeof kernelOf>[0] = {}): Called[] {
  return kernelOf({
    "GET /api/spec/read": (call) => {
      const name = call.query.get("name");
      if (name === null) return { docs: LIST };
      return { doc: LIST.find((doc) => doc.name === name) ?? ref(name), text: TEXTS[name] ?? "text of " + name };
    },
    ...more,
  });
}

function configure(over: Partial<Configure> = {}): Configure {
  return {
    frame: frame([PRODUCTS, LANTERN]),
    product: { id: "lantern", name: "Lantern", text: null, remote: "/scratch/lantern.git", main_branch: "main", rev: 4 },
    budget: { cap_cents: null, capped: [], spent: banner().spent, starts: null, due: null },
    releases: [{ ...release(2, { name: "Shelves", current: true }), rev: 5 }],
    outcomes: [{ ...outcome(2, { name: "Sharing" }), rev: 1 }],
    features: [{ ...feature(9, { name: "Invite a reader by name", status: "building" }), rev: 7 }],
    tasks: [{ ...task(6, { name: "Comments under a shared book" }), features: ["FEA-8"], rev: 3 }],
    stands: [],
    lifted: [],
    standard: { loop_minutes: 60 },
    secrets: [],
    dev: { address: null, commit_at: null },
    ...over,
  };
}
function drawConfigure(query: string, data = configure(), again: () => void = () => {}): void {
  // As the frame mounts it: its tabs in the navigation bar, then its Sections.
  render(<Whole def={configurePage} data={data} route={parse("/p/lantern/configure", query)} again={again} />, root);
}

describe("the documents of a line, listed", () => {
  it("names a document plainly and says whose it is by its folder", () => {
    expect([docName("vision.md"), docName("spec.md"), docName("study.md"), docName("way/how-it-works-today.md"), docName("features/FEA-8.md")]).toEqual(["Vision", "Your spec", "The study", "How it works today", "FEA-8"]);
    expect([docKind("way/working.md"), docKind("features/FEA-8.md"), docKind("releases/REL-1.md"), docKind("outcomes/OUT-1.md"), docKind("spec.md")]).toEqual(["the way of working", "a Feature's", "a Release's", "an Outcome's", "the Product's"]);
    expect(LIST.map((doc) => doc.name).filter(hasNoOtherPlace)).toEqual(["way/working.md", "spec.md"]);
  });

  it("reads the list from `spec read` with no name, for the line in view, and opens a row in place as its text", async () => {
    const calls = docsKernel();
    render(<OtherDocs page="made-up" first product="lantern" line={4} zone="UTC" can={false} title="Documents" />, root);
    await until("the rows", () => root.querySelectorAll(".vd").length === 5);
    expect(calls[0]!.query.toString()).toBe("product=lantern&line=4");
    expect(text(".vd button.vdw b")).toEqual(["Vision", "The way of working", "Your spec", "FEA-8", "OUT-2"]);
    // What each is and when it changed; a kind that only repeats the name is not said twice.
    expect(text(".vd button.vdw .file")[1]).toMatch(/^way\/working\.md · changed \d\d-\d\d$/);
    expect(text(".vd button.vdw .file")[3]).toMatch(/^features\/FEA-8\.md · a Feature's · changed \d\d-\d\d$/);
    expect(root.querySelector(".doc.md")).toBeNull();
    openRow("way/working.md");
    await until("the text", () => root.querySelector(".doc.md") !== null);
    expect(root.querySelector(".doc.md")!.textContent).toBe("One loop is one hour or less.");
    expect(root.querySelector("pre.doc")).toBeNull();
    // The document stands directly under its row: no card inside the Section's card, and no second heading that
    // repeats the file's name (the row above says it).
    expect(root.querySelector(".docs .card, .docs .fh")).toBeNull();
    expect(root.querySelector('.vd[data-doc="way/working.md"] button.vdw')!.getAttribute("aria-expanded")).toBe("true");
    // The Section's fact is what is in it, by name where they are few and by count past that: never a bare "1".
    expect(text("section.sec .secw .f")).toEqual(["· 5"]);
    // Choosing the row again closes it.
    openRow("way/working.md");
    await until("it is closed", () => root.querySelector(".doc.md") === null);
    expect(root.querySelector('.vd[data-doc="way/working.md"] button.vdw')!.getAttribute("aria-expanded")).toBe("false");
    openRow("way/working.md");
    await until("the text again", () => root.querySelector(".doc.md") !== null);
    expect(calls[1]!.query.toString()).toBe("product=lantern&name=way%2Fworking.md&line=4");
    // Where he may not write, nothing offers an edit.
    expect(root.querySelector("button.docedit")).toBeNull();
  });

  it("arrives with the one document open where the address names it: a link to a document shows that document", async () => {
    docsKernel();
    window.history.replaceState(null, "", "/p/lantern/configure?tab=documents&doc=way%2Fworking.md");
    render(<OtherDocs page="made-up" first product="lantern" line={4} zone="UTC" can={false} title="Documents" />, root);
    await until("the text", () => root.querySelector(".doc.md") !== null);
    expect([...root.querySelectorAll(".vd button.vdw")].filter((row) => row.getAttribute("aria-expanded") === "true").map((row) => row.closest(".vd")!.getAttribute("data-doc"))).toEqual(["way/working.md"]);
    window.history.replaceState(null, "", "/");
  });

  it("reads nothing until its Section is open, and says so where there is none", async () => {
    const calls = kernelOf({ "GET /api/spec/read": () => ({ docs: [ref("vision.md")] }) });
    render(<OtherDocs page="made-up" name="closed" product="lantern" line={null} zone="UTC" can only={hasNoOtherPlace} note="the way of working" />, root);
    await tick();
    expect(calls).toEqual([]);
    expect(text("section.sec .secw .f")).toEqual(["· the way of working"]);
    fold(root, "closed");
    await until("the words", () => root.querySelector("p.fine")?.textContent === "There is none.");
    await until("the fact", () => text("section.sec .secw .f")[0] === "· none");
    render(null, root);
    render(<OtherDocs page="made-up" first product="lantern" line={null} zone="UTC" can title="Documents" only={hasNoOtherPlace} none="This Product has no document yet." />, root);
    await until("the words", () => root.querySelector("p.fine")?.textContent === "This Product has no document yet.");
  });

  it("says plainly when the list could not be had", async () => {
    kernelOf({ "GET /api/spec/read": () => ({ status: 503, body: { error: { code: "internal", message: "the record could not be read" } } }) });
    render(<OtherDocs page="made-up" first product="lantern" line={null} zone="UTC" can title="Documents" />, root);
    await until("the refusal", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["The documents could not be listed: the record could not be read"]);
  });
});

describe("his plain edit of a document", () => {
  it("is written at once, whole, with the revision the page showed, and the page reads again", async () => {
    const calls = docsKernel({ "POST /api/spec/write": () => ({ name: "way/working.md", change: 151 }) });
    const again = vi.fn();
    render(<Doc product="lantern" doc={ref("way/working.md")} line={null} zone="UTC" edit again={again} />, root);
    await until("the text", () => root.querySelector(".doc.md") !== null);
    press("Edit");
    await tick();
    expect(root.querySelector<HTMLTextAreaElement>("textarea.doc")!.value).toBe("One loop is one hour or less.\n");
    expect(text(".docform .fine")).toEqual(["Written at once, as yours, as revision 2."]);
    put("textarea.doc", "One loop is forty minutes or less.\n");
    await tick();
    press("Save");
    await until("the write", () => posts(calls).length === 1);
    expect(posts(calls)).toEqual([["/api/spec/write", { product: "lantern", name: "way/working.md", text: "One loop is forty minutes or less.\n", revision: 1 }]]);
    expect(calls.find((call) => call.method === "POST")!.key).toBeTruthy();
    await until("the box closed", () => root.querySelector("textarea.doc") === null);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("names the line when a variation is in view, and Cancel writes nothing", async () => {
    const calls = docsKernel({ "POST /api/spec/write": () => ({ name: "vision.md" }) });
    render(<Doc product="lantern" doc={ref("vision.md", 2)} line={4} zone="UTC" edit />, root);
    await until("the text", () => root.querySelector(".doc.md") !== null);
    press("Edit");
    await tick();
    press("Cancel");
    await tick();
    expect(root.querySelector("textarea.doc")).toBeNull();
    expect(posts(calls)).toEqual([]);
    press("Edit");
    await tick();
    put("textarea.doc", "Another vision.\n");
    await tick();
    press("Save");
    await until("the write", () => posts(calls).length === 1);
    expect(posts(calls)[0]![1]).toEqual({ product: "lantern", name: "vision.md", text: "Another vision.\n", revision: 2, line: 4 });
  });

  it("a run changed it meanwhile: both texts are shown, nothing of his is lost, and he saves again on the revision that stands", async () => {
    let revision = 1;
    let stands = "One loop is one hour or less.\n";
    const calls = kernelOf({
      "GET /api/spec/read": () => ({ doc: ref("way/working.md", revision), text: stands }),
      "POST /api/spec/write": (call) => {
        const body = call.body as { revision: number };
        if (body.revision !== revision) return { status: 409, body: { error: { code: "stale", message: "way/working.md is at revision 2; read it again before writing it", detail: { current: ref("way/working.md", revision) } } } };
        return { name: "way/working.md" };
      },
    });
    render(<Doc product="lantern" doc={ref("way/working.md")} line={null} zone="UTC" edit />, root);
    await until("the text", () => root.querySelector(".doc.md") !== null);
    press("Edit");
    await tick();
    put("textarea.doc", "Mine.\n");
    // A run writes revision 2 while he types.
    revision = 2;
    stands = "A run's text.\n";
    await tick();
    press("Save");
    await until("both texts", () => root.querySelector("pre.doc.theirs") !== null);
    expect(text(".docform .err")[0]).toContain("it is at revision 2 now. Nothing of yours is lost.");
    expect(root.querySelector<HTMLTextAreaElement>("textarea.doc")!.value).toBe("Mine.\n");
    expect(root.querySelector("pre.doc.theirs")!.textContent).toBe("A run's text.\n");
    press("Save mine again");
    await until("the second write", () => posts(calls).length === 2);
    expect(posts(calls)[1]![1]).toEqual({ product: "lantern", name: "way/working.md", text: "Mine.\n", revision: 2 });
    await until("the box closed", () => root.querySelector("textarea.doc") === null);
  });

  it("a refusal that is not about the revision is said, and his text stays", async () => {
    docsKernel({ "POST /api/spec/write": () => ({ status: 503, body: { error: { code: "read_only", message: "this Product can only be read here" } } }) });
    render(<Doc product="lantern" doc={ref("way/working.md")} line={null} zone="UTC" edit />, root);
    await until("the text", () => root.querySelector(".doc.md") !== null);
    press("Edit");
    await tick();
    put("textarea.doc", "Mine.\n");
    await tick();
    press("Save");
    await until("the refusal", () => root.querySelector(".docform .err") !== null);
    expect(text(".docform .err")).toEqual(["It was not written: this Product can only be read here"]);
    expect(root.querySelector<HTMLTextAreaElement>("textarea.doc")!.value).toBe("Mine.\n");
  });
});

describe("where the documents stand", () => {
  it("the Product's page lists the way of working and his spec under its vision, and each can be edited there", async () => {
    docsKernel();
    const Product = productPage.View;
    render(<Product data={productPlace({ doc: ref("vision.md", 2) })} route={parse("/p/lantern", "?tab=settings")} again={() => {}} />, root);
    // Folded until he asks: nothing is read for it before.
    const other = 'section.sec[data-section="other-documents"]';
    expect(text(other + " .secw .t")).toEqual(["Other documents"]);
    expect(text(other + " .secw .f")).toEqual(["· those with no page of their own"]);
    expect(root.querySelector(other)!.classList.contains("closed")).toBe(true);
    fold(root, "other-documents");
    await until("the list", () => root.querySelectorAll(other + " .vd").length === 2);
    expect(text(other + " .vd button.vdw b")).toEqual(["The way of working", "Your spec"]);
    // Read, its fact is the documents by name: what is there, no more and no less.
    await until("the fact", () => text(other + " .secw .f")[0] === "· The way of working, Your spec");
    expect(text(other + " .secw .f")).toEqual(["· The way of working, Your spec"]);
    // And it closes again (item 262).
    fold(root, "other-documents");
    await until("it is closed", () => root.querySelector(other + " .vd") === null);
    // The vision is a Section of its own, closed until he opens it; its text is not read before.
    expect(root.querySelector('section.sec[data-section="vision"] .doc.md')).toBeNull();
    render(<Product data={productPlace({ doc: ref("vision.md", 2) })} route={parse("/p/lantern", "?tab=vision")} again={() => {}} />, root);
    await until("the vision", () => root.querySelector('section.sec[data-section="vision"] .doc.md') !== null);
    expect(root.querySelector('section.sec[data-section="vision"] button.docedit')).not.toBeNull();
  });

  it("Configure has a Documents tab that lists every document of the line in view", async () => {
    const calls = docsKernel();
    expect(tabOf("/p/lantern/configure?tab=documents")).toBe("documents");
    drawConfigure("?tab=documents&v=3");
    expect(text('[role="tab"]').at(-1)).toBe("Documents");
    expect(root.querySelector('[role="tab"][aria-selected="true"]')!.getAttribute("href")).toBe("/p/lantern/configure?v=3&tab=documents");
    await until("the rows", () => root.querySelectorAll('section.sec[data-section="documents"] .docs .vd').length === 5);
    expect(calls[0]!.query.toString()).toBe("product=lantern&line=3");
    openRow("vision.md");
    await until("the text", () => root.querySelector(".doc.md") !== null);
    expect(root.querySelector("button.docedit")).not.toBeNull();
  });

  it("a Product brought in: 'Documents' leads to Configure's documents and 'Tasks' to its tasks", () => {
    const Brought = broughtPage.View;
    // What it made is a Section of the page, closed on arriving: he has opened it on an earlier visit.
    window.localStorage.setItem("provost.section.brought.made", "open");
    render(<Brought data={thimblePlace(bring())} route={parse("/p/thimble/brought", "")} again={() => {}} />, root);
    window.localStorage.removeItem("provost.section.brought.made");
    const link = (what: string) => root.querySelector('.vdr[data-count="' + what + '"] a')!.getAttribute("href");
    expect([link("documents"), link("tasks")]).toEqual(["/p/thimble/configure?tab=documents", "/p/thimble/configure?tab=tasks"]);
  });
});

describe("deleting, which is his alone and is done on the HUD", () => {
  it("a live Product: quiet at the foot of Configure; what goes is said first; only its name typed out deletes it", async () => {
    sectionsOpenHere();
    const calls = kernelOf({ "POST /api/delete": () => ({ product: "lantern", deleted: true, remote_branch: "removed", said: "Provost's branch on the remote is removed, and what Provost kept on this machine is gone; the code there is untouched." }) });
    drawConfigure("", configure({ frame: frame([PRODUCTS, LANTERN], { banner: banner({ product: { ...banner().product, running: 2 } }) }) }));
    expect(root.querySelector("form.del")).toBeNull();
    press("Delete Lantern…");
    await tick();
    expect(text("form.del ul.delwhat li")).toEqual([
      "All that Provost keeps of it: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.",
      "Its tokens, and the working copies and folders Provost made for it on this machine.",
      "Provost's own branch on its remote. The Product's code there, and its other branches, are not touched.",
      "The 2 runs at work for it are ended. Any page of it open in the HUD stops showing it.",
    ]);
    const go = [...root.querySelectorAll<HTMLButtonElement>("form.del button")].find((b) => b.textContent?.trim() === "Delete it")!;
    expect(go.disabled).toBe(true);
    put("form.del input.in", "lantern");
    await tick();
    expect(go.disabled).toBe(true);
    put("form.del input.in", "Lantern");
    await tick();
    expect(go.disabled).toBe(false);
    root.querySelector<HTMLFormElement>("form.del")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the answer", () => root.querySelector(".del.gone") !== null);
    expect(posts(calls)).toEqual([["/api/delete", { product: "lantern", name: "Lantern" }]]);
    expect(text(".del.gone .then")[0]).toContain("Lantern is deleted. Provost's branch on the remote is removed");
    expect(root.querySelector(".del.gone a")!.getAttribute("href")).toBe("/");
  });

  it("a Product with no remote is told, loud, that its code goes too; a refusal is said and nothing is lost", async () => {
    kernelOf({ "POST /api/delete": () => ({ status: 400, body: { error: { code: "invalid", message: "to delete the Product, type its name exactly: Quill" } } }) });
    render(<DeleteProduct product="quill" name="Quill" remote={false} running={0} />, root);
    press("Delete Quill…");
    await tick();
    expect(text("ul.delwhat li.loud")).toEqual(["It has no remote: its record and its code are on this machine only, and both are gone for good."]);
    expect(text("ul.delwhat li").at(-1)).toBe("Nothing runs for it now. Any page of it open in the HUD stops showing it.");
    put("form.del input.in", "Quill");
    await tick();
    root.querySelector<HTMLFormElement>("form.del")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the refusal", () => root.querySelector("form.del .err") !== null);
    expect(text("form.del .err")).toEqual(["Provost did not delete it: to delete the Product, type its name exactly: Quill"]);
  });

  it("is not offered on Configure where the Product can only be read, on another tab, or with a variation in view", () => {
    const locked = banner({ record: { ...banner().record, read_only: true, state: "not_holder" } });
    drawConfigure("", configure({ frame: frame([PRODUCTS, LANTERN], { banner: locked }) }));
    expect(root.querySelector("button.delete")).toBeNull();
    drawConfigure("?tab=features");
    expect(root.querySelector("p.del")).toBeNull();
    drawConfigure("?v=3");
    expect(root.querySelector("p.del")).toBeNull();
  });

  it("a bring-in that could not finish can be deleted from its own page, the only way on from there", async () => {
    const calls = kernelOf({ "POST /api/delete": () => ({ product: "thimble", deleted: true, remote_branch: "no_remote", said: "It is gone." }) });
    const Brought = broughtPage.View;
    render(<Brought data={thimblePlace(bring({ state: "could_not", reason: "The study ended at its cap.", brought: null, judged_doc: null, counts: [], found: [], asks: [] }))} route={parse("/p/thimble/brought", "")} again={() => {}} />, root);
    expect(text(".asks .fine")).toEqual(["Nothing is asked of you about it. To try again, delete it here and bring it in again."]);
    press("Delete Thimble…");
    await tick();
    put("form.del input.in", "Thimble");
    await tick();
    root.querySelector<HTMLFormElement>("form.del")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the call", () => posts(calls).length === 1);
    expect(posts(calls)).toEqual([["/api/delete", { product: "thimble", name: "Thimble" }]]);
  });

  it("a thing: 'Delete…' in its open row on Configure, one confirm that says what goes, then the one change", async () => {
    // The kernel's preview is asked first and writes nothing; its words follow the page's own sentence.
    const calls = kernelOf({
      "POST /api/delete": (call) =>
        (call.body as { preview?: boolean }).preview === true
          ? { preview: true, deleted: false, of: "thing", kind: "feature", id: "FEA-9", name: "Invite", removes: { thing: true, asks_lapsed: ["ASK-3"] }, keeps: { history: true, named_by: [], runs_live: [] } }
          : { kind: "feature", id: "FEA-9", deleted: true },
    });
    const again = vi.fn();
    drawConfigure("?tab=features", configure(), again);
    const row = [...root.querySelectorAll<HTMLTableRowElement>("tbody tr")].find((tr) => tr.querySelector("td.id")?.textContent === "FEA-9")!;
    press("Change", row);
    await tick();
    press("Delete…");
    await tick();
    expect(text("p.deleting")[0]).toContain(deleteThingWords("FEA-9"));
    await until("the preview", () => root.querySelector("p.deleting .more") !== null);
    expect(text("p.deleting .more")).toEqual(["Lapses: ASK-3."]);
    expect(deleteThingWords("FEA-9")).toBe("Delete FEA-9? No page shows it after this; its entries stay in the history. What names it is kept and shown without it, and an open ask about it lapses. This cannot be taken back.");
    expect(posts(calls)).toEqual([]);
    press("Yes, delete it");
    await until("the change", () => posts(calls).length === 1);
    expect(posts(calls)).toEqual([["/api/delete", { product: "lantern", thing: "FEA-9" }]]);
    await until("read again", () => again.mock.calls.length === 1);
  });

  it("a cost figure typed wrong: deleted from under 'Your last figure', after one confirm", async () => {
    sectionsOpenHere();
    const calls = kernelOf({ "POST /api/delete": () => ({ kind: "cost", id: "COST-2", deleted: true }) });
    const again = vi.fn();
    const Cost = costPage.View;
    render(<Cost data={costRead()} route={parse("/p/lantern/cost", "")} again={again} />, root);
    expect(text("p.delfig")).toEqual(["Typed wrong? Delete this figure…"]);
    press("Delete this figure…");
    await tick();
    expect(text(".delask")[0]).toContain("Delete COST-2?");
    press("No");
    await tick();
    expect(posts(calls)).toEqual([]);
    press("Delete this figure…");
    await tick();
    press("Yes, delete it");
    await until("the change", () => posts(calls).length === 1);
    expect(posts(calls)).toEqual([["/api/delete", { product: "lantern", thing: "COST-2" }]]);
    await until("read again", () => again.mock.calls.length === 1);
  });
});
