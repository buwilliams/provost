import type {
  AgentProfiles, Configure, FeatureRow, Frame, LineRow, Machines, OutcomeRow, PlaceAt, ProductsPage, ReleaseRow, Session, TaskRow, Tokens,
} from "../api";
import { oneLine } from "../parts/question";
import { sourceHref } from "../parts/sourceData";
import { agentRunsHref, compareHref, deletionReview, pageUnder, productTab, withLine, type Route } from "../router";
import { provostMenu, railHref, railRoot } from "./detailLinks";
import { conversationName, sessionState } from "./SessionMenu";
import { normalize, type Choice } from "./commandSearch";

// Only form openers can be pressed after a route change. No mutation, submit or
// confirmation can run on the strength of a text match in a newly loaded page.
export type Target = "add" | "evidence" | "restart" | "dev" | "control" | "machine" | "token" | "profile" | "signout" | "deletion" | "variation";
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

// These installation reads are already on screen. Search the records behind the
// menu rows without fetching tokens or profiles in the background.
function installationChoices(data: unknown, route: Route, visit: Visit): Choice[] {
  if (!data || typeof data !== "object") return [];
  if (route.name === "agents" && "profiles" in data) {
    const { profiles, default_agent } = data as AgentProfiles;
    const query = new URLSearchParams(route.address.split("?")[1]);
    return profiles.map(row => {
      query.set("profile", row.id);
      const canDelete = default_agent?.id !== row.id;
      const canSet = canDelete && default_agent && !default_agent.overridden;
      return link(visit, row.name, "/agents?" + query, "Agent profile", ["edit", canDelete && "delete", canSet && "make system default"].filter(Boolean).join(" "));
    });
  }
  if (route.name === "tokens" && "tokens" in data) {
    return (data as Tokens).tokens.map(row => link(visit, row.name, "/tokens?token=" + encodeURIComponent(row.id),
      "Token · " + (row.kind === "runner" ? "Runner" : row.product + " · Line " + row.line), row.struck_ms === null ? "strike live" : "struck"));
  }
  if (route.name === "machines" && "machines" in data) {
    const { machines } = data as Machines;
    const move = machines.filter(row => row.state !== "ended").length > 1;
    return machines.flatMap(row => {
      const href = "/machines?machine=" + encodeURIComponent(row.id);
      const ended = row.state === "ended";
      const open = link(visit, row.name, href, "Machine", !ended && row.token && !row.here ? "end" : "");
      if (ended) return [open];
      return [open, link(visit, "Limits", href + "&limits=1", row.name, "machine"),
        ...row.lines.map(line => link(visit, line.product_name, href + "&product=" + encodeURIComponent(line.product) + "&line=" + line.line,
          row.name + " · Line " + line.line, move ? "move" : ""))];
    });
  }
  return [];
}

function hasLines(rows: LineRow[]) {
  return rows?.some((row, index) => index > 0 && (row.state === "live" || row.in_view));
}

export function workspaceChoices(frame: Frame, portfolio: ProductsPage | undefined, route: Route, visit: Visit, data?: unknown) {
  const workspace = (title: string, href: string, aliases?: string, target?: Target) => link(visit, title, href, "Provost", aliases, target);
  const choices = [
    workspace("Provost menu", provostMenu, "workspace installation"),
    workspace("Products", railHref("/", "summaries"), "your products all products"),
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
    workspace("Sign out", provostMenu, "log out", "signout"),
    ...installationChoices(data, route, visit),
  ];
  const variationsById = new Set(portfolio?.products.filter(row => row.variations_live).map(row => row.id));
  const products = new Map(portfolio?.products.map(row => [row.id, row.banner]));
  if (frame.banner) products.set(frame.banner.product.id, frame.banner);
  const open = data && typeof data === "object" && "stop" in data && data.stop === "product" ? data as PlaceAt<"product"> : null;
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
    const lines = local && open ? hasLines(open.page.lines) : variationsById.has(id);
    if (lines) add("Switch line", railHref(base, "lines"), "variations");
    const variations = compareHref(id, null, local ? route.line : null);
    add("Compare lines", variations, "variations alternatives");
    for (const [tab, title] of Object.entries({
      needs: "Needs you", sources: "Sources", outcomes: "Outcomes", releases: "Releases", features: "Features",
      tasks: "Tasks", runs: "Runs", settings: "Settings", vision: "Product vision", working: "Working", main: "Main",
      dev: "DEV", production: "Production", delivery: "Delivery settings",
      velocity: "Velocity", pace: "Pace", estimate: "Estimate",
    })) add(title, productTab(base, tab));
    for (const [page, title] of Object.entries({
      history: "Activity", changed: "Change details", outside: "From outside",
      leaving: "Work details", cost: banner.record.read_only ? "Bills" : "Record a bill",
    })) add(title, pageUnder(base, page), page);
    add("Report", pageUnder(base, "report"), "copy report");
    add("What could stop work", pageUnder(base, "leaving?work=stops"));
    const configure = pageUnder(base, "configure");
    add("Documents", productTab(configure, "documents"));
    const stands = productTab(configure, "stands");
    add("Standing instructions", stands, "permissions");
    for (const [key, title] of Object.entries({
      feedback: "Overlay feedback", dev: "DEV address", overlay: "Install the Provost Overlay",
      standard: "Pace standard", secrets: "Secrets given",
    })) add(title, stands + "&setting=" + key);
    add("Product agent", productTab(configure, "agent"), "agent profiles model billing");
    add("Run limits", pageUnder(base, "limits"), "edit limits");
    add("Environments", productTab(base, "deploy"), "deploy deployment");
    add("Budget and dates", productTab(configure, "budget"));
    add("Product record", pageUnder(base, "leaving?work=record"));
    add("Cost and limits", productTab(pageUnder(base, "cost"), "comes"));
    add("Budget balances", productTab(pageUnder(base, "cost"), "budgets"));
    add("Deployment machines", productTab(base, "deploy") + "#machines");
    add("Current work", railHref(base, "work"));
    if (banner.needs.thrashing) add("Repeated work", banner.needs.thrashing, "investigate");
    if (banner.needs.to_vet) add("Review Product", banner.needs.to_vet, "confirm planning");
    if (!banner.record.read_only) {
      add("New input", pageUnder(base, "outside?say=new"), "from outside feedback");
      add("New variation", variations, "create line", "variation");
      add(banner.product_cap ? "Change Product budget" : "Set Product budget", productTab(configure, "budget") + "&setting=product");
      add("Add Sources", sourceHref(productTab(base, "sources"), "add"), "note link files");
      if (!local || (route.line === null && frame.in_view?.main !== false)) {
        add("Remote", railHref(base, "remote"), "repository git");
        add("Delete Product", railHref(base, "deletion"), "review deletion", "deletion");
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

type RecordPlace = PlaceAt<"outcome" | "release" | "feature" | "task">;
type RecordChoice = Choice & { record: string };

// The current record is already loaded. Use its permissions and controls immediately,
// even when the read of the rest of this Product is slow or unavailable.
export function currentRecordChoices(data: unknown, route: Route, visit: Visit): RecordChoice[] {
  if (!data || typeof data !== "object" || !("stop" in data) || data.stop !== route.name ||
      !["outcome", "release", "feature", "task"].includes(route.name)) return [];
  const place = data as RecordPlace;
  const product = place.frame.banner?.product;
  if (!product || product.id !== route.product || place.page.thing.id !== route.thing) return [];
  return recordCommands(product, place.frame, place.stop, place.page.thing, route.line, visit, { place, href: railRoot(route.address) });
}

// Retain only labels, links and supported actions from the settings read.
export function recordChoices(data: Configure, line: number | null, visit: Visit): RecordChoice[] {
  const choices: RecordChoice[] = [];
  const instructions = productTab(withLine("/p/" + encodeURIComponent(data.product.id) + "/configure", { v: line }), "stands");
  for (const row of [...(data.stands ?? []), ...(data.lifted ?? [])]) {
    const href = instructions + "&instruction=" + encodeURIComponent(row.id);
    choices.push({ ...link(visit, oneLine(row.text, 90), href, data.product.name + " · " + row.id, "standing instruction " + row.id),
      product: data.product.id, record: row.id });
  }
  for (const kind of ["outcome", "release", "feature", "task"] as const) {
    for (const row of data[`${kind}s`]) {
      choices.push(...recordCommands(data.product, data.frame, kind, row, line, visit));
    }
  }
  return choices;
}

function recordCommands(product: { id: string; name: string }, frame: Frame, kind: RecordPlace["stop"],
  row: OutcomeRow | ReleaseRow | FeatureRow | TaskRow, line: number | null, visit: Visit, current?: { place: RecordPlace; href: string }) {
  const { id, name } = product;
  const base = withLine("/p/" + encodeURIComponent(id), { v: line });
  const active = current?.place;
  const href = current?.href ?? withLine(row.href, { v: line });
  const label = kind[0]!.toUpperCase() + kind.slice(1);
  const detail = name + " · " + row.id;
  const ref = { product: id, record: row.id, local: !!active };
  const choices: RecordChoice[] = [{ ...link(visit, row.name, href, detail, label + " " + row.id), ...ref }];
  const add = (title: string, to: string, alias = "", target?: Target) => {
    choices.push({ ...link(visit, title, to, detail + " · " + row.name, label + " " + alias, target), ...ref });
  };
  add("Runs", productTab(href, "runs"), "view");
  add("Sources", sourceHref(href, "here"));
  add("Activity", pageUnder(base, "history?thing=" + row.id), "history");
  add("Change details", pageUnder(base, "changed?thing=" + row.id));
  if (kind === "outcome" || kind === "feature") {
    add("Compare lines", compareHref(id, row.id, line), "variations");
    const lines = active && "lines" in active.page ? hasLines(active.page.lines) : "variations" in row && row.variations;
    if (lines) add("Switch line", railHref(href, "lines"), "variations");
  }
  if (kind === "outcome" || kind === "release") add("Features", productTab(href, "features"));
  if (kind !== "task") add("Specification", railHref(href, "document"), "document");
  if (kind === "outcome") add("Intent and evidence", railHref(href, "evidence"), "acceptance");
  if (kind === "release") {
    add("Budget and dates", railHref(href, "budget"));
    if (!active || (active.stop === "release" && active.page.velocity)) add("Velocity", railHref(href, "velocity"));
  }
  if (kind === "feature") {
    add("Tasks", productTab(href, "tasks"));
    add("Verification", railHref(href, "checks"), "checks evidence");
    const attempts = active?.stop === "feature" ? active.page.progress?.attempts : "attempts" in row && row.attempts?.month;
    if (attempts) add("Progress", railHref(href, "progress"));
    add("Attempts", railHref(href, "attempts"));
  }
  const locked = frame.banner?.record.read_only;
  const actions = railHref(href, "actions");
  const preview = kind === "feature" || kind === "task";
  if (!locked || preview) add("Record actions", actions);
  if (preview && (frame.dev?.address || frame.in_view?.dev?.his)) add("Show on DEV", actions, "see preview", "dev");
  if (locked || ("state" in row && row.state === "dropped") || ("status" in row && row.status === "dropped")) return choices;
  if ("status" in row && row.status === "parked") add("Restart work", actions, "set building again", "restart");
  add("Add Sources", sourceHref(href, "add"), "note link files");
  if (kind === "outcome") add("Add evidence", railHref(href, "evidence"), "acceptance", "evidence");
  if (kind === "outcome" || kind === "feature") add("New variation", compareHref(id, row.id, line), "create line", "variation");
  add("Change " + label, productTab(pageUnder(base, "configure"), kind + "s") + "&record=" + row.id, "edit");
  const review = deletionReview(id, row.id, line);
  if (review) add("Delete " + label, review, "review deletion");
  const owner = active?.page ?? row;
  const control = "control" in owner ? owner.control : undefined;
  if (control) add(control.paused ? "Start work" : "Pause work", actions, control.paused ? "resume" : "stop", "control");
  if (kind === "feature") add("Add Task", productTab(href, "tasks"), "new", "add");
  if (kind === "outcome" || (kind === "release" && "state" in row && row.state === "open")) add("Add Feature", productTab(href, "features"), "new", "add");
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
