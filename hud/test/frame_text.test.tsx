import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Crumb } from "../src/api";
import { Shell } from "../src/frame/Shell";
import { page as products } from "../src/pages/Products";
import { parse } from "../src/router";
import { banner, frame, glance, PRODUCTS, productsRow } from "./frame_made_up";
import { ask } from "./pages_made_up";

// Nothing an agent or a Product wrote is ever drawn as HTML (architecture, section 10): a name is text.
const SCRIPT = "<script>alert(1)</script>";
const IMAGE = '<img src=x onerror="alert(2)">';

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
});

function noElementMade(): void {
  expect(root.querySelector("script")).toBeNull();
  expect(root.querySelector("img")).toBeNull();
  expect(root.querySelector("[onerror]")).toBeNull();
}

describe("a name that holds markup is drawn as text", () => {
  it("in every part of the frame: breadcrumb, rail, banner, record line, About", async () => {
    const product: Crumb = { stop: "product", id: "lantern", name: SCRIPT, href: "/p/lantern" };
    const feature: Crumb = { stop: "feature", id: IMAGE, name: IMAGE, href: "/p/lantern/f/FEA-8" };
    const b = banner({
      product: { id: "lantern", name: SCRIPT, href: "/p/lantern", paused: false, halted: false, running: 0 },
      record: { ...banner().record, state: "cannot_reach", reason: IMAGE, holder: SCRIPT },
    });
    b.velocity = { ...b.velocity, of: { kind: "release", id: IMAGE, name: SCRIPT } };
    render(
      <Shell frame={frame([PRODUCTS, product, feature], { provost: SCRIPT, banner: b })} live={false} out={null} into={null}>
        <p>the page</p>
      </Shell>,
      root,
    );
    root.querySelector<HTMLButtonElement>(".menub")?.click();
    await new Promise((done) => setTimeout(done, 0));

    noElementMade();
    expect(root.querySelector(".crumbs")?.textContent).toContain(SCRIPT);
    expect(root.querySelector(".crumbs")?.textContent).toContain(IMAGE);
    expect(root.querySelector("#stops")?.textContent).toContain(SCRIPT);
    expect(root.querySelector("#stops")?.textContent).toContain(IMAGE);
    expect(root.querySelector("#banner .name")?.textContent).toBe(SCRIPT);
    expect(root.querySelector("#banner .strip a.m")?.getAttribute("title")).toContain(SCRIPT);
    // The record's trouble is the banner's mark, with the kernel's reason in its hover, and the same words at the Menu's foot.
    expect(root.querySelector("#banner .stopmark")?.getAttribute("title")).toContain(IMAGE);
    expect(root.querySelector("#menu p.zone.record")?.textContent).toContain(IMAGE);
    expect(root.querySelector("#talk .lvb")?.textContent).toContain(IMAGE);
    expect(root.querySelector("#talk .lvm")?.textContent).toContain(SCRIPT);
  });

  it("in the glance: a Product's name, its text, its record's mark, and the two lines across every Product", async () => {
    const row = productsRow({
      name: SCRIPT,
      text: IMAGE,
      banner: banner({
        product: { id: "lantern", name: SCRIPT, href: "/p/lantern", paused: false, halted: false, running: 0 },
        record: { ...banner().record, state: "not_holder", holder: IMAGE },
      }),
      leaving: { verdict: "runs_without_limit", unbounded: true, thrashing: false, href: "/p/lantern/leaving" },
      asks: [{ ...ask(1), question: IMAGE }],
    });
    const View = products.View;
    render(<View data={glance([row], 1)} route={parse("/", "")} again={() => {}} />, root);

    noElementMade();
    expect(root.querySelector(".strip .name")?.textContent).toContain(SCRIPT);
    expect(root.querySelector(".strip .state")?.textContent).toBe(IMAGE);
    // Its record's trouble is the mark's own words, on hover: an attribute, so nothing in it is markup.
    expect(root.querySelector(".strip .stopmark")?.getAttribute("title")).toContain(IMAGE);
    expect(root.querySelector("h1.verdict")?.textContent).toContain(SCRIPT);
    root.querySelector<HTMLButtonElement>('section.sec[data-section="needs"] button.secw')!.click();
    await new Promise((done) => setTimeout(done, 0));
    noElementMade();
    expect(root.querySelector("ul.allneeds")?.textContent).toContain(SCRIPT);
    expect(root.querySelector("ul.allneeds")?.textContent).toContain(IMAGE);
  });
});
