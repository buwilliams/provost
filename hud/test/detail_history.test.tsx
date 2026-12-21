import { render } from "preact";
import { afterEach, expect, it } from "vitest";
import type { Configure } from "../src/api";
import { InDetailsRail } from "../src/frame/detailContext";
import type { PageDef } from "../src/frame/page";
import { page as changed } from "../src/pages/Changed";
import { page as configure } from "../src/pages/Configure";
import { page as cost } from "../src/pages/Cost";
import { page as history } from "../src/pages/History";
import { page as run } from "../src/pages/Run";
import { parse } from "../src/router";
import { costRead } from "./figures_made_up";
import { entry, historyRead, release } from "./pages_made_up";
import { commit, runRead } from "./runs_made_up";
import { changedRead, managed } from "./vet_made_up";

const root = document.createElement("div");
afterEach(() => render(null, root));

function show<T>(page: PageDef<T>, data: T, path: string, query: string) {
  const route = parse("/p/lantern/" + path, query);
  render(<InDetailsRail.Provider value>
    <page.View data={data} route={route} again={() => {}} />
  </InDetailsRail.Provider>, root);
}

function links() {
  return [...root.querySelectorAll("a.detailRow")].map(row => row.getAttribute("href"));
}

it("keeps the record and variation when drilling into a plan change and confirms only the selected change", () => {
  const data = changedRead([], [managed("d-141")]);
  const scope = "?thing=FEA-9&v=4";
  show(changed, data, "changed", scope);
  expect(links()).toContain("/p/lantern/changed" + scope + "&tab=management");
  show(changed, data, "changed", scope + "&tab=management");
  expect(links()).toEqual(["/p/lantern/changed" + scope + "&tab=management&change=d-141"]);
  expect(root.querySelector(".vet")).toBeNull();
  show(changed, data, "changed", scope + "&tab=management&change=d-141");
  expect(root.querySelector(".detailActions .vet")).not.toBeNull();
  expect(links()).toEqual(["/p/lantern/f/FEA-9"]);
});

it("shows a single Activity entry with its related records", () => {
  const data = historyRead([entry(14), entry(13)]);
  show(history, data, "history", "?thing=FEA-8");
  expect(links()).toContain("/p/lantern/history?thing=FEA-8&change=14");
  show(history, data, "history", "?thing=FEA-8&change=14");
  expect(root.textContent).toContain("building → done");
  expect(root.querySelector(".collection")).toBeNull();
  expect(links()).toEqual(["/p/lantern/f/FEA-8"]);
});

it("opens the Run package, commands and each commit by address", () => {
  const row = commit(3);
  const data = runRead({ commits: [row], diff: { commit: row.commit, text: "+edit", cut: false } });
  show(run, data, "run/RUN-7", "?v=2");
  for (const part of ["tab=commands", "tab=package", "commit=" + row.commit]) {
    expect(links()).toContain("/p/lantern/run/RUN-7?v=2&" + part);
  }
  expect(root.querySelector(".diffb")).toBeNull();
  show(run, data, "run/RUN-7", "?v=2&commit=" + row.commit);
  expect(root.querySelector("pre.diff")?.textContent).toBe("+edit");
  expect(root.querySelector(".detailActions")).toBeNull();
});

it("keeps deletion on the latest bill detail and links releases to their own budget", () => {
  const data = costRead();
  show(cost, data, "cost", "?tab=bills");
  expect(links()).toContain("/p/lantern/cost?tab=bills&bill=COST-1");
  expect(root.querySelector(".delete")).toBeNull();
  show(cost, data, "cost", "?tab=bills&bill=COST-1");
  expect(root.querySelector(".delete")).toBeNull();
  show(cost, data, "cost", "?tab=bills&bill=COST-2");
  expect(root.querySelector(".detailActions .delete")).not.toBeNull();
  show(cost, data, "cost", "?v=3&tab=budgets");
  expect(links()).toContain("/p/lantern/r/REL-2?v=3&rail=budget");
});

it("keeps the selected variation in settings and opens a single setting at a time", () => {
  const { frame, spent } = costRead();
  const data: Configure = {
    frame, product: { id: "lantern", name: "Lantern", text: null, remote: null, main_branch: "main", rev: 1 },
    budget: { spent, cap_cents: null, capped: [], starts: null, due: null },
    releases: [{ ...release(2), rev: 1 }], outcomes: [], features: [], tasks: [], stands: [], lifted: [],
    standard: { loop_minutes: 60 }, secrets: [], dev: { address: null, commit_at: null },
  };
  show(configure, data, "configure", "?v=3&tab=budget");
  expect(links()).toContain("/p/lantern/r/REL-2?v=3&rail=budget");
  expect(root.querySelector("form")).toBeNull();
  show(configure, data, "configure", "?v=3&tab=stands");
  expect(links()).toContain("/p/lantern/configure?v=3&tab=stands&setting=feedback");
  expect(root.querySelector("input")).toBeNull();
  show(configure, data, "configure", "?v=3&tab=stands&setting=feedback");
  expect(root.querySelectorAll("input[type=checkbox]")).toHaveLength(2);
  expect(root.querySelector(".detailRow")).toBeNull();
});
