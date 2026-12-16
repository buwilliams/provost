// @vitest-environment node
// The stand-in kernel's speaking, over HTTP: the shapes the right rail is built to, and both states of a turn
// (waiting, then answered a moment later), so the walk and a photograph see what the real kernel will give.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Conversation, Said, SayRow, Stood, TakenBack } from "../src/api";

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
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port), FAKE_REPLY_MS: "150" }, stdio: ["ignore", "pipe", "pipe"] });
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

async function post(path: string, body: object): Promise<{ status: number; body: unknown }> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "speak-" + ++keys }, body: JSON.stringify(body) });
  return { status: answer.status, body: await answer.json() };
}

/** The words as the conversation gives them, once their turn has ended. */
async function answered(id: string, thing: string | null): Promise<SayRow> {
  for (let i = 0; i < 100; i++) {
    const read = await get<Conversation>("conversation?product=lantern" + (thing !== null ? "&thing=" + thing : ""));
    const row = read.says.find((say) => say.id === id);
    if (row !== undefined && row.turn.state !== "working" && row.turn.state !== "waiting") return row;
    await new Promise((done) => setTimeout(done, 20));
  }
  throw new Error(id + " was never answered");
}

describe("the stand-in kernel, spoken to", () => {
  it("gives the made-up conversation of a place, oldest first, and of an ask's row", async () => {
    const whole = await get<Conversation>("conversation?product=lantern");
    expect(whole.says.map((say) => say.id)).toEqual(["SAY-1", "SAY-2", "SAY-3", "SAY-4", "SAY-5"]);
    expect(whole.about).toBeNull();
    const feature = await get<Conversation>("conversation?product=lantern&thing=FEA-9");
    expect(feature.says.map((say) => say.id)).toEqual(["SAY-3"]);
    expect(feature.about).toEqual({ kind: "feature", id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" });
    expect(feature.frame.path.map((crumb) => crumb.id)).toEqual([null, "lantern", "OUT-2", "REL-2", "FEA-9"]);
    const ask = await get<Conversation>("conversation?product=lantern&ask=ASK-1");
    expect(ask.says.map((say) => say.id)).toEqual(["SAY-4"]);
    expect(ask.about?.kind).toBe("ask");
    const paged = await get<Conversation>("conversation?product=lantern&limit=2&before=4");
    expect(paged.says.map((say) => say.id)).toEqual(["SAY-2", "SAY-3"]);
    expect(paged.more).toBe(true);
    expect((await fetch(base + "/api/conversation?product=lantern&thing=FEA-999")).status).toBe(404);
  });

  it("opens a new Product from its Run and keeps repository imports for review", async () => {
    const home = { scope: "products", queue: true };
    const created = await post("say", { text: "Create a Product called Field Notes", home });
    expect(created.body).toMatchObject({ turn: { state: "answered", created_product: { href: "/p/field-notes" } } });
    expect(await get("place?product=field-notes")).toMatchObject({ frame: { banner: { product: { paused: true } } } });
    const repository = await post("say", { text: "Bring in /work/existing", home });
    expect(repository.body).toMatchObject({ turn: { creation: { bring: true } } });
  });

  it("keeps his words exactly and at once, with a turn at work; a moment later the turn has answered and placed them", async () => {
    const words = "Put the newest page first in the list, not second.\n  (the second line, kept) ";
    const sent = await post("say", { product: "lantern", text: words, about: "FEA-9", at: "FEA-9" });
    expect(sent.status).toBe(200);
    const said = sent.body as Said;
    expect(said.kind).toBe("say");
    expect(said.thing.text).toBe(words);
    expect(said.thing.turn.state).toBe("working");
    expect(said.thing.turn.href).toBe("/p/lantern/run/" + said.thing.turn.run);
    expect(said.thing.replies).toEqual([]);

    const row = await answered(said.id, "FEA-9");
    expect(row.turn.state).toBe("answered");
    expect(row.replies.length).toBe(1);
    const reply = row.replies[0]!;
    expect(reply.intervention).toBe("correction");
    expect(reply.placed?.id).toBe("FEA-9");
    expect(reply.did.map((did) => [did.command, did.thing?.kind])).toEqual([["make", "task"]]);
    expect(reply.can_take_back).toBe(true);

    const back = await post("take/back", { product: "lantern", say: said.id });
    expect(back.status).toBe(200);
    const taken = back.body as TakenBack;
    expect(taken.thing.taken_back_ms).not.toBeNull();
    expect(taken.put_back.map((did) => [did.command, did.to])).toEqual([["drop", "dropped"]]);
    expect(taken.thing.replies[0]!.can_take_back).toBe(false);
    expect((await post("take/back", { product: "lantern", say: said.id })).status).toBe(409);
  });

  it("makes what stands from 'From now on', and lets him change its words and lift it", async () => {
    const sent = (await post("say", { product: "lantern", text: "From now on, keep every list sorted by date." })).body as Said;
    const row = await answered(sent.id, null);
    expect(row.replies[0]!.intervention).toBe("standing");
    const id = row.replies[0]!.did[0]!.to!;
    const changed = await post("standing", { product: "lantern", id, text: "Keep every list sorted by the date added." });
    expect(changed.status).toBe(200);
    expect((changed.body as Stood).thing.text).toBe("Keep every list sorted by the date added.");
    expect((changed.body as Stood).thing.words?.say).toBe(sent.id);
    const lifted = await post("standing", { product: "lantern", id, lift: true });
    expect((lifted.body as Stood).thing.state).toBe("lifted");
    expect((await post("standing", { product: "lantern", id, lift: true })).status).toBe(409);
    const made = await post("standing", { product: "lantern", text: "Plain words on every button." });
    expect((made.body as Stood).thing).toMatchObject({ kind: "how", state: "stands", thing: { kind: "product", id: "lantern" } });
  });

  it("answers a turn that says nothing by the program, refuses words that are empty, and names what is not there", async () => {
    const mute = (await post("say", { product: "lantern", text: "fake: mute" })).body as Said;
    const row = await answered(mute.id, null);
    expect(row.turn.state).toBe("none");
    expect(row.replies[0]!.by).toBe("program");
    const failed = (await post("say", { product: "lantern", text: "fake: fail" })).body as Said;
    expect((await answered(failed.id, null)).turn.state).toBe("failed");
    const empty = await post("say", { product: "lantern", text: "" });
    expect(empty.status).toBe(400);
    expect((empty.body as { error: { detail: { field: string } } }).error.detail.field).toBe("text");
    expect((await post("say", { product: "lantern", text: "x", about: "FEA-999" })).status).toBe(404);
    expect((await post("take/back", { product: "lantern", say: mute.id })).status).toBe(400);
  });
});
