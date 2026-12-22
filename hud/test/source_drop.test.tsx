import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Place } from "../src/api";
import { openCommands } from "../src/frame/Commands";
import { Shell } from "../src/frame/Shell";
import { Uploads } from "../src/frame/Uploads";
import { page as uploadPage } from "../src/pages/Uploads";
import { page as products } from "../src/pages/Products";
import { NewThing } from "../src/parts/NewThing";
import { Sources } from "../src/parts/Sources";
import { current, follow, go, listen } from "../src/router";
import { placeKey } from "../src/frame/page";
import { glance, productsRow, T0 } from "./frame_made_up";
import { featurePlace, productPlace, releasePlace, taskPlace } from "./pages_made_up";
import { conversation, kernelOf, type, until } from "./speak_made_up";

let app: HTMLElement;
let stop: () => void;
beforeEach(() => {
  app = document.createElement("div");
  document.body.appendChild(app);
  document.addEventListener("click", follow);
});
afterEach(() => {
  stop();
  document.removeEventListener("click", follow);
  render(null, app);
  app.remove();
  window.localStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/** A file transfer can span several requests. Only the last part queues the saved batch. */
function show(address: string, options: { workspace?: boolean; locked?: boolean; fail?: boolean; editing?: boolean; empty?: boolean } = {}) {
  const row = productsRow();
  const portfolio = glance(options.empty ? [] : [row], 0);
  const product = productPlace();
  product.frame.banner!.record.read_only = row.banner.record.read_only = !!options.locked;
  const pages: Partial<Record<string, Place>> = {
    products: portfolio, uploads: portfolio, product, feature: featurePlace(), release: releasePlace(), task: taskPlace(),
  };
  const namesByJob = new Map<string, string[]>();
  const jobs: Record<string, unknown>[] = [];
  let failNext = options.fail;
  const calls = kernelOf({
    "GET /api/sessions": () => ({ sessions: [] }),
    "GET /api/conversation": () => conversation([]),
    "GET /api/sources": ({ query }) => query.get("jobs") === "true" ? { jobs } : { plans: [], sources: [], products: [] },
    "GET /api/spec/read": () => ({ docs: [] }),
    "POST /api/source": ({ body }) => {
      if (failNext) {
        failNext = false;
        throw new Error("Offline");
      }
      if (body?.action !== "upload") throw new Error("Only uploads are expected on drop.");
      const id = String(body.job);
      const names = [...(namesByJob.get(id) ?? []), String(body.name)];
      namesByJob.set(id, names);
      const source = { id: "SRC-" + body.name, name: body.name };
      if (names.length !== body.total) return { source };
      const job = {
        id, names, ids: names.map(name => "SRC-" + name), total: body.total, state: "queued",
        product: body.product ?? null, line: body.line ?? 1, thing: body.thing ?? null,
        created_ms: T0, updated_ms: T0, agent: null, message: "", plans: [],
      };
      jobs.unshift(job);
      return { source, job };
    },
  });
  window.history.replaceState(null, "", address);
  function draw() {
    const route = current();
    const data = pages[route.name]!;
    const sources = data.stop !== "products" && (data.stop !== "product" || route.address.includes("tab=sources"));
    render(
      <Uploads signedIn embedded={options.workspace} viewing={route.name === "uploads"} hint={!data.frame.banner?.record.read_only}>
        <Shell data={{ ...data, frame:{ ...data.frame, sessions: options.workspace } }} frame={{ ...data.frame, sessions: options.workspace }} portfolio={portfolio.page} route={route} live out={null} into={null}>
          <div id="content">
            {route.name === "uploads" ? <uploadPage.View data={portfolio} route={route} again={() => {}} />
              : data.stop === "products" ? <products.View data={data} route={route} again={() => {}} /> : "Page content"}
          </div>
          {sources && <Sources key={placeKey(route)} data={data} route={route} again={() => {}} />}
          {options.editing && <NewThing kind="feature" product="lantern" productName="Lantern" close={() => {}} made={() => {}} />}
        </Shell>
      </Uploads>, app,
    );
  }
  stop = listen(draw);
  draw();
  return () => calls.filter(c => c.method === "POST").map(c => c.body);
}

function drag(target: string | HTMLElement, names: string[] = ["notes.txt"]) {
  const el = typeof target === "string" ? app.querySelector(target)! : target;
  const transfer = { types: names.length ? ["Files"] : ["text/plain"], dropEffect: "", files: names.map(name => new File(["abc"], name)) };
  for (const type of ["dragover", "drop"]) {
    const event = new Event(type, { bubbles: true, cancelable: true });
    Object.defineProperty(event, "dataTransfer", { value: transfer });
    el.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(!!names.length);
  }
  return transfer.dropEffect;
}
const uploads = () => app.querySelector<HTMLAnchorElement>('footer a[href="/uploads"]')!;
const sent = () => until("batch queued", () => /Uploads.*Queued/i.test(uploads()?.textContent ?? ""));
const agent = () => app.querySelector<HTMLTextAreaElement>('#talk textarea[aria-label="Ask or tell Provost"]')!;
const draft = () => app.querySelector<HTMLTextAreaElement>(".srcComposer textarea")!;
async function panelLink(label: string, href: string) {
  const link = Array.from(app.querySelectorAll<HTMLAnchorElement>("#talk a")).find(a => a.textContent?.includes(label))!;
  expect(link.getAttribute("href")).toBe(href);
  link.click();
  await until(label, () => current().address === href && (href === "/" ? !!agent() : !!draft()));
}

function expectPanelSources() {
  expect(current().address).toBe("/?sources=add");
  expect(app.querySelector("#space .sources")).toBeNull();
  expect(app.querySelectorAll(".srcComposer")).toHaveLength(1);
  expect(app.querySelector("#talk:not(.folded) .srcComposer")).not.toBeNull();
  expect(agent()).toBeNull();
}

async function about(name: string) {
  app.querySelector<HTMLButtonElement>("#talk .lvb")!.click();
  Array.from(app.querySelectorAll<HTMLButtonElement>("#talk [role=option]")).find(o => o.textContent!.startsWith(name))!.click();
  await until("Agent selection", () => app.querySelector("#talk .lvb b")?.textContent === name);
}

describe("workspace files", () => {
  it("lets search focus staged-file actions without removing or sending files", async () => {
    const posted = show("/", { workspace: true });
    expect(drag(".wsWest", ["comments.txt"])).toBe("copy");
    await until("staged", () => !!app.querySelector(".wsFiles"));
    for (const title of ["Remove comments.txt", "Save and organize"]) {
      openCommands();
      await until("search", () => !!app.querySelector('dialog [role="combobox"]'));
      const input = app.querySelector<HTMLInputElement>('dialog [role="combobox"]')!;
      input.value = title;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      await until("selected", () => !!app.querySelector('dialog [aria-selected="true"]')?.textContent?.includes(title));
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      const button = title.startsWith("Remove") ? '[aria-label="Remove comments.txt"]' : ".go";
      await until("review", () => document.activeElement === app.querySelector(".wsFiles " + button));
      expect(app.querySelector(".wsFiles")?.textContent).toContain("comments.txt");
      expect(posted()).toEqual([]);
    }
  });

  it("stages rail drops for a record and line until explicitly saved", async () => {
    const feature = "/p/lantern/f/FEA-8?v=2";
    const posted = show(feature, { workspace: true });
    expect(app.textContent).not.toContain("Drop files anywhere");
    for (const target of ["#sessionDock", document.body]) expect(drag(target)).toBe("none");
    expect(app.querySelector(".wsFiles")).toBeNull();
    expect(drag(".wsWest #wsNavigation", ["skip.md", "use.md"])).toBe("copy");
    await until("staged", () => !!app.querySelector(".wsFiles"));
    app.querySelector<HTMLButtonElement>('.wsFiles [aria-label="Remove skip.md"]')!.click();
    await until("removed", () => !app.querySelector(".wsFiles")!.textContent?.includes("skip.md"));
    go("/p/lantern");
    await until("different destination", () => !app.querySelector(".wsFiles"));
    go(feature);
    await until("restored", () => !!app.querySelector(".wsFiles"));
    expect(posted()).toEqual([]);
    app.querySelector<HTMLButtonElement>(".wsFiles button.go")!.click();
    await until("queued", () => !!app.querySelector(".wsUpload")?.textContent?.includes("Queued"));
    expect(posted()).toEqual([expect.objectContaining({ product:"lantern", thing:"FEA-8", line:2, name:"use.md" })]);
    expect(current().address).toBe(feature);
    app.querySelector<HTMLAnchorElement>(".wsUpload")!.click();
    await until("uploads", () => !!app.querySelector(".uploadList"));
    app.querySelector<HTMLButtonElement>(".wsBrand")!.click();
    await until("Product list", () => !!app.querySelector("a.wsProducts"));
    app.querySelector<HTMLAnchorElement>(".wsUpload")!.click();
    await until("uploads visible again", () => app.querySelector(".uploadList")?.closest("[hidden]") === null);
    expect(posted()).toHaveLength(1);
  });

  it("keeps a drop in the Sources editor local until the user confirms", async () => {
    const posted = show("/?sources=add", { workspace:true });
    await until("editor", () => !!draft());
    type(draft(), "An unfinished thought");
    expect(drag(draft())).toBe("copy");
    await until("file staged", () => !!app.querySelector(".srcComposer .srcChip"));
    expect(posted()).toEqual([]);
    expect(draft().value).toBe("An unfinished thought");
  });

  it("switches between Add Sources, Sessions and Requests without losing the Source draft", async () => {
    const posted = show("/?sources=add", { workspace:true });
    await until("editor", () => !!draft());
    type(draft(), "My ideas");
    await Promise.resolve();
    app.querySelector<HTMLButtonElement>(".sessionPicker")!.click();
    await until("menu", () => !!app.querySelector(".agentMenu"));
    const requests = [...app.querySelectorAll<HTMLButtonElement>(".agentMenu > button")].find(b=>b.textContent==="Requests");
    requests!.click();
    await until("requests", () => !!agent());
    app.querySelector<HTMLButtonElement>(".wsBack")!.click();
    await until("restored", () => draft()?.value === "My ideas");
    expect(posted()).toEqual([]);
  });

  it("returns to a draft from the Product list even when Add Sources has the same address", async () => {
    const posted = show("/?sources=add", { workspace: true });
    await until("editor", () => !!draft());
    type(draft(), "Private notes");
    app.querySelector<HTMLButtonElement>(".wsBrand")!.click();
    await until("Product list", () => !!app.querySelector("a.wsProducts"));
    app.querySelector<HTMLButtonElement>(".sessionPicker")!.click();
    await until("menu", () => !!app.querySelector(".agentMenu"));
    app.querySelector<HTMLAnchorElement>('.agentMenu a[href="/?sources=add"]')!.click();
    await until("editor visible", () => !!app.querySelector(".wsDocument .srcComposer"));
    expect(draft().value).toBe("Private notes");
    expect(posted()).toEqual([]);
  });

  it("refuses drops on a read-only Product", () => {
    const posted = show("/p/lantern", { workspace:true, locked:true });
    expect(drag(".wsWest")).toBe("none");
    expect(app.querySelector(".wsDrop input,.wsFiles")).toBeNull();
    expect(posted()).toEqual([]);
  });
});

describe("file drops in the legacy HUD", () => {
  it("saves a batch before any Product exists, leaving the page and unsent Agent words alone", async () => {
    const posted = show("/", { empty: true });
    expect(app.querySelector("footer")?.textContent).toContain("Drop files anywhere on the page and Provost will sort them out for you.");
    expect(app.querySelector(".sources, .srcComposer")).toBeNull();
    type(agent(), "Private draft");
    expect(drag("#talk textarea", ["book.md", "demo.webm"])).toBe("copy");
    await sent();
    expect(current().address).toBe("/");
    const job = posted()[0]?.job;
    expect(job).toMatch(/^JOB-[0-9a-f]{32}$/);
    expect(posted()).toEqual([
      { action: "upload", job, part: 0, total: 2, name: "book.md", offset: 0, size: 3, data: "YWJj" },
      { action: "upload", job, part: 1, total: 2, name: "demo.webm", offset: 0, size: 3, data: "YWJj" },
    ]);
    expect(app.querySelector(".srcComposer")).toBeNull();
    expect(agent().value).toBe("Private draft");
    uploads().click();
    await until("batch details", () => !!app.textContent?.includes("book.md") && !!app.textContent.includes("demo.webm"));
    expect(current().address).toBe("/uploads");
    expect(app.querySelector("#field .uploadList h1")?.textContent).toBe("Uploads");
    expect(app.querySelector("dialog")).toBeNull();
    expect(agent().value).toBe("Private draft");
  });

  it("accepts a new file on the empty Uploads screen without changing the address", async () => {
    const posted = show("/uploads");
    await until("empty", () => !!app.textContent?.includes("No recent uploads."));
    drag(".uploadList");
    await sent();
    expect(posted()).toEqual([expect.objectContaining({ name: "notes.txt" })]);
    expect(posted()[0]).not.toHaveProperty("product");
    expect(current().address).toBe("/uploads");
    expect(app.querySelector(".uploadNames a")?.getAttribute("href")).toBe("/uploads?sources=SRC-notes.txt");
  });

  it("keeps the private Sources draft on its original page when dropping in another context", async () => {
    const posted = show("/");
    expect(app.querySelector(".sources, .srcComposer")).toBeNull();
    await panelLink("Add Sources", "/?sources=add");
    expectPanelSources();
    expect(app.querySelector("#space .project")).not.toBeNull();
    type(draft(), "An unfinished thought");
    await Promise.resolve();
    await panelLink("Back to chat", "/");
    await about("Lantern");
    drag("#talk");
    await sent();
    expect(current().address).toBe("/");
    expect(draft()).toBeNull();
    expect(posted()).toEqual([expect.objectContaining({ product: "lantern" })]);
    expect(JSON.stringify(posted())).not.toContain("An unfinished thought");
    await about("Products");
    await panelLink("Add Sources", "/?sources=add");
    await until("draft restored", () => draft()?.value === "An unfinished thought");
  });

  it.each([390, 1440])("keeps the Agent folded through consecutive global drops at %ipx", async width => {
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(width);
    window.localStorage.setItem("provost.talk.folded", "1");
    const posted = show("/");
    expect(app.querySelector("#talk.folded")).not.toBeNull();
    drag("#content");
    await sent();
    expect(app.querySelector("#talk.folded")).not.toBeNull();
    drag(document.body, ["next.txt"]);
    await until("second batch", () => posted().length === 2);
    expect(current().address).toBe("/");
    expect(app.querySelector("#talk.folded")).not.toBeNull();
    expect(posted()[1]).toMatchObject({ action: "upload", part: 0, total: 1, name: "next.txt" });
    expect(posted()[1]?.job).not.toBe(posted()[0]?.job);
  });

  it.each([390, 1440])("keeps the Agent open and uses the Product selected in About at %ipx", async width => {
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(width);
    window.localStorage.setItem("provost.talk.folded", "0");
    const posted = show("/");
    expect(app.querySelector("#talk:not(.folded)")).not.toBeNull();
    await about("Lantern");
    drag("#talk");
    await sent();
    expect(current().address).toBe("/");
    expect(app.querySelector("#talk:not(.folded)")).not.toBeNull();
    expect(posted()).toHaveLength(1);
    for (const call of posted()) expect(call).toMatchObject({ product: "lantern" });
  });

  it("honors All Products for a panel drop from a Feature", async () => {
    const posted = show("/p/lantern/f/FEA-8?v=2");
    await about("All Products");
    drag("#talk");
    await sent();
    expect(current().address).toBe("/p/lantern/f/FEA-8?v=2");
    expect(posted()).toHaveLength(1);
    for (const call of posted()) {
      expect(call).not.toHaveProperty("product");
      expect(call).not.toHaveProperty("thing");
      expect(call).not.toHaveProperty("line");
    }
  });

  it("uses the selected Release and variation on the panel, matching Add Sources", async () => {
    const posted = show("/p/lantern/f/FEA-8?v=2");
    await about("REL-2");
    const href = "/p/lantern/r/REL-2?v=2&sources=add";
    expect(app.querySelector("#talk .givefile a")?.getAttribute("href")).toBe(href);
    drag("#conv");
    await sent();
    expect(current().address).toBe("/p/lantern/f/FEA-8?v=2");
    expect(posted()).toHaveLength(1);
    for (const call of posted()) expect(call).toMatchObject({ product: "lantern", line: 2, thing: "REL-2" });
  });

  it("keeps the current Task, Feature and variation when dropping outside the folded panel", async () => {
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(390);
    window.localStorage.setItem("provost.talk.folded", "1");
    const posted = show("/p/lantern/t/TSK-6?f=FEA-8&v=3");
    expect(app.querySelector("#talk.folded")).not.toBeNull();
    drag(document.body);
    await sent();
    expect(current().address).toBe("/p/lantern/t/TSK-6?f=FEA-8&v=3");
    expect(app.querySelector("#talk.folded")).not.toBeNull();
    expect(posted()).toHaveLength(1);
    for (const call of posted()) expect(call).toMatchObject({ product: "lantern", line: 3, thing: "TSK-6" });
  });

  it.each([
    ["/p/lantern/f/FEA-8?v=2", '.productnav a[href*="tab=sources"]'],
    ["/p/lantern?tab=sources&v=2", ".srcPage"],
    ["/p/lantern?tab=sources&sources=add&v=2", ".srcPad"],
    ["/p/lantern?tab=tasks&v=2", "#where"],
  ])("submits one batch when dropping on %s at %s", async (address, selector) => {
    const posted = show(address);
    drag(selector);
    await sent();
    expect(current().address).toBe(address);
    expect(posted()).toEqual([
      { action: "upload", job: expect.stringMatching(/^JOB-[0-9a-f]{32}$/), part: 0, total: 1,
        product: "lantern", line: 2, name: "notes.txt", offset: 0, size: 3, data: "YWJj" },
    ]);
  });

  it.each([
    ["/", "#content"],
    ["/?sources=add", ".srcPad"],
    ["/p/lantern", "#talk textarea"],
    ["/p/lantern", '.productnav a[href*="tab=sources"]'],
    ["/p/lantern?tab=sources", ".srcPage"],
  ])("blocks stale drops on %s at %s until the new page opens", async (address, target) => {
    const posted = show(address);
    // The router has changed the address but the next page's API read is still pending.
    const next = "/p/lantern/f/FEA-8";
    window.history.pushState(null, "", next);
    expect(drag(target)).toBe("none");
    expect(current().address).toBe(next);
    expect(posted()).toEqual([]);
    go(next);
    expect(drag("#content")).toBe("copy");
    await sent();
    expect(posted()).toHaveLength(1);
    for (const call of posted()) expect(call).toMatchObject({ product: "lantern", thing: "FEA-8" });
  });

  it("leaves text drags alone and accepts another batch while a network failure awaits retry", async () => {
    const posted = show("/p/lantern", { fail: true });
    drag("#talk textarea", []);
    expect(current().address).toBe("/p/lantern");
    drag("#content");
    await until("failure visible", () => !!uploads()?.textContent?.includes("Upload failed"));
    expect(posted()).toHaveLength(1);
    go("/p/lantern/f/FEA-8?v=2");
    expect(drag("footer", ["next.md"])).toBe("copy");
    await until("second batch", () => posted().length === 2);
    expect(posted()[1]?.job).not.toBe(posted()[0]?.job);
    expect(posted()[1]).toMatchObject({ name: "next.md", thing: "FEA-8", line: 2 });
    uploads().click();
    const retry = () => Array.from(app.querySelectorAll("button")).find(button => button.textContent?.includes("Retry upload"));
    await until("retry available", () => !!retry());
    retry()!.click();
    await until("retry sent", () => posted().length === 3);
    expect(posted()[2]).toEqual(posted()[0]);
    expect(posted()[2]).not.toHaveProperty("thing");
    expect(current().address).toBe("/uploads");
  });

  it("prevents browser file navigation on a read-only Product", () => {
    const posted = show("/p/lantern", { locked: true });
    expect(drag("#content")).toBe("none");
    expect(drag("#talk")).toBe("none");
    expect(current().address).toBe("/p/lantern");
    expect(posted()).toHaveLength(0);
  });

  it("respects a read-only About selection even on the Products screen", async () => {
    const posted = show("/", { locked: true });
    await about("Lantern");
    expect(drag("#talk")).toBe("none");
    expect(current().address).toBe("/");
    expect(posted()).toHaveLength(0);
  });

  it("protects unsaved edits and accepts files once the draft is clear", async () => {
    const posted = show("/p/lantern?tab=features", { editing: true });
    const box = app.querySelector<HTMLTextAreaElement>(".nf textarea")!;
    type(box, "Feature draft");
    await new Promise(done => setTimeout(done, 0));
    expect(drag("#where")).toBe("none");
    expect(box.value).toBe("Feature draft");
    expect(posted()).toHaveLength(0);
    type(box, "");
    await new Promise(done => setTimeout(done, 0));
    drag("#where");
    await sent();
    expect(posted()).toHaveLength(1);
  });
});
