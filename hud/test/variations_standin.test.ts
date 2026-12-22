// @vitest-environment node
// The Variations table uses a single read for the rows and their available actions across the Product.
// Exercise the same contract against the stand-in kernel over HTTP.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Compared, DeletedVariation, DevChanged, DevPreview, DroppedVariation, MadeVariation, MainChosen, MainPreview, WindowOpened } from "../src/api";

const HUD = join(dirname(fileURLToPath(import.meta.url)), "..");
let kernel: ChildProcess;
let base = "";
let keys = 0;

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

beforeAll(async () => {
  const port = await freePort();
  base = "http://127.0.0.1:" + port;
  kernel = await new Promise<ChildProcess>((resolve, reject) => {
    // The stand-in's "deploying" and "stopping" take 150 ms here.
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port), FAKE_DEV_MS: "150" }, stdio: ["ignore", "pipe", "pipe"] });
    let said = "";
    child.stdout!.on("data", (chunk: Buffer) => {
      said += chunk.toString("utf8");
      if (said.includes("serves the HUD")) resolve(child);
    });
    child.stderr!.on("data", (chunk: Buffer) => (said += chunk.toString("utf8")));
    child.on("error", reject);
    child.on("exit", (code) => reject(new Error("the stand-in kernel stopped (" + code + "): " + said)));
  });
});
afterAll(() => {
  kernel?.kill("SIGTERM");
});

async function get<T>(path: string): Promise<T> {
  const answer = await fetch(base + "/api/" + path);
  expect(answer.status, path).toBe(200);
  return (await answer.json()) as T;
}

type Refused = { error: { code: string; message: string; detail?: { field?: string; reason?: string; lines?: number[]; line?: number } } };

async function post<T>(path: string, body: object): Promise<{ status: number; body: T; refused: Refused }> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "variations-" + ++keys }, body: JSON.stringify(body) });
  const read = JSON.parse(await answer.text());
  return { status: answer.status, body: read as T, refused: read as Refused };
}

const compare = (line?: number) => get<Compared>("place?product=lantern&compare=true" + (line !== undefined ? "&line=" + line : ""));
const column = (data: Compared, n: number) => data.compare.columns.find((c) => c.line.n === n)!;
const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

describe("Product comparison in the stand-in kernel", () => {
  it("compares each saved copy with the one in view", async () => {
    const data = await compare(3);
    expect(data.compare.level).toBe("product");
    expect(data.compare.columns.map((c) => c.line.n)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(column(data, 1).differs?.documents).toContain("spec.md");
    expect(column(data, 3).differs).toBeNull();
    expect(column(data, 4).can_choose).toBe(false);
    expect(column(data, 6)).toMatchObject({ can_choose: true, can_bring_back: true, can_delete: true });
    expect((await post("main", { product: "lantern", variation: 4, preview: true })).refused.error.detail?.reason).toBe("on_dev");
  });

  it("refuses comparisons below the Product", async () => {
    for (const thing of ["OUT-2", "REL-2", "FEA-9", "TSK-7"]) {
      const denied = await fetch(base + "/api/place?product=lantern&compare=true&thing=" + thing);
      expect(denied.status).toBe(400);
      expect(await denied.json()).toMatchObject({ error: { detail: { field: "compare" } } });
    }
  });
});

describe("the stand-in kernel: his control of a variation's DEV", () => {
  it("shows the sizes with their prices and the room first, and writes nothing", async () => {
    const before = (await compare()).frame.change;
    const preview = (await post<DevPreview>("dev", { product: "lantern", variation: 5, preview: true })).body;
    expect(preview.preview).toBe(true);
    expect(preview.forms.map((f) => [f.name, f.month_cents, f.hour_cents, f.leaves_out])).toEqual([["like the main DEV", 6000, 9, "nothing"], ["small, sample data", 2400, 4, "your own data"]]);
    expect(preview.room).toEqual({ cap: { release: "REL-2", cap_cents: 100000, room_cents: 62050 }, enough: true });
    expect(preview.last_loop_cents).toBe(2310);
    expect(preview.refused).toBeNull();
    expect(preview.note).toContain("The host's bill is the truth.");
    expect((await compare()).frame.change).toBe(before);
    expect((await post<DevPreview>("dev", { product: "lantern", variation: 1, preview: true })).body.refused!.reason).toBe("main_line");
  });

  it("needs a size where there are sizes, then reads putting, on DEV, stopping, and not on DEV again", async () => {
    const none = await post<DevChanged>("dev", { product: "lantern", variation: 5 });
    expect([none.status, none.refused.error.detail]).toEqual([400, { field: "form", reason: "pick_one" }]);
    const wrong = await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "huge" });
    expect(wrong.refused.error.detail).toEqual({ field: "form", reason: "no_such_form" });
    expect((await post<DevChanged>("dev", { product: "lantern", variation: 1, form: "small, sample data" })).refused.error.detail).toEqual({ field: "variation", reason: "main_line" });

    const put = (await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "small, sample data" })).body;
    expect([put.line.dev.state, put.line.dev.form, put.line.dev.month_cents, put.line.dev.his]).toEqual(["putting", "small, sample data", 2400, true]);
    expect(put.line.dev.owed).not.toBeNull();
    expect((await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "small, sample data" })).refused.error.detail).toEqual({ field: "variation", reason: "already" });
    // The window does not open on a line that is not up yet.
    expect((await post<WindowOpened>("window/open", { product: "lantern", line: 5 })).refused.error.detail).toEqual({ field: "line", reason: "not_on_dev" });

    await wait(400);
    const up = column(await compare(), 5).line.dev;
    expect([up.state, up.address !== null, up.owed]).toEqual(["on_dev", true, null]);
    expect((await post<WindowOpened>("window/open", { product: "lantern", line: 5 })).body.address).toContain(up.address!);

    const off = (await post<DevChanged>("dev", { product: "lantern", variation: 5, off: true })).body;
    expect(off.line.dev.state).toBe("stopping");
    await wait(400);
    expect(column(await compare(), 5).line.dev.state).toBe("not_on_dev");
    expect((await post<DevChanged>("dev", { product: "lantern", variation: 5, off: true })).refused.error.detail).toEqual({ field: "variation", reason: "not_on_dev" });
  });

  it("'Stop it' while agents are putting it there returns it to not on DEV at once", async () => {
    await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "like the main DEV" });
    const stopped = (await post<DevChanged>("dev", { product: "lantern", variation: 5, off: true })).body;
    expect(stopped.line.dev.state).toBe("not_on_dev");
    await wait(400);
    expect(column(await compare(), 5).line.dev.state).toBe("not_on_dev");
  });
});

const product = "lantern";
const copy = async (name: string, line?: number) => {
  const made = await post<MadeVariation>("make", { product, kind: "variation", name, line });
  expect(made.body).toMatchObject({ say: null, thing: { state: "set_aside", letter: name } });
  return made.body.thing.n;
};
const spec = (line?: number) => get<{ text: string; doc: { revision: number } }>(
  "spec/read?product=lantern&name=spec.md" + (line === undefined ? "" : "&line=" + line));

describe("Product Variation changes", () => {
  it("pauses and resumes just one copy and requires an exact name to delete an unused copy", async () => {
    const parent = await copy("Parent");
    const child = await copy("Child", parent);
    const resume = (variation: number) => post("change", { product, variation, state: "live" });
    expect((await resume(child)).status).toBe(200);
    expect((await resume(parent)).status).toBe(200);
    const paused = await post<DroppedVariation>("drop", { product, variation: parent });
    expect(paused.body).toMatchObject({ line: { state: "set_aside" }, set_aside: [] });
    expect(column(await compare(), child).line.state).toBe("live");
    const remove = (variation: number, name: string) => post<DeletedVariation>("delete", { product, variation, name });
    expect((await remove(parent, "Parent")).refused.error.detail).toEqual({ field: "variation", reason: "read_by", lines: [child] });
    expect((await remove(child, "Child")).refused.error.detail?.reason).toBe("not_set_aside");
    expect((await post("drop", { product, variation: child })).status).toBe(200);
    expect((await remove(child, "child")).refused.error.detail?.field).toBe("name");
    expect((await remove(child, "Child")).body.deleted).toBe(true);
    expect((await remove(parent, "Parent")).body.deleted).toBe(true);
    expect(await copy("Replacement")).toBeGreaterThan(child);
  });

  it("copies saved records from a paused Variation and isolates subsequent edits", async () => {
    const parent = await copy("Cards");
    const edit = (name: string) => post("change", { product, line: parent, thing: "FEA-9", name });
    expect((await edit("Card sharing")).status).toBe(200);
    const child = await copy("Compact cards", parent);
    expect(column(await compare(parent), child).differs?.things).toEqual([]);
    expect((await edit("Shared card")).status).toBe(200);
    expect(column(await compare(parent), child).differs?.things).toContainEqual(
      expect.objectContaining({ id: "FEA-9", name: "Card sharing", href: "/p/lantern/f/FEA-9?v=" + child }));
  });

  it("fences Make main by revision and preserves the other copies and their work states", async () => {
    const variation = await copy("Reader view");
    const original = await spec();
    const preview = async () => (await post<MainPreview & { revision: number }>("main", { product, variation, preview: true })).body;
    const before = await preview();
    expect(before).toMatchObject({ previous: { n: 1 }, title: "Reader view", changes: [] });
    expect((await post("main", { product, variation })).refused.error.detail?.field).toBe("revision");
    const text = "A shorter reading list";
    const edit = await post("spec/write", { product, line: variation, name: "spec.md", text, revision: original.doc.revision });
    expect(edit.status).toBe(200);
    expect((await spec()).text).toBe(original.text);
    expect((await spec(variation)).text).toBe(text);
    const stale = await post("main", { product, variation, revision: before.revision });
    expect([stale.status, stale.refused.error.code]).toEqual([409, "stale"]);
    const after = await preview();
    expect(after).toMatchObject({ changes: ["spec.md"] });
    const chosen = await post<MainChosen>("main", { product, variation, revision: after.revision });
    expect(chosen.body).toMatchObject({ previous: 1, variation, line: { main: true, state: "set_aside" }, set_aside: [] });
    expect((await spec()).text).toBe(text);
    expect((await spec(1)).text).toBe(original.text);
    expect(column(await compare(), 1).line).toMatchObject({ state: "live", main: false, href: "/p/lantern?v=1" });
    expect((await post("change", { product, variation, state: "live" })).status).toBe(200);
    expect((await post("drop", { product, variation })).status).toBe(200);
    expect((await post("delete", { product, variation, name: "Reader view" })).refused.error.detail?.reason).toBe("main_line");
    expect((await post("main", { product, variation, back: true })).status).toBe(400);
  });
});
