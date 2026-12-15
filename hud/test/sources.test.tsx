import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Place } from "../src/api";
import { Drafts } from "../src/frame/Drafts";
import { ProductNav } from "../src/frame/ProductNav";
import { Sources } from "../src/parts/Sources";
import { saveSource, seekTo, sourceHref } from "../src/parts/sourceData";
import type { Library, Pending, Proposal, Source, SourceLink } from "../src/parts/sourceData";
import { current, follow, listen } from "../src/router";
import { glance, T0 } from "./frame_made_up";
import { featurePlace, productPlace } from "./pages_made_up";
import { kernelOf, type, until } from "./speak_made_up";

const source: Source = {
  id: "SRC-1", kind: "text", name: "Note.txt", preview: "Line 1 | Let readers share a book", size: 24,
  warning: null, created_ms: T0, links: [], href: "/api/source/file?id=SRC-1", status: "saved", url: null,
};
const link: SourceLink = {
  source: source.id, product: "lantern", line: 2, thing: "FEA-8", name: "Comments", kind: "feature",
  href: "/p/lantern/f/FEA-8?v=2", relation: "request", locator: "Line 1", note: "From the interview",
  quote: "share a book", interpretation: "Show books shared with friends.",
};
const plan: Proposal = {
  id: "PLN-1", name: "Lantern", ids: [source.id], product: null, line: 1,
  created_ms: T0, status: "proposed", summary: "A reading app.", questions: ["Who can share?"],
  items: [{ kind: "feature", parent: null, target: null, name: "Comments", ref: "f1", text: "Talk about a book.", citations: [link] }],
  links: [],
};
function library(plans: Proposal[], sources = [source]): Library {
  return { plans, sources, products: [{ id: "lantern", name: "Lantern", href: "/p/lantern" }] };
}

let root: HTMLElement;
let off: () => void;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  document.addEventListener("click", follow);
});
afterEach(() => {
  off?.();
  document.removeEventListener("click", follow);
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function show(address: string, data: Place = glance([], 0)) {
  window.history.replaceState(null, "", address);
  const draw = () => render(<Sources data={data} route={current()} again={() => {}} />, root);
  off = listen(draw);
  draw();
}

const tick = () => new Promise(done => setTimeout(done, 0));
const btn = (label: string) => Array.from(root.querySelectorAll("button")).find(button => button.textContent?.includes(label))!;
const area = () => root.querySelector("textarea")!;
const text = () => root.textContent ?? "";
async function enter(words: string) {
  type(area(), words);
  await tick();
}

function choose(...files: File[]) {
  const input = root.querySelector<HTMLInputElement>('input[type="file"]')!;
  Object.defineProperty(input, "files", { value: files });
  input.dispatchEvent(new Event("change", { bubbles: true }));
}

function drop(selector: string, ...files: File[]) {
  const event = new Event("drop", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "dataTransfer", { value: { files, types: ["Files"] } });
  root.querySelector(selector)!.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(true);
}

describe("Agent-first intake", () => {
  it("organizes files immediately without a Product and keeps the owner's unsent notes private", async () => {
    const calls = kernelOf({
      "POST /api/source": ({ body }) => body?.action === "upload" ? { source } : { plans: [plan] },
      "GET /api/sources": () => library([plan]),
    });
    show("/");
    await enter("Queued but private");
    btn("Add another note").click();
    await tick();
    await enter("Still typing");
    choose(new File(["abc"], "Note.txt"));
    await until("review before approval", () => !!btn("Apply proposal"));
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([
      { action: "upload", name: "Note.txt", offset: 0, size: 3, data: "YWJj" },
      { action: "organize", ids: [source.id] },
    ]);
    root.querySelector<HTMLAnchorElement>('a[href="/"]')!.click();
    await until("return to notes", () => !!btn("Queued but private"));
    expect(area().value).toBe("Still typing");
  });

  it("retries only the failed transfer or Agent turn for a dropped batch in the same variation", async () => {
    let failUpload = true;
    let failOrganize = true;
    const calls = kernelOf({
      "POST /api/source": ({ body }) => {
        if (body?.action === "upload") {
          if (body.name === "two.md" && failUpload) {
            failUpload = false;
            throw new Error("Disconnected");
          }
          return { source: { ...source, id: body.name === "one.md" ? "SRC-1" : "SRC-2" } };
        }
        if (failOrganize) {
          failOrganize = false;
          throw new Error("Timed out");
        }
        return { plans: [plan] };
      },
      "GET /api/sources": () => library([plan]),
    });
    show("/p/lantern?v=2&tab=sources", productPlace());
    await until("originals", () => !!root.querySelector(".sourceTable"));
    drop(".srcDrop", new File(["a"], "one.md"), new File(["b"], "two.md"));
    const posts = () => calls.filter(c => c.method === "POST");
    await until("upload failure", () => !!btn("Retry upload"));
    expect(posts().map(c => c.body?.name)).toEqual(["one.md", "two.md"]);
    btn("Retry upload").click();
    await until("organization failure", () => !!btn("Retry organization"));
    expect(text()).toContain("Files saved.");
    expect(posts()).toHaveLength(4);
    btn("Retry organization").click();
    await until("proposal", () => !!btn("Apply proposal"));
    expect(current().address).toBe("/p/lantern?v=2&tab=sources&sources=PLN-1");
    expect(posts().map(c => c.body?.action)).toEqual(["upload", "upload", "upload", "organize", "organize"]);
    for (const c of posts()) expect(c.body).toMatchObject({ product: "lantern", line: 2 });
    expect(posts()[3]?.body?.ids).toEqual(["SRC-1", "SRC-2"]);
    for (const index of [1, 3]) {
      expect(posts()[index]?.key).toBeTruthy();
      expect(posts()[index + 1]?.key).toBe(posts()[index]?.key);
      expect(posts()[index + 1]?.body).toEqual(posts()[index]?.body);
    }
  });

  it("carries a drop on the Sources tab to its Product once and preserves the variation", async () => {
    const calls = kernelOf({
      "POST /api/source": ({ body }) => body?.action === "upload" ? { source } : { plans: [], message: "Saved for later." },
    });
    const data = productPlace();
    window.history.replaceState(null, "", "/p/lantern/f/FEA-8?v=2");
    const draw = () => render(<Drafts>
      <ProductNav frame={data.frame} route={current()} />
      {current().name === "product" && <Sources data={data} route={current()} again={() => {}} />}
    </Drafts>, root);
    off = listen(draw);
    draw();
    drop('.productnav a[href*="tab=sources"]', new File(["abc"], "brief.md"));
    await until("file delivered", () => text().includes("Saved for later."));
    expect(calls.map(c => c.body)).toEqual([
      { action: "upload", name: "brief.md", size: 3, data: "YWJj", offset: 0, product: "lantern", line: 2 },
      { action: "organize", ids: ["SRC-1"], product: "lantern", line: 2 },
    ]);
  });

  it("saves notes and standalone links before organizing, then revises and applies only the selected proposal", async () => {
    const other = { ...plan, id: "PLN-2", name: "Quill" };
    const revision = { ...plan, id: "PLN-3", guidance: "Friends only.", previous: plan.id };
    let plans: Proposal[] = [];
    const calls = kernelOf({
      "POST /api/source": ({ body }) => {
        if (body?.action === "add") return { source: body.url ? { ...source, id: "SRC-2" } : source };
        if (body?.action === "organize") {
          plans = body.plan ? [revision] : [plan, other];
          return { message: "Ready to review.", plans };
        }
        if (body?.action === "apply") {
          plans = [{ ...revision, status: "applied", product: "lantern", links: [link] }];
          return { plan: plans[0], href: "/p/lantern", product: "lantern" };
        }
        throw new Error("Unexpected action");
      },
      "GET /api/sources": () => library(plans),
    });
    show("/");
    await enter("Let readers share a book");
    btn("Add another note").click();
    await tick();
    await enter("https://example.invalid/report");
    expect(calls).toHaveLength(0);
    expect(text()).toContain("configured Agent");
    btn("Organize with Agent").click();
    await until("review", () => !!btn("Apply proposal"));
    const changes = () => calls.filter(call => call.method === "POST").map(call => call.body);
    expect(changes()).toEqual([
      { action: "add", text: "Let readers share a book" },
      { action: "add", url: "https://example.invalid/report" },
      { action: "organize", ids: ["SRC-1", "SRC-2"] },
    ]);
    expect(text()).toContain("2 proposals");
    expect(text()).toContain("Quill");
    expect(text()).toContain("Who can share?");
    expect(root.querySelector("blockquote")?.textContent).toBe(link.quote);
    expect(root.querySelector(".srcCitations a")?.getAttribute("href")).toBe("/?sources=SRC-1&at=Line+1");
    await enter("Friends only.");
    expect(btn("Apply proposal").disabled).toBe(true);
    root.querySelector<HTMLAnchorElement>(".srcCitations a")!.click();
    await until("citation", () => root.querySelector("mark")?.textContent === "Line 1");
    root.querySelector<HTMLAnchorElement>('.srcPlans a[href="/?sources=PLN-1"]')!.click();
    await until("return to draft", () => !!btn("Revise with Agent"));
    expect(area().value).toBe("Friends only.");
    btn("Revise with Agent").click();
    await until("revised", () => text().includes("Earlier proposal"));
    expect(changes().at(-1)).toEqual({ action: "organize", ids: ["SRC-1"], text: "Friends only.", plan: "PLN-1" });
    expect(text()).toContain("Quill");
    btn("Apply proposal").click();
    await until("applied", () => !!root.querySelector('.srcLinks a[href="/p/lantern/f/FEA-8?v=2"]'));
    expect(changes().at(-1)).toEqual({ action: "apply", plan: "PLN-3" });
    expect(btn("Apply proposal")).toBeUndefined();
    expect(text()).toContain("Open Product");
  });

  it("retries a failed save without duplicating earlier Sources or running the Agent on a partial batch", async () => {
    let attempts = 0;
    const calls = kernelOf({
      "POST /api/source": ({ body }) => {
        if (body?.action === "organize") return { message: "More context needed.", plans: [] };
        attempts++;
        if (attempts === 2) throw new Error("Disconnected");
        return { source: { ...source, id: "SRC-" + attempts } };
      },
    });
    show("/");
    await enter("https://example.invalid/one\nhttps://example.invalid/two");
    btn("Organize with Agent").click();
    await until("failure", () => !!root.querySelector("[role=alert]"));
    expect(calls).toHaveLength(2);
    expect(root.querySelectorAll(".srcChip")).toHaveLength(2);
    btn("Organize with Agent").click();
    await until("answer", () => text().includes("More context needed."));
    expect(calls[1]?.key).toBeTruthy();
    expect(calls[2]?.key).toBe(calls[1]?.key);
    expect(calls[2]?.body).toEqual(calls[1]?.body);
    expect(calls[3]?.body).toEqual({ action: "organize", ids: ["SRC-1", "SRC-3"] });
  });

  it("uploads video in bounded binary chunks, retaining the last accepted offset on retry", async () => {
    const size = 2 * 1024 ** 2;
    const file = new File([new Uint8Array(size), new Uint8Array([255, 0, 127])], "clip.mp4");
    const item: Pending = { file, name: file.name };
    let fail = true;
    const calls = kernelOf({
      "POST /api/source": ({ body }) => {
        if (body?.offset === 0) return { upload: "UPL-1", offset: size };
        if (fail) throw new Error("Offline");
        return { source };
      },
    });
    const upload = () => saveSource(item, { product: "lantern" }, () => {});
    await expect(upload()).rejects.toThrow();
    fail = false;
    await expect(upload()).resolves.toEqual(source);
    expect(calls).toHaveLength(3);
    expect(calls[1]?.key).not.toBe(calls[0]?.key);
    expect(calls[2]?.key).toBe(calls[1]?.key);
    expect(calls[2]?.body).toEqual({
      action: "upload", name: file.name, size: size + 3, product: "lantern", offset: size, upload: "UPL-1", data: "/wB/",
    });
  });

  it("keeps typed notes when recording is unavailable and never submits them automatically", async () => {
    vi.stubGlobal("MediaRecorder", undefined);
    const calls = kernelOf({});
    show("/");
    await enter("Keep this thought.");
    btn("Record audio").click();
    await until("recording unavailable", () => !!root.querySelector("[role=alert]"));
    expect(text()).toContain("microphone");
    expect(area().value).toBe("Keep this thought.");
    expect(calls).toHaveLength(0);
  });
});

describe("linked Sources", () => {
  it("rejects another tab drop while an upload is waiting for a retry", async () => {
    const calls = kernelOf({ "POST /api/source": () => { throw new Error("Offline"); } });
    const data = productPlace();
    window.history.replaceState(null, "", "/p/lantern?tab=sources&sources=add");
    const draw = () => render(<Drafts>
      <ProductNav frame={data.frame} route={current()} />
      <Sources data={data} route={current()} again={() => {}} />
    </Drafts>, root);
    off = listen(draw);
    draw();
    choose(new File(["abc"], "first.md"));
    await until("upload failed", () => !!btn("Retry upload"));
    drop('.productnav a[href*="tab=sources"]', new File(["def"], "other.md"));
    await tick();
    btn("Retry upload").click();
    await until("retry", () => calls.length >= 2);
    expect(calls.map(c => c.body?.name)).toEqual(["first.md", "first.md"]);
    expect(calls[0]!.key).toBe(calls[1]!.key);
  });

  it("opens a working spec inside Sources with its own revision and variation", async () => {
    const doc = { name: "features/FEA-8.md", revision: 5, bytes: 40, changed_ms: T0 };
    const calls = kernelOf({ "GET /api/spec/read": ({ query }) => query.get("name")
      ? { doc, text: "People can find a book by title." } : { docs: [doc] } });
    show("/p/lantern?v=2&tab=sources&sources=docs", productPlace());
    await until("spec metadata", () => !!root.querySelector(".sourceTable a"));
    expect(root.querySelector('[data-name=Revision]')?.textContent).toBe("5");
    root.querySelector<HTMLAnchorElement>(".sourceTable a")!.click();
    await until("read", () => text().includes("People can find a book"));
    expect(current().address).toBe("/p/lantern?v=2&tab=sources&sources=docs&doc=features%2FFEA-8.md");
    expect(calls.every(c => c.query.get("line") === "2" && c.query.get("product") === "lantern")).toBe(true);
    expect(root.querySelector(".docedit")).not.toBeNull();
    expect(root.querySelector<HTMLAnchorElement>('a[href*="sources=here"]')?.href).not.toContain("doc=");
  });

  it("sorts and filters Product Originals, keeping the selected upload separate from a same-name note", async () => {
    const note: Source = { ...source, origin: "note", status: "linked", links: [link] };
    const upload: Source = { ...source, origin: "upload", id: "SRC-2", status: "proposed", created_ms: T0 + 2, size: 4096 };
    const video: Source = { ...source, origin: "upload", id: "SRC-3", name: "Demo.mp4", kind: "video", created_ms: T0 + 1, size: 512 };
    const calls = kernelOf({
      "GET /api/sources": () => library([plan], [note, upload, video]),
      "POST /api/source": ({ body }) => body?.action === "upload"
        ? { source: { ...upload, id: "SRC-4", name: "fresh.md" } }
        : { plans: [], message: "Organized files." },
    });
    show("/p/lantern?v=2&tab=sources", productPlace({ source_count: 3 }));
    const names = () => Array.from(root.querySelectorAll(".sourceTable .srcName"), a => a.textContent);
    async function filter(column: string, value: string) {
      const input = root.querySelector<HTMLInputElement>(`input[aria-label="Filter by ${column}"]`)!;
      input.value = value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      await tick();
    }
    await until("originals loaded", () => names().length === 3);
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", line: "2" });
    expect(names()).toEqual(["Note.txt", "Demo.mp4", "Let readers share a book"]);
    expect(root.querySelector('.sourceTable a[href="/p/lantern/f/FEA-8?v=2"]')?.textContent).toBe("Comments");
    expect(text()).toContain("Note or prompt");
    expect(text()).toContain("4 KB");
    btn("Size").click();
    await tick();
    expect(names()).toEqual(["Let readers share a book", "Demo.mp4", "Note.txt"]);
    await filter("Type", "Text file");
    expect(names()).toEqual(["Note.txt"]);
    root.querySelector<HTMLInputElement>('input[aria-label="Select Note.txt"]')!.click();
    await tick();
    btn("Clear").click();
    await tick();
    await filter("Source", "FEA-8");
    expect(names()).toEqual(["Let readers share a book"]);
    await filter("Source", "");
    await filter("Status", "For review");
    expect(names()).toEqual(["Note.txt"]);
    expect(root.querySelector<HTMLInputElement>('input[aria-label="Select Note.txt"]')?.checked).toBe(true);
    root.querySelector<HTMLAnchorElement>('a[href$="sources=add"]')!.click();
    await until("use selected", () => !!btn("Organize with Agent"));
    expect(calls).toHaveLength(1);
    await enter("Private draft");
    drop(".srcPad", new File(["abc"], "fresh.md"));
    await until("new files organized", () => text().includes("Organized files."));
    expect(area().value).toBe("Private draft");
    expect(btn("Note.txt")).toBeTruthy();
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([
      { action: "upload", name: "fresh.md", size: 3, offset: 0, data: "YWJj", product: "lantern", line: 2 },
      { action: "organize", ids: ["SRC-4"], product: "lantern", line: 2 },
    ]);
  });

  it("supports saving without credits and revisiting the same Feature and variation", async () => {
    const data = featurePlace({ source_count: 1 });
    const calls = kernelOf({
      "GET /api/sources": () => library([]),
      "POST /api/source": () => ({ source }),
    });
    show("/p/lantern/f/FEA-8?v=2", data);
    expect(text()).toContain("Sources (1)");
    expect(calls).toHaveLength(0);
    root.querySelector<HTMLAnchorElement>('a[href$="sources=add"]')!.click();
    await until("open", () => !!area());
    await enter("A new interview");
    btn("Save only").click();
    await until("library", () => !!root.querySelector(".sourceTable tbody tr"));
    expect(calls[0]?.body).toEqual({ action: "add", product: "lantern", thing: "FEA-8", line: 2, text: "A new interview" });
    expect(calls.filter(c => c.method === "POST")).toHaveLength(1);
    expect(Object.fromEntries(calls.at(-1)!.query)).toEqual({ product: "lantern", thing: "FEA-8", line: "2" });
    expect(root.querySelector(".srcName")?.textContent).toBe("Let readers share a book");
    expect(root.querySelector(".srcName")?.getAttribute("href")).toBe("/p/lantern/f/FEA-8?v=2&sources=SRC-1");
  });

  it("seeks to the cited moment and records an explicit link with attribution", async () => {
    const video = { ...source, name: "Walkthrough", kind: "video" as const, warning: "No transcript.", links: [link] };
    const calls = kernelOf({
      "GET /api/sources": () => library([plan], [video]),
      "POST /api/source": () => ({ source: video }),
    });
    show("/p/lantern/f/FEA-8?v=2&sources=SRC-1&at=00%3A10", featurePlace());
    await until("video", () => !!root.querySelector("video"));
    expect(root.querySelector("video")?.getAttribute("src")).toBe(source.href + "#t=10");
    expect(root.querySelector("a[download]")?.getAttribute("href")).toBe(source.href);
    expect(text()).toContain("No transcript.");
    expect(text()).toContain(link.interpretation);
    expect(text()).toContain(link.quote);
    await enter("share a book");
    btn("Link Source").click();
    await until("linked", () => text().includes("Source linked."));
    expect(calls.find(call => call.method === "POST")?.body).toEqual({
      action: "link", id: source.id, product: "lantern", line: 2, thing: "FEA-8", relation: "observation", locator: "", note: "", quote: "share a book",
    });
  });

  it("preserves the parent Feature of a Task and avoids treating page numbers as media offsets", () => {
    expect(sourceHref("/p/lantern/t/TSK-6?f=FEA-8&v=2&sources=here&at=123", "all"))
      .toBe("/p/lantern/t/TSK-6?f=FEA-8&v=2&sources=all");
    expect(seekTo("01:02:03.25")).toBe("#t=3723.25");
    expect(seekTo("8.5 seconds")).toBe("#t=8.5");
    expect(seekTo("Page 14")).toBe("");
  });

  it("keeps readings inert and prevents edits on a read-only record", async () => {
    const data = featurePlace();
    data.frame.banner!.record.read_only = true;
    const malicious = { ...source, text: "<script>example()</script>", url: "javascript:example()" };
    const calls = kernelOf({ "GET /api/sources": () => library([plan], [malicious]) });
    show("/p/lantern/f/FEA-8?sources=SRC-1", data);
    await until("source reading", () => !!root.querySelector(".srcText"));
    expect(text()).toContain(malicious.text);
    expect(root.querySelector('script,a[href^="javascript:"],.srcManual')).toBeNull();
    expect(btn("Select for Agent")).toBeUndefined();
    root.querySelector<HTMLAnchorElement>(".srcPlans a")!.click();
    await until("proposal", () => !!root.querySelector(".srcItem"));
    expect(btn("Apply proposal")).toBeUndefined();
    expect(calls.some(call => call.method === "POST")).toBe(false);
  });
});
