import { render, type ComponentChildren } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Drafts } from "../src/frame/Drafts";
import { InDetailsRail } from "../src/frame/detailContext";
import { railParent } from "../src/frame/detailLinks";
import { Uploads, type UploadJob } from "../src/frame/Uploads";
import { page as agents } from "../src/pages/Agents";
import { page as shutdown } from "../src/pages/EmergencyStop";
import { page as machines } from "../src/pages/Machines";
import { page as tokens } from "../src/pages/Tokens";
import { page as uploads } from "../src/pages/Uploads";
import { parse } from "../src/router";
import { glance, productsRow, T0 } from "./frame_made_up";
import { token } from "./figures_made_up";
import { machine } from "./leaving_made_up";
import { kernelOf, until } from "./speak_made_up";

const portfolio = glance([productsRow()], 0);
const again = vi.fn();
let root: HTMLElement;
function draw(children: ComponentChildren) {
  act(() => render(<Drafts><InDetailsRail.Provider value={true}>{children}</InDetailsRail.Provider></Drafts>, root));
}
function links() {
  return [...root.querySelectorAll(".detailGroup a.detailRow")].map(row => row.getAttribute("href"));
}
beforeEach(() => {
  root = document.createElement("div");
  document.body.append(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
});

describe("Installation menus in the details rail", () => {
  it("cancels Shutdown without stopping work", () => {
    const calls = kernelOf({});
    window.history.replaceState(null, "", "/emergency-stop");
    draw(<shutdown.View data={portfolio} route={parse("/emergency-stop", "")} again={again} />);
    const cancel = root.querySelector<HTMLButtonElement>(".detailActions button:not(.stopAll)")!;
    expect(cancel.textContent).toBe("Cancel");
    act(() => cancel.click());
    expect(window.location.pathname).toBe("/");
    expect(calls).toHaveLength(0);
  });

  it("preserves the originating Product and puts profile commands on the selected profile", () => {
    const profiles = [{ id: "one", name: "Quick", command: "codex" }, { id: "two", name: "Careful", command: "claude" }];
    const data = { frame: portfolio.frame, profiles, default_agent: { id: "one", name: "Quick", configured: "Claude", overridden: false } };
    const show = (query: string) => draw(<agents.View data={data} route={parse("/agents", query)} again={again} />);
    const calls = kernelOf({});
    show("?for=lantern&v=3");
    expect(links()).toContain("/agents?for=lantern&v=3&profile=two");
    expect(root.querySelector('[aria-label="Edit Careful"]')).toBeNull();
    show("?for=lantern&v=3&profile=two");
    expect(railParent(parse("/agents", "?for=lantern&v=3&profile=two"))).toBe("/agents?for=lantern&v=3");
    expect(root.querySelector(".installFacts code")?.textContent).toBe("claude");
    act(() => root.querySelector<HTMLButtonElement>('.detailActions [aria-label="Delete Careful"]')!.click());
    expect(root.textContent).toContain("Yes, delete");
    expect(calls).toHaveLength(0);
    show("?for=lantern&v=3&profile=one");
    expect(root.querySelector('[aria-label="Delete Quick"]')).toBeNull();
    act(() => root.querySelector<HTMLButtonElement>('[aria-label="Edit Quick"]')!.click());
    show("?for=lantern&v=3&profile=two");
    expect(root.querySelector("form.profileForm")).toBeNull();
    expect(root.textContent).toContain("Return to unsaved profile");
  });

  it("never strikes from the token list or for a token already struck", async () => {
    const data = { glance: portfolio, tokens: [token(1), token(2, { struck_ms: T0 }), token(3)] };
    const calls = kernelOf({ "POST /api/token": () => ({}) });
    const show = (query: string) => draw(<tokens.View data={data} route={parse("/tokens", query)} again={again} />);
    show("");
    expect(links()).toContain("/tokens?token=tok-3");
    expect(root.querySelector(".strike")).toBeNull();
    show("?token=tok-2");
    expect(root.querySelector(".strike")).toBeNull();
    show("?token=tok-3");
    expect(calls).toHaveLength(0);
    act(() => root.querySelector<HTMLButtonElement>(".detailActions .strike")!.click());
    await until("token struck", () => !!again.mock.calls.length);
    expect(calls.map(call => call.body)).toEqual([{ act: "strike", id: "tok-3" }]);
  });

  it("keeps machine, limits, and line-specific move controls in separate views", () => {
    const line = { product: "lantern", product_name: "Lantern", line: 3, href: "/p/lantern?v=3" };
    const data = { glance: portfolio, machines: [machine(0), machine(1, { lines: [line] })] };
    const show = (query: string) => draw(<machines.View data={data} route={parse("/machines", query)} again={again} />);
    const calls = kernelOf({});
    show("");
    expect(links()).toContain("/machines?machine=mac-1");
    expect(root.querySelector(".end")).toBeNull();
    show("?machine=mac-1");
    expect(links()).toContain("/machines?machine=mac-1&product=lantern&line=3");
    expect(links()).toContain("/machines?machine=mac-1&limits=1");
    expect(root.querySelector(".detailActions .end")).toBeTruthy();
    expect(root.querySelector(".move, form.boxes")).toBeNull();
    show("?machine=mac-1&limits=1");
    expect(root.querySelector("form.boxes")).toBeTruthy();
    show("?machine=mac-1&product=lantern&line=3");
    expect(links()).toContain(line.href);
    expect(root.querySelector(".detailActions .move")).toBeTruthy();
    expect(root.querySelector(".end, form.boxes")).toBeNull();
    expect(calls).toHaveLength(0);
  });

  it("opens a single upload to review a proposal or original before dismissing it", async () => {
    const job: UploadJob = { id: "JOB-1", state: "ready", ids: ["SRC-2"], names: ["Notes.txt"], total: 1,
      updated_ms: T0, message: "", plans: [{ id: "PLN-1", status: "proposed", product: "lantern", name: "Lantern", line: 3, ids: ["SRC-2"] }] };
    const calls = kernelOf({ "GET /api/sources": () => ({ jobs: [job] }) });
    const show = (query: string) => draw(<Uploads embedded signedIn viewing>
      <uploads.View data={portfolio} route={parse("/uploads", query)} again={again} />
    </Uploads>);
    show("");
    await until("upload menu", () => links().includes("/uploads?job=JOB-1"));
    expect(root.textContent).not.toContain("Dismiss");
    show("?job=JOB-1");
    expect(links()).toContain("/p/lantern?tab=sources&v=3&sources=PLN-1");
    expect(links()).toContain("/p/lantern?tab=sources&v=3&sources=SRC-2");
    expect(root.querySelector(".detailActions")?.textContent).toContain("Dismiss");
    expect(calls.some(call => call.method === "POST")).toBe(false);
  });
});
