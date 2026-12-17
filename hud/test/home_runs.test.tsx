import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as runs } from "../src/pages/AgentRuns";
import { crumbsOf } from "../src/frame/crumbs";
import { Shell } from "../src/frame/Shell";
import type { HomeRun } from "../src/frame/HomeRuns";
import { page as agents } from "../src/pages/Agents";
import { current, follow, go, listen, moved, parse } from "../src/router";
import { glance, T0 } from "./frame_made_up";
import { enter, kernelOf, stream, type, until } from "./speak_made_up";

const profile = { id: "one", name: "Quick", command: "codex" };
const book = { id: "library", name: "Library", href: "/p/library" };
const make = (id: number, state: HomeRun["state"] = "answered", text = "Question " + id): HomeRun => ({
  run: "RUN-" + id, scope: "products", text, state, created_ms: T0, started_ms: state === "queued" ? null : T0,
  ended_ms: state === "answered" || state === "failed" ? T0 : null,
  message: state === "answered" ? "Answer " + id : state === "failed" ? "Check the selected model." : undefined,
});
let root: HTMLElement;
let connection: ReturnType<typeof stream>;
let stop: () => void;
const box = () => root.querySelector<HTMLTextAreaElement>("#talk textarea")!;
const text = (selector: string) => root.querySelector(selector)?.textContent;
const links = () => [...root.querySelectorAll<HTMLAnchorElement>("#conv .meta a")];
const show = (address: string, saved = true) => {
  const portfolio = glance([], 0);
  portfolio.page.profiles = [profile];
  const frame = { ...portfolio.frame, home_runs: saved };
  const draw = () => {
    const route = current();
    render(<Shell frame={frame} route={route} crumbs={crumbsOf(frame, route)} live into={null} out={null} portfolio={portfolio.page}>
      {(route.name === "agent-runs" || route.name === "profile-runs") &&
        <runs.View key={route.address} data={{ ...portfolio, frame }} route={route} again={() => {}} />}
      {route.name === "agents" && <agents.View data={{ frame, profiles: [profile] }} route={route} again={() => {}} />}
    </Shell>, root);
  };
  window.history.replaceState(null, "", address);
  stop = listen(draw);
  draw();
};
beforeEach(() => {
  root = document.body.appendChild(document.createElement("div"));
  document.addEventListener("click", follow);
  connection = stream();
});
afterEach(() => {
  stop?.();
  connection.live.stop();
  document.removeEventListener("click", follow);
  render(null, root);
  root.remove();
  window.history.replaceState(null, "", "/");
  vi.unstubAllGlobals();
});

describe("local Agent Runs", () => {
  it("pages through one session without filtering the Requests queue", async () => {
    const calls = kernelOf({
      "GET /api/conversation": ({ query }) => !query.has("session") ? { turns: [make(50)], more: false }
        : query.get("before") === "42" ? { turns: [make(1)], more: false } : { turns: [make(42)], more: true },
    });
    show("/agent-runs?session=abc");
    await until("filtered", () => !!text(".homeRuns tbody")?.includes("RUN-42"));
    expect(text(".homeRuns tbody")).not.toContain("RUN-50");
    expect(text("#conv")).toContain("Question 50");
    expect(root.querySelector(".conversationFilter a")?.getAttribute("href")).toBe("/agent-runs");
    root.querySelector<HTMLButtonElement>(".homeRuns button.go")!.click();
    await until("older", () => !!text(".homeRuns tbody")?.includes("RUN-1"));
    expect(calls.some(c => c.query.get("before") === "42" && c.query.get("session") === "abc")).toBe(true);
    expect(text(".homeRuns tbody")).not.toContain("RUN-50");
    root.querySelector<HTMLAnchorElement>(".homeRuns tbody a")!.click();
    await until("Run detail", () => text(".crumbs .here") === "RUN-42");
    expect(root.querySelector('.crumbs a[href="/agent-runs?session=abc"]')).toBeTruthy();
  });

  it("links directly to a created Product in chat and on the Run without resubmitting", async () => {
    const turn = { ...make(1), created_product: book };
    const calls = kernelOf({ "GET /api/conversation": () => ({ turns: [turn], more: false }) });
    show("/agent-runs/RUN-1");
    await until("Open Product on Run", () => !!text("#field .chatProduct a"));
    for (const area of ["#conv", "#field"]) {
      const link = root.querySelector(area + " .chatProduct a")!;
      expect(link.textContent).toBe("Open Product");
      expect(link.getAttribute("href")).toBe(book.href);
    }
    expect(root.querySelector(".newp")).toBeNull();
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("shares an older draft's paused creation, errors and retry key between chat and Run", async () => {
    const creation = { words: "A library for friends", bring: false };
    let fail!: () => void;
    let attempts = 0;
    const calls = kernelOf({
      "GET /api/conversation": () => ({ turns: [{ ...make(1), creation }], more: false }),
      "POST /api/make": () => ++attempts === 1 ? new Promise(resolve => {
        fail = () => resolve({ status: 503, body: { error: { code: "unreadable", message: "Connection lost." } } });
      }) : { product: book },
    });
    show("/agent-runs/RUN-1");
    const button = (scope: string) => root.querySelector<HTMLButtonElement>(scope + " .chatProduct button")!;
    await until("draft ready", () => button("#field")?.textContent === "Create paused");
    type(box(), "Keep my follow-up");
    button("#field").click();
    button("#conv").click();
    await until("action locked", () => button("#conv").disabled && button("#field").disabled);
    expect(attempts).toBe(1);
    fail();
    await until("can retry", () => !!text("#conv .chatProduct [role=alert]"));
    expect(text("#field .chatProduct [role=alert]")).toContain("Connection lost");
    button("#conv").click();
    await until("created", () => text("#field .chatProduct a") === "Open Product");
    expect(text("#conv .chatProduct a")).toBe("Open Product");
    expect(box().value).toBe("Keep my follow-up");
    expect(root.querySelector(".newp")).toBeNull();
    const requests = calls.filter(c => c.method === "POST");
    expect(requests).toHaveLength(2);
    for (const request of requests) {
      expect(request.path).toBe("/api/make");
      expect(request.key).toBe("home-create-RUN-1");
      expect(request.body).toEqual({ kind: "product", words: creation.words, paused: true });
    }
  });

  it("refreshes a completed Run when another tab has created its Product", async () => {
    const turn: HomeRun = { ...make(2), creation: { words: "Library", bring: false } };
    kernelOf({ "GET /api/conversation": () => ({ turns: [turn], more: false }) });
    show("/agent-runs/RUN-2");
    await until("offer", () => !!text("#conv .chatProduct button"));
    turn.created_product = book;
    connection.source.tell("products", {});
    await until("resolved", () => text("#field .chatProduct a") === "Open Product");
    expect(root.querySelector(".chatProduct button")).toBeNull();
  });

  it("uses the configured default for a legacy reply and accepts a direct receipt", async () => {
    const words = "Library";
    const calls = kernelOf({
      "POST /api/say": c => c.body?.text === "Existing" ? { message: "Already created", created_product: book }
        : { message: "Draft", creation: { words, bring: false } },
      "POST /api/make": () => ({ product: book }),
    });
    show("/", false);
    type(box(), words);
    enter(box());
    await until("offer", () => !!text("#conv .chatProduct button"));
    root.querySelector<HTMLButtonElement>("#conv .chatProduct button")!.click();
    await until("link", () => text("#conv .chatProduct a") === "Open Product");
    type(box(), "Existing");
    enter(box());
    await until("direct link", () => root.querySelectorAll('#conv a[href="/p/library"]').length === 2);
    expect(calls.filter(c => c.path === "/api/make").map(c => c.body)).toEqual([{ kind: "product", words, paused: true }]);
  });

  it("reviews imports on a separate page, retaining edits by Run and keeping chat usable", async () => {
    const turns = [1, 2].map(id => ({ ...make(id), creation: { words: "Bring in /work/book-" + id, bring: true } }));
    const calls = kernelOf({
      "GET /api/conversation": () => ({ turns, more: false }),
      "POST /api/make": () => ({ product: book, bring: null }),
    });
    show("/agent-runs/RUN-1");
    await until("Review import", () => text("#field .chatProduct a") === "Review import");
    const review = "/agent-runs/RUN-1?review=import";
    const spec = () => root.querySelector<HTMLTextAreaElement>("#field .newp textarea")!;
    expect(root.querySelector("#conv .chatProduct a")?.getAttribute("href")).toBe(review);
    type(box(), "Follow-up");
    root.querySelector<HTMLAnchorElement>("#field .chatProduct a")!.click();
    await until("form", () => spec()?.value === turns[0]!.creation.words);
    expect(current().address).toBe(review);
    expect(root.querySelector("#talk .newp, dialog")).toBeNull();
    expect(text("#field h1")).toBe("Review import");
    expect(text(".crumbs .here")).toBe("Review import");
    expect(crumbsOf(glance([], 0).frame, current()).map(p => p.href)).toEqual(["/", "/agent-runs", "/agent-runs/RUN-1", review]);
    type(spec(), "Bring in /work/edited");
    root.querySelector<HTMLInputElement>(".startPaused input")!.click();
    await until("paused", () => text(".newp .btns button") === "Save paused");
    go("/agent-runs/RUN-2?review=import");
    await until("second form", () => spec()?.value === turns[1]!.creation.words);
    expect(text(".newp .btns button")).toBe("Bring it in");
    root.querySelector<HTMLButtonElement>(".newp .btns button:nth-child(2)")!.click();
    await until("back to Run", () => current().address === "/agent-runs/RUN-2");
    expect(calls.every(c => c.method === "GET")).toBe(true);
    root.querySelector<HTMLAnchorElement>("#conv .chatProduct a")!.click();
    await until("restored", () => spec()?.value === "Bring in /work/edited");
    expect(box().value).toBe("Follow-up");
    expect(text(".newp .btns button")).toBe("Save paused");
    root.querySelector<HTMLButtonElement>(".newp .btns button")!.click();
    await until("imported", () => current().address === book.href);
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual([
      { kind: "product", words: "Bring in /work/edited", bring_in: true, paused: true, agent_profile: profile.id },
    ]);
    go(review);
    await until("existing", () => text("#field .homeRuns a") === "Open Product");
    expect(spec()).toBeNull();
  });

  it("keeps prior chat links working and isolates them from Product Runs", () => {
    expect(moved(parse("/", "?agent_run=history"))).toBe("/agent-runs");
    expect(moved(parse("/agents", "?agent_run=RUN-6"))).toBe("/agents/runs/RUN-6");
    expect(moved(parse("/p/lantern", "?agent_run=RUN-6"))).toBeNull();
    expect(parse("/p/lantern/run/RUN-6", "").name).toBe("run");
    for (const address of ["/agent-runs/no", "/agent-runs/RUN-1/extra", "/agents/runs/RUN-0", "/profile-runs"])
      expect(parse(address, "").name).toBe("notfound");
  });

  it("queues follow-ups before a reply and keeps their links, state, draft and live detail in sync", async () => {
    const turns: HomeRun[] = [];
    const calls = kernelOf({
      "GET /api/conversation": () => ({ turns, more: false }),
      "POST /api/say": ({ body }) => {
        const turn = make(turns.length + 1, turns.length ? "queued" : "working", String(body!.text));
        turns.push(turn);
        return { turn };
      },
    });
    show("/");
    await until("ready", () => !!text("#conv .hint")?.includes("Ask"));
    for (const words of ["First", "Follow-up"]) {
      type(box(), words);
      enter(box());
      await until("accepted", () => !box().value && !box().readOnly);
    }
    expect(calls.filter(c => c.method === "POST").map(c => c.body)).toEqual(["First", "Follow-up"].map(text => ({
      text, home: { scope: "products", queue: true },
    })));
    expect(links().map(a => a.getAttribute("href"))).toEqual(["/agent-runs/RUN-1", "/agent-runs/RUN-2"]);
    expect(text("#conv")).toMatch(/Working.*Queued/);
    type(box(), "Later");
    links()[0]!.click();
    await until("working detail", () => !!text(".homeRuns")?.includes("Working"));
    turns[0] = make(1, "answered", "First");
    turns[1] = make(2, "failed", "Follow-up");
    connection.source.tell("products", {});
    await until("receipt updated", () => !!text(".homeRuns")?.includes("Answer 1"));
    expect(text("#conv")).toContain("Check the selected model.");
    expect(links()).toHaveLength(2);
    expect(root.querySelector("dialog")).toBeNull();
    expect(text("#field h1")).toBe("Conversation");
    expect(text(".crumbs .here")).toBe("RUN-1");
    root.querySelector<HTMLAnchorElement>('.crumbs a[href="/agent-runs"]')!.click();
    await until("history", () => root.querySelectorAll(".homeRuns tbody tr").length === 2);
    expect(text(".homeRuns tbody tr")).toContain("RUN-2");
    expect(text(".homeRuns tbody tr")).toContain("Failed");
    const search = root.querySelector<HTMLInputElement>('.homeRuns input[type="search"]')!;
    search.value = "selected model";
    search.dispatchEvent(new Event("input"));
    await until("search", () => root.querySelectorAll(".homeRuns tbody tr").length === 1);
    root.querySelector<HTMLAnchorElement>(".homeRuns tbody a")!.click();
    await until("failed detail", () => !!text("#field")?.includes("What went wrong"));
    expect(current().address).toBe("/agent-runs/RUN-2");
    root.querySelector<HTMLAnchorElement>("#talk .t-h a")!.click();
    await until("back to filtered history", () => root.querySelectorAll(".homeRuns tbody tr").length === 1);
    expect(root.querySelector<HTMLInputElement>('.homeRuns input[type="search"]')!.value).toBe("selected model");
    root.querySelector<HTMLAnchorElement>('.crumbs a[href="/"]')!.click();
    await until("back", () => !root.querySelector(".homeRuns"));
    expect(box().value).toBe("Later");
    expect(current().address).toBe("/");
  });

  it("opens older Runs by address even with the Agent folded, and pages back", async () => {
    const calls = kernelOf({
      "GET /api/conversation": ({ query }) => query.get("run") || query.get("before")
        ? { turns: [make(1)], more: false } : { turns: [make(2)], more: true },
    });
    show("/agent-runs/RUN-1");
    await until("old Run", () => !!text(".homeRuns")?.includes("Answer 1"));
    expect(root.querySelector(".homeRuns")!.closest("#talk")).toBeNull();
    expect(calls.some(c => c.query.get("home") === "products" && c.query.get("run") === "RUN-1")).toBe(true);
    go("/");
    await until("earlier", () => !!text("#conv .earlier button"));
    root.querySelector<HTMLButtonElement>("#conv .earlier button")!.click();
    await until("both", () => links().length === 2);
    expect(calls.some(c => c.query.get("before") === "2")).toBe(true);
    expect(links().map(a => a.textContent)).toEqual(["RUN-1", "RUN-2"]);
    expect(text("#conv .earlier")).toBeUndefined();
  });

  it("catches up with a pending Run pushed off the newest page during a disconnect", async () => {
    let moved = false;
    const calls = kernelOf({
      "GET /api/conversation": ({ query }) => {
        if (!moved) return { turns: [make(1, "working")], more: false };
        if (query.get("before") === "3") return { turns: [make(1), make(2)], more: false };
        return { turns: Array.from({ length: 30 }, (_, i) => make(i + 3)), more: true };
      },
    });
    show("/");
    await until("first message", () => !!text("#conv")?.includes("Working"));
    connection.source.onerror?.(new Event("error"));
    moved = true;
    connection.source.tell("hello", { products: {} });
    await until("caught up", () => links().length === 32);
    expect(calls.some(c => c.query.get("before") === "3")).toBe(true);
    expect(text("#conv .said")).toBe("Answer 1");
    expect(text("#conv")).not.toContain("Working");
    expect(text("#conv .earlier")).toBeUndefined();
  });

  it("keeps a lost receipt retry idempotent, and never lets an old receipt undo a completed Run", async () => {
    let attempts = 0;
    const calls = kernelOf({
      "GET /api/conversation": () => ({ turns: attempts ? [make(1)] : [], more: false }),
      "POST /api/say": () => ++attempts === 1
        ? { status: 503, body: { error: { code: "unreadable", message: "Connection lost." } } }
        : { turn: make(1, "queued") },
    });
    show("/");
    await until("ready", () => !!text("#conv .hint")?.includes("Ask"));
    type(box(), "Question 1");
    enter(box());
    await until("refused", () => !!text("#talk .t-f .err"));
    expect(box().value).toBe("Question 1");
    connection.source.tell("products", {});
    await until("saved", () => text("#conv .said") === "Answer 1");
    enter(box());
    await until("receipt", () => !box().value);
    const posted = calls.filter(c => c.method === "POST");
    expect(posted).toHaveLength(2);
    expect(posted[0]!.key).toBe(posted[1]!.key);
    expect(text("#conv .said")).toBe("Answer 1");
    expect(links()).toHaveLength(1);
  });

  it("isolates profile Runs and refuses to overwrite a different draft", async () => {
    const draft = { ...make(3), scope: "profiles", profile: { name: "New draft", command: "claude" } };
    const calls = kernelOf({
      "GET /api/conversation": ({ query }) => ({ turns: query.get("home") === "profiles" ? [draft] : [make(2)], more: false }),
    });
    show("/");
    await until("products", () => text("#conv .said") === "Answer 2");
    go("/agents");
    await until("profiles", () => text("#conv .said") === "Answer 3");
    expect(text("#conv")).not.toContain("Answer 2");
    expect(links()[0]!.getAttribute("href")).toBe("/agents/runs/RUN-3");
    root.querySelector<HTMLButtonElement>('button[aria-label="Edit Quick"]')!.click();
    await until("editing", () => !!root.querySelector(".profileForm"));
    links()[0]!.click();
    await until("profile history", () => !!text("#field")?.includes("Answer 3"));
    expect(text("#field")).not.toContain("Answer 2");
    expect(root.querySelector('.crumbs a[href="/agents/runs"]')).toBeTruthy();
    root.querySelector<HTMLAnchorElement>('.crumbs a[href="/agents"]')!.click();
    await until("edit restored", () => !!root.querySelector(".profileForm"));
    root.querySelector<HTMLButtonElement>("#conv button")!.click();
    await until("protected", () => !!text("#talk .err")?.includes("current profile edits"));
    expect(root.querySelector<HTMLInputElement>(".profileForm input")!.value).toBe("Quick");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });
});
