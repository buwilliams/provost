import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Place } from "../src/api";
import { Uploads, type UploadJob } from "../src/frame/Uploads";
import { page as uploads } from "../src/pages/Uploads";
import { Drafts } from "../src/frame/Drafts";
import { ProductNav } from "../src/frame/ProductNav";
import { Sources } from "../src/parts/Sources";
import { saveSource, seekTo, sourceHref } from "../src/parts/sourceData";
import type { Library, Pending, Proposal, Source, SourceLink } from "../src/parts/sourceData";
import { current, follow, go, listen } from "../src/router";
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

function show(address: string, data: Place = glance([], 0), signedIn = false) {
  window.history.replaceState(null, "", address);
  const draw = () => {
    const route = current();
    const viewing = route.name === "uploads";
    render(<Uploads signedIn={signedIn} viewing={viewing}><Drafts>
      {viewing ? <uploads.View data={glance([], 0)} route={route} again={() => {}} />
        : <Sources data={data} route={route} again={() => {}} />}
    </Drafts></Uploads>, root);
  };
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

async function filter(column: string, value: string) {
  const input = root.querySelector<HTMLInputElement | HTMLSelectElement>(`[aria-label="Filter by ${column}"]`)!;
  input.value = value;
  input.dispatchEvent(new Event(input.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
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

const job: UploadJob = { id: "JOB-1", state: "ready", plans: [plan], ids: [source.id], names: ["Note.txt"], total: 1, updated_ms: T0, message: "" };
const batch = { job: expect.stringMatching(/^JOB-[a-f0-9]{32}$/), total: 1, part: 0 };
const uploadLink = () => root.querySelector<HTMLAnchorElement>('footer a[href="/uploads"]');
async function openUploads() {
  await until("upload status", () => !!uploadLink());
  uploadLink()!.click();
  await until("details", () => root.querySelector(".uploadList h1")?.textContent === "Uploads");
  expect(current().address).toBe("/uploads");
  expect(root.querySelector("dialog, .srcComposer")).toBeNull();
}
async function review() {
  await until("review link", () => !!root.querySelector('.uploadList a[href*="PLN-1"]'));
  root.querySelector<HTMLAnchorElement>('.uploadList a[href*="PLN-1"]')!.click();
  await until("proposal", () => !!btn("Apply proposal"));
}

describe("Agent-first intake", () => {
  it("distinguishes keeping reference files from proposing work", async () => {
    kernelOf({ "GET /api/sources": () => library([{ ...plan, items: [] }]) });
    show("/uploads?sources=PLN-1");
    await until("filing proposal", () => !!btn("Apply proposal"));
    expect(text()).toContain("Keep these Sources with Lantern. No work proposed.");
    expect(text()).toContain("The new Product starts paused.");
    expect(text()).not.toContain("Applying adds work");
  });

  it("lets you return to chat during a revision and ignores its late navigation", async () => {
    let finish!: (result: unknown) => void;
    kernelOf({
      "GET /api/sources": () => library([plan]),
      "POST /api/source": () => new Promise(done => { finish = done; }),
    });
    show("/?sources=PLN-1");
    await until("review", () => !!btn("Revise with Agent"));
    await enter("Only share with friends.");
    btn("Revise with Agent").click();
    await until("revision pending", () => !!finish && text().includes("Revising proposal"));
    const back = root.querySelector<HTMLAnchorElement>('.srcTop a[href="/"]')!;
    expect(back.textContent).toBe("Back to chat");
    back.click();
    await tick();
    finish({ plans: [{ ...plan, id: "PLN-2" }] });
    await tick();
    expect(current().address).toBe("/");
  });

  it("organizes files immediately without a Product and keeps the owner's unsent notes private", async () => {
    const calls = kernelOf({
      "POST /api/source": ({ body }) => body?.action === "upload" ? { source, job } : { plans: [plan] },
      "GET /api/sources": () => library([plan]),
    });
    show("/");
    await enter("Queued but private");
    btn("Add another note").click();
    await tick();
    await enter("Still typing");
    choose(new File(["abc"], "Note.txt"));
    await openUploads();
    await review();
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([
      { ...batch, action: "upload", name: "Note.txt", offset: 0, size: 3, data: "YWJj" },
    ]);
    expect(current().address).toBe("/uploads?sources=PLN-1");
    expect(root.querySelector("h1")?.textContent).toBe("Review proposal");
    go("/");
    await until("return to notes", () => !!btn("Queued but private"));
    expect(area().value).toBe("Still typing");
  });

  it("retries only the failed transfer or Agent turn for a dropped batch in the same variation", async () => {
    let failUpload = true;
    const scoped = { ...job, ids: ["SRC-1", "SRC-2"], names: ["one.md", "two.md"], total: 2, product: "lantern",
      line: 2, plans: [{...plan, product: "lantern", line: 2}] };
    const calls = kernelOf({
      "POST /api/source": ({ body }) => {
        if (body?.action === "retry") return { job: scoped };
        if (body?.name === "one.md") return { source };
        if (failUpload) {
          failUpload = false;
          throw new Error("Disconnected");
        }
        return { source: { ...source, id: "SRC-2" },
          job: { ...scoped, state: "failed", message: "Claude Code timed out.", plans: [] } };
      },
      "GET /api/sources": ({ query }) => query.has("jobs") ? { jobs: [] } : library([plan]),
      "GET /api/spec/read": () => ({ docs: [] }),
    });
    show("/p/lantern?v=2&tab=sources", productPlace());
    await until("originals", () => !!root.querySelector(".sourceTable"));
    drop(".sourceTable", new File(["a"], "one.md"), new File(["b"], "two.md"));
    const posts = () => calls.filter(c => c.method === "POST");
    await openUploads();
    await until("upload failure", () => !!btn("Retry upload"));
    expect(posts().map(c => c.body?.name)).toEqual(["one.md", "two.md"]);
    btn("Retry upload").click();
    await until("organization failure", () => !!btn("Retry organization"));
    expect(text()).toContain("Claude Code timed out.");
    expect(text()).toContain("2 of 2 saved");
    expect(root.querySelector('.uploadList a[href="/agents"]')).toBeTruthy();
    expect(posts()).toHaveLength(3);
    btn("Retry organization").click();
    await review();
    expect(current().address).toBe("/p/lantern?tab=sources&v=2&sources=PLN-1");
    expect(posts().map(c => c.body?.action)).toEqual(["upload", "upload", "upload", "retry"]);
    for (const c of posts().slice(0,3)) expect(c.body).toMatchObject({ product: "lantern", line: 2, total: 2 });
    expect(posts()[3]?.body).toEqual({ action: "retry", job: scoped.id });
    expect(posts()[1]?.key).toBeTruthy();
    expect(posts()[2]?.key).toBe(posts()[1]?.key);
    expect(posts()[2]?.body).toEqual(posts()[1]?.body);
  });

  it("carries a drop on the Sources tab to its Product once and preserves the variation", async () => {
    const calls = kernelOf({
      "POST /api/source": ({ body }) => body?.action === "upload" ? { source, job } : {},
    });
    const data = productPlace();
    window.history.replaceState(null, "", "/p/lantern/f/FEA-8?v=2");
    const draw = () => render(<Uploads><Drafts>
      <ProductNav frame={data.frame} route={current()} />
      {current().name === "product" && <Sources data={data} route={current()} again={() => {}} />}
    </Drafts></Uploads>, root);
    off = listen(draw);
    draw();
    drop('.productnav a[href*="tab=sources"]', new File(["abc"], "brief.md"));
    await until("file delivered", () => text().includes("Ready to review"));
    expect(current().address).toBe("/p/lantern/f/FEA-8?v=2");
    expect(calls.map(c => c.body)).toEqual([
      { ...batch, action: "upload", name: "brief.md", size: 3, data: "YWJj", offset: 0, product: "lantern", line: 2 },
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
          return body.plan ? { message: "Ready to review.", plans } : { job: { ...job, plans } };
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
    await openUploads();
    expect(text()).toContain("Review Quill");
    await review();
    const changes = () => calls.filter(call => call.method === "POST").map(call => call.body);
    expect(changes()).toEqual([
      { action: "add", text: "Let readers share a book" },
      { action: "add", url: "https://example.invalid/report" },
      { action: "organize", background: true, ids: ["SRC-1", "SRC-2"] },
    ]);
    expect(text()).toContain("Who can share?");
    expect(root.querySelector("blockquote")?.textContent).toBe(link.quote);
    expect(root.querySelector(".srcCitations a")?.getAttribute("href")).toBe("/uploads?sources=SRC-1&at=Line+1");
    await enter("Friends only.");
    expect(btn("Apply proposal").disabled).toBe(true);
    root.querySelector<HTMLAnchorElement>(".srcCitations a")!.click();
    await until("citation", () => root.querySelector("mark")?.textContent === "Line 1");
    root.querySelector<HTMLAnchorElement>('.srcPlans a[href="/uploads?sources=PLN-1"]')!.click();
    await until("return to draft", () => !!btn("Revise with Agent"));
    expect(area().value).toBe("Friends only.");
    btn("Revise with Agent").click();
    await until("revised", () => text().includes("Earlier proposal"));
    expect(changes().at(-1)).toEqual({ action: "organize", ids: ["SRC-1"], text: "Friends only.", plan: "PLN-1" });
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
        if (body?.action === "organize") return { job: { ...job, state: "complete", message: "More context needed.", plans: [] } };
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
    await openUploads();
    await until("answer", () => text().includes("More context needed."));
    expect(calls[1]?.key).toBeTruthy();
    expect(calls[2]?.key).toBe(calls[1]?.key);
    expect(calls[2]?.body).toEqual(calls[1]?.body);
    expect(calls[3]?.body).toEqual({ action: "organize", background: true, ids: ["SRC-1", "SRC-3"] });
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
  it.each(["/", "/?sources=all", "/?sources=here", "/?sources=plans"])("keeps Products for intake at %s", async address => {
    const data = glance([], 0);
    data.page.source_count = 21;
    const calls = kernelOf({ "GET /api/sources": () => library([], []) });
    show(address, data);
    await until("intake", () => calls.length === 1);
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ unassigned: "true" });
    expect(root.querySelector(".srcComposer")).toBeTruthy();
    expect(root.querySelector('table, a[href*="sources=all"]')).toBeNull();
    expect(text()).not.toMatch(/All Sources|Browse Sources|Sources \(21\)|Awaiting a Product/);
  });

  it("keeps unfinished intake accessible without offering a cross-Product list", async () => {
    const data = glance([], 0);
    data.page.source_count = 12;
    const calls = kernelOf({
      "GET /api/sources": ({ query }) => query.has("unassigned") ? library([plan], [
        { ...source, status: "proposed" },
        { ...source, id: "SRC-2", preview: "Saved before choosing a Product" },
      ]) : library([plan]),
    });
    show("/", data);
    await until("resume intake", () => !!root.querySelector("details"));
    expect(text()).toContain("Awaiting a Product (2)");
    expect(text()).toContain("Saved before choosing a Product");
    expect(root.querySelector('a[href*="SRC-1"]')).toBeNull();
    expect(root.querySelector("table")).toBeNull();
    root.querySelector<HTMLAnchorElement>('a[href*="PLN-1"]')!.click();
    await until("resume proposal", () => !!btn("Apply proposal"));
    expect(Object.fromEntries(calls.at(-1)!.query)).toEqual({ plan: "PLN-1" });
    expect(text()).not.toMatch(/All Sources|Browse Sources/);
  });

  it("keeps an old all bookmark inside the Product and variation, including details", async () => {
    const calls = kernelOf({
      "GET /api/sources": () => library([plan]),
      "GET /api/spec/read": () => ({ docs: [] }),
    });
    show("/p/lantern?v=2&tab=sources&sources=all", productPlace());
    await until("scoped list", () => !!root.querySelector(".sourceTable a"));
    expect(text()).not.toContain("All Sources");
    expect(root.querySelector('a[href*="sources=all"]')).toBeNull();
    root.querySelector<HTMLAnchorElement>('.srcName[href*="PLN-1"]')!.click();
    await until("scoped proposal", () => !!btn("Apply proposal"));
    root.querySelector<HTMLAnchorElement>(".srcCitations a")!.click();
    await until("scoped citation", () => !!root.querySelector("a[download]"));
    expect(root.querySelector(".srcManual select")).not.toBeNull();
    expect(root.querySelector(".srcManual option[value=lantern]")).toBeNull();
    const context = { product: "lantern", line: "2" };
    expect(calls.filter(call => call.path === "/api/sources").map(call => Object.fromEntries(call.query)))
      .toEqual([context, { ...context, plan: "PLN-1" }, { ...context, id: "SRC-1" }]);
  });

  it("recovers after repeated identical status failures while the page stays open", async () => {
    const later = window.setTimeout.bind(window);
    vi.spyOn(window, "setTimeout").mockImplementation(((fn: TimerHandler, ms: number) =>
      later(fn, ms === 5000 ? 5 : ms)) as typeof window.setTimeout);
    let attempts = 0;
    kernelOf({
      "GET /api/sources": () => {
        if (++attempts <= 2) throw new Error("Offline");
        return { jobs: [job] };
      },
    });
    render(<Uploads signedIn><span>Products</span></Uploads>, root);
    await until("automatic recovery", () => text().includes("Ready to review"));
    expect(attempts).toBe(3);
  });

  it("keeps transfer instructions visible while another batch is already organizing", async () => {
    const second = { ...job, id: "JOB-2", state: "uploading", total: 2, plans: [] };
    const first = { ...job, state: "organizing", plans: [] };
    kernelOf({ "GET /api/sources": () => ({ jobs: [second, first] }) });
    show("/", glance([], 0), true);
    await openUploads();
    expect(text()).toContain("Keep the sending tab open");
    expect(text()).not.toContain("close the browser");
  });

  it("shows progress on Product originals and prevents submitting the same selection twice", async () => {
    const data = productPlace({ source_count: 2 });
    const next = { ...source, id: "SRC-2", name: "next.md" };
    const partial = { ...job, ids: [source.id, next.id], names: [source.name, next.name], total: 2, state: "organizing" };
    window.history.replaceState(null, "", "/p/lantern?tab=sources");
    kernelOf({
      "GET /api/sources": ({ query }) => query.has("jobs") ? { jobs: [partial] } : library([], [source, next]),
      "GET /api/spec/read": () => ({ docs: [] }),
    });
    render(<Uploads signedIn><Sources data={data} route={current()} again={() => {}} /></Uploads>, root);
    await until("active original", () => !!root.querySelector(".sourceTable input[type=checkbox]:disabled"));
    expect(root.querySelector(".sourceTable")?.textContent).toContain("Organizing");
    expect(root.querySelectorAll(".sourceTable input[type=checkbox]:disabled")).toHaveLength(1);
    expect(root.querySelector(".sourceTable input:disabled")?.getAttribute("aria-label")).toBe("Select next.md");
  });

  it("offers recovery when previously saved files cannot be loaded", async () => {
    const data = glance([], 0);
    data.page.source_count = 6;
    let retry = false;
    kernelOf({ "GET /api/sources": () => {
      if (!retry) throw new Error("Offline");
      return library([]);
    } });
    show("/?sources=add", data);
    await until("load failed", () => !!btn("Try again"));
    retry = true;
    btn("Try again").click();
    await until("recovered", () => text().includes("Awaiting a Product (1)"));
  });

  it("restores saved failures after reopening, then dismisses the status without deleting originals", async () => {
    const failed = { ...job, state: "failed", message: "Sign in to Claude Code.", plans: [] };
    const calls = kernelOf({
      "GET /api/sources": () => ({ jobs: [failed] }),
      "POST /api/source": () => ({ message: "Dismissed" }),
    });
    show("/", glance([], 0), true);
    await openUploads();
    expect(text()).toContain("Sign in to Claude Code.");
    expect(root.querySelector('a[href="/uploads?sources=SRC-1"]')).toBeTruthy();
    await enter("An unsent correction");
    btn("Dismiss").click();
    await until("last status dismissed", () => text().includes("No recent uploads."));
    expect(current().address).toBe("/uploads");
    expect(uploadLink()).toBeNull();
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([{ action: "dismiss_job", job: job.id }]);
  });

  it("links directly to a newly created Product and its saved Sources without a review step", async () => {
    const created = { ...plan, product: "lantern", status: "applied", created_product: true };
    kernelOf({ "GET /api/sources": () => ({ jobs: [{ ...job, state: "complete", plans: [created] }] }) });
    show("/uploads", glance([], 0), true);
    await until("created Product", () => !!root.querySelector(".uploadDestination"));
    const destination = root.querySelector(".uploadDestination")!;
    expect(destination.textContent).toContain("Created · Lantern");
    expect(destination.querySelector('a[href="/p/lantern"]')?.textContent).toBe("Open Product");
    expect(destination.querySelector('a[href="/p/lantern?tab=sources&v=1"]')?.textContent).toBe("Open Sources");
    expect(destination.textContent).not.toContain("Review");
  });

  it("shows where files belong and keeps existing proposals available while retrying the rest", async () => {
    const existing = { ...plan, id: "PLN-2", product: "quill", name: "Quill", line: 2, ids: ["SRC-2"] };
    const applied = { ...plan, id: "PLN-3", product: "reader", name: "Reader", ids: ["SRC-3"], status: "applied" as const };
    let currentJob: UploadJob = {
      ...job, state: "unassigned", plans: [plan, existing, applied], unassigned: ["SRC-4"],
      names: ["new.md", "existing.md", "applied.md", "left.md"], ids: [source.id, "SRC-2", "SRC-3", "SRC-4"], total: 4,
    };
    const calls = kernelOf({
      "GET /api/sources": () => ({ jobs: [currentJob] }),
      "POST /api/source": () => {
        currentJob = { ...currentJob, state: "queued", unassigned: [] };
        return { job: currentJob };
      },
    });
    show("/", glance([], 0), true);
    await openUploads();
    expect(uploadLink()?.textContent).toContain("Needs a Product");
    const groups = () => [...root.querySelectorAll(".uploadDestination")];
    expect(groups()[0]?.textContent).toContain("New Product · Lantern");
    expect(groups()[0]?.querySelector(".uploadNames")?.textContent).toBe("new.md");
    expect(groups()[0]?.querySelector(".btn")?.getAttribute("href")).toBe("/uploads?sources=PLN-1");
    expect(groups()[1]?.textContent).toContain("Existing Product · Quill");
    expect(groups()[1]?.querySelector(".uploadNames")?.textContent).toBe("existing.md");
    expect(groups()[1]?.querySelector(".btn")?.getAttribute("href")).toBe("/p/quill?tab=sources&v=2&sources=PLN-2");
    expect(groups()[2]?.textContent).toContain("Applied · Reader");
    expect(groups()[2]?.querySelector(".btn")?.getAttribute("href")).toBe("/p/reader?tab=sources&v=1");
    expect(root.querySelector("article > .uploadNames a")?.textContent).toBe("left.md");
    expect(text()).toContain("Name an existing Product or suggest a new one.");
    await enter("  Use Quill  ");
    go("/");
    await openUploads();
    expect(area().value).toBe("  Use Quill  ");
    btn("Retry organization").click();
    await until("remaining files queued", () => text().includes("Queued"));
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([
      { action: "retry", job: job.id, text: "Use Quill" },
    ]);
    expect(groups()[0]?.querySelector(".btn")?.getAttribute("href")).toBe("/uploads?sources=PLN-1");
    expect(root.querySelectorAll(".uploadNames a")).toHaveLength(4);
    expect(btn("Retry organization")).toBeUndefined();
  });

  it("opens Uploads directly with a loading state and an empty result", async () => {
    let finish!: (value: { jobs: UploadJob[] }) => void;
    kernelOf({ "GET /api/sources": () => new Promise(resolve => { finish = resolve; }) });
    show("/uploads", glance([], 0), true);
    await until("status requested", () => !!finish);
    expect(text()).toContain("Checking uploads…");
    finish({ jobs: [] });
    await until("no uploads", () => text().includes("No recent uploads."));
    expect(root.querySelector(".uploadList h1")?.textContent).toBe("Uploads");
    expect(uploadLink()).toBeNull();
  });

  it("keeps transferring while navigating between Uploads and the original page", async () => {
    let finish!: () => void;
    const pending = new Promise<void>(resolve => { finish = resolve; });
    const jobs: UploadJob[] = [];
    const calls = kernelOf({
      "GET /api/sources": () => ({ jobs }),
      "POST /api/source": async ({ body }) => {
        await pending;
        jobs.push({ ...job, id: String(body?.job) });
        return { source, job: jobs[0] };
      },
    });
    show("/?sources=add", glance([], 0), true);
    await enter("Private draft");
    drop(".srcPad", new File(["abc"], "Note.txt"));
    await openUploads();
    expect(text()).toContain("Keep this tab open");
    window.history.back();
    await until("draft restored", () => area()?.value === "Private draft");
    expect(uploadLink()?.textContent).toContain("Uploading Note.txt");
    finish();
    await until("saved", () => uploadLink()?.textContent?.includes("Ready to review") ?? false);
    window.history.forward();
    await until("saved file on return", () => !!root.querySelector('.uploadList a[href="/uploads?sources=SRC-1"]'));
    expect(calls.filter(c => c.method === "POST")).toHaveLength(1);
  });

  it("stays on Uploads when the last skipped-file warning is dismissed", async () => {
    const calls = kernelOf({});
    show("/");
    drop(".srcPad", new File([], "empty.txt"));
    await openUploads();
    expect(text()).toContain("Skipped empty.txt");
    btn("Dismiss").click();
    await until("warning dismissed", () => text().includes("No recent uploads."));
    expect(current().address).toBe("/uploads");
    expect(calls).toEqual([]);
  });

  it("keeps a failed transfer after dismissing a warning and restores the draft on return", async () => {
    let failed = true;
    const calls = kernelOf({
      "GET /api/sources": () => ({ jobs: [] }),
      "POST /api/source": () => {
        if (failed) throw new Error("Disconnected");
        return { source, job };
      },
    });
    show("/");
    await enter("Private draft");
    const file = new File(["abc"], "Note.txt");
    drop(".srcPad", new File([], "empty.txt"), file);
    await openUploads();
    await until("transfer failed", () => !!btn("Retry upload"));
    btn("Dismiss").click();
    await until("warning removed", () => !text().includes("Skipped empty.txt"));
    expect(btn("Retry upload")).toBeTruthy();
    btn("Dismiss").click();
    await until("failure dismissed", () => text().includes("No recent uploads."));
    go("/");
    failed = false;
    drop(".srcPad", file);
    await until("new batch queued", () => text().includes("Ready to review"));
    expect(root.querySelector(".uploadList")).toBeNull();
    expect(area().value).toBe("Private draft");
    const posts = calls.filter(c => c.method === "POST");
    expect(posts.map(c => c.body?.action)).toEqual(["upload", "upload"]);
    expect(posts[0]?.body?.job).not.toBe(posts[1]?.body?.job);
  });

  it("keeps a batch that arrives while the previous dismissal is pending", async () => {
    let finish!: () => void;
    const dismissal = new Promise<void>(resolve => { finish = resolve; });
    kernelOf({
      "POST /api/source": async ({ body }) => {
        if (body?.action === "dismiss_job") {
          await dismissal;
          return { message: "Dismissed" };
        }
        return { source, job: { ...job, id: body?.job, names: [body?.name] } };
      },
    });
    show("/");
    drop(".srcPad", new File(["abc"], "first.txt"));
    await openUploads();
    await until("first batch", () => !!btn("Dismiss"));
    btn("Dismiss").click();
    go("/");
    drop(".srcPad", new File(["abc"], "second.txt"));
    await openUploads();
    await until("second batch", () => !!root.querySelector('.uploadNames a') && text().includes("second.txt"));
    finish();
    await until("old batch dismissed", () => !text().includes("first.txt"));
    expect(root.querySelector(".uploadList")?.textContent).toContain("second.txt");
  });

  it("submits previously saved unassigned files together without uploading again", async () => {
    const data = glance([], 0);
    data.page.source_count = 2;
    const calls = kernelOf({
      "GET /api/sources": () => library([], [source, { ...source, id: "SRC-2", name: "brief.md" }]),
      "POST /api/source": () => ({ job }),
    });
    show("/?sources=add", data);
    await until("saved batch", () => !!btn("Select all"));
    btn("Select all").click();
    await tick();
    btn("Organize with Agent").click();
    await openUploads();
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([
      { action: "organize", background: true, ids: ["SRC-1","SRC-2"] },
    ]);
  });

  it("lists originals, working documents and proposals together with one set of filters and sorting", async () => {
    const doc = { name: "features/FEA-8/spec.md", revision: 3, bytes: 52, changed_ms: T0 + 1 };
    const calls = kernelOf({
      "GET /api/spec/read": () => ({ docs: [doc] }),
      "GET /api/sources": () => library([{ ...plan, created_ms: T0 + 2 }]),
    });
    show("/p/lantern?v=2&tab=sources", productPlace());
    const types = () => Array.from(root.querySelectorAll('td[data-name="Type"]'), cell => cell.textContent);
    await until("all categories", () => types().length === 3);
    expect(root.querySelectorAll("table")).toHaveLength(1);
    expect(root.querySelector("nav")).toBeNull();
    expect(types()).toEqual(["Proposal", "Feature document", "Note or prompt"]);
    expect(root.querySelectorAll('input[type="checkbox"]')).toHaveLength(1);
    expect(root.querySelector('td[data-name="Linked work"] a')?.getAttribute("href")).toBe("/p/lantern/f/FEA-8?v=2");
    btn("Updated").click();
    await tick();
    expect(types()).toEqual(["Note or prompt", "Feature document", "Proposal"]);
    await filter("Category", "Documents and specs");
    expect(types()).toEqual(["Feature document"]);
    await filter("Status", "For review");
    expect(text()).toContain("No matching records.");
    btn("Clear").click();
    await tick();
    expect(types()).toHaveLength(3);
    await filter("Source", "Who can share");
    expect(types()).toEqual(["Proposal"]);
    expect(root.querySelector(".srcName")?.textContent).toContain("1 source · 1 item");
    expect(calls).toHaveLength(2);
    root.querySelector<HTMLAnchorElement>(".srcName")!.click();
    await until("review", () => !!btn("Apply proposal"));
    expect(current().address).toBe("/p/lantern?v=2&tab=sources&sources=PLN-1");
    root.querySelector<HTMLAnchorElement>('a[href$="sources=here"]')!.click();
    await until("return to filtered list", () => types().includes("Proposal"));
    expect(types()).toEqual(["Proposal"]);
    expect(root.querySelector<HTMLInputElement>('[aria-label="Filter by Source"]')?.value).toBe("Who can share");
    expect(root.querySelector('th[aria-sort="ascending"]')?.textContent).toContain("Updated");
  });

  it("shows existing proposal bookmarks as a filter and keeps the list usable if document metadata fails", async () => {
    kernelOf({
      "GET /api/sources": () => library([plan]),
      "GET /api/spec/read": () => { throw new Error("Disconnected"); },
    });
    show("/p/lantern?tab=sources&sources=plans", productPlace());
    await until("filtered proposals", () => !!root.querySelector(".sourceTable tbody tr") && !!root.querySelector("[role=alert]"));
    expect(root.querySelectorAll("tbody tr")).toHaveLength(1);
    expect(text()).toContain("Could not load documents");
    expect(root.querySelector<HTMLSelectElement>('select[aria-label="Filter by Category"]')?.value).toBe("Proposals");
    btn("Clear").click();
    await tick();
    expect(root.querySelectorAll("tbody tr")).toHaveLength(2);
  });

  it("opens a working spec inside Sources with its own revision and variation", async () => {
    const doc = { name: "features/FEA-8/spec.md", revision: 5, bytes: 40, changed_ms: T0 };
    const calls = kernelOf({
      "GET /api/sources": () => library([plan]),
      "GET /api/spec/read": ({ query }) => query.get("name")
        ? { doc, text: "People can find a book by title." } : { docs: [doc] },
    });
    show("/p/lantern?v=2&tab=sources&sources=docs", productPlace());
    await until("spec metadata", () => !!root.querySelector(".sourceTable a"));
    expect(root.querySelector(".srcName")?.textContent).toContain("Revision 5");
    expect(root.querySelectorAll("tbody tr")).toHaveLength(1);
    expect(root.querySelector<HTMLSelectElement>('select[aria-label="Filter by Category"]')?.value).toBe("Documents and specs");
    root.querySelector<HTMLAnchorElement>(".sourceTable a")!.click();
    await until("read", () => text().includes("People can find a book"));
    expect(current().address).toBe("/p/lantern?v=2&tab=sources&sources=docs&doc=features%2FFEA-8%2Fspec.md");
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
      "GET /api/spec/read": () => ({ docs: [] }),
      "POST /api/source": ({ body }) => body?.action === "upload"
        ? { source: { ...upload, id: "SRC-4", name: "fresh.md" }, job }
        : { plans: [], message: "Organized files." },
    });
    show("/p/lantern?v=2&tab=sources", productPlace({ source_count: 3 }));
    const names = () => Array.from(root.querySelectorAll(".sourceTable .srcName"), a => a.textContent);
    await until("list loaded", () => names().length === 4);
    expect(calls).toHaveLength(2);
    expect(calls.every(c => c.query.get("product") === "lantern" && c.query.get("line") === "2")).toBe(true);
    await filter("Category", "Originals");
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
    await filter("Category", "Originals");
    await filter("Status", "For review");
    expect(names()).toEqual(["Note.txt"]);
    expect(root.querySelector<HTMLInputElement>('input[aria-label="Select Note.txt"]')?.checked).toBe(true);
    root.querySelector<HTMLAnchorElement>('a[href$="sources=add"]')!.click();
    await until("use selected", () => !!btn("Organize with Agent"));
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    await enter("Private draft");
    drop(".srcPad", new File(["abc"], "fresh.md"));
    await until("new files organized", () => text().includes("Ready to review"));
    expect(area().value).toBe("Private draft");
    expect(btn("Note.txt")).toBeTruthy();
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([
      { ...batch, action: "upload", name: "fresh.md", size: 3, offset: 0, data: "YWJj", product: "lantern", line: 2 },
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
    expect(sourceHref("/p/lantern/t/TSK-6?f=FEA-8&v=2&sources=SRC-1&at=123", "here"))
      .toBe("/p/lantern/t/TSK-6?f=FEA-8&v=2&sources=here");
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
