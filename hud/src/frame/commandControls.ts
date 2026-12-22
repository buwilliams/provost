import type { Target, Visit } from "./commandChoices";
import type { Choice } from "./commandSearch";
import { parse } from "../router";

const selectors: Record<Target, string> = {
  add: "button.add[aria-expanded]",
  evidence: ".detailActions button.addEvidence",
  dev: ".detailActions button.seedev, .detailActions .seedev-off a",
  restart: ".detailActions .parked button.ready",
  control: ".detailActions .scopeControl button,.detailWork .scopeControl button",
  deletion: ".del.quiet button.delete",
  machine: "button.addmach",
  profile: "button.addProfile",
  variation: "button.newvar[aria-expanded]",
  token: "button.make[aria-expanded]",
  signout: 'form[action="/signout"] button',
};

// Only form openers can be clicked. Other targets stay focused for review.
const fields: Partial<Record<Target, string>> = {
  add: "form.nf.new textarea",
  variation: "form.newv input",
  machine: "form.addm input",
  token: "form.tk select",
  profile: 'form.profileForm[aria-label="New profile"] input',
};

function focus(node: HTMLElement) {
  for (let element = node.parentElement; element; element = element.parentElement) {
    if (element instanceof HTMLDetailsElement && !(node.matches("summary") && element === node.parentElement)) element.open = true;
  }
  node.focus({ preventScroll: true });
  node.scrollIntoView?.({ block: "nearest" });
}

/** Resolve a form only after the destination has rendered, including on a slow connection. */
export function reachControl(area: HTMLElement, target: Target) {
  const node = area.querySelector<HTMLElement>(selectors[target]);
  if (node?.matches(":disabled")) return;
  if (node) focus(node);
  const field = fields[target];
  if (target === "evidence") node?.click(); // Open the draft request, leaving Send to the user.
  if (!field) return;
  if (node && node.getAttribute("aria-expanded") !== "true") node.click();
  requestAnimationFrame(() => {
    if (document.activeElement !== node && document.activeElement !== document.body) return;
    const first = area.querySelector<HTMLElement>(field);
    if (first?.isConnected) focus(first);
  });
}

function label(node: HTMLElement) {
  return (node.getAttribute("aria-label") || node.textContent || node.title).replace(/\s+/g, " ").trim();
}

/** Use the live rail for controls that depend on a form, permissions, or a specific record.
 * Search can reveal a confirmation, but never press its final button. */
export function railChoices(area: HTMLElement | null, known: Choice[], visit: Visit, reveal?: () => void) {
  const choices: Choice[] = [];
  if (!area) return choices;
  const seen = new Set(known.map(item => item.href));
  const labels = new Set(known.filter(item => !item.product || item.local).map(item => item.title.toLowerCase()));
  const controls = area.querySelectorAll<HTMLElement>("a[href],summary,button:not(:disabled)");
  const staged = area.closest(".wsWest")?.querySelectorAll<HTMLButtonElement>(".wsFiles button:not(:disabled)");
  for (const node of [...controls, ...(staged ?? [])]) {
    if (node.closest('[hidden],[inert],[aria-hidden="true"],[aria-disabled="true"],dialog:not([open]),.leaving')) continue;
    if (node.closest(".wsPane[data-focus=false], .wsTabs, .wsMobile, .wsNavBar, .wsWest>header, .wsSessions")) continue;
    const rowLabel = node.matches(".detailRow") && node.querySelector(":scope > span");
    const name = rowLabel ? Array.from(rowLabel.childNodes).filter(child => child.nodeName !== "SMALL").map(child => child.textContent).join(" ") : "";
    const title = (name?.trim() || label(node)).replace(/^\+\s*/, "");
    if (!title) continue;
    if (node instanceof HTMLAnchorElement) {
      const href = node.pathname + node.search + node.hash;
      if (node.origin !== location.origin || seen.has(href) || node.target || node.hasAttribute("download") ||
        parse(node.pathname, node.search).name === "notfound") continue;
      seen.add(href);
      const detail = rowLabel && [rowLabel.querySelector("small")?.textContent, node.querySelector(":scope > em")?.textContent].filter(Boolean).join(" · ");
      choices.push({ title, detail: detail || "This page", local: true, href, run: () => visit(href) });
      continue;
    }
    if (labels.has(title.toLowerCase())) continue;
    const row = node.closest("tr")?.querySelector<HTMLElement>("th,td");
    const context = row && !row.contains(node) ? label(row) : "This page";
    const opens = node.matches('summary,button[type="button"][aria-expanded],button[role="tab"]');
    choices.push({
      title, detail: opens ? context : context + " · Review", local: true,
      run() {
        reveal?.();
        requestAnimationFrame(() => {
          if (!node.isConnected || node.matches(":disabled")) return;
          focus(node);
          if (opens) node.click();
        });
      },
    });
  }
  return choices;
}
