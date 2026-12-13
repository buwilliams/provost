// @vitest-environment node
// The stand-in kernel over HTTP: a Product brought in through the one box moves studying, formalizing, to vet; what
// the study judged is vetted singly; "It reads right" and its undo; a new Product from his words; the remote's ask.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Bring, BroughtVetted, Made, Needs, PlaceAt, SpecList } from "../src/api";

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

function start(port: number): Promise<ChildProcess> {
  return new Promise<ChildProcess>((resolve, reject) => {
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

beforeAll(async () => {
  // A port that was free may be taken before the stand-in binds it: try again with another.
  let failure: unknown = null;
  for (let i = 0; i < 3; i++) {
    const port = await freePort();
    try {
      kernel = await start(port);
      base = "http://127.0.0.1:" + port;
      return;
    } catch (error) {
      failure = error;
    }
  }
  throw failure;
});
afterAll(() => {
  kernel?.kill("SIGTERM");
});

async function get<T>(path: string): Promise<T> {
  const answer = await fetch(base + "/api/" + path);
  expect(answer.status, path).toBe(200);
  return (await answer.json()) as T;
}

type Refused = { error: { code: string; message: string; detail?: { field?: string; reason?: string } } };

async function post<T>(path: string, body: object): Promise<{ status: number; body: T; refused: Refused }> {
  const answer = await fetch(base + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "bring-" + ++keys }, body: JSON.stringify(body) });
  const read = JSON.parse(await answer.text());
  return { status: answer.status, body: read as T, refused: read as Refused };
}

const WORDS = "It is in the folder ../thimble. Bring it in as it stands, and tell me what is done and what is left.";
const bringOf = async (product: string) => (await get<PlaceAt<"product">>("place?product=" + product)).page.bring!;
const rowOf = async (product: string) => (await get<PlaceAt<"products">>("place")).page.products.find((row) => row.id === product)!;

describe("the stand-in kernel: bringing a Product in", () => {
  it("refuses words with no place in them, and a place that cannot be fetched", async () => {
    const none = await post<Made>("/api/make", { kind: "product", bring_in: true, words: "Bring in my recipe box." });
    expect([none.status, none.refused.error.detail]).toEqual([400, { field: "words", reason: "no_place" }]);
    const failed = await post<Made>("/api/make", { kind: "product", bring_in: true, words: "It is at /srv/unreachable/box.git." });
    expect([failed.status, failed.refused.error.code]).toEqual([502, "remote_failed"]);
    expect((await get<PlaceAt<"products">>("place")).page.products.map((row) => row.id)).toEqual(["lantern", "quill"]);
  });

  it("takes the place and the name from his words; the Product shows at once, being studied, on one machine only", async () => {
    const made = await post<Made>("/api/make", { kind: "product", bring_in: true, words: WORDS });
    expect(made.status).toBe(200);
    expect(made.body.product).toEqual({ id: "thimble", name: "Thimble", href: "/p/thimble" });
    const bring = made.body.bring!;
    expect([bring.from, bring.where, bring.words, bring.state, bring.one_machine, bring.brought, bring.formalize]).toEqual(["repository", "../thimble", WORDS, "studying", true, null, null]);
    expect(bring.study).toMatchObject({ href: "/p/thimble/run/" + bring.study!.run, state: "running" });
    expect((await rowOf("thimble")).bring).toMatchObject({ state: "studying", href: "/p/thimble/brought" });
    const place = await get<PlaceAt<"product">>("place?product=thimble");
    expect([place.frame.banner!.velocity.value, place.frame.banner!.record.state, place.page.features.length]).toEqual([null, "no_remote", 0]);
    // /brought answers the HUD's page.
    expect((await fetch(base + "/p/thimble/brought")).status).toBe(200);
  });

  it("moves to formalizing (the study's documents and what it judged) and to vet (the tree, the counts)", async () => {
    const formalizing = (await post<Bring>("/dev/bring?product=thimble&state=formalizing", {})).body;
    expect([formalizing.state, formalizing.study!.state, formalizing.formalize!.state, formalizing.brought]).toEqual(["formalizing", "finished", "running", null]);
    expect(formalizing.found.map((doc) => doc.name)).toEqual(["way/working.md", "way/numbering.md"]);
    // What the study judged is one list in its document, and no ask.
    expect(formalizing.judged_doc).not.toBeNull();

    const made = (await post<Bring>("/dev/bring?product=thimble&state=to_vet", {})).body;
    expect(made.state).toBe("to_vet");
    expect(made.brought).toMatchObject({ short: "4c1d9e0", outcomes: 1, releases: 1, features: 4, tasks: 2, documents: 2 });
    expect(made.counts).toEqual([{ what: "Features done", its: 3, provosts: 2, differs: true }, { what: "Features with a number", its: 4, provosts: 4, differs: false }]);
    // Its own numbers are kept as names.
    expect((await get<PlaceAt<"product">>("place?product=thimble")).page.features.map((f) => f.id)).toEqual(["FEA-3", "FEA-7", "FEA-12", "FEA-15"]);
    expect((await get<SpecList>("spec/read?product=thimble")).docs.map((doc) => doc.name)).toEqual(made.found.map((doc) => doc.name));
    expect((await rowOf("thimble")).bring!.state).toBe("to_vet");
    const needs = await get<Needs>("needs?product=thimble");
    expect(needs.vet.brought).toMatchObject({ state: "to_vet", href: "/p/thimble/brought" });
    expect(needs.asks.map((ask) => ask.kind)).toEqual([]);
    expect(needs.vet.defaults.map((ask) => ask.kind)).toEqual([]);
  });

  it("'It reads right' and its undo", async () => {
    const right = await post<BroughtVetted>("/api/vetted", { product: "thimble", brought: true });
    expect([right.status, right.body.bring.state, right.body.bring.vetted_ms !== null]).toEqual([200, "vetted", true]);
    expect((await rowOf("thimble")).bring).toBeNull();
    expect((await get<Needs>("needs?product=thimble")).vet.brought).toBeNull();
    const back = await post<BroughtVetted>("/api/vetted", { product: "thimble", brought: true, undo: true });
    expect([back.body.bring.state, back.body.bring.vetted_ms]).toEqual(["to_vet", null]);
  });

  it("attaches its remote by `change`: the ask of kind remote is settled and it is no longer on one machine", async () => {
    const failed = await post("/api/change", { product: "thimble", thing: "thimble", remote: "/srv/unreachable.git" });
    expect([failed.status, failed.refused.error.code]).toEqual([502, "remote_failed"]);
    expect((await post("/api/change", { product: "thimble", thing: "thimble", remote: "/srv/git/thimble.git" })).status).toBe(200);
    const bring = await bringOf("thimble");
    expect([bring.one_machine, bring.asks.length]).toEqual([false, 0]);
    expect((await get<PlaceAt<"product">>("place?product=thimble")).frame.banner!.record.state).toBe("stored");
  });

  it("deleting it with its name typed removes it, and says the code is untouched", async () => {
    expect((await post("/api/delete", { product: "thimble", name: "thimble" })).status).toBe(400);
    const gone = await post<{ deleted: boolean; said: string }>("/api/delete", { product: "thimble", name: "Thimble" });
    expect([gone.body.deleted, gone.body.said.includes("Its code is untouched.")]).toEqual([true, true]);
  });
});

describe("the stand-in kernel: a new Product from his words", () => {
  it("is named by their first line, has no study, is on one machine only, and is not ready to vet before it is made", async () => {
    const made = await post<Made>("/api/make", { kind: "product", words: "Pebble: a tide table for one beach.\nShow today's two high tides and two low tides." });
    expect(made.body.product).toEqual({ id: "pebble", name: "Pebble", href: "/p/pebble" });
    expect(made.body.record.state).toBe("no_remote");
    const bring = made.body.bring!;
    expect([bring.from, bring.where, bring.state, bring.study, bring.formalize!.state, bring.one_machine]).toEqual(["spec", null, "formalizing", null, "running", true]);
    // No remote is one quiet line on the page: it is no ask.
    expect(bring.asks).toEqual([]);
    const early = await post("/api/vetted", { product: "pebble", brought: true });
    expect([early.status, early.refused.error.detail]).toEqual([400, { field: "brought", reason: "not_ready" }]);
    const could = (await post<Bring>("/dev/bring?product=pebble&state=could_not", {})).body;
    expect([could.state, typeof could.reason]).toEqual(["could_not", "string"]);
  });

  it("refuses words that are empty of a name", async () => {
    const none = await post("/api/make", { kind: "product", words: "..." });
    expect([none.status, none.refused.error.detail]).toEqual([400, { field: "name" }]);
  });
});
