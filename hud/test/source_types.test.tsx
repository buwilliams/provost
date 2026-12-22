import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ProductSources } from "../src/parts/SourceTables";
import type { Proposal, Source } from "../src/parts/sourceData";
import { T0 } from "./frame_made_up";
import { productPlace } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";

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

async function show(paths: string[], sources: Source[] = [], plans: Proposal[] = []) {
  const docs = paths.map(name => ({ name, revision: 1, bytes: 42, changed_ms: T0 }));
  kernelOf({ "GET /api/spec/read": () => ({ docs }) });
  render(<ProductSources data={productPlace()} line={null} document={null} address="/p/lantern?tab=sources"
    zone="UTC" view="here" locked={false} selected={[]} toggle={() => {}} library={{ sources, plans, products: [] }} />, root);
  await until("Sources listed", () => !!root.querySelector("table") && rows().length === paths.length + sources.length + plans.length);
}

const rows = () => Array.from(root.querySelectorAll('td[data-name="Type"]'), cell => cell.textContent);
const select = (name = "Type") => root.querySelector<HTMLSelectElement>(`select[aria-label="Filter by ${name}"]`)!;
const option = (value: string) => select().querySelector<HTMLOptionElement>(`option[value="${value}"]`)!;
async function filter(name: string, value: string) {
  const field = name === "Source" ? root.querySelector<HTMLInputElement>('input[type="search"]')! : select(name);
  field.value = value;
  field.dispatchEvent(new Event(name === "Source" ? "input" : "change", { bubbles: true }));
  await Promise.resolve();
}

const groups = ["Originals", "Documents and specs", "Proposals"];
const upload: Source = {
  id: "SRC-1", name: "Notes.txt", kind: "text", origin: "upload", status: "saved", links: [],
  size: 5, preview: "Shelf", created_ms: T0, url: null, warning: null, href: "/api/source/file?id=SRC-1",
};

describe("Source type filter", () => {
  it("lists every type in its category on a Product with only working documents", async () => {
    await show(["spec.md", "features/FEA-8/spec.md", "features/FEA-9/spec.md"]);
    const sections = Array.from(select().querySelectorAll("optgroup"));
    expect(sections.map(group => group.label)).toEqual(groups);
    expect(sections.map(group => Array.from(group.querySelectorAll("option"), item => item.value))).toEqual([
      ["Note or prompt", "Text file", "Document", "Link", "Image", "Audio", "Video", "File"],
      ["Product spec", "Product document", "Outcome document", "Task document", "Feature document", "Release document", "Product summary"],
      ["Proposal"],
    ]);
    expect(option("Video")).toMatchObject({ textContent: "Video (0)", disabled: true });
    expect(option("Feature document")).toMatchObject({ textContent: "Feature document (2)", disabled: false });
    await filter("Type", "Feature document");
    expect(rows()).toEqual(["Feature document", "Feature document"]);
    expect(option("Product spec").textContent).toBe("Product spec (1)");
  });

  it("keeps all filters available on an empty Product", async () => {
    await show([]);
    expect(root.textContent).toContain("No saved Sources yet.");
    expect(Array.from(select("Category").options, item => item.value)).toEqual(["", ...groups]);
    expect(option("").disabled).toBe(false);
    const types = Array.from(select().querySelectorAll("optgroup option"));
    expect(types).toHaveLength(16);
    for (const type of types) expect(type).toMatchObject({ disabled: true, textContent: expect.stringMatching(/\(0\)$/) });
    await filter("Category", "Originals");
    expect(root.querySelector(".finders button")?.textContent).toBe("Clear");
  });

  it("counts matches for the search, Category and Status while excluding Type itself", async () => {
    const plan: Proposal = {
      id: "PLN-1", name: "New shelf", product: "lantern", line: 1, created_ms: T0, status: "proposed",
      ids: ["SRC-1"], summary: "", questions: [], items: [], links: [],
    };
    await show(["spec.md"], [
      { ...upload, name: "Note.txt" },
      { ...upload, id: "SRC-2", name: "Note.txt", origin: "note", status: "proposed" },
      { ...upload, id: "SRC-3", name: "Preview", kind: "ebook" as Source["kind"], preview: "" },
    ], [plan]);
    expect(option("").textContent).toBe("All types (5)");
    expect(option("ebook").textContent).toBe("ebook (1)");
    await filter("Type", "ebook");
    expect(rows()).toEqual(["ebook"]);
    await filter("Source", "shelf");
    expect(option("").textContent).toBe("All types (3)");
    expect(option("Text file").textContent).toBe("Text file (1)");
    expect(option("ebook").disabled).toBe(true);
    await filter("Type", "Note or prompt");
    expect(rows()).toEqual(["Note or prompt"]);
    await filter("Status", "For review");
    expect(option("Text file").disabled).toBe(true);
    expect(option("Proposal").textContent).toBe("Proposal (1)");
    await filter("Category", "Originals");
    expect(option("Proposal").disabled).toBe(true);
    expect(option("").textContent).toBe("All types (1)");
  });
});
