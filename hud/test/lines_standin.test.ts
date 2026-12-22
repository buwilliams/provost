// @vitest-environment node
// Exercise named Product snapshots and scoped navigation against the stand-in over HTTP.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Conversation, MadeVariation, Needs, PlaceAt } from "../src/api";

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

async function post<T>(path: string, body: object): Promise<{ status: number; body: T; text: string }> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "lines-" + ++keys }, body: JSON.stringify(body) });
  const text = await answer.text();
  return { status: answer.status, body: JSON.parse(text) as T, text };
}

type Refused = { error: { code: string; message: string; detail?: { field?: string; reason?: string } } };

describe("Product Variations in the stand-in kernel", () => {
  it("lists all copies at the Product and counts only live alternatives", async () => {
    const place = await get<PlaceAt<"product">>("place?product=lantern");
    expect(place.page.lines.map((row) => [row.n, row.letter, row.state])).toEqual([
      [1, null, "live"], [2, "Weekly planning", "live"], [3, "Offline shelves", "live"],
      [4, "Compact lists", "live"], [5, "Table view", "live"], [6, "One tap offline", "set_aside"],
    ]);
    expect(place.page.lines[0]).toMatchObject({ main: true, in_view: true, href: "/p/lantern", dev: { his: false } });
    expect(place.page.lines[1]).toMatchObject({ href: "/p/lantern?v=2", compare_href: "/p/lantern/variations",
      of: { kind: "product", id: "lantern" }, made_from: { line: 1, main: true }, dev: { state: "not_on_dev", his: true } });
    const glance = await get<PlaceAt<"products">>("place");
    expect(glance.page.products[0]!.variations_live).toBe(4);
    const needs = await get<Needs>("needs?product=lantern");
    expect(needs.vet.variations.map((row) => [row.line.n, row.thing.id, row.href])).toEqual([
      [3, "lantern", "/p/lantern/variations"], [5, "lantern", "/p/lantern/variations"],
    ]);
  });

  it("keeps the copy in view below the Product without adding per-record Variations", async () => {
    const place = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-9&line=4");
    expect(place.frame.in_view).toMatchObject({ n: 4, letter: "Compact lists", href: "/p/lantern/f/FEA-9?v=4",
      compare_href: "/p/lantern/variations?v=4", of: { kind: "product", id: "lantern" } });
    expect(place.frame.banner!.of_line).toEqual({ n: 1, main: true, letter: null });
    expect(place.page.lines).toEqual([]);
    expect(place.page.tasks.length).toBeGreaterThan(0);
    expect(place.page.tasks.every((row) => row.href.endsWith("?v=4"))).toBe(true);
    expect(place.page.outcome!.href).toBe("/p/lantern/o/OUT-2?v=4");
    const outcome = await get<PlaceAt<"outcome">>("place?product=lantern&thing=OUT-2&line=4");
    expect(outcome.page.lines).toEqual([]);
    expect((await fetch(base + "/api/place?product=lantern&line=99")).status).toBe(404);
  });

  it("creates a named, paused snapshot and keeps optional instructions on the new copy", async () => {
    const words = "Keep readers’ initials.\n  Keep the names in the title. ";
    const made = await post<MadeVariation>("make", { kind: "variation", product: "lantern", name: " Initials ", line: 2, words });
    expect(made.status, made.text).toBe(200);
    expect(made.body.thing).toMatchObject({ n: 7, main: false, letter: "Initials", words, state: "set_aside",
      href: "/p/lantern?v=7", made_from: { line: 2, letter: "Weekly planning" }, dev: { state: "not_on_dev" } });
    const said = await get<Conversation>("conversation?product=lantern&line=7");
    expect(said.says.map((say) => [say.id, say.text, say.line])).toContainEqual([made.body.say, words, 7]);
  });

  it("rejects scoped copies and missing, duplicate, reserved or multiline names", async () => {
    const invalid = async (body: object) => {
      const answer = await post<Refused>("make", { kind: "variation", product: "lantern", ...body });
      expect(answer.status).toBe(400);
      return answer.body.error.detail;
    };
    for (const of of ["lantern", "OUT-2", "REL-2", "FEA-9", "TSK-7"]) {
      expect(await invalid({ name: "New", of })).toEqual({ field: "of" });
    }
    for (const name of [undefined, " ", "Main", "original", "two\nlines", "a".repeat(201)]) {
      expect(await invalid({ name })).toEqual({ field: "name" });
    }
    expect(await invalid({ name: "weekly PLANNING" })).toEqual({ field: "name", reason: "duplicate" });
  });
});
