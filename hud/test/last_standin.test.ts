// @vitest-environment node
// The stand-in kernel, in step with the last pass: a document written by his plain edit and refused when stale, a
// thing and a cost figure deleted, the report at a change, the Product's machines in `cost`, and the banner's to_vet.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Configure, Cost, History, PlaceAt, Report, SpecList, SpecRead, Tokens } from "../src/api";
import { lineChoices } from "../src/pages/Tokens";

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
});
afterAll(() => {
  kernel?.kill("SIGTERM");
});

async function get<T>(path: string): Promise<T> {
  const answer = await fetch(base + "/api/" + path);
  expect(answer.status, path).toBe(200);
  return (await answer.json()) as T;
}
async function post<T>(path: string, body: object): Promise<{ status: number; body: T }> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "last-" + ++keys }, body: JSON.stringify(body) });
  return { status: answer.status, body: (await answer.json()) as T };
}
type Refused = { error: { code: string; message: string; detail?: { current?: { revision: number } | null } } };

describe("the stand-in kernel, in step with the last pass", () => {
  it("lists a Product's documents, the way of working among them, and takes his edit with the revision it replaces", async () => {
    const list = await get<SpecList>("spec/read?product=lantern");
    expect(list.docs.map((doc) => doc.name)).toContain("way/working.md");
    const wrote = await post<{ name: string }>("spec/write", { product: "lantern", name: "way/working.md", text: "One loop is forty minutes or less.\n", revision: 1 });
    expect([wrote.status, wrote.body.name]).toEqual([200, "way/working.md"]);
    const now = await get<SpecRead>("spec/read?product=lantern&name=way/working.md");
    expect([now.doc.revision, now.text]).toEqual([2, "One loop is forty minutes or less.\n"]);
  });

  it("refuses a write on any revision but the newest as stale, with the document as it stands", async () => {
    const stale = await post<Refused>("spec/write", { product: "lantern", name: "way/working.md", text: "Too late.\n", revision: 1 });
    expect([stale.status, stale.body.error.code, stale.body.error.detail?.current?.revision]).toEqual([409, "stale", 2]);
    expect((await get<SpecRead>("spec/read?product=lantern&name=way/working.md")).text).toBe("One loop is forty minutes or less.\n");
  });

  it("deletes a thing and a cost figure, and a Product only with its name typed out", async () => {
    const before = await get<Configure>("configure?product=lantern");
    const gone = before.features.at(-1)!.id;
    expect((await post<{ deleted: boolean }>("delete", { product: "lantern", thing: gone })).body.deleted).toBe(true);
    expect((await get<Configure>("configure?product=lantern")).features.map((row) => row.id)).not.toContain(gone);
    const figures = (await get<Cost>("cost?product=lantern")).figures;
    expect((await post<{ kind: string }>("delete", { product: "lantern", thing: figures[0]!.id })).body.kind).toBe("cost");
    expect((await get<Cost>("cost?product=lantern")).figures.length).toBe(figures.length - 1);
    expect((await post<Refused>("delete", { product: "lantern", thing: "FEA-999" })).status).toBe(404);
    expect((await post<Refused>("delete", { product: "quill", name: "quill" })).status).toBe(400);
    expect((await post<{ deleted: boolean }>("delete", { product: "quill", name: "Quill" })).body.deleted).toBe(true);
  });

  it("gives the report at a change, the Product's machines with its cost, and the lines a token may be made for", async () => {
    const report = await get<Report>("report?product=lantern");
    expect((await get<Report>("report?product=lantern&at=" + (report.change - 1))).change).toBe(report.change - 1);
    expect((await fetch(base + "/api/report?product=lantern&at=" + (report.change + 50))).status).toBe(400);
    const cost = await get<Cost>("cost?product=lantern");
    expect(cost.machines!.map((machine) => [machine.name, machine.hour_cents, machine.to_ms === null, machine.cents, machine.claimed])).toEqual([
      ["preview-1", 9, true, 459, true],
      ["build-1", 42, false, 252, true],
    ]);
    // As the kernel gives them: those up first, with the host and whether each is up; a machine that is down has no "from".
    expect(cost.machines!.map((machine) => [machine.up, machine.host, typeof machine.from_ms])).toEqual([[true, "made-up-host", "number"], [false, "made-up-host", "object"]]);
    const lines = lineChoices(await get<Tokens>("tokens")).filter((row) => row.product === "lantern");
    expect(lines.slice(0, 2).map((row) => [row.line, row.main])).toEqual([[1, true], [2, false]]);
    expect(lines[0]!.named).toBe("the main line");
    const made = await post<{ token: { line: number } }>("token", { act: "make", kind: "agent", product: "lantern", line: 2, name: "on a variation" });
    expect(made.body.token.line).toBe(2);
  });

  it("says what a delete would remove without removing it, gives a file with words as a document, and the glance its work", async () => {
    const preview = await post<{ preview: boolean; deleted: boolean; removes: { remote_branch: string }; keeps: { machines_up: string[] } }>("delete", { product: "lantern", preview: true });
    expect([preview.status, preview.body.preview, preview.body.deleted, preview.body.keeps.machines_up]).toEqual([200, true, false, ["preview-1"]]);
    await get<History>("history?product=lantern");
    const said = await post<{ id: string; thing: { file: { name: string; bytes: number; revision: number } | null } }>("say", { product: "lantern", text: "Here are my notes.", file_name: "notes.md", file_text: "# Notes\n" });
    expect(said.body.thing.file).toEqual({ name: "given/" + said.body.id + "/notes.md", bytes: 8, revision: 1 });
    expect((await get<SpecRead>("spec/read?product=lantern&name=" + encodeURIComponent(said.body.thing.file!.name))).text).toBe("# Notes\n");
    expect((await post<Refused>("say", { product: "lantern", text: "x", file_name: "a/b.md", file_text: "x" })).status).toBe(400);
    const glance = await get<PlaceAt<"products">>("place");
    const row = glance.page.products.find((p) => p.id === "lantern")!;
    // No state waits for his press: what a line owes is counted, and nothing says "wake".
    expect(typeof row.work!.owed.ready).toBe("number");
    expect("needs_wake" in glance.page || "needs_wake" in row.work!).toBe(false);
  });

  it("history carries what was noticed about a record and, once the remote's branch is moved, both ends until he rules", async () => {
    expect((await get<History>("history?product=lantern")).record).toEqual({ said: [], said_before: 0, moved: null });
    expect((await fetch(base + "/dev/record?product=lantern", { method: "POST" })).status).toBe(200);
    const moved = await get<History>("history?product=lantern");
    expect([moved.frame.banner!.record.state, moved.record!.said.length, moved.record!.moved!.ours.commit, moved.record!.moved!.theirs_only]).toEqual(["remote_moved", 1, "9b1d3e5a", 1]);
    // Nothing else is written while it stands; his ruling is, and the record is stored again.
    expect((await post<Refused>("spec/write", { product: "lantern", name: "x.md", text: "x" })).status).not.toBe(200);
    const ruled = await post<{ ruled: string; over: string | null; record: { state: string } }>("change", { product: "lantern", thing: "lantern", record: "ours" });
    expect([ruled.status, ruled.body.ruled, ruled.body.over, ruled.body.record.state]).toEqual([200, "ours", "4f2a91c0", "stored"]);
    expect((await get<History>("history?product=lantern")).record!.moved).toBeNull();
    expect((await post<Refused>("change", { product: "lantern", thing: "lantern", record: "theirs" })).status).toBe(400);
  });
});
