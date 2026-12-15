import { render } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TopBar } from "../src/frame/TopBar";
import { current } from "../src/router";
import { frame, LANTERN, PRODUCTS } from "./frame_made_up";
import { stream, until } from "./speak_made_up";

const page = (build: string) => `<script type="module" src="/assets/index-${build}.js"></script>`;
let root: HTMLElement;
let connection: ReturnType<typeof stream>;
const notice = () => root.querySelector<HTMLAnchorElement>('.interfaceUpdate[role="status"] a');

beforeEach(() => {
  // The loaded module belongs to an inert document. No script is fetched.
  vi.stubGlobal("document", new DOMParser().parseFromString(page("loaded"), "text/html"));
  root = document.createElement("div");
  document.body.appendChild(root);
  connection = stream();
});

afterEach(() => {
  render(null, root);
  connection.live.stop();
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

async function show(address: string) {
  window.history.replaceState(null, "", address);
  await act(() => render(<TopBar frame={frame([PRODUCTS, LANTERN])} route={current()} live />, root));
}

function reconnect() {
  connection.source.onerror?.(new Event("error"));
  connection.source.tell("hello", { products: {} });
}

describe("browser interface updates", () => {
  it("checks only after reconnecting and stays quiet when the loaded build is current", async () => {
    const fetch = vi.fn(async () => new Response(page("loaded")));
    vi.stubGlobal("fetch", fetch);
    await show("/p/lantern");
    connection.source.tell("hello", { products: {} });
    expect(fetch).not.toHaveBeenCalled();
    reconnect();
    await until("bundle checked", () => fetch.mock.calls.length === 1);
    expect(fetch).toHaveBeenCalledWith("/", expect.objectContaining({ cache: "no-store", redirect: "error" }));
    expect(notice()).toBeNull();
  });

  it("offers the changed build in a new tab at the current route and clears the link if the original build returns", async () => {
    const fetch = vi.fn().mockResolvedValueOnce(new Response(page("new"))).mockResolvedValueOnce(new Response(page("loaded")));
    vi.stubGlobal("fetch", fetch);
    await show("/p/lantern?tab=sources&v=2&sources=add#notes");
    const original = window.location.href;
    reconnect();
    await until("updated interface link", () => !!notice());
    expect(notice()?.textContent).toContain("Open updated Provost");
    expect(notice()?.target).toBe("_blank");
    expect(notice()?.rel).toContain("noopener");
    expect(notice()?.href).toBe(original);
    expect(window.location.href).toBe(original);
    await show("/p/lantern?tab=features&v=2");
    expect(notice()?.href).toBe(window.location.href);
    reconnect();
    await until("loaded build current again", () => !notice());
    expect(fetch).toHaveBeenCalledTimes(2);
  });
});
