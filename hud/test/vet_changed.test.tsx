// What changed, for him to confirm: the two tabs in the navigation bar, each one list under its Section's header
// line, what he has not seen first and the rest folded, whether a commit is on DEV, the "confirmed" tick and its
// undo, a change opened in place with its difference, and "Mark all as seen".

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ComponentChildren } from "preact";
import type { Changed as ChangedRead } from "../src/api";
import { byThing, devToSee, page as changedPage } from "../src/pages/Changed";
import { tabs } from "../src/parts/changes";
import { pageFile, parse } from "../src/router";
import { LANTERN, OUT2, PRODUCTS, T0, frame } from "./frame_made_up";
import { kernelOf, until } from "./speak_made_up";
import { FEA9_THING, NOT_ON_DEV, variation } from "./lines_made_up";
import { BEHIND, changedRead, commit, managed } from "./vet_made_up";
import { Whole, expectOneFirst, sections } from "./draw_support";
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
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
/** The page as the frame draws it: the navigation bar its `nav` gives, then its View. */
const Changed = (props: { data: ChangedRead; route: Route; again: () => void }) => <Whole def={changedPage} data={props.data} route={props.route} again={props.again} />;
const at = parse("/p/lantern/changed", "");
const atManagement = parse("/p/lantern/changed", "?tab=management");

/** Three commits (one not seen and not on DEV, one behind a silent DEV, one vetted) and three changes to the structure. */
function made() {
  return changedRead(
    [
      commit("4f2a91c07b3e", { title: "Show who wrote a comment", dev: "not_on_dev", seen_ms: null }),
      commit("9b1d3e5a7c20", { title: "Comments under a shared book", dev: "on_dev" }),
      commit("07c4e11ab95d", { title: "A shared shelf keeps its order", dev: "not_known", vetted_ms: T0 - 1000 }),
    ],
    [managed("d-141", { seen_ms: null }), managed("e-138"), managed("e-140", { title: "Sync" })],
    { dev: BEHIND },
  );
}

describe("what changed: the page", () => {
  it("groups what the agents made by the Feature he would look at, each Feature once and what has none last", () => {
    const loose = commit("aaaa11112222", { title: "Tidy the build", features: [], tasks: [] });
    const first = commit("bbbb11112222", { title: "Show who wrote a comment" });
    const second = commit("cccc11112222", { title: "Comments under a shared book" });
    const parts = byThing([loose, first, managed("d-141"), second]);
    expect(parts.map((part) => [part.thing?.id ?? null, part.rows.map((row) => row.id)])).toEqual([
      ["FEA-8", ["c-bbbb11112222", "c-cccc11112222"]],
      ["FEA-9", ["d-141"]],
      [null, ["c-aaaa11112222"]],
    ]);
    render(<Changed data={changedRead([loose, first, second], [])} route={at} again={() => {}} />, root);
    expect(text(".cl li.grp")).toEqual(["FEA-8 " + first.features[0]!.name, "Not under one Feature"]);
    expect(root.querySelector(".cl li.grp a")?.getAttribute("href")).toBe(first.features[0]!.href);
  });

  it("is the page of /p/<product>/changed, and its read names the thing, the line and the change of the address", async () => {
    expect(pageFile(at.name)).toBe("Changed");
    const calls = kernelOf({ "GET /api/changed": () => made() });
    await changedPage.read(parse("/p/lantern/changed", "?thing=FEA-9&v=2&change=d-141"));
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", line: "2", thing: "FEA-9", change: "d-141" });
    await changedPage.read(at);
    expect(Object.fromEntries(calls[1]!.query)).toEqual({ product: "lantern" });
  });

  it("draws one list with two tabs in the navigation bar, each with its counts in its header line", () => {
    render(<Changed data={made()} route={at} again={() => {}} />, root);
    // No heading and no sentence over the list: the bar and the breadcrumb name the page, and the Section says the counts.
    expect(root.querySelector(".ph")).toBeNull();
    expect(root.querySelector(".seg.tabs")).toBeNull();
    expect(text("#navbar .tabs a")).toEqual(["The product itself", "The project management"]);
    expect([...root.querySelectorAll("#navbar .tabs a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/changed?tab=product", "/p/lantern/changed?tab=management"]);
    expect(text("#navbar .tabs a.on")).toEqual(["The product itself"]);
    expect(text("section.sec .sech")).toEqual(["▾What you would see on DEV · 3 · 1 not seen · 1 confirmed by you"]);
    // One list: one Section, the screen's first, and it folds like any other.
    expect(sections(root)).toEqual(["on-dev"]);
    expect(root.querySelectorAll("section.sec.open").length).toBe(1);
    expect(root.querySelector("section.sec button.secw")!.getAttribute("aria-expanded")).toBe("true");
    expectOneFirst(root);
    expect([...root.querySelectorAll("li[data-change]")].map((li) => li.getAttribute("data-change"))).toEqual(["c-4f2a91c07b3e"]);
    render(null, root);
    render(<Changed data={made()} route={atManagement} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The project management"]);
    expect(text("section.sec .sech")).toEqual(["▾The documents and the plan · 3 · 1 not seen · none confirmed"]);
    expect(sections(root)).toEqual(["the-plan"]);
    expectOneFirst(root);
    expect([...root.querySelectorAll("li[data-change]")].map((li) => li.getAttribute("data-change"))).toEqual(["d-141"]);
    expect(root.querySelectorAll("section.sec").length).toBe(1);
  });

  it("a tab keeps the thing and the line of the address and drops the change that was open; an unknown tab opens the first", () => {
    render(<Changed data={made()} route={parse("/p/lantern/changed", "?thing=FEA-9&v=2&change=d-141&tab=management")} again={() => {}} />, root);
    expect([...root.querySelectorAll("#navbar .tabs a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/changed?thing=FEA-9&v=2&tab=product", "/p/lantern/changed?thing=FEA-9&v=2&tab=management"]);
    render(null, root);
    render(<Changed data={made()} route={parse("/p/lantern/changed", "?tab=nothing")} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The product itself"]);
  });

  it("an address that names no tab opens the one that holds what he has not seen, and stays there once they are marked seen", async () => {
    const seenAll = [commit("9b1d3e5a7c20", { title: "Comments under a shared book", dev: "on_dev" })];
    const unseen = changedRead(seenAll, [managed("d-141", { seen_ms: null }), managed("e-138")], { dev: BEHIND });
    const calls = kernelOf({ "POST /api/seen": () => ({ marked: 1 }) });
    let data = unseen;
    const draw = () => render(<Changed data={data} route={at} again={draw} />, root);
    draw();
    // Nothing unseen on the first tab, one on the second: the second is the one on view, with the unseen row on screen.
    expect(text("#navbar .tabs a.on")).toEqual(["The project management"]);
    expect(root.querySelector('li[data-change="d-141"]')).not.toBeNull();
    // The first tab can still be reached: its link names it.
    expect(root.querySelector("#navbar .tabs a")?.getAttribute("href")).toBe("/p/lantern/changed?tab=product");
    data = changedRead(seenAll, [managed("d-141"), managed("e-138")], { dev: BEHIND, counts: { ...unseen.counts, not_seen: 0 } });
    root.querySelector<HTMLButtonElement>("button.allseen")!.click();
    await until("all are marked and the page is read again", () => calls.length === 1 && root.querySelector("button.allseen") === null);
    expect(text("#navbar .tabs a.on")).toEqual(["The project management"]);
    // With something unseen on the first tab, or nothing unseen at all, the bare address is the first tab.
    render(null, root);
    render(<Changed data={made()} route={at} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The product itself"]);
    render(null, root);
    render(<Changed data={data} route={at} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The product itself"]);
    // The first tab named is the first tab, whatever is unseen.
    render(null, root);
    render(<Changed data={unseen} route={parse("/p/lantern/changed", "?tab=product")} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The product itself"]);
  });

  it("an address that opens a change and names no tab shows the tab that holds it, and 'Open' and 'Close' stay on that tab", () => {
    kernelOf({});
    render(<Changed data={made()} route={parse("/p/lantern/changed", "?change=e-138")} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The project management"]);
    expect(root.querySelector("li.open")?.getAttribute("data-change")).toBe("e-138");
    expect(root.querySelector("li.open .act a.go")?.getAttribute("href")).toBe("/p/lantern/changed?tab=management");
    expect(root.querySelector('li[data-change="d-141"] .act a.go')?.getAttribute("href")).toBe("/p/lantern/changed?change=d-141&tab=management");
    render(null, root);
    render(<Changed data={made()} route={parse("/p/lantern/changed", "?change=c-9b1d3e5a7c20")} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The product itself"]);
    expect(root.querySelector("li.open .act a.go")?.getAttribute("href")).toBe("/p/lantern/changed?tab=product");
    // The tab the address names is the one shown, whatever change it also names.
    render(null, root);
    render(<Changed data={made()} route={parse("/p/lantern/changed", "?change=e-138&tab=product")} again={() => {}} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["The product itself"]);
    expect(root.querySelector("li.open")).toBeNull();
  });

  it("puts what he has not seen first and folds the rest under 'N more you have seen'", () => {
    render(<Changed data={made()} route={at} again={() => {}} />, root);
    const card = () => root.querySelector("section.sec")!;
    expect([...card().querySelectorAll("li[data-change]")].map((li) => li.getAttribute("data-change"))).toEqual(["c-4f2a91c07b3e"]);
    expect(card().querySelector(".tag")?.textContent).toBe("not seen");
    expect(card().querySelector("button.more")?.textContent).toBe("2 more you have seen");
    card().querySelector<HTMLButtonElement>("button.more")!.click();
    return until("the fold opens", () => card().querySelectorAll("li[data-change]").length === 3).then(() => {
      expect(card().querySelector("button.more")).toBeNull();
      // The other tab is folded when he comes to it.
      render(<Changed data={made()} route={atManagement} again={() => {}} />, root);
      expect(card().querySelectorAll("li[data-change]").length).toBe(1);
      expect(card().querySelector("button.more")?.textContent).toBe("2 more you have seen");
    });
  });

  it("says of a commit 'on DEV', 'not on DEV yet' or 'DEV not heard', and nothing where the line has no DEV or it is no commit", async () => {
    const data = changedRead([commit("aaa", { dev: "on_dev", seen_ms: null }), commit("bbb", { dev: "not_on_dev", seen_ms: null }), commit("ccc", { dev: "not_known", seen_ms: null }), commit("ddd", { dev: "no_dev", seen_ms: null })], [managed("e-1", { seen_ms: null })]);
    render(<Changed data={data} route={at} again={() => {}} />, root);
    const tags = () => [...root.querySelectorAll("li[data-change]")].map((li) => li.querySelector(".dv")?.textContent?.replace(/\s+/g, " ").trim() ?? null);
    expect(tags()).toEqual(["· on DEV", "· not on DEV yet", "· DEV not heard", null]);
    render(null, root);
    render(<Changed data={data} route={atManagement} again={() => {}} />, root);
    expect(tags()).toEqual([null]);
  });

  it("draws a row's time, words, moved fields and its Features and Tasks as links", () => {
    render(<Changed data={changedRead([commit("4f2a91c07b3e", { title: "Show who wrote a comment", seen_ms: null })], [managed("e-138", { seen_ms: null })])} route={at} again={() => {}} />, root);
    // The commit's row as the first tab drew it, then the management row from its own tab.
    const rows = [...root.querySelectorAll("li[data-change]")].map((li) => li.cloneNode(true) as Element);
    expect(rows.length).toBe(1);
    render(null, root);
    render(<Changed data={changedRead([commit("4f2a91c07b3e", { title: "Show who wrote a comment", seen_ms: null })], [managed("e-138", { seen_ms: null })])} route={atManagement} again={() => {}} />, root);
    rows.push(...root.querySelectorAll("li[data-change]"));
    expect(rows[0]!.querySelector(".w b")?.textContent).toBe("03-21 11:00");
    expect(rows[0]!.querySelector(".t")?.textContent?.replace(/\s+/g, " ").trim()).toBe("Show who wrote a comment, for Comments on a shared book · the commit “Show who wrote a comment” · 4f2a91c · FEA-8, TSK-7");
    // The management row's moved field is drawn in the list's own size, not as a banner figure.
    expect(rows[1]!.querySelector(".t .mv")).toBeNull();
    expect(rows[1]!.querySelector(".t .chg")?.textContent).toContain("due: 2026-03-27");
    expect([...rows[0]!.querySelectorAll(".ids a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/f/FEA-8", "/p/lantern/t/TSK-7"]);
    expect(rows[1]!.querySelector(".t")?.textContent?.replace(/\s+/g, " ").trim()).toBe("REL-2 Shelves · due: 2026-03-27 → 2026-03-30");
    expect(rows[0]!.querySelector(".act a.go")?.getAttribute("href")).toBe("/p/lantern/changed?tab=product&change=c-4f2a91c07b3e");
  });

  it("ticks 'vetted' with the change's id, unticks it with undo, and reads the page again", async () => {
    const calls = kernelOf({ "POST /api/vetted": () => ({ marked: [], counts: { total: 6, not_seen: 0, not_vetted: 0 }, change: 143 }) });
    const again = vi.fn();
    render(<Changed data={made()} route={parse("/p/lantern/changed", "?v=2")} again={again} />, root);
    [...root.querySelectorAll<HTMLButtonElement>("button.more")].forEach((b) => b.click());
    await until("the fold opens", () => root.querySelectorAll("li[data-change]").length === 3);
    const tick = (id: string) => root.querySelector<HTMLButtonElement>('li[data-change="' + id + '"] button.vet')!;
    expect([tick("c-4f2a91c07b3e").getAttribute("aria-checked"), tick("c-07c4e11ab95d").getAttribute("aria-checked")]).toEqual(["false", "true"]);
    expect(tick("c-07c4e11ab95d").className).toBe("vet on");
    tick("c-4f2a91c07b3e").click();
    await until("the page is read again", () => again.mock.calls.length === 1);
    expect(calls[0]!.body).toEqual({ product: "lantern", line: 2, change: "c-4f2a91c07b3e" });
    expect(calls[0]!.key).not.toBeNull();
    tick("c-07c4e11ab95d").click();
    await until("the page is read again", () => again.mock.calls.length === 2);
    expect(calls[1]!.body).toEqual({ product: "lantern", line: 2, change: "c-07c4e11ab95d", undo: true });
  });

  it("shows a refusal of the tick in the kernel's words", async () => {
    kernelOf({ "POST /api/vetted": () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } }) });
    render(<Changed data={made()} route={at} again={() => {}} />, root);
    root.querySelector<HTMLButtonElement>("button.vet")!.click();
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: This Product can only be read here."]);
  });

  it("marks everything seen: the whole line, or the thing the page is about", async () => {
    const calls = kernelOf({ "POST /api/seen": () => ({ marked: [], counts: { total: 6, not_seen: 0, not_vetted: 5 }, change: 143 }) });
    const again = vi.fn();
    render(<Changed data={made()} route={at} again={again} />, root);
    root.querySelector<HTMLButtonElement>("button.allseen")!.click();
    await until("read again", () => again.mock.calls.length === 1);
    expect(calls[0]!.body).toEqual({ product: "lantern" });
    render(null, root);
    render(<Changed data={{ ...made(), frame: frame([PRODUCTS, LANTERN, OUT2]) }} route={parse("/p/lantern/changed", "?thing=OUT-2")} again={again} />, root);
    expect(text(".chips .chip")).toEqual(["All of Lantern", "OUT-2"]);
    root.querySelector<HTMLButtonElement>("button.allseen")!.click();
    await until("read again", () => again.mock.calls.length === 2);
    expect(calls[1]!.body).toEqual({ product: "lantern", thing: "OUT-2" });
  });

  it("offers no 'Mark all as seen' when all is seen", () => {
    render(<Changed data={changedRead([commit("aaa")], [])} route={at} again={() => {}} />, root);
    expect(root.querySelector("button.allseen")).toBeNull();
    expect(text("section.sec .sech")).toEqual(["▾What you would see on DEV · 1 · all seen · none confirmed"]);
  });

  it("says so when nothing has changed", () => {
    render(<Changed data={changedRead([], [])} route={at} again={() => {}} />, root);
    expect(text("section.sec .sech")).toEqual(["▾What you would see on DEV · none"]);
    expect(text(".cl .none")).toEqual(["Nothing here."]);
    render(null, root);
    render(<Changed data={changedRead([], [])} route={atManagement} again={() => {}} />, root);
    expect(text(".cl .none")).toEqual(["Nothing here."]);
  });
});

describe("what changed: one change opened in place", () => {
  const EVIL = '<script>window.evil = 1</script><img src=x onerror="window.evil = 1">';
  const patch = "diff --git a/list.js b/list.js\n--- a/list.js\n+++ b/list.js\n@@ -1,2 +1,2 @@\n context\n-old " + EVIL + "\n+new " + EVIL + "\n";

  it("marks it seen when he opens one he has not seen, once, and reads again", async () => {
    const calls = kernelOf({ "POST /api/seen": () => ({ marked: ["c-4f2a91c07b3e"], counts: { total: 6, not_seen: 1, not_vetted: 5 }, change: 143 }) });
    const again = vi.fn();
    const route = parse("/p/lantern/changed", "?change=c-4f2a91c07b3e");
    const data = { ...made(), difference: { change: "c-4f2a91c07b3e", kind: "patch" as const, text: patch, cut: false } };
    render(<Changed data={data} route={route} again={again} />, root);
    await until("seen is posted and the page read again", () => again.mock.calls.length === 1);
    expect(calls.map((call) => [call.path, call.body])).toEqual([["/api/seen", { product: "lantern", change: "c-4f2a91c07b3e" }]]);
    // Drawn again before the kernel's answer shows it seen: it is not posted twice.
    render(<Changed data={{ ...data }} route={route} again={again} />, root);
    await new Promise((done) => setTimeout(done, 10));
    expect(calls.length).toBe(1);
  });

  it("posts nothing for a change he had seen, and keeps it in sight above the fold", async () => {
    const calls = kernelOf({});
    render(<Changed data={{ ...made(), difference: { change: "c-9b1d3e5a7c20", kind: "patch", text: patch, cut: true } }} route={parse("/p/lantern/changed", "?change=c-9b1d3e5a7c20")} again={() => {}} />, root);
    await new Promise((done) => setTimeout(done, 10));
    expect(calls).toEqual([]);
    const card = root.querySelector("section.sec")!;
    expect([...card.querySelectorAll("li[data-change]")].map((li) => li.getAttribute("data-change"))).toEqual(["c-4f2a91c07b3e", "c-9b1d3e5a7c20"]);
    expect(card.querySelector("button.more")?.textContent).toBe("1 more you have seen");
    expect(text("li.open .who")).toEqual(["Made by builder in RUN-5"]);
    expect(root.querySelector("li.open .who a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-5");
    expect(root.querySelector("li.open .act a.go")?.textContent).toBe("Close");
    expect(root.querySelector("li.open .act a.go")?.getAttribute("href")).toBe("/p/lantern/changed?tab=product");
    expect(text("li.open .nodiff")).toEqual(["The difference is longer than is shown here."]);
  });

  it("draws the difference as plain monospace text, tinted by a line's first character, never as HTML", () => {
    kernelOf({});
    render(<Changed data={{ ...made(), difference: { change: "c-9b1d3e5a7c20", kind: "patch", text: patch, cut: false } }} route={parse("/p/lantern/changed", "?change=c-9b1d3e5a7c20")} again={() => {}} />, root);
    const pre = root.querySelector("pre.diff")!;
    expect(pre.textContent).toBe(patch);
    expect([...pre.querySelectorAll("span")].map((span) => span.className)).toEqual(["h", "h", "h", "h", "", "r", "a"]);
    expect(pre.querySelector("script")).toBeNull();
    expect(pre.querySelector("img")).toBeNull();
    expect(root.querySelector("script")).toBeNull();
    expect((window as unknown as { evil?: number }).evil).toBeUndefined();
  });

  it("draws a title and a moved value an agent wrote as text", () => {
    for (const route of [at, atManagement]) {
      render(<Changed data={changedRead([commit("aaa", { title: EVIL, by: EVIL, seen_ms: null })], [managed("e-1", { title: EVIL, moved: [{ field: EVIL, from: EVIL, to: EVIL }], seen_ms: null })])} route={route} again={() => {}} />, root);
      expect(root.querySelectorAll(".cl li[data-change]").length).toBe(1);
      expect(root.querySelector(".cl script")).toBeNull();
      expect(root.querySelector(".cl img")).toBeNull();
      expect(root.querySelector(".cl .t")?.textContent).toContain(EVIL);
      render(null, root);
    }
  });

  it("says a plain sentence where nothing can be shown, and that a change asked for is not listed", () => {
    kernelOf({});
    render(<Changed data={{ ...made(), difference: { change: "e-138", kind: "none", text: "Nothing more is kept of this change.", cut: false } }} route={parse("/p/lantern/changed", "?change=e-138")} again={() => {}} />, root);
    expect(text("li.open .nodiff")).toEqual(["Nothing more is kept of this change."]);
    expect(root.querySelector("pre.diff")).toBeNull();
    render(null, root);
    render(<Changed data={made()} route={parse("/p/lantern/changed", "?change=c-000")} again={() => {}} />, root);
    expect(text(".fine.made")).toEqual(["The change c-000 is not among those listed here."]);
  });
});

describe("what changed: where DEV stands", () => {
  it("says in one line where DEV stands; 'See it on DEV' is in the Menu and not on the page", () => {
    render(<Changed data={made()} route={at} again={() => {}} />, root);
    expect(text(".devline > span:first-child")).toEqual(["DEV is behind: the newest changes are not on DEV yet. Asked 03-21 12:00."]);
    // Behind is the usual state between a run and its deploy: it is said quietly; the accent is kept for DEV not heard.
    expect(root.querySelector(".devline > span:first-child")?.className).toBe("");
    expect(root.querySelector(".devline > span:first-child")?.getAttribute("title")).toBe("DEV serves the commit 9b1d3e5");
    expect(root.querySelector("button.seedev")).toBeNull();
    // "Mark all as seen" is the page's one act: at the right of the list's header line.
    expect(text("section.sec .secr button")).toEqual(["Mark all as seen"]);
    expect(root.querySelector(".devline button")).toBeNull();
  });

  it("with no DEV says so, offers Configure, and no 'See it on DEV'", () => {
    render(<Changed data={changedRead([commit("aaa", { dev: "no_dev" })], [])} route={at} again={() => {}} />, root);
    expect(text(".devline > span:first-child")).toEqual(["No DEV address is registered for this line, so no change says whether it is on DEV."]);
    expect(root.querySelector(".devline a.go")?.getAttribute("href")).toBe("/p/lantern/configure?tab=stands");
    expect(root.querySelector("button.seedev")).toBeNull();
  });

  it("says what DEV said when it could not be heard", () => {
    render(<Changed data={changedRead([], [], { dev: { ...BEHIND, state: "not_known", commit: null, short: null, said: "it did not answer within 5 seconds" } })} route={at} again={() => {}} />, root);
    expect(text(".devline > span:first-child")).toEqual(["DEV has not been heard: it did not answer within 5 seconds"]);
  });
});

describe("what changed: its entry of the Menu", () => {
  const nothing = { again: () => {}, close: () => {} };
  /** The page's entries drawn as the Menu draws them: inside `#menu`. */
  function inMenu(data: ChangedRead, address = "", at = nothing): void {
    const entries = changedPage.menu!(data, parse("/p/lantern/changed", address), at) as ComponentChildren;
    render(
      <div id="menu" role="menu">
        {entries}
      </div>,
      root,
    );
  }

  it("is 'See it on DEV' when the line has a DEV address, and nothing when it has none", () => {
    inMenu(made());
    expect(text("#menu button")).toEqual(["See it on DEV"]);
    expect(root.querySelector("#menu button.seedev")?.className).toBe("go seedev");
    expect(devToSee(made())).toBe(true);
    const none = changedRead([commit("aaa", { dev: "no_dev" })], []);
    expect(devToSee(none)).toBe(false);
    expect(changedPage.menu!(none, at, nothing)).toBeNull();
  });

  it("opens the tab in the same click and asks for the window on the line of the address", async () => {
    const went: string[] = [];
    const open = vi.spyOn(tabs, "open").mockReturnValue({ go: (address) => went.push(address), close: () => {} });
    const calls = kernelOf({ "POST /api/window/open": () => ({ address: "http://127.0.0.1:8792/#provost=one", expires_ms: 1 }) });
    inMenu(made(), "?v=2");
    root.querySelector<HTMLButtonElement>("#menu button.seedev")!.click();
    // The blank tab is opened before anything is awaited, so the browser takes it as his own click.
    expect(open).toHaveBeenCalledTimes(1);
    await until("the tab is sent there", () => went.length === 1);
    expect(calls.map((call) => call.body)).toEqual([{ product: "lantern", line: 2 }]);
    expect(went).toEqual(["http://127.0.0.1:8792/#provost=one"]);
    open.mockRestore();
  });

  it("keeps a refusal in sight under the entry, and does not close the Menu", async () => {
    const open = vi.spyOn(tabs, "open").mockReturnValue(null);
    const close = vi.fn();
    inMenu(made(), "", { again: () => {}, close });
    root.querySelector<HTMLButtonElement>("#menu button.seedev")!.click();
    await until("the refusal is shown", () => root.querySelector("#menu .err") !== null);
    expect(text("#menu .err[role=alert]")).toEqual(["Your browser did not open a new tab. Allow Provost to open one, and press again."]);
    expect(close).not.toHaveBeenCalled();
    open.mockRestore();
  });

  it("with a variation in view that is not on DEV says so, with the way to put it there", () => {
    const view = variation(5, "B", FEA9_THING, "One table for the whole list", { in_view: true });
    const data = changedRead([], [], { frame: frame([PRODUCTS, LANTERN], { line: 5, in_view: view, dev: BEHIND }), line: 5, dev: BEHIND });
    inMenu(data, "?v=5");
    expect(root.querySelector("#menu button.seedev")).toBeNull();
    expect(text("#menu .seedev-off")).toEqual(["not on DEV · Put it on DEV…"]);
    expect(root.querySelector("#menu .seedev-off a")?.getAttribute("href")).toBe("/p/lantern/f/FEA-9?v=5&put=5");
    // A variation with its own DEV at his word has an entry even where the line's own address is not given.
    expect(devToSee({ ...data, dev: { ...BEHIND, address: null } })).toBe(true);
    expect(view.dev).toEqual(NOT_ON_DEV);
  });
});
