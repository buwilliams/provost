import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Approx, approxWords } from "../src/parts/Approx";
import { Section, Settled, useAskedFor } from "../src/parts/Section";
import { expectSectionsVisible, sections } from "./draw_support";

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

describe("visible sections", () => {
  it("draws the complete page immediately and ignores old preferences", () => {
    window.localStorage.setItem("provost.section.product.vision", "closed");
    const read = vi.fn(() => <p>Vision text</p>);
    render(
      <>
        <Section page="product" name="budget" title="Budget" fact="over" loud right={<button>Change</button>}>
          <p>Budget rows</p>
        </Section>
        <Section page="product" name="vision" title="Vision" bare>
          {read}
        </Section>
      </>,
      root,
    );
    expect(sections(root)).toEqual(["budget", "vision"]);
    expectSectionsVisible(root);
    expect(root.querySelector(".sech .f.loud")?.textContent).toContain("over");
    expect(root.querySelector(".secr button")?.textContent).toBe("Change");
    expect(root.querySelector(".sec.bare .secb")?.textContent).toBe("Vision text");
    expect(read).toHaveBeenCalledOnce();
    expect(root.querySelector(".chev, .sec [aria-expanded]")).toBeNull();
    expect(window.localStorage.getItem("provost.section.product.vision")).toBe("closed");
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

  it("notifies the linked form and removes the fragment without changing storage", async () => {
    window.localStorage.setItem("provost.section.release.budget", "closed");
    window.history.replaceState(null, "", "/p/lantern/r/REL-2#budget");
    render(
      <>
        <Section page="release" name="document" title="Its document">
          <p>words</p>
        </Section>
        <Section page="release" name="budget" title="Budget and dates" id="budget">
          <Form />
        </Section>
      </>,
      root,
    );
    await vi.waitFor(() => expect(document.body.getAttribute("data-asked")).toBe("1"));
    expectSectionsVisible(root);
    expect(window.localStorage.getItem("provost.section.release.budget")).toBe("closed");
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
    expectSectionsVisible(root);
    expect(window.location.hash).toBe("#budget");
    draw(true);
    await vi.waitFor(() => expect(window.location.hash).toBe(""));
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
