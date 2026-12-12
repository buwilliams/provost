const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();

/** A Section's one short fact, by the Section's name, as he reads it (without the dot that parts it from the title). */
export function factOf(root: ParentNode, name: string): string | null {
  const fact = root.querySelector('section.sec[data-section="' + name + '"] .sech .f');
  return fact === null ? null : clean(fact.textContent).replace(/^·\s*/, "");
}

/** The titles of the Sections drawn, in order. */
export function titles(root: ParentNode): string[] {
  return [...root.querySelectorAll("section.sec .sech .t")].map((title) => clean(title.textContent));
}
