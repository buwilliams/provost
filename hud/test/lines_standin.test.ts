// @vitest-environment node
// The stand-in kernel's lines, over HTTP: the contract's shapes for page.lines, frame.in_view and the
// banner's of_line, every address of a page carrying the line in view, and a variation made from his words alone.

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

describe("the stand-in kernel's lines", () => {
  it("gives the Product's page the main line first, then the Product's variations, and counts them on the glance", async () => {
    const place = await get<PlaceAt<"product">>("place?product=lantern");
    expect(place.page.lines.map((row) => [row.n, row.main, row.letter, row.state, row.in_view])).toEqual([
      [1, true, null, "live", true],
      [2, false, "A", "live", false],
    ]);
    const [main, a] = place.page.lines;
    expect(main!.href).toBe("/p/lantern");
    expect(a).toMatchObject({ words: "Try the reading list as a week planner.", href: "/p/lantern?v=2", compare_href: "/p/lantern/variations", of: { kind: "product", id: "lantern", name: "Lantern", href: "/p/lantern" }, made_from: { line: 1, letter: null, main: true }, chosen: null });
    // Starting one deployed nothing: it reads not on DEV, and that DEV would be his.
    expect(a!.dev).toMatchObject({ state: "not_on_dev", his: true, address: null, spent_cents: 0 });
    expect(main!.dev.his).toBe(false);
    expect(place.frame.in_view).toMatchObject({ n: 1, main: true });
    expect(place.frame.banner!.of_line).toEqual({ n: 1, main: true, letter: null });
    expect(place.page.bring).toBeNull();
    // The rows of things that have variations say how many.
    expect(place.page.outcomes.map((row) => [row.id, row.variations])).toEqual([["OUT-1", 0], ["OUT-2", 0], ["OUT-3", 1]]);
    expect(place.page.features.filter((row) => row.variations > 0).map((row) => [row.id, row.variations])).toEqual([["FEA-9", 2]]);
    const glance = await get<PlaceAt<"products">>("place");
    expect(glance.frame.in_view).toBeNull();
    expect(glance.page.products.map((row) => [row.id, row.variations_live, row.bring])).toEqual([["lantern", 1, null], ["quill", 0, null]]);
  });

  it("gives a Feature its base line and its own variations, one on DEV and one not, and none to a Feature that has none", async () => {
    const fea9 = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-9");
    expect(fea9.page.lines.map((row) => [row.n, row.letter, row.dev.state, row.href, row.compare_href])).toEqual([
      [1, null, fea9.frame.dev!.state, "/p/lantern/f/FEA-9", "/p/lantern/variations?of=FEA-9"],
      [4, "A", "on_dev", "/p/lantern/f/FEA-9?v=4", "/p/lantern/variations?of=FEA-9"],
      [5, "B", "not_on_dev", "/p/lantern/f/FEA-9?v=5", "/p/lantern/variations?of=FEA-9"],
    ]);
    expect(fea9.page.lines[1]!.dev).toMatchObject({ form: "small, sample data", month_cents: 2400, hour_cents: 4 });
    expect((await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-8")).page.lines.map((row) => row.n)).toEqual([1]);
    // One that was chosen and has landed is kept in the list, and is no longer live.
    const fea11 = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-11");
    expect(fea11.page.lines.map((row) => [row.n, row.state, row.chosen?.state ?? null])).toEqual([[1, "live", null], [6, "landed", "landed"]]);
    expect(fea11.page.thing.variations).toBe(0);
    const out3 = await get<PlaceAt<"outcome">>("place?product=lantern&thing=OUT-3");
    expect(out3.page.lines.map((row) => [row.n, row.letter, row.behind?.landings ?? 0])).toEqual([[1, null, 0], [3, "A", 2]]);
  });

  it("puts a variation in view with `line`: the frame names it and every address of the page carries it", async () => {
    const place = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-9&line=4");
    expect(place.frame.line).toBe(4);
    expect(place.frame.in_view).toMatchObject({ n: 4, main: false, letter: "A", in_view: true, href: "/p/lantern/f/FEA-9?v=4", of: { kind: "feature", id: "FEA-9" } });
    expect(place.page.lines.map((row) => [row.n, row.in_view])).toEqual([[1, false], [4, true], [5, false]]);
    // An Outcome's or a Feature's variation: the banner is the base line's.
    expect(place.frame.banner!.of_line).toEqual({ n: 1, main: true, letter: null });
    expect(place.frame.path.map((crumb) => crumb.href)).toEqual(["/", "/p/lantern?v=4", "/p/lantern/o/OUT-2?v=4", "/p/lantern/r/REL-2?v=4", "/p/lantern/f/FEA-9?v=4"]);
    expect(place.page.tasks.length).toBeGreaterThan(0);
    expect(place.page.tasks.every((row) => row.href.endsWith("?v=4"))).toBe(true);
    expect(place.page.outcome!.href).toBe("/p/lantern/o/OUT-2?v=4");
    // The lines' own addresses are theirs: the way back to the main line carries no v.
    expect(place.page.lines[0]!.href).toBe("/p/lantern/f/FEA-9");

    // Another Feature seen with that line in view: the line is none of its own, and the frame still names it.
    const other = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-8&line=4");
    expect(other.page.lines.map((row) => [row.n, row.in_view])).toEqual([[1, false]]);
    expect(other.frame.in_view).toMatchObject({ n: 4, letter: "A", of: { id: "FEA-9" } });
  });

  it("shows a Product's variation its own figures, written in the fixture: no figures yet", async () => {
    const place = await get<PlaceAt<"product">>("place?product=lantern&line=2");
    expect(place.frame.banner!.of_line).toEqual({ n: 2, main: false, letter: "A" });
    expect(place.frame.banner!.velocity.value).toBeNull();
    expect(place.frame.banner!.pace.last).toBeNull();
    expect(place.frame.banner!.estimate.date).toBeNull();
    expect(place.page.lines.map((row) => [row.n, row.in_view])).toEqual([[1, false], [2, true]]);
    expect(place.page.outcomes.every((row) => row.href.endsWith("?v=2"))).toBe(true);
    // A thing seen in the Product's variation has that line as its base, and the variations made from it: none here.
    const fea9 = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-9&line=2");
    expect(fea9.page.lines.map((row) => [row.n, row.letter, row.href, row.in_view])).toEqual([[2, "A", "/p/lantern/f/FEA-9?v=2", true]]);
    expect(fea9.page.thing.variations).toBe(0);
    const missing = await fetch(base + "/api/place?product=lantern&line=99");
    expect(missing.status).toBe(404);
  });

  it("makes a variation from his words alone: the next letter, not on DEV, his words kept, and the list and the tag follow", async () => {
    const words = "Show the readers as a row of initials.\n  Keep the names in the title. ";
    const made = await post<MadeVariation>("make", { kind: "variation", product: "lantern", of: "FEA-9", words });
    expect(made.status, made.text).toBe(200);
    expect(made.body).toMatchObject({ kind: "variation", id: "7", say: expect.stringMatching(/^SAY-\d+$/) });
    expect(made.body.thing).toMatchObject({ n: 7, main: false, letter: "C", words, state: "live", href: "/p/lantern/f/FEA-9?v=7", compare_href: "/p/lantern/variations?of=FEA-9", in_view: true, made_from: { line: 1, main: true }, chosen: null });
    expect(made.body.thing.dev).toMatchObject({ state: "not_on_dev", his: true, address: null });
    const place = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-9");
    expect(place.page.lines.map((row) => row.letter)).toEqual([null, "A", "B", "C"]);
    expect(place.page.thing.variations).toBe(3);
    expect(place.frame.change).toBe(made.body.change);
    // His words are kept at the thing, on the new line, word for word.
    const said = await get<Conversation>("conversation?product=lantern&thing=FEA-9&line=7");
    expect(said.says.map((say) => [say.id, say.text, say.line])).toContainEqual([made.body.say, words, 7]);

    // Of the Product, from its variation in view: `of` left out, `line` the Product-level line it is made from.
    const nested = await post<MadeVariation>("make", { kind: "variation", product: "lantern", of: "OUT-3", words: "Keep one shelf offline.", line: 2 });
    expect(nested.body.thing).toMatchObject({ n: 8, letter: "B", made_from: { line: 2, letter: "A", main: false } });
    const ofProduct = await post<MadeVariation>("make", { kind: "variation", product: "lantern", words: "Try shelves as tabs." });
    expect(ofProduct.body.thing).toMatchObject({ n: 9, letter: "B", href: "/p/lantern?v=9", compare_href: "/p/lantern/variations", of: { kind: "product" } });
    expect((await get<PlaceAt<"products">>("place")).page.products[0]!.variations_live).toBe(2);
  });

  it("refuses a variation with no words, of a Release or a Task, or made from a line that is not the Product's", async () => {
    const refused = async (body: object) => {
      const answer = await post<Refused>("make", { kind: "variation", product: "lantern", ...body });
      return [answer.status, answer.body.error.code, answer.body.error.detail?.field, answer.body.error.detail?.reason ?? null];
    };
    expect(await refused({ words: "  " })).toEqual([400, "invalid", "words", null]);
    expect(await refused({ of: "FEA-9" })).toEqual([400, "invalid", "words", null]);
    expect(await refused({ of: "REL-2", words: "Try it." })).toEqual([400, "invalid", "of", null]);
    expect(await refused({ of: "TSK-8", words: "Try it." })).toEqual([400, "invalid", "of", null]);
    expect(await refused({ of: "FEA-999", words: "Try it." })).toEqual([400, "invalid", "of", null]);
    expect(await refused({ of: "FEA-9", words: "Try it.", line: 4 })).toEqual([400, "invalid", "line", "not_product_line"]);
  });

  it("answers the shapes later pages read: the variations ready for him to check, and a Product that was not brought in", async () => {
    const needs = await get<Needs>("needs?product=lantern");
    // Live, not chosen, nothing running, with work of their own finished: neither is on DEV. A on FEA-9 still runs.
    expect(needs.vet.variations.map((row) => [row.line.n, row.line.letter, row.thing.id, row.href, row.line.dev.state])).toEqual([
      [3, "A", "OUT-3", "/p/lantern/variations?of=OUT-3", "not_on_dev"],
      [5, "B", "FEA-9", "/p/lantern/variations?of=FEA-9", "not_on_dev"],
    ]);
    expect(needs.vet.brought).toBeNull();
    expect(needs.frame.in_view).toMatchObject({ n: 1, main: true });
  });
});
