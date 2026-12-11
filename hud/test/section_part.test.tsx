// The Section part (items 262): one header line with a name and one short fact, a real button that opens and
// closes it, the first-open rule, and what he chose remembered in this browser per page and section name.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Approx, approxWords } from "../src/parts/Approx";
import { Section, Settled, remembered, sectionKey, useAskedFor } from "../src/parts/Section";
import { expectOneFirst, fold, openSections, sections } from "./draw_support";

let root: HTMLElement;

beforeEach(() => {
  window.localStorage.clear();
  window.history.replaceState(null, "", "/p/lantern");
  root = document.createElement("div");
  document.body.appendChild(root);
});

afterEach(() => {
  render(null, root);
  root.remove();
  window.history.replaceState(null, "", "/");
});

const button = (name: string) => root.querySelector<HTMLButtonElement>('section.sec[data-section="' + name + '"] button.secw');
const body = (name: string) => root.querySelector('section.sec[data-section="' + name + '"] .secb');
const clean = (words: string | null | undefined) => (words ?? "").replace(/\s+/g, " ").trim();

function Three(props: { page?: string }) {
  const page = props.page ?? "product";
  return (
    <>
      <Section page={page} name="budget" title="Budget" fact="$1,250 spent of $1,000" loud first id="budget" right={<button class="edit">Edit</button>}>
        <p>the budget</p>
      </Section>
      <Section page={page} name="vision" title="Vision" fact="vision.md · changed 03-19">
        <p>the vision</p>
      </Section>
      <Section page={page} name="other-documents" title="Other documents">
        <p>the others</p>
      </Section>
    </>
  );
}

describe("a Section's header", () => {
  it("is one line: a heading holding a real button with the name and one short fact, and says whether it is open", () => {
    render(<Three />, root);
    const head = root.querySelector('section.sec[data-section="budget"] h2.sech > button.secw')!;
    expect(head.getAttribute("type")).toBe("button");
    expect(head.getAttribute("aria-expanded")).toBe("true");
    expect(head.getAttribute("aria-controls")).toBe(body("budget")!.id);
    expect(clean(head.querySelector(".t")!.textContent)).toBe("Budget");
    expect(clean(head.querySelector(".f")!.textContent)).toBe("· $1,250 spent of $1,000");
    // Read as words, the name and the fact are apart.
    expect(clean(head.textContent)).toBe("▾Budget · $1,250 spent of $1,000");
    expect(head.querySelector(".f")!.classList.contains("loud")).toBe(true);
    expect(button("vision")!.getAttribute("aria-expanded")).toBe("false");
    expect(button("vision")!.querySelector(".f")!.classList.contains("loud")).toBe(false);
    // No fact: the name alone.
    expect(button("other-documents")!.querySelector(".f")).toBeNull();
    expect(body("budget")!.getAttribute("role")).toBe("group");
    expect(body("budget")!.getAttribute("aria-labelledby")).toBe(root.querySelector('section.sec[data-section="budget"] h2')!.id);
  });

  it("draws the acts at its right only while it is open", async () => {
    render(<Three />, root);
    expect(root.querySelectorAll(".secr button.edit").length).toBe(1);
    fold(root, "budget");
    await vi.waitFor(() => expect(body("budget")).toBeNull());
    expect(root.querySelector(".secr")).toBeNull();
    // The fact stays, and stays loud, while it is closed.
    expect(clean(button("budget")!.textContent)).toBe("▸Budget · $1,250 spent of $1,000");
    expect(button("budget")!.querySelector(".f.loud")).not.toBeNull();
  });
});

describe("the first-open rule", () => {
  it("with nothing remembered, the first section is open and the rest are closed", () => {
    render(<Three />, root);
    expect(sections(root)).toEqual(["budget", "vision", "other-documents"]);
    expect(openSections(root)).toEqual(["budget"]);
    expectOneFirst(root);
    expect(body("vision")).toBeNull();
  });

  it("a closed section does not call its content: nothing is read for it", async () => {
    const drawn = vi.fn(() => <p>read</p>);
    render(
      <Section page="product" name="lazy" title="Lazy">
        {drawn}
      </Section>,
      root,
    );
    expect(drawn).not.toHaveBeenCalled();
    fold(root, "lazy");
    await vi.waitFor(() => expect(body("lazy")?.textContent).toBe("read"));
    expect(drawn).toHaveBeenCalled();
  });

  it("a tab that is one list folds like any other Section: his words are that all content sections open and close", async () => {
    window.localStorage.setItem(sectionKey("product", "features"), "closed");
    render(
      <Section page="product" name="features" title="All Features" fact="7" first>
        <p>rows</p>
      </Section>,
      root,
    );
    const button = root.querySelector<HTMLButtonElement>("button.secw")!;
    expect(button.getAttribute("aria-expanded")).toBe("false");
    expect(clean(button.textContent)).toBe("▸All Features · 7");
    expect(body("features")).toBeNull();
    expect(root.querySelector("section.sec")!.className).toBe("sec closed");
    button.click();
    await vi.waitFor(() => expect(body("features")!.textContent).toBe("rows"));
    expect(window.localStorage.getItem(sectionKey("product", "features"))).toBe("open");
  });
});

describe("what he opens or closes is remembered", () => {
  it("in localStorage, per page and section name, and is found again on arriving", async () => {
    render(<Three />, root);
    expect(remembered("product", "vision")).toBeNull();
    fold(root, "vision");
    await vi.waitFor(() => expect(body("vision")).not.toBeNull());
    fold(root, "budget");
    await vi.waitFor(() => expect(body("budget")).toBeNull());
    expect(window.localStorage.getItem("provost.section.product.vision")).toBe("open");
    expect(window.localStorage.getItem("provost.section.product.budget")).toBe("closed");
    expect([remembered("product", "vision"), remembered("product", "budget"), remembered("product", "other-documents")]).toEqual([true, false, null]);
    // Arriving again (another Product, the same level): as he left it, the first no longer open.
    render(null, root);
    render(<Three />, root);
    expect(openSections(root)).toEqual(["vision"]);
  });

  it("not per thing, and not across levels: the same name on another page is its own", async () => {
    render(<Three />, root);
    fold(root, "budget");
    await vi.waitFor(() => expect(body("budget")).toBeNull());
    render(null, root);
    render(<Three page="release" />, root);
    expect(openSections(root)).toEqual(["budget"]);
  });

  it("a browser that refuses storage leaves the first-open rule, and the control still works", async () => {
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("refused");
    });
    const read = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("refused");
    });
    try {
      render(<Three />, root);
      expect(openSections(root)).toEqual(["budget"]);
      fold(root, "vision");
      await vi.waitFor(() => expect(openSections(root)).toEqual(["budget", "vision"]));
    } finally {
      refuse.mockRestore();
      read.mockRestore();
    }
  });
});

describe("an address that ends #<id>", () => {
  function Form() {
    useAskedFor(() => {
      document.body.setAttribute("data-asked", String(Number(document.body.getAttribute("data-asked") ?? "0") + 1));
    });
    return <p>the form</p>;
  }

  afterEach(() => document.body.removeAttribute("data-asked"));

  it("opens that section whatever is remembered, tells what is inside, remembers nothing, and is taken off the address", async () => {
    window.localStorage.setItem(sectionKey("release", "budget"), "closed");
    window.history.replaceState(null, "", "/p/lantern/r/REL-2#budget");
    render(
      <>
        <Section page="release" name="document" title="Its document" first>
          <p>words</p>
        </Section>
        <Section page="release" name="budget" title="Budget and dates" id="budget">
          <Form />
        </Section>
      </>,
      root,
    );
    await vi.waitFor(() => expect(document.body.getAttribute("data-asked")).toBe("1"));
    expect(openSections(root)).toEqual(["document", "budget"]);
    expect(window.localStorage.getItem(sectionKey("release", "budget"))).toBe("closed");
    expect(window.location.hash).toBe("");
    expect(window.location.pathname).toBe("/p/lantern/r/REL-2");
  });

  it("is not answered by the page he is leaving: only once the page of the address is drawn", async () => {
    window.history.replaceState(null, "", "/p/lantern/r/REL-2#budget");
    const draw = (settled: boolean) =>
      render(
        <Settled.Provider value={settled}>
          <Section page="release" name="budget" title="Budget and dates" id="budget">
            <p>the form</p>
          </Section>
        </Settled.Provider>,
        root,
      );
    draw(false);
    await new Promise((done) => setTimeout(done, 20));
    expect(openSections(root)).toEqual([]);
    expect(window.location.hash).toBe("#budget");
    draw(true);
    await vi.waitFor(() => expect(openSections(root)).toEqual(["budget"]));
    expect(window.location.hash).toBe("");
  });
});

describe('the mark "~"', () => {
  it("says what it means on itself: on hover and to a screen reader, in the kernel's reason where it gave one", () => {
    render(
      <p>
        $699.50
        <Approx why="brought in, not yet confirmed" />
      </p>,
      root,
    );
    const mark = root.querySelector("abbr.approx")!;
    expect(mark.textContent).toBe("~");
    expect(mark.getAttribute("title")).toBe("about: brought in, not yet confirmed");
    expect(mark.getAttribute("aria-label")).toBe("about: brought in, not yet confirmed");
    expect(root.textContent).toMatch(/^\$699\.50\s~$/);
    expect([approxWords(), approxWords(null), approxWords("")]).toEqual(["about: an estimate", "about: an estimate", "about: an estimate"]);
  });
});
