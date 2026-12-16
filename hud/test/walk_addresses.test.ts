// The whole HUD, walked: the real main.tsx is started in a made-up window and taken through every address of the
// contract against the stand-in kernel (dev/fake-kernel.mjs, started here on a free port, with its fixtures).
// The walk fails if any page throws, says it could not be read, is not built, or leaves the frame without its
// breadcrumb, its rail, its banner (where a Product is in view) or "Provost Agent".

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import type { ChildProcess } from "node:child_process";
import http from "node:http";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { go, pageFile, parse } from "../src/router";
import type { RouteName } from "../src/router";

const HUD = join(dirname(fileURLToPath(import.meta.url)), "..");

let kernel: ChildProcess;
let base = "";
const thrown: string[] = [];
const streams: StreamOverHttp[] = [];

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.on("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const address = probe.address();
      probe.close(() => (address !== null && typeof address === "object" ? resolve(address.port) : reject(new Error("no port was given"))));
    });
  });
}

function startKernel(port: number): Promise<ChildProcess> {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port) }, stdio: ["ignore", "pipe", "pipe"] });
    let said = "";
    child.stdout!.on("data", (chunk: Buffer) => {
      said += chunk.toString("utf8");
      if (said.includes("serves the HUD")) resolve(child);
    });
    child.stderr!.on("data", (chunk: Buffer) => (said += chunk.toString("utf8")));
    child.on("error", reject);
    child.on("exit", (code) => reject(new Error("the stand-in kernel stopped (" + code + "): " + said)));
  });
}

/** One call to the stand-in kernel over HTTP, answered as fetch answers. */
function call(input: RequestInfo | URL, init: RequestInit = {}): Promise<Response> {
  return new Promise((resolve, reject) => {
    const request = http.request(base + String(input), { method: init.method ?? "GET", headers: (init.headers ?? {}) as Record<string, string> }, (answer) => {
      const chunks: Buffer[] = [];
      answer.on("data", (chunk: Buffer) => chunks.push(chunk));
      answer.on("end", () => resolve(new Response(Buffer.concat(chunks).toString("utf8"), { status: answer.statusCode ?? 500 })));
    });
    request.on("error", reject);
    if (typeof init.body === "string") request.write(init.body);
    request.end();
  });
}

/** The kernel's live stream read over HTTP: what EventSource does in a browser, for the part live.ts uses. */
class StreamOverHttp {
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readyState = 0;
  private heard = new Map<string, (event: MessageEvent) => void>();
  private request: http.ClientRequest;

  constructor(path: string) {
    streams.push(this);
    this.request = http.get(base + path, (answer) => {
      this.readyState = 1;
      let kept = "";
      answer.on("data", (chunk: Buffer) => {
        kept += chunk.toString("utf8");
        let end = kept.indexOf("\n\n");
        while (end >= 0) {
          this.tell(kept.slice(0, end));
          kept = kept.slice(end + 2);
          end = kept.indexOf("\n\n");
        }
      });
    });
    this.request.on("error", () => {
      if (this.readyState !== 2) this.onerror?.(new Event("error"));
    });
  }

  private tell(block: string): void {
    const lines = block.split("\n");
    const type = lines.find((l) => l.startsWith("event: "))?.slice(7);
    const data = lines.find((l) => l.startsWith("data: "))?.slice(6);
    if (type !== undefined && data !== undefined) this.heard.get(type)?.({ data } as MessageEvent);
  }

  addEventListener(type: string, listener: (event: MessageEvent) => void): void {
    this.heard.set(type, listener);
  }

  close(): void {
    this.readyState = 2;
    this.request.destroy();
  }
}

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();

/** Go to an address and wait until the page that belongs to it is drawn. */
async function open(address: string): Promise<void> {
  go(address);
  await wait(15);
  for (let i = 0; i < 400; i++) {
    const page = document.querySelector("#field .main > div[data-address]");
    if (document.querySelector(".err.page") !== null) return;
    // A page is drawn once it and its document block (read by a call of its own) have stopped reading.
    const reading = [...document.querySelectorAll("#field .main p")].some((p) => clean(p.textContent) === "Reading…");
    if (page?.getAttribute("data-address") === window.location.pathname + window.location.search && !page.classList.contains("leaving") && !reading) return;
    await wait(5);
  }
  throw new Error("the page at " + address + " was never drawn");
}

/** The frame holds at this address: breadcrumb, rail, banner where a Product is in view, and the right rail. */
function frameHolds(address: string, product: boolean): void {
  const at = " at " + address;
  expect(document.querySelector(".err.page"), "a read failed" + at + ": " + clean(document.querySelector(".err.page")?.textContent)).toBeNull();
  expect(document.querySelectorAll("#where nav.crumbs a").length, "the breadcrumb" + at).toBeGreaterThanOrEqual(1);
  expect(clean(document.querySelector("#where nav.crumbs a")?.textContent), "the breadcrumb starts at Products" + at).toBe("Products");
  expect(document.querySelector("#rail")).toBeNull();
  expect(document.querySelectorAll(".productnav .destination").length,at).toBe(product?11:0);
  expect(document.querySelectorAll(".productnav [aria-current]").length,at).toBe(product?1:0);
  if (address === "/?sources=add") {
    expect(document.querySelector("#talk .srcComposer"), "the Agent's intake" + at).not.toBeNull();
    expect(document.querySelector('#talk .sources a[href="/"]')?.textContent).toBe("Back to chat");
    expect(document.querySelector("#field .sources")).toBeNull();
  } else {
    expect(document.querySelector("#talk .lvb"), "the About drop-down" + at).not.toBeNull();
  }
  expect(document.querySelector("#talk textarea"), "the many-line box" + at).not.toBeNull();
  expect(clean(document.querySelector("#talk")?.textContent), "Provost Agent" + at).toContain("Provost Agent");
  // xterm sizes its own screen by style attributes, inside the terminal's box and nowhere else (the kernel's policy allows styles for it).
  expect([...document.querySelectorAll("#app [style]")].filter((styled) => styled.closest(".termbox") === null).length, "no style attribute at " + address).toBe(0);
  expect(document.querySelectorAll("#app script").length, "no script element" + at).toBe(0);
}

/** Every address of the HUD that a link on the page goes to. */
function linksOnPage(): string[] {
  const found: string[] = [];
  for (const link of document.querySelectorAll("#app a[href]")) {
    const href = link.getAttribute("href") ?? "";
    if (!href.startsWith("/") || href.startsWith("//")) continue;
    const [path, query] = href.split("?") as [string, string | undefined];
    if (parse(path, query !== undefined ? "?" + query : "").name !== "notfound") found.push(href);
  }
  return found;
}

beforeAll(async () => {
  const port = await freePort();
  base = "http://127.0.0.1:" + port;
  kernel = await startKernel(port);
  // Leave a different Run in each installation conversation for the walk to follow.
  for (const scope of ["products", "profiles"]) {
    const receipt = await call("/api/say", {
      method: "POST",
      headers: { "Idempotency-Key": "walk-" + scope },
      body: JSON.stringify({ home: { scope, queue: true }, text: "How do I use " + scope + "?" }),
    });
    expect(receipt.status).toBe(200);
  }
  (window as unknown as { happyDOM: { setURL(url: string): void } }).happyDOM.setURL(base + "/");
  globalThis.fetch = call as typeof fetch;
  (globalThis as unknown as { EventSource: unknown }).EventSource = StreamOverHttp;
  window.addEventListener("error", (event) => thrown.push(String((event as ErrorEvent).message)));
  process.on("unhandledRejection", (reason) => thrown.push(String(reason)));
  const app = document.createElement("div");
  app.id = "app";
  document.body.appendChild(app);
  await import("../src/main");
}, 20000);

afterAll(() => {
  for (const stream of streams) stream.close();
  kernel?.removeAllListeners("exit");
  kernel?.kill("SIGTERM");
});

describe("the whole HUD, walked against the stand-in kernel", () => {
  const seen = new Map<string, RouteName>();

  it("draws every address a link leads to, starting at the glance, with the frame holding at each", async () => {
    // Keep old report bookmarks readable.
    const queue = ["/","/p/lantern/report","/p/quill/report"];
    const visits = { page: 0, add: 0, here: 0, docs: 0, plans: 0 };
    while (queue.length > 0) {
      const address = queue.shift()!;
      if (seen.has(address)) continue;
      const [path, query] = address.split("?") as [string, string | undefined];
      const route = parse(path, query !== undefined ? "?" + query : "");
      seen.set(address, route.name);
      await open(address);
      frameHolds(address, route.product !== null);
      expect(document.querySelectorAll("#field .main h1"), address).toHaveLength(1);
      if (route.name === "configure" && address.includes("&doc=")) {
        const back = document.querySelector(".configure .overviewHead .tools a");
        expect(back?.textContent, address).toBe("All documents");
        expect(back?.getAttribute("href"), address).toBe(address.split("&doc=")[0]);
      }
      const page = clean(document.querySelector("#field .main")?.textContent);
      expect(page.length, "something is drawn at " + address).toBeGreaterThan(20);
      // An address whose page is written by a later piece of the build says so plainly until that file is there.
      if (existsSync(join(HUD, "src", "pages", pageFile(route.name) + ".tsx"))) expect(page, address).not.toContain("This page is not built yet.");
      expect(page, address).not.toContain("Nothing is at this address.");
      expect(page, address).not.toContain("Reading…");
      expect(document.querySelector("#where .menub, #menu"), address).toBeNull();
      expect(document.querySelector("#space > #navbar"), address).toBeNull();
      expect(document.querySelectorAll("nav.productnav"), address).toHaveLength(route.product === null ? 0 : 1);
      if (route.name === "products") {
        document.querySelector<HTMLElement>('.jump summary[aria-label="Jump from Products"]')!.click();
        await wait(5);
        expect(document.querySelector('.jump form[action="/signout"]'), address).toBeTruthy();
      }
      // A page with a variation in view is opened and checked, and the walk does not go on from it: every address
      // below would be walked once more for each line. What such a page links to is tested with the lines.
      if (route.line === null) {
        expect(document.querySelector("#field section.sec button.secw")).toBeNull();
        for (const href of linksOnPage()) if (!seen.has(href)) queue.push(href);
      }
      // The same page can open each Sources view. Keep the original bound for pages
      // and check each new view independently so a runaway query still fails here.
      const mode = new URLSearchParams(query?.split("#")[0]).get("sources") ?? "page";
      expect(Object.hasOwn(visits, mode), address).toBe(true);
      expect(++visits[mode as keyof typeof visits], "the walk does not run away").toBeLessThan(550);
    }
    expect(thrown).toEqual([]);
  }, 120000);

  it("has been to every kind of address the contract names, for the full Product and the empty one", () => {
    const kinds = new Set(seen.values());
    for (const kind of ["products", "product", "outcome", "release", "feature", "task", "needs", "need", "outside", "configure", "changed", "cost", "report", "history", "tokens", "run", "leaving", "limits", "agents", "agent-runs", "profile-runs", "uploads", "emergency-stop", "machines", "variations"]) {
      expect(kinds.has(kind as RouteName), "an address of kind " + kind).toBe(true);
    }
    const addresses = [...seen.keys()];
    for (const path of ["/agent-runs", "/agent-runs/RUN-1", "/agents/runs", "/agents/runs/RUN-2", "/uploads"]) {
      expect(addresses).toContain(path);
    }
    expect(addresses).toContain("/?sources=add");
    expect(addresses.some(href => href.includes("sources=all"))).toBe(false);
    expect(addresses).toContain("/p/lantern?tab=sources");
    expect(addresses).toContain("/p/lantern?tab=sources&sources=add");
    expect(addresses.some(address => address.startsWith("/p/lantern?tab=sources&sources=docs&doc="))).toBe(true);
    expect(addresses).not.toContain("/p/lantern?tab=sources&sources=docs");
    expect(addresses).not.toContain("/p/lantern?tab=sources&sources=plans");
    for (const route of ["product", "outcome", "release", "feature", "task"]) {
      for (const view of ["add", "here"]) {
        expect(addresses.some(href => seen.get(href) === route && href.includes("sources=" + view)), route + " " + view).toBe(true);
      }
    }
    // The measures and the list of what needs him are tabs of the Product (item 273): no page links to the measures'
    // old address, and the kernel's own address of the list ("needs", above) is walked and lands on the tab.
    expect(kinds.has("measures"), "no link leads to the old address of the measures").toBe(false);
    for (const address of ["/p/lantern?tab=velocity", "/p/lantern?tab=pace", "/p/lantern?tab=estimate", "/p/lantern?tab=needs"]) expect(addresses, address).toContain(address);
    for (const address of ["/", "/agents", "/emergency-stop", "/tokens", "/p/lantern", "/p/lantern/needs", "/p/lantern/needs/ASK-1", "/p/lantern/needs/ASK-2", "/p/lantern/needs/ASK-3", "/p/lantern/needs/ASK-4", "/p/lantern/needs/ASK-5", "/p/lantern/outside", "/p/lantern?tab=settings", "/p/lantern?tab=outcomes", "/p/lantern?tab=releases", "/p/lantern?tab=features", "/p/lantern?tab=tasks", "/p/lantern/configure?tab=stands", "/p/lantern/configure?tab=budget", "/p/lantern/configure?tab=documents", "/p/lantern/configure?tab=features&record=FEA-9", "/p/quill?tab=settings", "/p/lantern/changed", "/p/lantern/changed?thing=FEA-9", "/p/lantern/changed?tab=product&change=c-4f2a91c07b3e", "/p/lantern/changed?tab=management", "/p/lantern/changed?tab=management&change=d-141", "/p/quill/changed", "/p/quill/needs", "/p/quill/outside", "/p/lantern/cost", "/p/lantern/cost?tab=comes", "/p/lantern/cost?tab=budgets", "/p/lantern/report", "/p/lantern/history", "/p/lantern/leaving", "/p/lantern/limits", "/machines", "/p/quill", "/p/quill/leaving", "/p/quill?tab=velocity", "/p/quill/cost", "/p/quill/report"]) {
      expect(addresses, address).toContain(address);
    }
    expect(addresses.some((a) => /^\/p\/lantern\/t\/TSK-\d+\?f=FEA-\d+$/.test(a)), "a Task by the Feature he came by").toBe(true);
    expect(addresses.some((a) => a.startsWith("/p/lantern/history?thing=")), "one thing's history").toBe(true);
    // Each variation of the made-up Product was put in view from its thing's switch, and each thing's side-by-side page was opened.
    for (const address of ["/p/lantern?v=2", "/p/lantern/o/OUT-3?v=3", "/p/lantern/f/FEA-9?v=4", "/p/lantern/f/FEA-9?v=5", "/p/lantern/variations", "/p/lantern/variations?of=OUT-3", "/p/lantern/variations?of=FEA-9"]) {
      expect(addresses, address).toContain(address);
    }
    // Every Outcome, Release, Feature and Task of the made-up Product was opened.
    expect(addresses.filter((a) => /^\/p\/lantern\/o\/OUT-\d+$/.test(a)).length).toBe(3);
    expect(addresses.filter((a) => /^\/p\/lantern\/r\/REL-\d+$/.test(a)).length).toBe(4);
    expect(addresses.filter((a) => /^\/p\/lantern\/f\/FEA-\d+$/.test(a)).length).toBe(14);
    expect(new Set(addresses.map((a) => /^\/p\/lantern\/t\/(TSK-\d+)/.exec(a)?.[1]).filter((id) => id !== undefined)).size).toBe(16);
    // Every run of the made-up Product that worked unattended was opened: in each state, a coordinating turn, one on another machine.
    expect(addresses.filter((a) => /^\/p\/lantern\/run\/RUN-\d+$/.test(a)).sort()).toEqual(["RUN-2", "RUN-3", "RUN-4", "RUN-5", "RUN-6", "RUN-7", "RUN-8", "RUN-9"].map((id) => "/p/lantern/run/" + id));
  });

  it("serves Agent Runs and Uploads at their own addresses with a path back through the breadcrumbs", async () => {
    for (const [path, heading, crumbs] of [
      ["/agent-runs", "Agent Runs", ["/", "/agent-runs"]],
      ["/agent-runs/RUN-1", "Conversation", ["/", "/agent-runs", "/agent-runs/RUN-1"]],
      ["/agents/runs", "Agent Runs", ["/", "/agents", "/agents/runs"]],
      ["/agents/runs/RUN-2", "Conversation", ["/", "/agents", "/agents/runs", "/agents/runs/RUN-2"]],
      ["/uploads", "Uploads", ["/", "/uploads"]],
    ] as const) {
      expect((await call(path)).status, path).toBe(200);
      await open(path);
      expect(document.querySelector("#field h1")?.textContent, path).toBe(heading);
      expect(document.querySelector("dialog[open]"), path).toBeNull();
      const trail = [...document.querySelectorAll("#where .crumbStep > a")].map(a => a.getAttribute("href"));
      expect(trail, path).toEqual(crumbs);
      if (path !== "/uploads") {
        const scope = path.startsWith("/agents/") ? "profiles" : "products";
        expect(document.querySelector("#field")?.textContent, path).toContain("How do I use " + scope + "?");
      }
    }
    await open("/?agent_run=history");
    expect(window.location.pathname + window.location.search).toBe("/agent-runs");
    await open("/agents?agent_run=RUN-2");
    expect(window.location.pathname + window.location.search).toBe("/agents/runs/RUN-2");
    expect(document.querySelector("#field")?.textContent).toContain("How do I use profiles?");
  });

  it.each([
    { label: "Lantern", path: "/p/lantern", line: 2, compare: "/p/lantern/variations" },
    { label: "OUT-3", path: "/p/lantern/o/OUT-3", line: 3, compare: "/p/lantern/variations?of=OUT-3" },
    { label: "FEA-9", path: "/p/lantern/f/FEA-9", line: 4, compare: "/p/lantern/variations?of=FEA-9" },
  ])("switches lines from the $label breadcrumb and compares them in the Variations tab", async ({ label, path, line, compare }) => {
    const tab = () => [...document.querySelectorAll(".productnav a")].find(a => clean(a.textContent) === "Variations");
    const jump = (name: string) => document.querySelector<HTMLElement>(`.jump summary[aria-label="Jump from ${name}"]`)!.click();
    const link = (name: string) => [...document.querySelectorAll(".jumpPanel a")].find(a => clean(a.textContent).startsWith(name))?.getAttribute("href");

    await open(path + "?tab=runs");
    expect(tab()?.getAttribute("href")).toBe(compare);
    jump(label);
    const selected = path + "?v=" + line + "&tab=runs";
    await vi.waitFor(() => expect(link("Variation A")).toBe(selected));
    expect(link("Main line")).toBe(path + "?tab=runs");
    expect(link("Variations")).toBe(compare);
    if (label === "FEA-9") {
      expect(link("Variation B")).toBe(path + "?v=5&tab=runs");
      // Its parent has a different Variation A. A Feature tab does not travel up to the Product.
      jump("Lantern");
      await vi.waitFor(() => expect(link("Variation A")).toBe("/p/lantern?v=2"));
      expect(link("Variation B")).toBeUndefined();
      expect(link("Variations")).toBe("/p/lantern/variations");
    }

    await open(selected);
    const comparison = compare + (compare.includes("?") ? "&" : "?") + "v=" + line;
    expect(tab()?.getAttribute("href")).toBe(comparison);
    await open(comparison);
    expect(document.querySelector(".productnav [aria-current=page]")).toBe(tab());
    expect(tab()?.getAttribute("href")).toBe(comparison);
    expect(document.querySelector(".crumbStep .here")?.textContent).toBe("Variations");
  });

  it("opens the old Configure address in Settings and keeps one Product tab bar throughout", async () => {
    const current = (tab: string) => {
      expect(document.querySelectorAll("nav.productnav")).toHaveLength(1);
      expect(document.querySelector(".productnav [aria-current]")?.textContent).toBe(tab);
      expect(document.querySelector("#space > #navbar .tabs")).toBeNull();
    };
    await open("/p/lantern/configure");
    expect(window.location.pathname + window.location.search).toBe("/p/lantern?tab=settings");
    current("Settings");
    expect(document.querySelector(".workActions, button.pause, button.resume")).toBeNull();
    expect(document.querySelector('.settingsGrid a[href$="/leaving"]')).toBeNull();
    for (const tab of ["budget", "agent", "documents", "stands"]) {
      await open("/p/lantern/configure?tab=" + tab);
      current("Settings");
      expect(document.querySelector(".configure .overviewHead a")?.getAttribute("href")).toBe("/p/lantern?tab=settings");
    }
    await open("/p/lantern#budget");
    expect(window.location.pathname + window.location.search).toBe("/p/lantern/configure?tab=budget");
    current("Settings");
    expect(document.querySelector(".budgetOverview")).toBeTruthy();
    await open("/p/lantern/configure?tab=features&record=FEA-9");
    current("Features");
    expect(document.querySelector(".configure h1")?.textContent).toBe("Change FEA-9");
    await open("/p/lantern/configure?tab=tasks");
    current("Tasks");
    expect(window.location.pathname + window.location.search).toBe("/p/lantern?tab=tasks");
  });

  it("keeps the frame at an address with a line, and where there is nothing", async () => {
    // An old address of the measures goes to the Product's tab, the line kept, and leaves no step of its own.
    await open("/p/lantern/measures?v=1");
    expect(window.location.pathname + window.location.search).toBe("/p/lantern?v=1&tab=velocity");
    frameHolds("/p/lantern?v=1&tab=velocity", true);
    expect(clean(document.querySelector("#field .main")?.textContent)).toContain("max(time used, cost used)");
    expect(clean(document.querySelector(".productnav [aria-current]")?.textContent)).toBe("Overview");

    // From inside a Release, the banner's Needs you goes to the Product's tab, and the zoom stands at the Product (item 273).
    await open("/p/lantern/r/REL-2");
    expect(clean(document.querySelector(".productnav [aria-current]")?.textContent)).toBe("Releases");
    const needs = document.querySelector<HTMLAnchorElement>(".productnav a[href$='tab=needs']")!;
    expect(needs.getAttribute("href")).toBe("/p/lantern?tab=needs");
    await open(needs.getAttribute("href")!);
    expect(clean(document.querySelector(".productnav [aria-current]")?.textContent)).toMatch(/^Needs you/);
    expect(clean(document.querySelector(".productnav [aria-current]")?.textContent)).toMatch(/^Needs you/);
    expect(document.querySelectorAll("#where nav.crumbs a").length).toBe(3);
    // The list's old address, and its old second tab, land there too.
    await open("/p/lantern/needs");
    expect(window.location.pathname + window.location.search + window.location.hash).toBe("/p/lantern?tab=needs");
    await open("/p/lantern/needs?tab=vet");
    // The legacy address now applies a filter in the shared list.
    expect(window.location.pathname + window.location.search + window.location.hash).toBe("/p/lantern?tab=needs");
    expect(document.querySelector<HTMLInputElement>('#field input[aria-label="Filter by Impact"]')?.value).toBe("To confirm");
    expect(clean(document.querySelector(".productnav [aria-current]")?.textContent)).toMatch(/^Needs you/);

    for (const [address, product] of [
      ["/p/lantern/f/FEA-999", true],
      ["/p/lantern/nothing", true],
      ["/p/no-such-product", false],
      ["/p/no-such-product/cost", false],
      ["/nowhere/at/all", false],
    ] as const) {
      await open(address);
      frameHolds(address, product);
      expect(clean(document.querySelector("#field .main")?.textContent), address).toContain("Nothing is at this address.");
    }
    expect(thrown).toEqual([]);
  }, 30000);

  it("moves the banner on every page when a cost figure is given, by the stream and with no reload", async () => {
    await open("/p/lantern");
    const before = clean(document.querySelector(".scoreboard")?.textContent);
    expect(before).toContain("+0.116");
    await open("/p/lantern/cost");
    const drawnInto=document.querySelector("#field");

    const boxes = document.querySelectorAll<HTMLInputElement>("form.give .gl:not(.gh) input");
    boxes[0]!.value = "Model, to today";
    boxes[0]!.dispatchEvent(new Event("input", { bubbles: true }));
    await wait(10);
    const amount = document.querySelectorAll<HTMLInputElement>("form.give .gl:not(.gh) input")[1]!;
    amount.value = "900.00";
    amount.dispatchEvent(new Event("input", { bubbles: true }));
    await wait(10);
    document.querySelector<HTMLFormElement>("form.give")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));

    for (let i = 0; i < 200 && document.querySelector(".given") === null; i++) await wait(10);
    expect(clean(document.querySelector(".given")?.textContent)).toContain("$900.00 by Provost's sum. Spent is now $900.00.");
    expect(document.querySelector("#field")).toBe(drawnInto);
    // The last figure is always visible. Wait for the stream to refresh its value.

    for (let i = 0; i < 200 && !document.querySelector(".card.last")?.textContent?.includes("Model, to today"); i++) await wait(10);
    expect(clean(document.querySelector(".card.last")?.textContent)).toContain("Model, to today");

    await open("/p/lantern");
    expect(clean(document.querySelector(".scoreboard")?.textContent)).not.toBe(before);
    // Another page of the same Product shows the same new figure.
    await open("/p/lantern/report");
    expect(clean(document.querySelector("dl.rp")?.textContent)).toContain("$900.00 of $1,000.00");
    expect(thrown).toEqual([]);
  }, 30000);

  it("draws a change the kernel makes while a page is open, with no reload", async () => {
    await open("/p/lantern/f/FEA-9");
    expect(clean(document.querySelector(".hd .one")?.textContent)).toContain("Building");
    const answer = await call("/dev/change", { method: "POST" });
    expect(answer.status).toBe(200);
    for (let i = 0; i < 300 && !clean(document.querySelector(".hd .one")?.textContent).includes("Done"); i++) await wait(10);
    expect(clean(document.querySelector(".hd .one")?.textContent)).toContain("Done");
    expect(document.querySelector(".notlive")).toBeNull();
    expect(thrown).toEqual([]);
  }, 30000);

  it("draws a run whole at its address, reached from the Feature it has an agent at", async () => {
    await open("/p/lantern/f/FEA-9");
    frameHolds("/p/lantern/f/FEA-9", true);
    // Who is at work on the Feature is no line under its title (item 262): the bar's Runs tab counts them, and on
    // that tab the Runs section says who, with the pass it has open over it, above the run's own row.
    expect(document.querySelector("p.atwork")).toBeNull();
    const runsTab = [...document.querySelectorAll<HTMLAnchorElement>("#navbar [role=tab]")].find((tab) => clean(tab.textContent).startsWith("Runs"))!;
    expect(clean(runsTab.textContent)).toBe("Runs1");
    runsTab.click();
    const runLink = () => document.querySelector<HTMLAnchorElement>('section.sec[data-section="runs"] a[href="/p/lantern/run/RUN-7"]');
    for (let i = 0; i < 200 && runLink() === null; i++) await wait(10);
    const fact = clean(document.querySelector('section.sec[data-section="runs"] .f')?.textContent);
    expect(fact).toContain("LOOP-8");
    expect(fact).toContain("1 at work");
    runLink()!.click();
    for (let i = 0; i < 200 && document.querySelector("section.sec[data-section=run]") === null; i++) await wait(10);
    expect(window.location.pathname + window.location.hash).toBe("/p/lantern/run/RUN-7");
    frameHolds("/p/lantern/run/RUN-7", true);
    // A run is three tabs, followed as links: the run's facts first, then its package, then what it ran.
    const cards = () => [...document.querySelectorAll("section.sec")].map((part) => part.getAttribute("data-section"));
    const tab = async (label: string, part: string) => {
      [...document.querySelectorAll<HTMLAnchorElement>('#navbar a[role="tab"]')].find((a) => clean(a.textContent) === label)!.click();
      for (let i = 0; i < 200 && document.querySelector("section.sec[data-section=" + part + "]") === null; i++) await wait(10);
    };
    expect([...document.querySelectorAll('#navbar a[role="tab"]')].map((a) => clean(a.textContent))).toEqual(["Run", "Package", "Commands"]);
    expect(cards()).toEqual(["run", "committed", "checks", "dev"]);
    expect(document.querySelectorAll("section.sec .secb:not([hidden])")).toHaveLength(4);
    for (let i = 0; i < 200 && document.querySelector("#committed button.diffb") === null; i++) await wait(10);
    document.querySelectorAll<HTMLButtonElement>("#committed button.diffb")[1]!.click();
    for (let i = 0; i < 200 && document.querySelector("pre.diff") === null; i++) await wait(10);
    expect(document.querySelector("pre.diff")?.textContent).toContain("+<script>alert(\"not run\")</script>");
    expect(document.querySelector("pre.diff")?.children.length).toBe(0);
    await tab("Commands", "commands");
    expect(window.location.pathname + window.location.search).toBe("/p/lantern/run/RUN-7?tab=commands");
    frameHolds("/p/lantern/run/RUN-7?tab=commands", true);
    expect(cards()).toEqual(["commands"]);
    // 30 events; a result is joined to its command's row.
    expect(document.querySelectorAll("[data-section=commands] table.evts tr").length).toBe(24);
    // An agent's command that holds a script tag is on the page as the text it is.
    expect(clean(document.querySelector("[data-section=commands]")?.textContent)).toContain("<script>alert(\"not run\")</script><img src=x onerror=alert(1)>");
    await tab("Package", "package");
    expect(window.location.pathname + window.location.search).toBe("/p/lantern/run/RUN-7?tab=package");
    expect(cards()).toEqual(["package"]);
    expect(clean(document.querySelector("[data-section=package] pre.told")?.textContent)).toBe("# The coordinating session of this line");
    expect([...document.querySelectorAll("[data-section=package] .pkpart h4")].map((head) => clean(head.textContent))).toEqual(["Situational awareness", "Your intent", "The current body of work", "The tools it answers with"]);
    expect(clean(document.querySelector("[data-section=package]")?.textContent)).toContain("You are one of them: this line's one coordinating session");
    expect(document.querySelectorAll("#app script, #app img[onerror]").length).toBe(0);
    expect(thrown).toEqual([]);
  }, 30000);

  it("adds a run's new events while its page is open, and draws its end, with no reload", async () => {
    await open("/p/lantern/run/RUN-7?tab=commands");
    const rows = () => document.querySelectorAll("[data-section=commands] table.evts tr").length;
    const tab = async (label: string, there: string) => {
      [...document.querySelectorAll<HTMLAnchorElement>('#navbar a[role="tab"]')].find((a) => clean(a.textContent) === label)!.click();
      for (let i = 0; i < 200 && document.querySelector(there) === null; i++) await wait(10);
    };
    expect(rows()).toBe(24);
    const firstRow = document.querySelector("[data-section=commands] table.evts tr");
    expect((await call("/dev/run", { method: "POST" })).status).toBe(200);
    for (let i = 0; i < 300 && rows() === 24; i++) await wait(10);
    expect(rows()).toBe(25);
    expect(document.querySelector("[data-section=commands] table.evts tr")).toBe(firstRow);
    expect(clean(document.querySelector(".hd .state")?.textContent)).toContain("Running");

    // A tab followed drops nothing: an event that arrives while he reads another tab is there when he comes back,
    // and the stream goes on being followed after.
    await tab("Run", "#committed");
    expect(document.querySelector("[data-section=commands]")).toBeNull();
    expect((await call("/dev/run", { method: "POST" })).status).toBe(200);
    await wait(300);
    await tab("Commands", "[data-section=commands]");
    for (let i = 0; i < 300 && rows() < 26; i++) await wait(10);
    expect(rows()).toBe(26);
    expect((await call("/dev/run", { method: "POST" })).status).toBe(200);
    for (let i = 0; i < 300 && rows() < 27; i++) await wait(10);
    expect(rows()).toBe(27);

    expect((await call("/dev/run?end=1", { method: "POST" })).status).toBe(200);
    for (let i = 0; i < 300 && !clean(document.querySelector(".hd .state")?.textContent).includes("Finished"); i++) await wait(10);
    expect(clean(document.querySelector(".hd .state")?.textContent)).toBe("Finished");
    expect(rows()).toBe(28);
    expect(document.querySelector(".hd-r button.stopRun")).toBeNull();
    await tab("Run", "dl.runfacts");
    expect(clean(document.querySelector("dl.runfacts")?.textContent)).toContain("$0.37");
    expect(thrown).toEqual([]);
  }, 30000);

  it("pauses and resumes from Overview, with a separate emergency confirmation covering idle Products too", async () => {
    const until = async (holds: () => boolean) => {
      for (let i = 0; i < 300 && !holds(); i++) await wait(10);
      expect(holds()).toBe(true);
    };
    const act = async (action: "pause" | "resume") => {
      await open("/p/lantern");
      const selector = ".scopeControl button." + action;
      document.querySelector<HTMLButtonElement>(selector)!.click();
      await until(() => document.querySelector(selector) === null);
      await open("/p/lantern?tab=runs");
      await until(() => !!document.querySelector("#workstrip"));
    };
    const figure = (key: string) => clean(document.querySelector('#workstrip .wf[data-figure="' + key + '"] dd')?.textContent);
    const figures = () => [...document.querySelectorAll("#workstrip .wf")].map((f) => f.getAttribute("data-figure"));
    const mark = () => clean(document.querySelector("#space a.stopmark")?.textContent);
    await open("/p/lantern?tab=runs");
    expect(document.querySelector(".runs.bare td button")).toBeNull();
    expect(document.querySelector('a[href="/p/lantern/leaving"]')?.textContent).toBe("Work details");
    expect(figures()).toEqual(["running", "waiting", "ready", "parked", "his"]);
    expect([figure("running"), figure("waiting"), figure("ready"), figure("parked"), figure("his")]).toEqual(["0", "1", "2", "1: FEA-12", "1 Feature"]);
    await act("pause");
    expect(mark()).toBe("paused");
    expect(figures()).toEqual(["hold", "running", "ready", "parked", "his"]);
    expect(figure("hold")).toMatch(/^by you since \d\d:\d\d$/);
    expect(document.querySelector("#space a.stopmark")!.getAttribute("href")).toBe("/p/lantern");
    await act("resume");
    expect(mark()).toBe("");
    expect(figures()).not.toContain("hold");

    await open("/");
    expect(document.querySelector(".stopAll")).toBeNull();
    await open("/emergency-stop");
    document.querySelector<HTMLButtonElement>(".emergency button.stopAll")!.click();
    await until(() => !!document.querySelector(".emergency [role=status]"));
    await open("/p/lantern?tab=runs");
    expect(mark()).toBe("stopped");
    expect(clean(document.querySelector(".runs.bare")?.textContent)).toContain("Stopped");
    await open("/");
    const rowMark = document.querySelector<HTMLAnchorElement>('#field .main a.stopmark[href="/p/lantern"]');
    expect(rowMark?.textContent).toBe("stopped");
    await act("resume");
    expect(figures()).toEqual(["running", "ready", "parked", "his"]);
    expect([figure("running"), figure("ready")]).toEqual(["0", "2"]);
    await open("/p/quill");
    expect(document.querySelector(".scopeControl button.resume")?.textContent).toBe("Start");
    expect(thrown).toEqual([]);
  }, 30000);

  it("Zoom in follows the tab on view, over the thing he last opened below", async () => {
    const zin = async () => {
      document.querySelector<HTMLElement>(".jump summary")!.click();
      await wait(5);
      const link=document.querySelector(".jump a[rel=next]")?.getAttribute("href")??null;
      document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}));
      await wait(5);
      return link;
    };
    // He opens a Feature: its Outcome is now the thing he last opened under the Product.
    await open("/p/lantern/f/FEA-9");
    await open("/p/lantern");
    expect(await zin()).toBe("/p/lantern/o/OUT-2");
    await open("/p/lantern?tab=releases");
    expect(await zin()).toBe("/p/lantern/r/REL-1");
    await open("/p/lantern?tab=features");
    expect(await zin()).toBe("/p/lantern/f/FEA-1");
    // A tab with no row of its own to open (an Outcome's runs are read by their card) keeps the thing he last opened.
    await open("/p/lantern/o/OUT-2?tab=runs");
    expect(await zin()).toBe("/p/lantern/r/REL-2");
    // A `?tab=` the level does not have opens the first tab, and is the first tab for Zoom in too.
    await open("/p/lantern?tab=zzz");
    expect(await zin()).toBe("/p/lantern/o/OUT-2");
    expect(thrown).toEqual([]);
  }, 30000);

  it("Zoom in has somewhere to go on a tab with no row of its own, with nothing opened below: where the first tab goes", async () => {
    const zin = async () => {
      document.querySelector<HTMLElement>(".jump summary")!.click();
      await wait(5);
      const link=document.querySelector(".jump a[rel=next]")?.getAttribute("href")??null;
      document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}));
      await wait(5);
      return link;
    };
    window.sessionStorage.clear();
    await open("/p/lantern/f/FEA-8");
    const task = await zin();
    expect(task).toMatch(/^\/p\/lantern\/t\/TSK-\d+/);
    // No run is at work on FEA-8: its Runs tab has no row to open, and Zoom in goes to its first Task, as it did.
    await open("/p/lantern/f/FEA-8?tab=runs");
    expect(await zin()).toBe(task);
    // Leave the Feature before clearing its remembered path. A live update can refresh it during navigation.
    await open("/");
    window.sessionStorage.clear();
    await open("/p/lantern/o/OUT-2");
    const feature = await zin();
    expect(feature).toMatch(/^\/p\/lantern\/f\/FEA-\d+/);
    window.sessionStorage.clear();
    await open("/p/lantern/o/OUT-2?tab=runs");
    expect(await zin()).toBe(feature);
    expect(thrown).toEqual([]);
  }, 30000);

  it("a thing's history reads the thing's whole path in the breadcrumb, wherever he last stood", async () => {
    const crumbs = () => [...document.querySelectorAll("#where .crumbs a")].map((a) => clean(a.textContent)).join(" > ");
    const whole = "Products > Lantern > OUT-2 > REL-2 > FEA-9 > Activity";
    window.sessionStorage.clear();
    await open("/p/lantern/history?thing=FEA-9");
    expect(crumbs()).toBe(whole);
    await open("/p/lantern/r/REL-2");
    await open("/p/lantern/history?thing=FEA-9");
    expect(crumbs()).toBe(whole);
    await open("/p/lantern/f/FEA-9");
    await open("/p/lantern/history?thing=FEA-9");
    expect(crumbs()).toBe(whole);
    // The whole Product's history stays under the Product.
    await open("/p/lantern/history");
    expect(crumbs()).toBe("Products > Lantern > Activity");
    expect(thrown).toEqual([]);
  }, 30000);

  it("makes a token and strikes it on the tokens page, the list following by itself", async () => {
    await open("/tokens");
    const rows = () => document.querySelectorAll("table.toks tbody tr").length;
    const had = rows();
    // The list is the page; the form that makes one opens in place from its head.
    expect(document.querySelector("form.tk")).toBeNull();
    document.querySelector<HTMLButtonElement>('.overviewHead button.make')!.click();
    await wait(10);
    const name = document.querySelector<HTMLInputElement>("form.tk input.in")!;
    name.value = "a walker";
    name.dispatchEvent(new Event("input", { bubbles: true }));
    await wait(10);
    document.querySelector<HTMLFormElement>("form.tk")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    for (let i = 0; i < 200 && rows() === had; i++) await wait(10);
    expect(rows()).toBe(had + 1);
    expect(clean(document.querySelector("code.secret")?.textContent)).toMatch(/^made-up-secret-/);

    const live = () => document.querySelectorAll("button.strike").length;
    const liveBefore = live();
    document.querySelectorAll<HTMLButtonElement>("button.strike")[liveBefore - 1]!.click();
    for (let i = 0; i < 200 && live() === liveBefore; i++) await wait(10);
    expect(live()).toBe(liveBefore - 1);
    expect(thrown).toEqual([]);
  }, 30000);
});
