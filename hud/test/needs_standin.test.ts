// @vitest-environment node
// The stand-in kernel's list of what needs him, over HTTP: the contract's shapes, and each way an ask is settled,
// so the walk and a photograph see what the real kernel will give.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Conversation, Decided, GivenSecret, History, Needs, Parked, PlaceAt } from "../src/api";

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

async function raw(path: string): Promise<{ status: number; text: string }> {
  const answer = await fetch(base + path);
  return { status: answer.status, text: await answer.text() };
}

async function get<T>(path: string): Promise<T> {
  const answer = await raw("/api/" + path);
  expect(answer.status, path).toBe(200);
  return JSON.parse(answer.text) as T;
}

async function post<T>(path: string, body: object): Promise<{ status: number; body: T; text: string }> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "needs-" + ++keys }, body: JSON.stringify(body) });
  const text = await answer.text();
  return { status: answer.status, body: JSON.parse(text) as T, text };
}

type Refused = { error: { code: string; message: string; detail?: { current?: { id: string; state: string; answer: string | null }; field?: string } } };
const ids = (needs: Needs) => needs.asks.map((ask) => ask.id + ":" + ask.state + (ask.holds ? ":holds" : ""));

describe("the stand-in kernel, asked what needs him", () => {
  it("lists what holds the work first, then what holds nothing up, then what is parked; a default-run choice is his to vet and not counted", async () => {
    const needs = await get<Needs>("needs?product=lantern");
    expect(ids(needs)).toEqual(["ASK-1:open:holds", "ASK-4:open:holds", "ASK-5:open", "ASK-3:parked"]);
    expect(needs.vet.defaults.map((ask) => [ask.id, ask.default, ask.ran_on_default, ask.vetted_ms])).toEqual([["ASK-2", "The link is enough.", true, null]]);
    expect(needs.vet.changes.href).toBe("/p/lantern/changed");
    expect(needs.frame.banner?.needs).toEqual({ open: 3, holding: 2, href: "/p/lantern/needs", to_vet: null });
    expect(needs.detail).toBeUndefined();
    const row = needs.asks[0]!;
    expect([row.href, row.his_alone, row.gives, row.secret_name, row.answer, row.decided_ms, row.settled_by]).toEqual(["/p/lantern/needs/ASK-1", true, "date", null, null, null, null]);
    expect(needs.asks[1]!.secret_name).toBe("MAIL_KEY");
  });

  it("gives one ask's detail: who raised it, the run, what it touches and the words said with it open", async () => {
    const needs = await get<Needs>("needs?product=lantern&ask=ASK-2");
    const detail = needs.detail!;
    expect(detail.ask.id).toBe("ASK-2");
    expect(detail.raised.by).toBe("builder");
    expect(detail.raised.run_href).toBe("/p/lantern/run/RUN-7");
    expect(detail.touches.map((thing) => [thing.kind, thing.id, thing.href])).toEqual([["feature", "FEA-9", "/p/lantern/f/FEA-9"], ["task", "TSK-10", "/p/lantern/t/TSK-10"]]);
    expect((await get<Needs>("needs?product=lantern&ask=ASK-1")).detail!.says.map((say) => say.id)).toEqual(["SAY-4"]);
    expect((await raw("/api/needs?product=lantern&ask=ASK-99")).status).toBe(404);
  });

  it("serves the HUD's page at the new addresses, as it does at the old ones", async () => {
    // What is served is hud/dist's page where the HUD has been built; an address the HUD does not have is answered otherwise.
    const known = await raw("/p/lantern/needs");
    for (const path of ["/p/lantern/needs/ASK-1", "/p/lantern/outside", "/p/lantern/changed", "/p/lantern/configure"]) {
      const page = await raw(path);
      expect([page.status, page.text], path).toEqual([known.status, known.text]);
    }
    expect((await raw("/p/lantern/needs/FEA-1")).text).not.toBe(known.text);
  });

  it("keeps a default-run choice out of the banner's number before and after he vets it", async () => {
    const before = (await get<Needs>("needs?product=lantern")).frame.banner!.needs;
    const kept = await post<{ marked: string[]; change: number }>("vetted", { product: "lantern", ask: "ASK-2" });
    expect(kept.status).toBe(200);
    expect(kept.body.marked).toEqual(["ASK-2"]);
    const after = await get<Needs>("needs?product=lantern");
    expect(after.vet.defaults).toEqual([]);
    expect(after.frame.banner!.needs).toEqual(before);
    // Put back, it is his to vet again.
    expect((await post("vetted", { product: "lantern", ask: "ASK-2", undo: true })).status).toBe(200);
    expect((await get<Needs>("needs?product=lantern")).vet.defaults.map((ask) => ask.id)).toEqual(["ASK-2"]);
    expect((await post<Refused>("vetted", { product: "lantern", ask: "ASK-1" })).body.error.code).toBe("invalid");
  });

  it("parks an ask and brings it back, and refuses either twice as stale with the row as it stands", async () => {
    const parked = await post<Parked>("park", { product: "lantern", ask: "ASK-5" });
    expect([parked.status, parked.body.thing.state]).toEqual([200, "parked"]);
    const twice = await post<Refused>("park", { product: "lantern", ask: "ASK-5" });
    expect([twice.status, twice.body.error.code, twice.body.error.detail?.current?.state]).toEqual([409, "stale", "parked"]);
    expect((await get<Needs>("needs?product=lantern")).frame.banner!.needs.open).toBe(2);
    const back = await post<Parked>("park", { product: "lantern", ask: "ASK-5", back: true });
    expect([back.status, back.body.thing.state]).toEqual([200, "open"]);
    expect((await post<Refused>("park", { product: "lantern", ask: "ASK-9" })).status).toBe(404);
  });

  it("decides by his words, with 'always' making a standing answer for that kind; a second answer is stale", async () => {
    const neither = await post<Refused>("decide", { product: "lantern", ask: "ASK-3" });
    expect([neither.status, neither.body.error.code, neither.body.error.detail?.field]).toEqual([400, "invalid", "answer"]);
    const decided = await post<Decided>("decide", { product: "lantern", ask: "ASK-3", answer: "Keep the cover.", always: true });
    expect(decided.status).toBe(200);
    expect([decided.body.kind, decided.body.id, decided.body.thing.state, decided.body.thing.answer]).toEqual(["ask", "ASK-3", "decided", "Keep the cover."]);
    expect([decided.body.standing?.kind, decided.body.standing?.ask_kind, decided.body.standing?.text, decided.body.standing?.thing.id]).toEqual(["answer", "choice", "Keep the cover.", "lantern"]);
    const again = await post<Refused>("decide", { product: "lantern", ask: "ASK-3", keep_default: true });
    expect([again.status, again.body.error.code, again.body.error.detail?.current?.answer]).toEqual([409, "stale", "Keep the cover."]);
    expect(ids(await get<Needs>("needs?product=lantern"))).not.toContain("ASK-3:parked");
  });

  it("decides a default-run choice by keeping its default, and refuses a default where there is none", async () => {
    const none = await post<Refused>("decide", { product: "lantern", ask: "ASK-1", keep_default: true });
    expect([none.status, none.body.error.detail?.field]).toEqual([400, "keep_default"]);
    const kept = await post<Decided>("decide", { product: "lantern", ask: "ASK-2", keep_default: true });
    expect([kept.body.thing.state, kept.body.thing.answer, kept.body.thing.vetted_ms !== null]).toEqual(["decided", "The link is enough.", true]);
    expect((await get<Needs>("needs?product=lantern")).vet.defaults).toEqual([]);
  });

  it("answers a dates ask by a date given, and the banner's number follows", async () => {
    const before = (await get<Needs>("needs?product=lantern")).frame.banner!.needs;
    const bad = await post<Refused>("give", { product: "lantern", what: "date", release: "REL-3", due: "next week", ask: "ASK-1" });
    expect([bad.status, bad.body.error.detail?.field]).toEqual([400, "due"]);
    const given = await post<{ kind: string; thing: { starts: string | null; due: string | null } }>("give", { product: "lantern", what: "date", release: "REL-3", starts: "2026-04-11", due: "2026-05-01", ask: "ASK-1" });
    expect([given.status, given.body.thing.starts, given.body.thing.due]).toEqual([200, "2026-04-11", "2026-05-01"]);
    const after = await get<Needs>("needs?product=lantern");
    expect(after.frame.banner!.needs).toEqual({ ...before, open: before.open - 1, holding: before.holding - 1 });
    expect((await get<PlaceAt<"release">>("place?product=lantern&thing=REL-3")).page.thing.due).toBe("2026-05-01");
    expect((await get<Needs>("needs?product=lantern&ask=ASK-1")).detail!.ask.state).toBe("decided");
  });

  it("takes a secret and keeps its value nowhere: no answer, list, history or conversation holds it", async () => {
    const VALUE = "not-a-real-key-123";
    const named = await post<Refused>("give", { product: "lantern", what: "secret", name: "mail key", value: VALUE });
    expect([named.status, named.body.error.detail?.field]).toEqual([400, "name"]);
    const empty = await post<Refused>("give", { product: "lantern", what: "secret", name: "MAIL_KEY", value: "" });
    expect([empty.status, empty.body.error.detail?.field]).toEqual([400, "value"]);
    const given = await post<GivenSecret>("give", { product: "lantern", what: "secret", name: "MAIL_KEY", value: VALUE, ask: "ASK-4" });
    expect(given.status).toBe(200);
    expect([given.body.kind, given.body.id, given.body.thing.name]).toEqual(["secret", "MAIL_KEY", "MAIL_KEY"]);
    expect(given.text).not.toContain(VALUE);
    const reads = ["needs?product=lantern&ask=ASK-4", "history?product=lantern", "conversation?product=lantern", "place?product=lantern", "since?product=lantern&after=0"];
    for (const path of reads) expect((await raw("/api/" + path)).text, path).not.toContain(VALUE);
    expect((await get<Needs>("needs?product=lantern&ask=ASK-4")).detail!.ask.answer).toBe("Given: the secret MAIL_KEY.");
    expect((await get<History>("history?product=lantern")).entries[0]!.command).toBe("give");
  });

  it("lists what came from outside, with where it was placed", async () => {
    const outside = await get<Conversation>("conversation?product=lantern&outside=true");
    expect(outside.says.map((say) => [say.id, say.outside, say.replies[0]?.placed?.id])).toEqual([["SAY-5", true, "FEA-7"]]);
    expect(outside.says[0]!.text.startsWith("Feedback from a reader:")).toBe(true);
  });
});
