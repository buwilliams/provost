import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { openRow } from "../src/frame/about";
import { Held } from "./rail_made_up";
import { parse } from "../src/router";
import type { Route } from "../src/router";
import { FEA8, frame, glance, LANTERN, OUT2, PRODUCTS, productsRow, REL2 } from "./frame_made_up";
import { conversation, enter, kernelOf, say, type, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const box = () => root.querySelector<HTMLTextAreaElement>("#talk textarea")!;
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const AT_FEA8 = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]);
const said = (calls: Called[]) => calls.filter((call) => call.path === "/api/say");

/** A kernel that keeps what is said and answers the conversation with nothing said yet. */
function quiet(extra: Parameters<typeof kernelOf>[0] = {}): Called[] {
  return kernelOf({
    "GET /api/conversation": () => conversation([]),
    "POST /api/say": (call) => ({ kind: "say", id: "SAY-1", thing: say(1, { text: String(call.body?.text), turn: { state: "waiting", run: "RUN-12", href: "/p/lantern/run/RUN-12" } }), change: 143 }),
    ...extra,
  });
}

async function draw(f: ReturnType<typeof frame>, route: Route): Promise<void> {
  render(<Held frame={f} route={route} />, root);
  await until("the rail has read", () => root.querySelector("#talk .hint") !== null && !text("#talk .hint")[0]!.startsWith("Reading"));
}

describe("the box of 'Provost Agent'", () => {
  it("sends on Enter, makes a new line on Shift and Enter, and sends nothing while it is empty or only spaces", async () => {
    const calls = quiet();
    await draw(AT_FEA8, parse("/p/lantern/f/FEA-8", ""));

    expect(enter(box())).toBe(true);
    type(box(), "   \n  ");
    enter(box());
    await new Promise((done) => setTimeout(done, 5));
    expect(said(calls)).toEqual([]);

    type(box(), "Put the newest page first in the list, not second.");
    // Shift and Enter is left to the box: it makes the new line itself, and nothing is sent.
    expect(enter(box(), true)).toBe(false);
    await new Promise((done) => setTimeout(done, 5));
    expect(said(calls)).toEqual([]);

    expect(enter(box())).toBe(true);
    await until("his words are sent", () => said(calls).length === 1);
    expect(said(calls)[0]!.body).toEqual({ product: "lantern", text: "Put the newest page first in the list, not second.", about: "FEA-8", at: "FEA-8" });
    expect(said(calls)[0]!.key).toMatch(/^[0-9a-f-]{36}$/);
    await until("the box is cleared once his words are kept", () => box().value === "");
    expect(text("#talk .me .you")).toEqual(["Put the newest page first in the list, not second."]);
  });

  it("keeps a paste of three lines as three lines, and grows with them to twelve", async () => {
    const calls = quiet();
    await draw(AT_FEA8, parse("/p/lantern/f/FEA-8", ""));
    const pasted = "Feedback from a reader:\n  the list is slow\nand the button is red ";
    type(box(), pasted);
    await until("the box grew", () => box().getAttribute("rows") === "3");
    type(box(), Array.from({ length: 20 }, (_, i) => "line " + i).join("\n"));
    await until("the box stops at twelve lines", () => box().getAttribute("rows") === "12");
    type(box(), pasted);
    enter(box());
    await until("his words are sent", () => said(calls).length === 1);
    // Word for word: the line breaks, the spaces at the start of a line and at the end.
    expect(said(calls)[0]!.body?.text).toBe(pasted);
  });

  it("sends the level picked in About, the stop he is at, the line of the address, and the ask whose row is open", async () => {
    const calls = quiet();
    await draw(AT_FEA8, parse("/p/lantern/f/FEA-8", "?v=2"));
    expect(calls[0]!.path).toBe("/api/conversation");
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", thing: "FEA-8", line: "2", limit: "30" });

    type(box(), "one");
    enter(box());
    await until("the first is sent", () => said(calls).length === 1);
    expect(said(calls)[0]!.body).toEqual({ product: "lantern", text: "one", about: "FEA-8", at: "FEA-8", line: 2 });

    // He picks the Release in About: the level follows his pick, the place stays where he is.
    await until("the box is cleared", () => box().value === "");
    root.querySelector<HTMLButtonElement>("#talk .lvb")!.click();
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[3]!.click();
    await until("About shows his pick", () => text("#talk .lvb .l1")[0] === "AboutREL-2");
    expect(text("#talk .lvb .l2")).toEqual(["the Release · picked by you"]);
    type(box(), "two");
    enter(box());
    await until("the second is sent", () => said(calls).length === 2);
    expect(said(calls)[1]!.body).toEqual({ product: "lantern", text: "two", about: "REL-2", at: "FEA-8", line: 2 });

    // The Product: its own id is the level.
    await until("the box is cleared", () => box().value === "");
    root.querySelector<HTMLButtonElement>("#talk .lvb")!.click();
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[1]!.click();
    await until("About shows the Product", () => text("#talk .lvb .l1")[0] === "AboutLantern");
    type(box(), "three");
    enter(box());
    await until("the third is sent", () => said(calls).length === 3);
    expect(said(calls)[2]!.body).toEqual({ product: "lantern", text: "three", about: "lantern", at: "FEA-8", line: 2 });
  });

  it("selects the stop he is at again when he moves, and reads that place's conversation", async () => {
    const calls = quiet();
    await draw(AT_FEA8, parse("/p/lantern/f/FEA-8", ""));
    root.querySelector<HTMLButtonElement>("#talk .lvb")!.click();
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[1]!.click();
    await until("About shows his pick", () => text("#talk .lvb .l1")[0] === "AboutLantern");
    render(<Held frame={frame([PRODUCTS, LANTERN, REL2])} route={parse("/p/lantern/r/REL-2", "")} />, root);
    await until("About selects the Release", () => text("#talk .lvb .l1")[0] === "AboutREL-2");
    expect(text("#talk .lvb .l2")).toEqual(["the Release · selected for you"]);
    await until("the Release's conversation is read", () => calls.some((call) => call.path === "/api/conversation" && call.query.get("thing") === "REL-2"));
  });

  it("on an ask's detail reads the words said with that row open, names the one thing in About, and sends the ask", async () => {
    const ask = { kind: "ask", id: "ASK-2", name: "Sort by title or by date added?", href: "/p/lantern/needs/ASK-2" };
    const calls = quiet({ "GET /api/conversation": () => conversation([], { about: ask }) });
    await draw(AT_FEA8, { ...parse("/p/lantern/needs", ""), thing: "ASK-2" });
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", thing: "FEA-8", ask: "ASK-2", limit: "30" });
    await until("About names the question", () => text("#talk .lvb .l1")[0] === "AboutSort by title or by date added?");
    expect(text("#talk .lvb .l2")).toEqual(["this one thing · selected for you"]);
    expect(text("#talk .hint")[0]).toContain("Ask about this one thing");
    type(box(), "By title.");
    enter(box());
    await until("his words are sent", () => said(calls).length === 1);
    expect(said(calls)[0]!.body).toEqual({ product: "lantern", text: "By title.", about: "FEA-8", at: "FEA-8", ask: "ASK-2" });
  });

  it("on Configure is about the Product, whatever stop he came from, and about the row he opens there while it is open", async () => {
    const calls = quiet();
    // The frame keeps his place (FEA-8) on a page that hangs from the Product; his words there are not about it.
    await draw(AT_FEA8, parse("/p/lantern/configure", "?tab=budget"));
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", limit: "30" });
    expect(text("#talk .lvb .l1")).toEqual(["AboutLantern"]);
    expect(text("#talk .lvb .l2")).toEqual(["the Product · selected for you"]);
    openRow({ id: "REL-4", name: "Sync" });
    await until("About follows the row", () => text("#talk .lvb .l1")[0] === "AboutREL-4");
    expect(text("#talk .lvb .l2")).toEqual(["the Release · selected for you, the row you opened"]);
    type(box(), "Cap it at 400 dollars.");
    enter(box());
    await until("his words are sent", () => said(calls).length === 1);
    expect(said(calls)[0]!.body).toEqual({ product: "lantern", text: "Cap it at 400 dollars.", about: "REL-4", at: "lantern" });
    openRow(null);
    await until("the Product is selected again", () => text("#talk .lvb .l1")[0] === "AboutLantern");
  });

  it("at the Product reads the whole Product's conversation and sends the Product's own id", async () => {
    const calls = quiet();
    await draw(frame([PRODUCTS, LANTERN]), parse("/p/lantern", ""));
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", limit: "30" });
    expect(text("#talk .hint")[0]).toContain("Ask about Lantern");
    type(box(), "Is the reading list on DEV yet?");
    enter(box());
    await until("his words are sent", () => said(calls).length === 1);
    expect(said(calls)[0]!.body).toEqual({ product: "lantern", text: "Is the reading list on DEV yet?", about: "lantern", at: "lantern" });
  });

  it("does not clear the box while the send is in flight, and sends the same words once", async () => {
    let answer: (value: unknown) => void = () => {};
    const calls = quiet({ "POST /api/say": () => new Promise((done) => (answer = done)) });
    await draw(AT_FEA8, parse("/p/lantern/f/FEA-8", ""));
    type(box(), "Held words.");
    enter(box());
    await until("the send is in flight", () => said(calls).length === 1);
    expect(box().value).toBe("Held words.");
    expect(box().readOnly).toBe(true);
    enter(box());
    await new Promise((done) => setTimeout(done, 5));
    expect(said(calls).length).toBe(1);
    answer({ kind: "say", id: "SAY-1", thing: say(1, { text: "Held words." }), change: 143 });
    await until("the box is cleared", () => box().value === "");
    expect(box().readOnly).toBe(false);
  });

  it("shows a refusal as its plain message under the box, with his words still in it", async () => {
    const calls = quiet({ "POST /api/say": () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } }) });
    await draw(AT_FEA8, parse("/p/lantern/f/FEA-8", ""));
    type(box(), "Words that must not be lost.\nNeither line.");
    enter(box());
    await until("the refusal is shown", () => root.querySelector("#talk .t-f .err") !== null);
    expect(text("#talk .t-f .err")).toEqual(["This Product can only be read here."]);
    expect(box().value).toBe("Words that must not be lost.\nNeither line.");
    expect(root.querySelector("#talk .me")).toBeNull();
    expect(said(calls).length).toBe(1);
  });

  it.each([
    ["/p/lantern", "?tab=needs&review=runs&v=3", "Repeated work", { thrashing: true }],
    ["/p/lantern/run/RUN-8", "?v=3", "RUN-8", { view_run: "RUN-8" }],
  ] as const)("uses the selected evidence on %s%s, and lets the owner switch back to Product", async (path, query, context, extra) => {
    const calls = quiet();
    await draw(frame([PRODUCTS, LANTERN]), parse(path, query));
    expect(text("#talk .lvb .l1 b")).toEqual(["Lantern · " + context]);
    type(box(), "What happened?");
    enter(box());
    await until("received", () => said(calls).length === 1 && !box().value);
    const base = { product: "lantern", about: "lantern", at: "lantern", line: 3 };
    expect(said(calls)[0]?.body).toEqual({ ...base, text: "What happened?", ...extra });
    root.querySelector<HTMLButtonElement>("#talk .lvb")!.click();
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[1]!.click();
    await until("About shows Product", () => text("#talk .lvb .l1 b")[0] === "Lantern");
    type(box(), "What is planned?");
    enter(box());
    await until("Product context only", () => said(calls).length === 2);
    expect(said(calls)[1]?.body).toEqual({ ...base, text: "What is planned?" });
  });

  it("answers questions about Products and keeps the conversation separate from each Product", async () => {
    const two = glance([productsRow(), productsRow({ id: "quill", name: "Quill", href: "/p/quill" })], 0);
    const calls = quiet({
      "GET /api/place": () => two,
      "POST /api/say": ({ body }) => body?.home ? { message: "You can start a new Product." } : { thing: say(1) },
    });
    render(<Held frame={two.frame} route={parse("/", "")} />, root);
    await until("About lists his Products", () => root.querySelectorAll("#talk .lvm button").length === 3);
    expect(text("#talk .lvm button b")).toEqual(["Lantern", "Quill"]);
    expect(text("#talk .lvb .l1")).toEqual(["AboutProducts"]);
    type(box(), "What can I do?");
    enter(box());
    await until("question answered", () => text("#conv .said")[0] === "You can start a new Product.");
    expect(root.querySelector(".agentCreation")).toBeNull();
    expect(said(calls)[0]?.body).toEqual({ text: "What can I do?", home: { scope: "products", history: [] } });
    root.querySelector<HTMLButtonElement>("#talk .lvb")!.click();
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[2]!.click();
    await until("About shows his pick", () => text("#talk .lvb .l1")[0] === "AboutQuill");
    await until("that Product's conversation is read", () => calls.some((call) => call.path === "/api/conversation" && call.query.get("product") === "quill"));
    type(box(), "What can Quill do?");
    enter(box());
    await until("his words are sent", () => said(calls).length === 2);
    expect(said(calls)[1]!.body).toEqual({ product: "quill", text: "What can Quill do?", about: "quill", at: "quill" });
  });

  it("keeps only the ten most recent replies in context and attaches a file just once", async () => {
    const none = glance([], 0);
    const calls = quiet({
      "GET /api/place": () => none,
      "POST /api/say": ({ body }) => ({ message: "Reply " + body?.text }),
    });
    render(<Held frame={none.frame} route={parse("/", "")} />, root);
    const input = root.querySelector<HTMLInputElement>("#talk input[type=file]")!;
    Object.defineProperty(input, "files", { value: [new File(["A shared library"], "notes.txt")] });
    input.dispatchEvent(new Event("change", { bubbles: true }));
    await until("file ready", () => !!root.querySelector("#talk .givefile b"));
    const history = [];
    for (let i = 0; i < 12; ++i) {
      const words = "Question " + i;
      type(box(), words);
      enter(box());
      await until("reply " + i, () => text("#conv .said")[i] === "Reply " + words);
      expect(said(calls)[i]?.body).toEqual({
        text: words, home: { scope: "products", history: history.slice(-10) },
        ...(i === 0 ? { file_name: "notes.txt", file_text: "A shared library" } : {}),
      });
      history.push({ text: words, message: "Reply " + words });
    }
  });

  it.each([false, true])("offers an explicit Product proposal for review before creation (bring %s)", async (bring) => {
    const none = glance([], 0);
    const calls = quiet({
      "GET /api/place": () => none,
      "POST /api/say": ({ body }) => body?.text === "A notebook"
        ? { message: "Which kind?", } : { message: "Review this.", creation: { words: "An offline notebook", bring } },
    });
    render(<Held frame={none.frame} route={parse("/", "")} />, root);
    type(box(), "A notebook");
    enter(box());
    await until("follow-up requested", () => text("#conv .said")[0] === "Which kind?");
    type(box(), "Offline");
    enter(box());
    await until("offer", () => !!root.querySelector("#conv button"));
    expect(root.querySelector(".agentCreation")).toBeNull();
    expect(said(calls)[1]?.body).toEqual({ text: "Offline", home: { scope: "products", history: [{ text: "A notebook", message: "Which kind?" }] } });
    expect(text("#conv button")).toEqual([bring ? "Review import" : "Review new Product"]);
    root.querySelector<HTMLButtonElement>("#conv button")!.click();
    await until("review", () => !!root.querySelector(".agentCreation textarea"));
    expect(root.querySelector<HTMLTextAreaElement>(".agentCreation textarea")!.value).toBe("An offline notebook");
    expect(root.querySelector(".agentCreation .tools [aria-pressed=true]")?.textContent).toBe(bring ? "Bring in a Product" : "New Product");
    expect(calls.some(c => c.path === "/api/make")).toBe(false);
  });
});
