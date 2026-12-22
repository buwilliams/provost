import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page, VariationActions } from "../src/pages/Variations";
import { parse } from "../src/router";
import { kernelOf, until } from "./speak_made_up";
import { productCompare } from "./variations_made_up";

const root = document.createElement("div");
const route = parse("/p/lantern/variations", "?v=1&at=FEA-9");
let data = productCompare();
const again = vi.fn();
const select = vi.fn();
const removed = vi.fn();
const hasDraft = vi.fn(() => false);
const copy = () => data.compare.columns[1]!;
const row = (n = 2) => root.querySelector<HTMLElement>('[data-line="' + n + '"]')!;
const button = (name: string, parent: HTMLElement = root) =>
  [...parent.querySelectorAll("button")].find(b => b.textContent?.trim() === name)!;
function draw() {
  render(
    <VariationActions.Provider value={{ select, removed, hasDraft }}>
      <page.View route={route} data={data} again={again} />
    </VariationActions.Provider>,
    root,
  );
}
function input(value: string) {
  const field = root.querySelector("input")!;
  field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
}
beforeEach(() => {
  vi.clearAllMocks();
  data = productCompare();
  data.frame.line = 1;
  hasDraft.mockReturnValue(false);
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

describe("Product Variations in the workspace", () => {
  it("loads the Product comparison even when opened from a Feature", async () => {
    const calls = kernelOf({ "GET /api/place": () => data });
    await page.read(route);
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", line: "1", compare: "true" });
  });
  it("lists changed documents and records on their own copy, without a second menu", () => {
    copy().differs = {
      commits: 1,
      documents: ["spec.md"],
      things: [{ id: "FEA-9", name: "Sharing", kind: "feature", href: "/p/lantern/f/FEA-9" }],
    };
    draw();
    expect(row(1).textContent).toContain("Selected");
    expect(row().textContent).toContain("spec.md");
    expect(row().textContent).toContain("FEA-9 · Sharing");
    expect(root.querySelector("dialog,[role=tab]")).toBeNull();
    expect(button("Delete")).toBeUndefined();
    expect(button("Make main", row(1))).toBeUndefined();
  });
  it("switches and compares without opening a terminal or sending a change", () => {
    const calls = kernelOf({});
    draw();
    button("Switch", row()).click();
    button("Compare", row()).click();
    expect(select.mock.calls).toEqual([
      [copy().line, false],
      [copy().line, true],
    ]);
    expect(calls).toEqual([]);
  });
  it("names a new copy of the selected saved Product and switches to the returned identity", async () => {
    const made = { ...copy().line, n: 8, letter: "Shelves" };
    data.frame.line = 2;
    data.frame.in_view = copy().line;
    hasDraft.mockReturnValue(true);
    const calls = kernelOf({ "POST /api/make": () => ({ thing: made, id: "8", kind: "variation" }) });
    draw();
    button("Create Variation").click();
    await until("inline form", () => !!root.querySelector("form.newv"));
    expect(root.textContent).toContain("Unsaved edits");
    expect(root.textContent).toContain("paused");
    expect(button("Create and switch").disabled).toBe(true);
    input(" Shelves ");
    await until("name", () => !button("Create and switch").disabled);
    button("Create and switch").click();
    await until("switch", () => select.mock.calls.length > 0);
    expect(calls.map(c => c.body)).toEqual([{ kind: "variation", product: "lantern", name: "Shelves", line: 2 }]);
    expect(select).toHaveBeenCalledWith(made, false);
  });
  it("preserves the typed name on refusal", async () => {
    kernelOf({ "POST /api/make": () => ({ status: 400, body: { error: { code: "invalid", message: "Already exists." } } }) });
    draw();
    button("Create Variation").click();
    await until("input", () => !!root.querySelector("input"));
    input("Shelves");
    await until("name", () => !button("Create and switch").disabled);
    button("Create and switch").click();
    await until("reason", () => !!root.querySelector('[role="alert"]'));
    expect(root.querySelector("input")!.value).toBe("Shelves");
    expect(select).not.toHaveBeenCalled();
  });
  it("hides mutating actions on a read-only Product", () => {
    data.frame.banner!.record.read_only = true;
    draw();
    for (const name of ["Create Variation", "Make main", "Pause", "Delete"]) expect(button(name)).toBeUndefined();
    expect(button("Switch")).toBeDefined();
  });
  it("requires the preview revision and reports stale promotion without switching away", async () => {
    const calls = kernelOf({
      "POST /api/main": call =>
        call.body?.preview
          ? {
              title: "Shelves",
              revision: 73,
              landings_not_in_it: 2,
              changes: ["spec.md"],
              running: 1,
              dev: "unchanged",
              others: [],
            }
          : { status: 409, body: { error: { code: "stale", message: "Preview again." } } },
    });
    draw();
    button("Make main").click();
    await until("preview", () => !!button("Confirm make main"));
    expect(calls.map(c => c.body)).toEqual([{ product: "lantern", variation: 2, preview: true }]);
    expect(row().textContent).toContain("2 main updates missing");
    button("Confirm make main").click();
    await until("stale", () => !!root.querySelector('[role="alert"]'));
    expect(calls.at(-1)?.body).toEqual({ product: "lantern", variation: 2, revision: 73 });
    expect(select).not.toHaveBeenCalled();
  });
  it.each([true, false])("reviews automatic work before Resume, main=%s", async main => {
    const n = main ? 1 : 2;
    const col = data.compare.columns[n - 1]!;
    col.line.state = "set_aside";
    col.ready_tasks = 3;
    col.eligible_features = 2;
    const calls = kernelOf({ "POST /api/change": () => ({ change: 3 }) });
    draw();
    button("Resume", row(n)).click();
    await until("review", () => !!button("Confirm resume"));
    expect(calls).toHaveLength(0);
    expect(row(n).textContent).toContain("3 ready Tasks");
    button("Confirm resume").click();
    await until("refresh", () => again.mock.calls.length === 1);
    expect(calls[0]!.body).toEqual({ product: "lantern", variation: n, state: "live" });
  });
  it("only pauses the copy explicitly confirmed", async () => {
    const calls = kernelOf({ "POST /api/drop": () => ({ change: 3 }) });
    draw();
    button("Pause", row()).click();
    await until("review", () => !!button("Confirm pause"));
    expect(calls).toHaveLength(0);
    button("Confirm pause").click();
    await until("refresh", () => again.mock.calls.length === 1);
    expect(calls[0]!.body).toEqual({ product: "lantern", variation: 2 });
  });
  it("blocks deletion of copies with drafts or dependencies", async () => {
    copy().line.state = "set_aside";
    copy().can_delete = false;
    draw();
    expect(button("Delete")).toBeUndefined();
    copy().can_delete = true;
    hasDraft.mockReturnValue(true);
    draw();
    button("Delete").click();
    await until("review", () => !!button("Delete permanently"));
    expect(button("Delete permanently").disabled).toBe(true);
    expect(root.querySelector("input")).toBeNull();
  });
  it("requires an exact name before removing a paused copy", async () => {
    copy().line.state = "set_aside";
    copy().can_delete = true;
    const calls = kernelOf({ "POST /api/delete": () => ({ deleted: true }) });
    draw();
    button("Delete").click();
    await until("review", () => !!button("Delete permanently"));
    expect(button("Delete permanently").disabled).toBe(true);
    input(copy().line.letter!);
    await until("matched", () => !button("Delete permanently").disabled);
    button("Delete permanently").click();
    await until("removed", () => removed.mock.calls.length === 1);
    expect(removed).toHaveBeenCalledWith(copy().line);
    expect(calls[0]!.body).toEqual({ product: "lantern", variation: 2, name: copy().line.letter });
  });
});
