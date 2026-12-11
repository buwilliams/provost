// @vitest-environment node
// The stand-in kernel's "what changed" and its window on DEV, over HTTP: the contract's shapes, seen and vetted,
// and the window's door (a code traded once, a session that may do only the window's own calls), so that the walk,
// the photographs and the frame meet what the real kernel will give.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Changed, Conversation, Marked, Needs, PlaceAt, Said, WindowOpened, WindowSession } from "../src/api";

const HUD = join(dirname(fileURLToPath(import.meta.url)), "..");
let kernel: ChildProcess;
let base = "";
let dev = "";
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

/** One try at starting the stand-in on two ports that were free a moment ago. */
async function start(): Promise<ChildProcess> {
  const port = await freePort();
  const devPort = await freePort();
  base = "http://127.0.0.1:" + port;
  dev = "http://127.0.0.1:" + devPort;
  return new Promise<ChildProcess>((resolve, reject) => {
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port), FAKE_DEV_PORT: String(devPort) }, stdio: ["ignore", "pipe", "pipe"] });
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

// On a busy machine a port that was free can be taken before the stand-in binds it: try again, twice.
beforeAll(async () => {
  let last: unknown = null;
  for (let tries = 0; tries < 3; tries += 1) {
    try {
      kernel = await start();
      return;
    } catch (error) {
      last = error;
    }
  }
  throw last;
});
afterAll(() => {
  kernel?.kill("SIGTERM");
});

async function get<T>(path: string, headers: Record<string, string> = {}): Promise<{ status: number; body: T }> {
  const answer = await fetch(base + "/api/" + path, { headers });
  return { status: answer.status, body: (await answer.json()) as T };
}

async function post<T>(path: string, body: object, headers: Record<string, string> = {}): Promise<{ status: number; body: T }> {
  const answer = await fetch(base + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "vet-" + ++keys, ...headers }, body: JSON.stringify(body) });
  return { status: answer.status, body: (await answer.json()) as T };
}

type Refused = { error: { code: string; message: string } };
const idsOf = (changed: Changed) => changed.groups.map((group) => group.changes.map((row) => row.id));

describe("the stand-in kernel, asked what changed", () => {
  it("gives both groups newest first, the counts, where DEV stands, and each commit's place against DEV", async () => {
    const { body } = await get<Changed>("changed?product=lantern");
    expect(body.groups.map((group) => group.key)).toEqual(["product", "management"]);
    expect(idsOf(body)).toEqual([["c-4f2a91c07b3e", "c-9b1d3e5a7c20", "c-07c4e11ab95d"], ["d-141", "e-140", "e-138"]]);
    expect(body.counts).toEqual({ total: 6, not_seen: 2, not_vetted: 5 });
    expect([body.dev.state, body.dev.address, body.dev.short]).toEqual(["behind", dev, "9b1d3e5"]);
    expect(body.groups[0].changes.map((row) => row.dev)).toEqual(["not_on_dev", "on_dev", "on_dev"]);
    expect(body.groups[1].changes.map((row) => row.dev)).toEqual([null, null, null]);
    const row = body.groups[0].changes[0]!;
    expect([row.kind, row.run_href, row.href, row.has_difference, row.commit?.short]).toEqual(["commit", "/p/lantern/run/RUN-5", "/p/lantern/changed?change=c-4f2a91c07b3e", true, "4f2a91c"]);
    expect(row.features).toEqual([{ kind: "feature", id: "FEA-8", name: "Comments on a shared book", href: "/p/lantern/f/FEA-8" }]);
    expect(body.difference).toBeUndefined();
    // Nothing kept for the fixture's own use leaves the stand-in.
    expect(Object.keys(row)).not.toContain("group");
    expect(Object.keys(row)).not.toContain("difference");
  });

  it("keeps to one thing and what is below it, and to the Features and Tasks a screen names", async () => {
    expect(idsOf((await get<Changed>("changed?product=lantern&thing=FEA-9")).body)).toEqual([[], ["d-141", "e-140"]]);
    // FEA-7, FEA-8 and FEA-9 are in REL-2; the Release's own date is tied to it too.
    expect(idsOf((await get<Changed>("changed?product=lantern&thing=REL-2")).body)).toEqual([["c-4f2a91c07b3e", "c-9b1d3e5a7c20", "c-07c4e11ab95d"], ["d-141", "e-140", "e-138"]]);
    expect(idsOf((await get<Changed>("changed?product=lantern&thing=OUT-1")).body)).toEqual([[], []]);
    const screen = (await get<Changed>("changed?product=lantern&features=FEA-9,TSK-7,FEA-7")).body;
    expect(idsOf(screen)).toEqual([["c-4f2a91c07b3e", "c-07c4e11ab95d"], ["d-141", "e-140"]]);
    expect(screen.counts.total).toBe(4);
    expect((await get<Refused>("changed?product=lantern&thing=FEA-99")).status).toBe(404);
    expect((await get<Refused>("changed?product=lantern&features=nonsense")).status).toBe(400);
    expect(idsOf((await get<Changed>("changed?product=quill")).body)).toEqual([[], []]);
  });

  it("gives one change's difference as plain text, and a plain sentence where there is none", async () => {
    const patch = (await get<Changed>("changed?product=lantern&change=c-4f2a91c07b3e")).body.difference!;
    expect([patch.change, patch.kind, patch.cut]).toEqual(["c-4f2a91c07b3e", "patch", false]);
    expect(patch.text).toContain("+  row.textContent = comment.text + ");
    expect((await get<Changed>("changed?product=lantern&change=d-141")).body.difference!.kind).toBe("document");
    expect((await get<Changed>("changed?product=lantern&change=e-138")).body.difference!.kind).toBe("none");
    expect((await get<Refused>("changed?product=lantern&change=c-000")).status).toBe(404);
  });

  it("counts the changes of a place in its frame, and under 'Yours to confirm'", async () => {
    const product = (await get<PlaceAt<"product">>("place?product=lantern")).body.frame;
    expect(product.changed).toEqual({ total: 6, not_seen: 2, href: "/p/lantern/changed" });
    expect(product.dev?.state).toBe("behind");
    const feature = (await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-9")).body.frame;
    expect(feature.changed).toEqual({ total: 2, not_seen: 1, href: "/p/lantern/changed?thing=FEA-9" });
    expect((await get<Needs>("needs?product=lantern")).body.vet.changes).toEqual({ not_seen: 2, not_vetted: 5, href: "/p/lantern/changed" });
    expect((await get<PlaceAt<"product">>("place?product=quill")).body.frame.dev?.state).toBe("no_dev");
  });

  it("marks seen and vetted: vetted implies seen, undo takes the tick away, and exactly one of change and ask is named", async () => {
    const seen = await post<Marked>("/api/seen", { product: "lantern", change: "d-141" });
    expect([seen.status, seen.body.marked, seen.body.counts]).toEqual([200, ["d-141"], { total: 6, not_seen: 1, not_vetted: 5 }]);
    const vetted = await post<Marked>("/api/vetted", { product: "lantern", change: "c-4f2a91c07b3e" });
    expect([vetted.body.marked, vetted.body.counts]).toEqual([["c-4f2a91c07b3e"], { total: 6, not_seen: 0, not_vetted: 4 }]);
    const row = (await get<Changed>("changed?product=lantern")).body.groups[0].changes[0]!;
    expect(row.seen_ms).not.toBeNull();
    expect(row.vetted_ms).not.toBeNull();
    const undone = await post<Marked>("/api/vetted", { product: "lantern", change: "c-4f2a91c07b3e", undo: true });
    expect(undone.body.counts).toEqual({ total: 6, not_seen: 0, not_vetted: 5 });
    expect((await post<Refused>("/api/vetted", { product: "lantern", change: "c-4f2a91c07b3e", ask: "ASK-2" })).status).toBe(400);
    expect((await post<Refused>("/api/vetted", { product: "lantern" })).status).toBe(400);
    expect((await post<Refused>("/api/seen", { product: "lantern", change: "c-000" })).status).toBe(404);
    // With neither a change nor a thing: everything on the line.
    expect((await post<Marked>("/api/seen", { product: "lantern" })).body.counts.not_seen).toBe(0);
  });

  it("says 'on DEV' for every commit once the made-up DEV serves the newest", async () => {
    expect((await (await fetch(dev + "/version")).text()).trim()).toBe("9b1d3e5a7c2044d1a0c6f3b2e8d7a5c4b3a29180");
    await fetch(base + "/dev/version", { method: "POST" });
    const { body } = await get<Changed>("changed?product=lantern");
    expect(body.dev.state).toBe("on_dev");
    expect(body.groups[0].changes.map((row) => row.dev)).toEqual(["on_dev", "on_dev", "on_dev"]);
    expect((await (await fetch(dev + "/version")).text()).trim()).toBe("4f2a91c07b3e5d6a7b8c9d0e1f2a3b4c5d6e7f80");
  });
});

describe("the stand-in kernel's window on DEV", () => {
  const own = () => ({ Origin: base });

  it("refuses to open a window where no DEV is registered, and a path that is not a path", async () => {
    const none = await post<Refused>("/api/window/open", { product: "quill" });
    expect([none.status, none.body.error.code]).toEqual([400, "invalid"]);
    expect((await post<Refused>("/api/window/open", { product: "lantern", path: "shelves" })).status).toBe(400);
  });

  it("gives the DEV address with a one-time code, traded once for a session and refused the second time", async () => {
    const opened = await post<WindowOpened>("/api/window/open", { product: "lantern", path: "/shelves" });
    expect(opened.body.address.startsWith(dev + "/shelves#provost=")).toBe(true);
    const code = opened.body.address.split("#provost=")[1]!;
    expect((await post<Refused>("/window/session", { code }, { Origin: dev })).body.error.code).toBe("bad_origin");
    const session = await post<WindowSession>("/window/session", { code }, own());
    expect(session.status).toBe(200);
    expect([session.body.product, session.body.line, session.body.dev_origin, session.body.hud]).toEqual(["lantern", 1, dev, base]);
    const again = await post<Refused>("/window/session", { code }, own());
    expect([again.status, again.body.error.code]).toEqual([403, "not_allowed"]);
    expect((await post<Refused>("/window/session", { code: "never-given" }, own())).status).toBe(403);
  });

  it("lets a session do the window's own calls for its own Product and line, and nothing else", async () => {
    const code = (await post<WindowOpened>("/api/window/open", { product: "lantern" })).body.address.split("#provost=")[1]!;
    const token = (await post<WindowSession>("/window/session", { code }, own())).body.token;
    const bearer = { Authorization: "Bearer " + token };
    for (const read of ["place?product=lantern", "needs?product=lantern", "changed?product=lantern&line=1", "conversation?product=lantern", "since?product=lantern&after=1"]) {
      expect((await get<unknown>(read, bearer)).status, read).toBe(200);
    }
    for (const read of ["history?product=lantern", "configure?product=lantern", "runs?product=lantern", "place?product=quill", "changed?product=lantern&line=2", "place"]) {
      const refused = await get<Refused>(read, bearer);
      expect([refused.status, refused.body.error.code], read).toEqual([403, "not_allowed"]);
    }
    // His words from the window arrive with the screen's address and the thing pointed at.
    const pointed = { screen: "/shelves?sort=added", mark: "FEA-9", label: "Add a page", text: "Add a page", path: "main > button#add" };
    const said = await post<Said>("/api/say", { product: "lantern", text: "Put the newest page first in the list, not second.", about: "FEA-9", at: "FEA-9", line: 1, pointed }, { ...bearer, ...own() });
    expect(said.status).toBe(200);
    expect([said.body.thing.from, said.body.thing.pointed, said.body.thing.level.id]).toEqual(["window", pointed, "FEA-9"]);
    const kept = (await get<Conversation>("conversation?product=lantern&thing=FEA-9")).body.says.find((say) => say.id === said.body.id)!;
    expect([kept.from, kept.pointed?.screen, kept.text]).toEqual(["window", "/shelves?sort=added", "Put the newest page first in the list, not second."]);
    expect((await post<Marked>("/api/seen", { product: "lantern", change: "d-141" }, { ...bearer, ...own() })).status).toBe(200);
    expect((await post<Marked>("/api/vetted", { product: "lantern", change: "d-141" }, { ...bearer, ...own() })).status).toBe(200);
    // What is his alone, another Product, and a call from another origin are refused.
    for (const [path, body] of [["/api/halt", { product: "lantern" }], ["/api/decide", { product: "lantern", ask: "ASK-1", answer: "x" }], ["/api/take/back", { product: "lantern", say: said.body.id }], ["/api/window/open", { product: "quill" }], ["/api/dev", { product: "lantern", variation: 5 }], ["/api/terminal/open", { product: "lantern" }], ["/api/say", { product: "quill", text: "x" }]] as const) {
      const refused = await post<Refused>(path, body, { ...bearer, ...own() });
      expect([refused.status, refused.body.error.code], path).toEqual([403, "not_allowed"]);
    }
    expect((await post<Refused>("/api/say", { product: "lantern", text: "x" }, { ...bearer, Origin: dev })).body.error.code).toBe("bad_origin");
    // A token that is not a session's is no sign-in at all; an ended session is answered 401.
    expect((await get<Refused>("place?product=lantern", { Authorization: "Bearer not-a-token" })).status).toBe(401);
    await fetch(base + "/dev/window", { method: "POST" });
    expect((await get<Refused>("place?product=lantern", bearer)).status).toBe(401);
  });

  it("serves the frame's page so that only the registered DEV may frame it, and the script for another origin to load", async () => {
    const frame = await fetch(base + "/window");
    const policy = frame.headers.get("content-security-policy") ?? "";
    // The Product's DEV, and the DEV of a variation that is on DEV.
    expect(policy).toContain("frame-ancestors " + dev + " http://127.0.0.1:8797;");
    expect(policy).toContain("form-action 'none'");
    expect(frame.headers.get("x-frame-options")).toBeNull();
    const page = await fetch(base + "/p/lantern/changed");
    expect(page.headers.get("content-security-policy")).toContain("frame-ancestors 'none'");
    expect(page.headers.get("x-frame-options")).toBe("DENY");
    const script = await fetch(base + "/dev/provost.js");
    // What is served is hud/dist's script where the HUD has been built.
    if (script.status === 200) {
      expect(script.headers.get("cross-origin-resource-policy")).toBe("cross-origin");
      expect(script.headers.get("cache-control")).toBe("no-cache");
    }
  });

  it("serves the made-up product page as Lantern's DEV, carrying Provost's address and the marks of what its Features made", async () => {
    const page = await (await fetch(dev + "/")).text();
    expect(page).toContain(base + "/dev/provost.js");
    expect(page).not.toContain("__PROVOST__");
    expect([...page.matchAll(/data-provost="([A-Z]+-\d+)"/g)].map((m) => m[1])).toEqual(["FEA-9", "TSK-7", "FEA-7"]);
  });
});
