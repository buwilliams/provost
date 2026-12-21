import type { Configure, Frame, ProductsPage, Session } from "../api";
import { sourceHref } from "../parts/sourceData";
import { agentRunsHref, compareHref, deletionReview, pageUnder, productTab, withLine, type Route } from "../router";
import { railHref } from "./detailLinks";
import { conversationName, sessionState } from "./SessionMenu";
import { normalize, type Choice } from "./commandSearch";

// Only form openers can be pressed after a route change. No mutation, submit or
// confirmation can run on the strength of a text match in a newly loaded page.
export type Target = "add" | "control" | "machine" | "token" | "profile" | "signout" | "deletion" | "variation";
export type Visit = (href: string, target?: Target) => void;

export function sessionChoices(rows: Session[], portfolio: ProductsPage | undefined, current: string | null, choose: (row: Session) => void): Choice[] {
  const names = new Map(portfolio?.products.map(p => [p.id, p.name]));
  return rows.filter(row => row.live).map(row => {
    const product = row.product ? names.get(row.product) ?? row.product : row.kind === "sources" ? "Uploads" : "Provost";
    const status = sessionState(row);
    const detail = [product, row.line && "Line " + row.line, row.thing ?? row.features?.[0], row.run, status].filter(Boolean).join(" · ");
    return {
      title: conversationName(row), detail, status, session: row.id, local: row.product === current,
      keywords: ["open sessions agents conversations", row.state, row.kind, row.product, row.title, row.view_run, ...(row.features ?? []), ...(row.runs ?? [])].join(" "),
      run: () => choose(row),
    };
  });
}

function link(visit: Visit, title: string, href: string, detail: string, keywords = "", target?: Target): Choice {
  return { title, detail, keywords, href: target ? undefined : href, run: () => visit(href, target) };
}

export function workspaceChoices(frame: Frame, portfolio: ProductsPage | undefined, route: Route, visit: Visit) {
  const menu = railHref("/", "workspace");
  const workspace = (title: string, href: string, aliases?: string, target?: Target) => link(visit, title, href, "Provost", aliases, target);
  const choices = [
    workspace("Provost menu", menu, "workspace installation"),
    workspace("Your Products", "/"),
    workspace("New Product", "/#new", "create discover start with an idea"),
    workspace("Bring in a Product", "/#bring", "import repository folder git"),
    workspace("Start with a plan", "/#plan", "plan from a specification repository"),
    workspace("Needs you", railHref("/", "decisions"), "all products decisions"),
    workspace("Uploads", "/uploads", "files"),
    workspace("Add Sources", sourceHref("/", "add"), "intake awaiting a product"),
    workspace("Agent Runs", agentRunsHref("products")),
    workspace("Agent profiles", "/agents", "system default"),
    workspace("Add profile", "/agents", "new agent", "profile"),
    workspace("Profile history", agentRunsHref("profiles"), "agent runs"),
    workspace("Machines", "/machines", "runner"),
    workspace("Add a machine", "/machines", "new runner", "machine"),
    workspace("Tokens", "/tokens", "setup links"),
    workspace("Make a token", "/tokens", "new create", "token"),
    workspace("Shutdown", "/emergency-stop", "stop all work"),
    workspace("Sign out", menu, "log out", "signout"),
  ];
  const products = new Map(portfolio?.products.map(row => [row.id, row.banner]));
  if (frame.banner) products.set(frame.banner.product.id, frame.banner);
  for (const [id, banner] of products) {
    const local = id === route.product;
    const base = withLine(banner.product.href, { v: local ? route.line : null });
    const name = banner.product.name;
    const add = (title: string, href: string, keywords = "", target?: Target) => {
      choices.push({ ...link(visit, title, href, name, keywords, target), local, product: id });
    };
    choices.push({ ...link(visit, name, base, "Product", id + " overview home"), local });
    add("Manage Product", railHref(base, "manage"));
    add("Work controls", railHref(base, "controls"));
    add("Measures", railHref(base, "measures"));
    add("Product summary", railHref(base, "summary"), "copy overview");
    add("Delivery", railHref(base, "delivery"));
    const variations = compareHref(id, null, local ? route.line : null);
    add("Compare lines", variations, "variations alternatives");
    for (const [tab, title] of Object.entries({
      needs: "Needs you", sources: "Sources", outcomes: "Outcomes", releases: "Releases", features: "Features",
      tasks: "Tasks", runs: "Runs", settings: "Settings", vision: "Product vision", working: "Working", main: "Main",
      dev: "DEV", production: "Production", delivery: "Delivery settings",
      velocity: "Velocity", pace: "Pace", estimate: "Estimate",
    })) add(title, productTab(base, tab));
    for (const [page, title] of Object.entries({
      history: "Activity", changed: "Change details", report: "Report", outside: "From outside",
      leaving: "Work details", cost: banner.record.read_only ? "Bills" : "Record a bill",
    })) add(title, pageUnder(base, page), page);
    const configure = pageUnder(base, "configure");
    add("Documents", productTab(configure, "documents"));
    add("Standing instructions", productTab(configure, "stands"), "overlay feedback permissions");
    add("Product agent", productTab(configure, "agent"), "agent profiles model billing");
    add("Run limits", pageUnder(base, "limits"), "edit limits");
    add("Environments", productTab(base, "deploy"), "deploy deployment");
    add("Budget and dates", productTab(configure, "budget"));
    add("Product record", pageUnder(base, "history") + "#record");
    add("Cost and limits", productTab(pageUnder(base, "cost"), "comes"));
    add("Budget balances", productTab(pageUnder(base, "cost"), "budgets"));
    add("Deployment machines", productTab(base, "deploy") + "#machines");
    add("Current work", productTab(base, "runs") + "#work");
    if (banner.needs.thrashing) add("Repeated work", banner.needs.thrashing, "investigate");
    if (banner.needs.to_vet) add("Review Product", banner.needs.to_vet, "confirm planning");
    if (!banner.record.read_only) {
      add("New variation", variations, "create line", "variation");
      add("Add Sources", sourceHref(productTab(base, "sources"), "add"), "note link files");
      if (!local || (route.line === null && frame.in_view?.main !== false)) {
        add("Delete Product", productTab(base, "settings"), "review deletion", "deletion");
      }
      const paused = banner.product.paused || banner.product.halted;
      add(paused ? "Start work" : "Pause work", railHref(base, "controls"), paused ? "resume" : "stop", "control");
      for (const kind of ["Outcome", "Release", "Feature", "Task"]) {
        add("Add " + kind, productTab(base, kind.toLowerCase() + "s"), "new create", "add");
      }
    }
  }
  for (const product of portfolio?.products ?? []) {
    if (product.bring && ["studying", "formalizing", "could_not"].includes(product.bring.state)) {
      choices.push({ ...link(visit, "Product setup", pageUnder(product.href, "brought"), product.name, "planning status"), local: product.id === route.product });
    }
    for (const ask of product.asks ?? []) {
      choices.push({ ...link(visit, ask.question, ask.href, product.name + " · " + ask.id, "needs you decision"), local: product.id === route.product });
    }
  }
  return choices;
}

// Retain only record labels, links and supported actions from the settings read.
// The record and its edits always point at the same Variation.
export function recordChoices(data: Configure, line: number | null, visit: Visit): Choice[] {
  const choices: Choice[] = [];
  const { id, name } = data.product;
  const base = withLine("/p/" + encodeURIComponent(id), { v: line });
  const configure = pageUnder(base, "configure");
  for (const key of ["outcomes", "releases", "features", "tasks"] as const) {
    const kind = key[0]!.toUpperCase() + key.slice(1, -1);
    for (const row of data[key]) {
      const href = withLine(row.href, { v: line });
      const detail = [name, row.id].join(" · ");
      choices.push({ ...link(visit, row.name, href, detail, kind + " " + row.id), product: id });
      const add = (title: string, to: string, alias = "", target?: Target) => {
        choices.push({ ...link(visit, title, to, detail + " · " + row.name, kind + " " + alias, target), product: id });
      };
      add("View Runs", productTab(href, "runs"));
      add("Sources", sourceHref(href, "here"));
      add("Activity", pageUnder(base, "history?thing=" + row.id), "history");
      add("Change details", pageUnder(base, "changed?thing=" + row.id));
      if (key === "outcomes" || key === "features") add("Compare lines", compareHref(id, row.id, line), "variations");
      if (key === "outcomes" || key === "releases") add("Features", productTab(href, "features"));
      if (key === "features") {
        add("Tasks", productTab(href, "tasks"));
        add("Verification", href + "#checks", "evidence");
        add("Attempts", productTab(href, "runs") + "#attempts", "progress");
      }
      if (data.frame.banner?.record.read_only || ("state" in row && row.state === "dropped") ||
          ("status" in row && row.status === "dropped")) continue;
      add("Add Sources", sourceHref(href, "add"), "note link files");
      if (key === "outcomes" || key === "features") add("New variation", compareHref(id, row.id, line), "create line", "variation");
      add("Change " + kind, productTab(configure, key) + "&record=" + row.id, "edit");
      const review = deletionReview(id, row.id, line);
      if (review) add("Delete " + kind, review, "review deletion");
      if ("control" in row && row.control) add(row.control.paused ? "Start work" : "Pause work", href, row.control.paused ? "resume" : "stop", "control");
      if (key === "features") add("Add Task", productTab(href, "tasks"), "new", "add");
      if (key === "outcomes" || (key === "releases" && "state" in row && row.state === "open")) add("Add Feature", productTab(href, "features"), "new", "add");
    }
  }
  return choices;
}

/** IDs work immediately even if a record is not among the latest visible rows. */
export function idChoices(text: string, product: string | null, name: string, line: number | null, visit: Visit): Choice[] {
  const match = normalize(text).match(/\b(run|ask|src|pln|fea|out|rel|tsk) ?([1-9]\d*)\b/);
  if (!match) return [];
  const id = match[1]!.toUpperCase() + "-" + match[2]!;
  if (!product) {
    if (match[1] === "run") return [
      link(visit, id, agentRunsHref("products", id), "Agent Runs"),
      link(visit, id, agentRunsHref("profiles", id), "Profile history"),
    ];
    if (match[1] === "src" || match[1] === "pln") return [link(visit, id, sourceHref("/uploads", id), "Uploads")];
    return [];
  }
  const base = withLine("/p/" + encodeURIComponent(product), { v: line });
  const path = (key: string) => pageUnder(base, key + "/" + id);
  const open = (title: string, href: string) => link(visit, title, href, title === id ? name : name + " · " + id, product + " " + id);
  const paths: Record<string, string> = { fea: "f", out: "o", rel: "r", tsk: "t", ask: "needs" };
  if (match[1] === "run") return [
    open(id, path("run")), open("Agent package", productTab(path("run"), "package")),
    open("Run trace", productTab(path("run"), "commands")),
  ];
  const page = paths[match[1]!];
  return [open(id, page ? path(page) : sourceHref(productTab(base, "sources"), id))];
}
