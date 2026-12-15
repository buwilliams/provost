import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Banner } from "../src/frame/Banner";
import { needsPage } from "./draw_support";
import { parse } from "../src/router";
import { ask, needsRead } from "./pages_made_up";
import { Whole } from "./draw_support";
import { questionPreview } from "../src/parts/question";
import { Assignments } from "../src/pages/Needs";
import { RepeatedWork } from "../src/pages/RepeatedWork";

let root: HTMLElement;
beforeEach(() => {
  window.localStorage.clear();
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
/** The tab's body, as the Product draws it under its bar. */
const Needs = (props: { data: ReturnType<typeof made>; route: ReturnType<typeof parse>; again: () => void }) => (
  <Whole def={needsPage} data={props.data} route={props.route} again={props.again} />
);
const at = parse("/p/lantern/needs", "");

const REL3 = { kind: "release", id: "REL-3", name: "Later", href: "/p/lantern/r/REL-3" };

it("keeps separate Feature investigations under Agent even when no Tasks remain", () => {
  const data = needsRead([]);
  const features = ["FEA-3", "FEA-9"].map((id, i) => ({
    feature: { kind: "feature", id, name: "Reader " + i, href: "/p/lantern/f/" + id + "?v=2" },
    recent: [], open_tasks: 0, reason: "Two passes without improvement.", action: i ? "Compare designs." : "Trace lookup."
  }));
  data.assignments = features.map(({ feature, action }) => ({
    key: "Recovery-" + feature.id, links: [feature], href: feature.href, scope: feature.id, action, assignee: "agent", state: "open",
  }));
  data.thrashing = { problem: true, reason: "Two Features need attention.", cause: null, idle_sessions: 0, idle_runs: [], features };
  render(<Assignments data={data} />, root);
  expect(text("tbody tr")).toHaveLength(2);
  expect(text("tbody tr").join(" ")).toContain("Recovery-FEA-9");
  render(<Assignments data={data} mine />, root);
  expect(root.textContent).toContain("Nothing pending.");
  render(<RepeatedWork data={data} route={at} />, root);
  expect(hrefs(".finding a")).toEqual(features.map(row => row.feature.href));
  for (const row of features) expect(root.textContent).toContain(row.action);
});

/** Made-up asks: one that holds the work, two that hold nothing up, one parked; and two choices that ran on a default. */
function made() {
  const data = needsRead([
    ask(1, { holds: true, his_alone: true, kind: "dates", gives: "date", question: "When is the second Release due?", thing: REL3 }),
    ask(4, { question: "A key for the made-up mail sender", kind: "secrets", gives: "secret", secret_name: "MAIL_KEY" }),
    ask(5, { question: "A new cost figure", kind: "figure", gives: "figure", thing: null }),
    ask(3, { state: "parked" }),
  ]);
  data.vet = {
    defaults: [
      ask(2, { question: "Sort by title or by date added?", default: "By date added", ran_on_default: true }),
      ask(6, { question: "Show the cover?", default: "Yes", ran_on_default: true, thing: null }),
    ],
    changes: { not_seen: 3, not_vetted: 5, href: "/p/lantern/changed" },
    variations: [],
    brought: null,
  };
  return data;
}

async function filter(name: string, value: string) {
  const input = root.querySelector<HTMLInputElement>('input[aria-label="Filter by ' + name + '"]')!;
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  await Promise.resolve();
}
const keys = () => text("tbody td:first-child");
const draw = (data = made()) => render(<Needs data={data} route={at} again={() => {}} />, root);

describe("one Needs you list", () => {
  it("shows review evidence on the existing decision without adding a second request", () => {
    const data = made();
    data.asks[0]!.attempt_review = {
      counts: { day: 3, week: 8, month: 11 }, tasks_open: 4, text: "Target still missed.", judgment: "ask", ask: "ASK-1",
    };
    draw(data);
    expect(text("tbody small")).toEqual(["At review · 8 attempts in 7d · 4 Tasks open"]);
    expect(keys().filter((id) => id === "ASK-1")).toHaveLength(1);
  });

  it("prioritizes open questions and retains direct access to every type of decision", () => {
    const data = made();
    data.asks.unshift(ask(7, { state: "dismissed", holds: true }));
    data.vet.brought = { state: "to_vet", since_ms: 123, href: "/p/lantern/brought" };
    draw(data);
    expect(root.querySelectorAll("table")).toHaveLength(1);
    expect(root.querySelector("details,button.secw")).toBeNull();
    expect(keys()).toEqual(["ASK-1", "ASK-4", "ASK-5", "Product", "ASK-2", "ASK-6", "ASK-3", "ASK-7"]);
    expect(text("tbody td:last-child")).toEqual(["Holding up work", "Can wait", "Can wait", "To confirm", "To confirm", "To confirm", "For later", "Dismissed"]);
    expect(hrefs("tbody td:first-child a")).toEqual(keys().map((key) => (key === "Product" ? "/p/lantern/brought" : "/p/lantern/needs/" + key)));
    expect(text("tbody td:nth-child(2)")).toContain("Sort by title or by date added?");
    expect(root.textContent).not.toContain("By date added");
  });
  it("combines impact, scope and search, including keys and text beyond the preview", async () => {
    const data = made();
    data.asks[1]!.question = "Which service should we use?\n\nLonger details about migration.";
    draw(data);
    await filter("Impact", "Can wait");
    expect(keys()).toEqual(["ASK-4", "ASK-5"]);
    await filter("Scope", "FEA-9");
    expect(keys()).toEqual(["ASK-4"]);
    await filter("Question", "migration");
    expect(keys()).toEqual(["ASK-4"]);
    await filter("Question", "ASK-5");
    expect(keys()).toEqual([]);
    expect(text("[role=status]")).toContain("No matching records.");
    root.querySelector<HTMLButtonElement>(".finders button")!.click();
    await Promise.resolve();
    expect(keys()).toHaveLength(6);
    await filter("Question", "ASK-5");
    expect(keys()).toEqual(["ASK-5"]);
  });
  it("sorts and filters across all pages before showing 25 rows", async () => {
    const data = needsRead(Array.from({ length: 31 }, (_, i) => ask(i + 1, { state: i % 2 ? "parked" : "open" })));
    draw(data);
    expect(keys()).toHaveLength(25);
    const sort = root.querySelector<HTMLButtonElement>("th button")!;
    sort.click();
    await Promise.resolve();
    expect(keys().slice(0, 3)).toEqual(["ASK-1", "ASK-2", "ASK-3"]);
    root.querySelector<HTMLButtonElement>(".turn button:last-child")!.click();
    await Promise.resolve();
    expect(keys()).toEqual(["ASK-26", "ASK-27", "ASK-28", "ASK-29", "ASK-30", "ASK-31"]);
    await filter("Impact", "For later");
    expect(keys()).toHaveLength(15);
    expect(root.querySelector(".turn")).toBeNull();
    sort.click();
    await Promise.resolve();
    expect(keys()[0]).toBe("ASK-30");
  });
  it("keeps the active count separate from reviews and deferred questions", () => {
    const data = made();
    data.frame.banner!.needs = { open: 3, holding: 1, href: "/p/lantern/needs" };
    render(
      <>
        <Banner banner={data.frame.banner!} zone={data.frame.zone} />
        <Needs data={data} route={at} again={() => {}} />
      </>,
      root,
    );
    expect(text("#banner .need .mv")).toEqual(["3"]);
    expect(text("#banner .need .mw")).toEqual(["1 pauses work"]);
    expect(keys()).toHaveLength(6);
  });
  it("uses a compact excerpt and leaves context on the detail page", () => {
    const long = "The remaining items ".repeat(500);
    draw(needsRead([ask(1, { question: "  Can we\nuse the new rules?  " + long, means: "private detail", default: "private default" }), ask(2, { question: long })]));
    expect(text("td[data-name=Question]")[0]).toBe("Can we use the new rules?");
    const second = text("td[data-name=Question]")[1]!;
    expect(second.endsWith("…")).toBe(true);
    expect(second.length).toBeLessThanOrEqual(110);
    expect(root.textContent).not.toContain("private");
    expect(root.querySelector('[aria-label="Filter by Question"]')?.hasAttribute("list")).toBe(false);
    expect(questionPreview("First paragraph.\n\nMore here.")).toBe("First paragraph.");
    expect(questionPreview("## Question\n\n**Should I send it?**\n\nContext")).toBe("Should I send it?");
    expect(questionPreview("Question the current rule?")).toBe("Question the current rule?");
    expect(hrefs("td[data-name=Question] a")[1]).toBe("/p/lantern/needs/ASK-2");
  });
  it("keeps confirmations accessible when there are no open questions", () => {
    const data = made();
    data.asks = [];
    draw(data);
    expect(keys()).toEqual(["ASK-2", "ASK-6"]);
    expect(text(".needs .none")).toEqual([]);
    draw(needsRead([]));
    expect(text(".needs .none")).toEqual(["Nothing pending."]);
  });

  it("says a record that takes no change in one line at the head of what needs him, with the way to its history; nothing while it is kept", () => {
    const data = made();
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(root.querySelector(".recalert")).toBeNull();
    data.frame.banner!.record = { ...data.frame.banner!.record, state: "cannot_reach", reason: null };
    render(<Needs data={data} route={at} again={() => {}} />, root);
    const alert = root.querySelector(".needs > .recalert");
    expect(alert?.getAttribute("role")).toBe("alert");
    expect(alert?.textContent).toContain("The remote cannot be reached.");
    expect(hrefs(".recalert a")).toEqual(["/p/lantern/history"]);
    expect(alert?.previousElementSibling?.matches(".overviewHead")).toBe(true);
    data.frame.banner!.record = { ...data.frame.banner!.record, state: "remote_moved" };
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(text(".recalert a")).toEqual(["See both ends and rule which stands"]);
    // Said once, at the head: not again inside "Decisions and variations".
    expect(root.querySelectorAll(".recalert").length).toBe(1);
  });

  it("draws no style attribute, and an agent's words as text", async () => {
    const evil = '<img src=x onerror="window.struck=true"><script>window.struck=true</script>';
    const data = made();
    data.vet.defaults = [ask(2, { question: evil, default: evil, ran_on_default: true })];
    render(<Needs data={data} route={at} again={() => {}} />, root);
    expect(root.querySelectorAll("[style], script, img").length).toBe(0);
    expect(text("td[data-name=Question]")).toContain(evil);
  });
});
