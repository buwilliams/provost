// The contract between the kernel and the HUD, as types, and the two helpers every call goes through.
// No figure is worked out here or anywhere in the HUD: it draws what the kernel gives.

export type Ms = number; // whole milliseconds since 1970-01-01 UTC
export type Day = string; // "YYYY-MM-DD", a calendar day in the kernel's zone
export type Cents = number; // whole US cents
export type Id = string; // "OUT-3", "REL-1", "FEA-12", "TSK-40", ...; a Product's id is a slug

export type Stop = "products" | "product" | "outcome" | "release" | "feature" | "task";

export interface Crumb {
  stop: Stop;
  id: string | null;
  name: string;
  href: string;
}

/** A coding agent as a page names it: the word a setting holds, the name shown, and whether its cost is an estimate (shown as "about"). */
export type Billing = "metered" | "subscription";
export interface AgentShown {
  billing?: Billing;
  name: string;
  shown: string;
  cost_about: boolean;
}

/** A conversation survives its process. One session can have many bounded Runs. */
export interface Session {
  id: string;
  /** The work in view stays separate from the conversation about it. */
  title: string;
  conversation_title?: string;
  unused?: boolean;
  kind: "agent" | "work" | "sources";
  state: "running" | "waiting" | "paused" | "idle" | "ended" | "failed";
  live: boolean;
  product?: string;
  line?: number;
  thing?: string;
  run?: string;
  runs?: string[];
  view_run?: string;
  features?: string[];
  updated_ms: Ms;
  detail?: string;
}

export interface Frame {
  /** The server can host native coding sessions in both HUDs. */
  sessions?: boolean;
  provost: string;
  zone: string;
  now_ms: Ms;
  line: number;
  /** The line of work in view; null at the glance. A variation is in view when it is not null and not `main`. */
  in_view: LineRow | null;
  change: number | null;
  path: Crumb[];
  banner: Banner | null;
  /** Changes at the place in view and below it, on the line in view; null at the glance. */
  changed: FrameChanged | null;
  /** Whether the line's DEV serves the newest commit; null at the glance. */
  dev: Dev | null;
  /** The coding agent of the Product in view; null (or absent, from an older kernel) where no one Product is. */
  agent?: AgentShown | null;
  /** A stand-in agent is playing: nothing is spent, its replies are canned and the costs its runs report are made up. */
  stand_in?: boolean;
  /** The kernel queues and saves chats outside a Product. */
  home_runs?: boolean;
  /** A newer Provost is downloaded, checked and waiting, as "N.N.N": the next start uses it. Absent when none is, which is nearly always. */
  update?: string;
}

/** A thing named and linked: a Product, an Outcome, a Release, a Feature, a Task or an ask. */
export interface ThingLink {
  kind: string;
  id: string;
  name: string;
  href: string;
}

export interface FrameChanged {
  total: number;
  not_seen: number;
  /** "/p/<product>/changed", with "?thing=<id>" below the Product. */
  href: string;
}

/**
 * no_dev: no address is registered for the line. on_dev: DEV answered and serves the landing branch's newest commit.
 * behind: it answered an older commit. not_known: it has not answered yet or could not be reached (`said` holds why).
 */
export interface Dev {
  state: "no_dev" | "on_dev" | "behind" | "not_known";
  address: string | null;
  commit: string | null;
  short: string | null;
  asked_ms: Ms | null;
  said: string | null;
}

export interface Banner {
  /** `halted`: held at his word after a halt of the whole Product, until `resume`. `running`: its unattended runs at work. */
  product: { id: string; name: string; href: string; paused: boolean; halted: boolean; running: number };
  velocity: Velocity;
  pace: Pace;
  estimate: Estimate;
  /** `to_vet`: the page of what Provost made of a Product from a spec or brought in, while that waits for him to vet; it is no ask and is not counted. */
  /** `remote`: the open ask where a Product with no remote has one attached; "Attach a remote" goes straight there. */
  /** `thrashing`: a link to the repeated work evidence, absent when work is converging. */
  needs: { actions?: Assignment[]; open: number; holding: number; href: string; to_vet?: string | null; remote?: string | null; thrashing?: string | null };
  spent: Spent;
  /** The Product's own budget, above its Releases'; absent when it has none. `room_cents`: it less the Product's whole spend. `nearest`: it has less room than the nearest Release's budget, or no open Release has one. */
  product_cap?: { cap_cents: Cents; room_cents: Cents; nearest: boolean } | null;
  /** What the newest landed loop of the line in view cost, as its runs said; null: none has been costed. */
  last_loop_cents?: Cents | null;
  record: RecordState;
  /** Whose figures the banner shows: a Product's variation in view shows its own; an Outcome's or a Feature's shows those of the line it was made from. */
  of_line: { n: number; main: boolean; letter: string | null };
  /** The line in view is a Product's variation that has landed no loop of its own: Velocity, Pace and the estimate say nothing yet. */
  no_figures_yet?: boolean;
  /** Only while what the figures rest on is not vetted by him: why Velocity and Spent carry "~". */
  approx_why?: string;
}

export interface Velocity {
  of: { kind: "product" | "release"; id: string; name: string };
  value: number | null;
  standing: "completion" | "on_plan" | "ahead" | "behind" | "none";
  approx: boolean;
  frozen: boolean;
  time: { value: number; days_gone: number; days_total: number; starts: Day; due: Day } | null;
  cost: { value: number; spent_cents: Cents; spent_at_start_cents: Cents; cap_cents: Cents; approx: boolean } | null;
  scope: { value: number; done: number; of: number };
  quality: {
    value: number;
    measured: boolean;
    correctness: { value: number; passed: number; done: number; measured: boolean };
    speed: { value: number; measured: boolean; kinds: { kind: string; passed: number; of: number; value: number; counted?: boolean }[] };
  };
}

export interface LoopFigure {
  id: Id;
  launched_ms: Ms;
  landed_ms: Ms;
  minutes: number;
  waited_minutes: number;
  gap_minutes?: number;
  gap_estimated?: boolean;
  within: boolean;
  claimed: boolean;
  /** The Feature it was a pass over; null for a loop kept before passes were over Features. */
  feature?: Id | null;
  /** The Tasks this pass made: what it found and did not finish. */
  tasks_made: number;
  /** Change in Tasks made since the previous pass, independent of the evidence against the specification. */
  convergence: number;
}

export interface AttemptCounts { day: number; week: number; month: number }
export interface PassProgress {
  id: Id;
  at_ms: Ms;
  commit: string | null;
  claimed: boolean;
  progress: "improved" | "unchanged" | "regressed" | "unverified";
  text: string;
  remaining: string;
  next: string;
  approach: string;
}
export interface FeatureProgress {
  stage: "tracking" | "investigate" | "change" | "alternatives" | "done" | "dropped";
  reason: string;
  action: string;
  stalled_passes: number;
  last_improved_ms: Ms | null;
  latest: PassProgress | null;
  best: PassProgress | null;
  landed: number;
  attempts: number;
  elapsed_ms: Ms | null;
  cost_cents: Cents | null;
  decisions: number;
  investigated: boolean;
  recovered: boolean;
}
export interface AttemptReview {
  judgment: "continue" | "change" | "ask";
  text: string;
  counts: AttemptCounts;
  tasks_open: number;
  ask: Id | null;
}
export interface PassFigure {
  progress?: PassProgress | null;
  run?: Id | null;
  run_href?: string | null;
  result?: "landed" | "claimed" | "active" | "interrupted" | "unlanded";
  review?: AttemptReview | null;
  id: Id;
  launched_ms: Ms;
  /** null while the pass is open. */
  landed_ms: Ms | null;
  tasks_made: number;
  /** Of those, the ones still open. */
  tasks_open: number;
  /** The open Tasks on the Feature as this pass landed, where the kernel counted them. */
  tasks_left?: number | null;
}

export interface Pace {
  standard_minutes: number;
  label: string;
  last: LoopFigure | null;
  loops: LoopFigure[];
}

export interface Estimate {
  date: Day | null;
  reason: "ok" | "no_rate" | "nothing_left" | "no_dated_release" | "no_figures_yet";
  left: number;
  done_3d: number;
  regressed_3d: number;
  rate_per_day: number;
  due: Day | null;
  needed_per_day: number | null;
}

export interface Spent {
  total_cents: Cents;
  approx: boolean;
  figure_cents: Cents | null;
  figure_as_of_ms: Ms | null;
  estimated_since_cents: Cents;
  hosting_since_cents: Cents;
  nearest_cap: { release: Id; cap_cents: Cents; room_cents: Cents } | null;
}

export interface RecordState {
  state: "stored" | "waiting" | "no_remote" | "cannot_reach" | "remote_moved" | "full" | "not_holder" | "in_doubt";
  pushed_change: number | null;
  pushed_ms: Ms | null;
  waiting: number;
  waiting_since_ms: Ms | null;
  reason: string | null;
  read_only: boolean;
  holder: string;
}

/** A line of work: the main line, or a variation of a Product, an Outcome or a Feature. Named by its number `n`. */
export interface LineRow {
  n: number;
  main: boolean;
  /** "A", "B", ... by thing, in the order started, never reused; null for a line that began as the main line. */
  letter: string | null;
  /** His words that started it, exact. */
  words: string | null;
  state: "live" | "set_aside" | "landed";
  /** The thing it is a variation of; null: it began as the main line. */
  of: ThingLink | null;
  /** The thing's page with this line in view ("/p/lantern/f/FEA-9?v=4"); the main line: no v. */
  href: string;
  /** "/p/<product>/variations", with "?of=<id>" below the Product. */
  compare_href: string;
  made_ms: Ms | null;
  made_from: { line: number; change: number; letter: string | null; main: boolean } | null;
  in_view: boolean;
  /** Unattended runs at work on it. */
  running: number;
  /** Made, waiting for room. */
  waiting_for_room: boolean;
  /** How far behind the line it was made from; null: not behind, or not a variation. */
  behind: { landings: number; since_ms: Ms | null } | null;
  chosen: LineChosen | null;
  set_aside_ms: Ms | null;
  dev: LineDev;
}

/** His choice of a variation: not_landed until agents land it; could_not with `reason` when the landing parked; undoing while a landing is undone. */
export interface LineChosen {
  state: "not_landed" | "could_not" | "landed" | "undoing";
  at_ms: Ms;
  task: Id | null;
  task_href: string | null;
  reason: string | null;
  commit: string | null;
}

/** Where a line's DEV stands. `his`: a variation's DEV, put there and taken off by him alone; false: the main line's own (no_dev, on_dev, behind, not_known only). */
export interface LineDev {
  state: "no_dev" | "not_on_dev" | "putting" | "on_dev" | "behind" | "stopping" | "not_known";
  his: boolean;
  /** Where it is served, once registered. */
  address: string | null;
  /** What he pressed; null prices: "price not known". */
  form: string | null;
  month_cents: Cents | null;
  hour_cents: Cents | null;
  /** putting: when he pressed. on_dev, behind: up since. stopping: since. */
  since_ms: Ms | null;
  /** putting: what is owed, in the kernel's plain words. */
  owed: string | null;
  /** This line's DEV cost counted so far. */
  spent_cents: Cents;
}

/** A line named shortly, in the answers that say which lines an act set aside or took off DEV. */
export interface LineName {
  n: number;
  letter: string | null;
  of: ThingLink | null;
}

export interface DocRef {
  name: string;
  revision: number;
  bytes: number;
  changed_ms: Ms;
}

export interface OutcomeRow {
  control?: ScopeControl;
  id: Id;
  name: string;
  href: string;
  features_done: number;
  features_total: number;
  achieved: boolean;
  test: "passed" | "failed" | "none";
  needs: number;
  /** Variations of it that are live (chosen and not yet landed included), made from the line in view. */
  variations: number;
}

export interface ReleaseRow {
  control?: ScopeControl;
  id: Id;
  name: string;
  href: string;
  state: "open" | "met" | "dropped";
  starts: Day | null;
  due: Day | null;
  met_ms: Ms | null;
  current: boolean;
  features_done: number;
  features_total: number;
  cap_cents: Cents | null;
  spent_cents: Cents | null;
  /** The Product's whole spend, which is what the cap is on (a met Release: as it stood when met); null where it has no cap. */
  spent_whole_cents: Cents | null;
  needs: number;
}

export interface FeatureRow {
  control?: ScopeControl;
  attempts?: AttemptCounts;
  id: Id;
  name: string;
  href: string;
  outcome: Id | null;
  release: Id | null;
  status: "planned" | "building" | "done" | "parked" | "dropped";
  since_ms: Ms;
  check: "passed" | "failed" | "none";
  /** The Tasks still owed on it: each holds its "done". */
  tasks_open: number;
  tasks_done: number;
  tasks_total: number;
  needs: number;
  /** Variations of it that are live (chosen and not yet landed included), made from the line in view. */
  variations: number;
}

export interface TaskRow {
  linked?: ThingLink;
  id: Id;
  name: string;
  href: string;
  role: string | null;
  loop: Id | null;
  state: "ready" | "running" | "finished" | "parked" | "dropped";
  result: string | null;
  landed_ms: Ms | null;
  claimed: boolean;
  /** With a variation in view: the Task was made on that line, since it began. False on the main line and for a Task it began with. */
  own?: boolean;
  /** Still owed: neither finished nor dropped. One of Provost's own jobs is never open so. */
  open: boolean;
}

export interface CheckRow {
  id: Id;
  name: string;
  kind: "full" | "speed" | "acceptance" | "step";
  passed: boolean;
  at_ms: Ms;
  by: string;
  minutes: number | null;
  /** The bar it was recorded against; left out where it named none. */
  bar?: BarName;
}

export interface Link {
  id: Id;
  name: string;
  href: string;
}

export interface TrendPoint {
  at_ms: Ms;
  value: number;
}

export interface ProductsRow {
  outcomes_total?: number;
  outcomes_achieved?: number;
  id: string;
  name: string;
  text: string | null;
  href: string;
  banner: Banner;
  trend: TrendPoint[];
  variations_live: number;
  current_release: ReleaseRow | null;
  /** Its unattended runs at work. */
  running: number;
  /** The changes that reached its work, and how many he has not seen: the same count as the frame's at the Product. */
  changed: FrameChanged;
  /** What Provost is doing with a Product started from a spec or brought in, until he has vetted it; null otherwise. */
  bring: { state: Bring["state"]; since_ms: Ms; href: string } | null;
  /** Where the unattended work of its main line stands: the same value as the Product's own page carries (`page.work`). Left out by a kernel that does not give it yet. */
  work?: Work | null;
  /** Whether it is safe to leave this one: the verdict of its own Leaving page. */
  leaving?: { verdict: LeavingVerdict; unbounded: boolean; thrashing: boolean; href: string };
  /** What needs him here, those that hold work first: the rows of its own list. */
  asks?: AskRow[];
}

export type LeavingVerdict = "nothing_runs" | "runs_within_limits" | "runs_without_limit" | "waits_on_you";

/** A Product in the list that is not found on this machine: its clone is gone, or what is there could not be opened. */
export interface ShutRow {
  id: string;
  name: string;
  remote: string | null;
  missing: boolean;
  reason: string;
}

export interface AgentProfile {
  id: string;
  name: string;
  command: string;
}

export interface AgentProfiles {
  frame: Frame;
  profiles: AgentProfile[];
  default_agent?: { id: string | null; name: string; configured: string; overridden: boolean };
}

export interface ProductsPage {
  source_count?: number;
  /** An older kernel may omit this. An empty list means all profiles were removed. */
  profiles?: AgentProfile[];
  holding: number;
  running: number;
  products: ProductsRow[];
  shut: ShutRow[];
}

export interface Destination {
  configured?: boolean;
  id: string;
  name: string;
  /** Empty follows verified main. A full commit pins this destination. */
  version: string;
  instructions: string;
  status_url: string;
  desired: string | null;
  commit: string | null;
  at_ms: Ms | null;
  healthy: boolean | null;
  note: string | null;
  state: "healthy" | "unconfirmed" | "stale" | "unhealthy" | "behind";
}

export interface Delivery {
  assignees?: Record<string, Assignment["assignee"]>;
  working: string;
  committed: string;
  main: string;
  main_tip: string | null;
  verified_main: string | null;
  automatic: boolean;
  can_promote: boolean;
  reason: string;
  primary: boolean;
  destinations: Destination[];
  dev: string;
  production: string;
  branch: string | null;
  base: string | null;
  tip: string | null;
  base_tip: string | null;
  ahead: number | null;
  behind: number | null;
  last_seen: boolean;
  active: { attempts?: AttemptCounts; id: string; name: string; href: string; runs: string[] }[];
  commits: { commit: string; at_ms: Ms; subject: string }[];
  workspaces: {
    branch: string | null;
    head: string | null;
    path: string;
    run: string | null;
    modified: number;
    untracked: number;
    unpushed: number | null;
    unmerged: { name: string; tip: string }[];
  }[];
  dev_version: Dev;
  not_on_dev: number | null;
  production_check: { standing: BarMark; commit: string | null; at_ms: Ms | null };
  compare_url: string | null;
  changes_href: string;
}

export interface ScopeControl {
  /** Explicit pause at this level. An inherited pause survives a local Start. */
  paused: boolean;
  inherited: string | null;
}

export interface ProductPage {
  source_count?: number;
  recovery?: { investigated: number; recovered: number; rate: number | null };
  completions?: {
    outcomes_24h: number; outcomes_7d: number;
    features_24h: number; features_7d: number;
    releases_24h: number; releases_7d: number;
    tasks_1h: number; tasks_24h: number;
  };
  control?: ScopeControl;
  thing: { id: string; name: string; text: string | null; remote: string | null; main_branch: string };
  lines: LineRow[];
  outcomes: OutcomeRow[];
  releases: ReleaseRow[];
  features: FeatureRow[];
  doc: DocRef | null;
  work: Work;
  /** Owner's view of this line. Absent on older kernels. */
  delivery?: Delivery;
  /** The line in view: every run not ended, then the 5 newest ended. */
  runs: RunRow[];
  /** A Product started from a spec or brought in: what Provost studied and made of it; null for any other. */
  bring: Bring | null;
  /** Where the three bars stand, what DEV serves and the machines: only when the read asked for it (`deploy=true`), which the Deploy tab does. */
  deploy?: Deploy;
}

// ---- the three bars of quality, and the Deploy tab (items 264, 266, 267) ----

/** MAIN: may it join the line. DEV: may it be put where he looks at it. PROD: may it be released. */
export type BarName = "main" | "dev" | "prod";

/** Where a bar stands: what the newest checks the agents recorded against it found. `none`: no check names it. */
export type BarMark = "pass" | "red" | "none";

/** One check a bar stands on. `met`: it ran every step and nothing failed or went unmeasured. */
export interface BarCheck {
  id: Id;
  name: string;
  kind: CheckRow["kind"];
  speed_kind: string | null;
  outcome: Id | null;
  complete: boolean;
  met: boolean;
  passed: number;
  failed: number;
  not_measured: number;
  minutes: number | null;
  by: string;
  at_ms: Ms;
}

export interface DeployBar {
  bar: BarName;
  /** The bar's question, the same for every Product. */
  question: string;
  /** What it asks and what a red costs: Provost's default, or the Product's own words (`own`, with `red` empty). */
  asks: string;
  red: string;
  own: boolean;
  standing: BarMark;
  /** The commit the standing is of; null where no check named one. */
  commit: string | null;
  short: string | null;
  at_ms: Ms | null;
  /** The checks it stands on, newest first. */
  checks: BarCheck[];
  /** The pass it stands on: the one MAIN was asked of; at DEV and PROD the one that landed the commit, so the commit can be said by its Feature. */
  pass?: DeployPass | null;
  /** Passes landed on the line after that pass, not asked yet; null where no pass is known for it. */
  since: number | null;
}

/** A landed pass as the Deploy tab names it: its Feature, its commit, when it landed, and how many of its checks named no bar. */
export interface DeployPass {
  loop: Id;
  feature: Id | null;
  name: string | null;
  commit: string | null;
  short: string | null;
  at_ms: Ms;
  no_bar?: number;
}

/** `place?product=P&deploy=true` adds this as `page.deploy`: the bars of the line in view. Provost judges nothing in it. */
export interface Deploy {
  line: { n: number; main: boolean; branch: string | null; apart_from: string | null };
  /** Always the three, in the order MAIN, DEV, PROD. */
  bars: DeployBar[];
  /** The newest pass landed on the line itself. Null: nothing has landed on it. */
  landed: DeployPass | null;
  /** What is coming up at MAIN: each pass at work that MAIN has been asked of and that has not landed. */
  coming?: { loop: Id; feature: Id | null; name: string | null; standing: BarMark; checks: BarCheck[] }[];
  /** How many of the line's own checks name no bar: they are on no bar. */
  no_bar?: number;
  /**
   * What the line's DEV serves; null: no DEV address is recorded. `since_ms`: since when it serves that commit.
   * `pass`: the pass that landed that commit. `asked`: whether it is the commit the DEV bar stands on; null: not known.
   */
  dev: (Dev & { since_ms: Ms | null; pass?: DeployPass | null; asked?: boolean | null }) | null;
  /** How many commits of the line DEV does not serve; null: git cannot say, or DEV is silent. */
  not_on_dev: { commits: number } | null;
  /** Each live variation of the Product: its own three marks. */
  marks: { line: number; main: BarMark; dev: BarMark; prod: BarMark }[];
  machines: ProductMachine[];
}

/** Older kernels give just the check row on the Outcome page. */
export interface AcceptanceCheck extends CheckRow {
  complete?: boolean;
  passed_count?: number;
  failed_count?: number;
  not_measured?: number;
  run?: Id;
  commit?: string;
}

export interface OutcomePage {
  source_count?: number;
  control?: ScopeControl;
  intent?: string | null;
  acceptance?: AcceptanceCheck | null;
  thing: OutcomeRow;
  lines: LineRow[];
  features: FeatureRow[];
  doc: DocRef | null;
}

export interface ReleasePage {
  source_count?: number;
  control?: ScopeControl;
  thing: ReleaseRow;
  open_reason?: string | null;
  /** The Release's own Velocity, term by term. The banner carries the Product's on every page. */
  velocity?: Velocity;
  features: FeatureRow[];
  doc: DocRef | null;
}

export interface FeaturePage {
  source_count?: number;
  progress?: FeatureProgress;
  control?: ScopeControl;
  thing: FeatureRow;
  outcome: Link | null;
  release: Link | null;
  lines: LineRow[];
  tasks: TaskRow[];
  /** The passes over it, oldest first, each with the Tasks it made. */
  passes: PassFigure[];
  checks: CheckRow[];
  doc: DocRef | null;
  /** The runs not ended that have a pass open over it: who is at work on it. */
  runs: RunRow[];
}

export interface TaskPage {
  source_count?: number;
  thing: TaskRow & { text: string | null };
  features: Link[];
  feature: Id | null;
  loop: LoopFigure | { id: Id; launched_ms: Ms; landed_ms: null } | null;
  siblings: TaskRow[];
}

/**
 * The lines of work on these pages, in order: first the base line (the Product-level line the thing is seen on:
 * the main line, or the Product's variation in view), then every variation of that thing made from it, by n,
 * set-aside and landed ones too. With no variation `lines` has one row.
 */
export type Place =
  | { frame: Frame; stop: "products"; page: ProductsPage }
  | { frame: Frame; stop: "product"; page: ProductPage }
  | { frame: Frame; stop: "outcome"; page: OutcomePage }
  | { frame: Frame; stop: "release"; page: ReleasePage }
  | { frame: Frame; stop: "feature"; page: FeaturePage }
  | { frame: Frame; stop: "task"; page: TaskPage };

export type PlaceAt<S extends Stop> = Extract<Place, { stop: S }>;

// ---- variations: checking them side by side ----

/** GET /api/place with `compare=true` (no `thing`, or an Outcome's or a Feature's id): today's Place with `compare` beside `page`. */
export type Compared = Extract<Place, { stop: "product" | "outcome" | "feature" }> & { compare: Compare };

/** The lines of one thing as columns, with the same rows in the same order. */
export interface Compare {
  of: ThingLink;
  level: "product" | "outcome" | "feature";
  /** Exactly page.lines, same order: the base line first. */
  columns: CompareColumn[];
  /** Things lower down that have variations; href is their compare page; [] at a Feature. */
  below: { thing: ThingLink; variations: number; on_dev: number; href: string }[];
}

/** Where a line stands, in its level's own figures. A Product's value null, last null, date null: "no figures yet". */
export type CompareStanding =
  | { level: "product"; velocity: Velocity; pace: Pace; estimate: Estimate }
  | { level: "outcome"; features_done: number; features_total: number; achieved: boolean; test: "passed" | "failed" | "none" }
  | { level: "feature"; status: FeatureRow["status"] | null; tasks_done: number; tasks_total: number; tasks_own: number; tasks_open: number; check: "passed" | "failed" | "none" };

/** One line's column: what it tries, where it stands, what differs, on DEV, choose. */
export interface CompareColumn {
  line: LineRow;
  /** His words; null for the base line ("The line of work as it stands."). */
  tries: string | null;
  standing: CompareStanding;
  /** Null for the base line. `commits`: on its branch and not on the base's; null: not known yet. */
  differs: { commits: number | null; documents: string[]; things: ThingLink[] } | null;
  can_choose: boolean;
  can_undo: boolean;
  can_bring_back: boolean;
  can_delete: boolean;
}

// ---- variations: starting, setting aside, bringing back, deleting, choosing, and his control of their DEVs ----

/** POST /api/make, a variation: from his words alone. `of`: an Outcome or a Feature; none: the Product. `line`: the Product-level line in view it is made from; none: the main line. */
export interface MakeVariation {
  kind: "variation";
  product: string;
  of?: Id;
  words: string;
  line?: number;
}

/** Its answer. It deploys nothing: thing.dev.state is "not_on_dev". `id` is String(n). */
export interface MadeVariation {
  kind: "variation";
  id: string;
  thing: LineRow;
  say: Id;
  change: number;
}

/** POST /api/drop, a variation: it is set aside and kept, with the lines made from it. */
export interface DropVariation {
  product: string;
  variation: number;
}

export interface DroppedVariation {
  change: number;
  line: LineRow;
  set_aside: LineName[];
  came_off_dev: LineName[];
}

/** POST /api/change, bringing a set-aside variation back: it reads not_on_dev. */
export interface BringBackVariation {
  product: string;
  variation: number;
  state: "live";
}

export interface BroughtBackVariation {
  change: number;
  line: LineRow;
}

/** POST /api/delete, a variation: the one act that cannot be taken back; `name` is its letter, typed. */
export interface DeleteVariation {
  product: string;
  variation: number;
  name: string;
}

export interface DeletedVariation {
  product: string;
  variation: number;
  deleted: true;
  branch: "removed" | "not_there" | "could_not";
  said: string;
}

/** POST /api/main, his alone: choose a variation; `preview` writes nothing; `back` is the page's "Undo". */
export interface MainBody {
  product: string;
  variation: number;
  preview?: true;
  back?: true;
}

/** What choosing would do, before he presses. `landings_not_in_it`: at the Product's level, what the main line landed since it was made. */
export interface MainPreview {
  preview: true;
  line: LineRow;
  level: "product" | "outcome" | "feature";
  /** True at the Product's level. */
  at_once: boolean;
  landings_not_in_it: number | null;
  sets_aside: LineName[];
  comes_off_dev: LineName[];
  dev: "keeps_its_dev" | "main_dev_shows_earlier_line" | "no_dev" | "unchanged";
  /** At the Product's level, where the chosen line keeps a DEV he put it on: the size and price he pressed, and the kernel's fixed words on what becomes of its cost. */
  its_dev?: { form: string | null; month_cents: Cents | null; hour_cents: Cents | null; note: string } | null;
  /** The room under the Product's nearest cap, as `dev` shows it. */
  /** `own`: the cap is the Product's own budget, and `release` holds the Product's name. */
  room?: { cap: { release: Id; cap_cents: Cents; room_cents: Cents; own?: boolean } | null; enough: boolean };
}

/** He chose. `task`: the landing Task, on the line it was made from; null at the Product's level. */
export interface MainChosen {
  change: number;
  line: LineRow;
  level: "product" | "outcome" | "feature";
  at_once: boolean;
  set_aside: LineName[];
  came_off_dev: LineName[];
  task: { id: Id; href: string } | null;
}

/** He took the choice back. `task`: the Task that undoes a landing, where it had landed. */
export interface MainBack {
  change: number;
  line: LineRow;
  brought_back: LineName[];
  task: { id: Id; href: string } | null;
}

/** A size a variation's DEV can be put up in. Every price is drawn with "~". */
export interface DevForm {
  name: string;
  text: string | null;
  month_cents: Cents | null;
  hour_cents: Cents | null;
  leaves_out: string | null;
  source: string | null;
  as_of: Day | null;
}

/** POST /api/dev, his alone: see the sizes and the room first; put it on DEV; stop it or take it off. */
export type DevBody =
  | { product: string; variation: number; preview: true }
  | { product: string; variation: number; form?: string }
  | { product: string; variation: number; off: true };

/** What putting it on DEV would cost, before he presses. `forms` []: "price not known", still his to press. */
export interface DevPreview {
  preview: true;
  line: LineRow;
  forms: DevForm[];
  /** `own`: the cap is the Product's own budget, and `release` holds the Product's name. */
  room: { cap: { release: Id; cap_cents: Cents; room_cents: Cents; own?: boolean } | null; enough: boolean };
  last_loop_cents: Cents | null;
  refused: { reason: "no_room" | "set_aside" | "main_line"; message: string } | null;
  /** The kernel's fixed words: recorded by the agents on that date; the host's bill is the truth. */
  note: string;
}

/** After his press or his stop: the line as it reads now. */
export interface DevChanged {
  change: number;
  line: LineRow;
}

// ---- runs ----

/** conversation: a turn of Provost's judgement on his words. */
export type RunKind = "worker" | "coordinating" | "conversation" | "study" | "formalize";
/** The kernel supplies the state separately from the reason and any live warning. */
export type RunState = "waiting" | "running" | "paused" | "finished" | "stopped" | "failed";
export type WaitingFor = "room" | "spacing" | "pause" | "halt" | "stretch_limit" | "product_cap" | "due" | "record" | "disk" | "machine" | "first_build" | "subscription";
export type RunHow =
  | "finished"
  | "parked"
  | "said_nothing"
  | "turn"
  | "crashed"
  | "would_not_start"
  | "halted"
  | "dollar_cap"
  | "time_cap"
  | "stalled"
  | "machine_lost"
  | "not_signed_in";
export type TurnState = "waiting" | "nothing_ready" | "needs_him" | "held";

/** A machine runs work on; id "here" is the kernel's own. */
export interface MachineRef {
  id: string;
  name: string;
  here: boolean;
}

export interface RunRow {
  /** Excerpt of the request on the owner's conversation history screen. */
  prompt?: string;
  report?: string;
  id: Id;
  product: { id: string; name: string; href: string };
  /** "/p/<product>/run/RUN-12". */
  href: string;
  kind: RunKind;
  line: number;
  /** One of Provost's own jobs it works: a landing, its undoing, a DEV put up or taken down. */
  task: Link | null;
  /** The Features a coordinating session has an open pass over: who works what. Left out where there are none. */
  features?: Link[];
  /** The record in view when the Run began. */
  at: Link | null;
  role: string | null;
  machine: MachineRef;
  state: RunState;
  warning?: "stalled" | "not_heard";
  /** Why the Run is waiting or paused. */
  waiting_for: WaitingFor | null;
  /** The limit it waits on, where that is one with a number: "4 starts a minute", "2 runs at once". */
  waiting_limit?: string | null;
  made_ms: Ms;
  started_ms: Ms | null;
  ended_ms: Ms | null;
  /** Its newest stream event, by the kernel's clock. */
  last_heard_ms: Ms | null;
  /** The command in flight now: one line of text an agent wrote. */
  in_flight: string | null;
  attempts: number;
  /** A coordinating turn: what woke it. */
  woke: string | null;
  /** `at_its_limit`: the tool said the limit of his plan's use is reached (stored with how "not_signed_in"). */
  end: { how: RunHow; turn: TurnState | null; note: string | null; at_its_limit?: boolean } | null;
  /** The coding agent it runs on. Absent from an older kernel. */
  agent?: AgentShown;
  /** The tool's own version, where its stream names one. */
  tool_version?: string | null;
  cost_cents: Cents | null;
  cost_counted: boolean;
  paid_by: "sign_in" | "api_key" | "subscription";
  /** The model the agent tool said it runs on; null until the tool has started. */
  model?: string | null;
  session: string;
  can: { halt: boolean };
}

export type MachineState = "heard" | "not_heard" | "lost" | "never" | "refused_version" | "ended";

export interface Work {
  /** A single sentence and the relevant next action for the Product Overview. */
  overview?: { text: string; action: "pause" | "resume" | "budget" | "limit" | "due" | "needs" | null };
  subscription_wait?: string;
  running: number;
  waiting: number;
  hold: "none" | "paused" | "halted";
  hold_since_ms: Ms | null;
  /** The halt is the one the Product was made with: no work has started on it yet. */
  hold_from_start: boolean;
  coordinating: {
    at_work: Id | null;
    last: { run: Id; turn: TurnState | null; how: RunHow; note: string | null; ended_ms: Ms } | null;
    wake_at_ms: Ms | null;
    wake_reason: string | null;
  };
  /** What the line owes with no session at work: Provost starts the next session itself, with no press of his. */
  /** `ready`: Features planned or building that nothing holds. `his`: Features an ask of his holds. `stopped`: Features whose Release has reached its due date. */
  owed: { ready: number; his: number; stopped: number; idle_sessions: number; last_end_ms: Ms | null };
  /** When the next session is started, where the last ones settled nothing (the wait doubles): the one brake. */
  again_at_ms: Ms | null;
  machine: MachineRef & { state: MachineState };
  /** No Feature is planned or building: a wake would find nothing. */
  nothing_left: boolean;
  /** Features an agent parked with no question for him: nothing starts them again by itself. The count, and the newest few. */
  parked_features: number;
  parked: Link[];
  /** Features that are not done. */
  features_left: number;
  /** What stops the line's work now: the nearest budget (with its Release), his limit for the stretch, or a Release's due date is reached. */
  /** `product`: the budget reached is the Product's own; `release` is then null. */
  short: { what: "stretch_limit" | "product_cap" | "due"; release: Link | null; product?: Link | null } | null;
  /** The line's landed work is not on the remote, and Provost's own push of its branch failed: git's reason. Nothing waits on it. */
  not_pushed: { pass: Id; commit: string; branch: string; reason: string; since_ms: Ms } | null;
}

export interface MachineRow extends MachineRef {
  state: MachineState;
  heard_ms: Ms | null;
  version: string | null;
  free_memory_mb: number | null;
  free_disk_mb: number | null;
  unpushed_commits: number | null;
  running: number;
  waiting: number;
  limits: { runs_at_once: number; memory_floor_mb: number; disk_floor_mb: number; lost_minutes: number };
  lines: { product: string; product_name: string; line: number; href: string }[];
  /** Null for "here". */
  token: TokenRow | null;
  /** Null for "here"; else text with the literal `<the token>` where the secret goes. */
  start_command: string | null;
}

/** One event of a run's kept stream. `text` is plain text an agent or its tool wrote; `cut` says it was longer. */
export interface RunEvent {
  seq: number;
  at_ms: Ms;
  runner_ms: Ms | null;
  /** "provost": a command of Provost's the run called, with its result. */
  kind: "start" | "says" | "command" | "result" | "provost" | "error" | "end" | "other";
  tool: string | null;
  text: string;
  seconds: number | null;
  ok: boolean | null;
  cut: boolean;
}

export interface CommitRow {
  commit: string;
  short: string;
  subject: string;
  at_ms: Ms;
  run: Id | null;
  branch: string;
  pushed: boolean;
  on_main: boolean;
  files: number;
  added: number;
  removed: number;
}

export interface DevServes {
  commit: string;
  at_ms: Ms;
  claimed: boolean;
  same_as_main: boolean | null;
}

/** GET /api/runs */
export interface Runs {
  frame: Frame;
  runs: RunRow[];
  more: boolean;
}

export interface AgentPackage {
  sent_ms: Ms;
  bytes: number;
  text: string;
  made_of: {
    task: Id | null;
    docs: { name: string; revision: number; bytes: number; whole: boolean }[];
    words: { id: string; text: string }[];
    on_dev: boolean;
  };
}

/** GET /api/run: one run and its technical detail. `events` are those with seq > after, oldest first. */
export interface RunRead {
  work?: FeatureRow[];
  /** The original message and its recorded replies on a conversation Run. */
  conversation?: SayRow;
  frame: Frame;
  run: RunRow;
  package: AgentPackage | null;
  events: RunEvent[];
  events_total: number;
  events_more: boolean;
  commits: CommitRow[];
  checks: CheckRow[];
  dev: DevServes | null;
  /** Only when `commit` was asked: the patch as plain text. */
  diff: { commit: string; text: string; cut: boolean } | null;
}

/** GET /api/machines */
export interface Machines {
  machines: MachineRow[];
}

export interface LeavingStop {
  what: "pause" | "halt" | "stretch_limit" | "product_cap" | "due" | "paused_by_agents" | "nothing_left" | "waits_on_you" | "record_full" | "disk" | "machine_lost" | "machine_not_heard";
  holds_now: boolean;
  room_cents: Cents | null;
  at_ms: Ms | null;
}

/** GET /api/leaving: what will go on without him and what will stop. The limits page reads this same address. */
export interface Leaving {
  frame: Frame;
  verdict: LeavingVerdict;
  work: Work;
  goes_on: RunRow[];
  ready: Link[];
  stops: LeavingStop[];
  rate: { cents_per_hour: number | null; from_ms: Ms | null; to_ms: Ms | null; runs: number };
  /** Whether the agents are thrashing: the Features whose passes keep making Tasks or leave as many open as before (each with the Tasks its passes made and, where counted, left open, oldest first), and sessions that settled nothing. */
  thrashing: { label: string; features: { feature: Link; passes: number[]; left?: number[]; open_tasks: number; reason?: string; action?: string }[]; open_tasks: number; idle_sessions: number; problem: boolean };
  room: { nearest_cap: Spent["nearest_cap"] };
  limits: {
    stretch: { cents: Cents; set_ms: Ms; spent_since_cents: Cents; room_cents: Cents } | null;
    run: { stall_minutes: number };
    starts_per_minute: number;
    caps: { release: Id; name: string; cap_cents: Cents; room_cents: Cents; nearest: boolean }[];
  };
  machines: MachineRow[];
  record: RecordState;
  devs_up: number;
  /** No cap on an open Release and no limit for this stretch: nothing bounds what the work may spend. */
  unbounded?: boolean;
  /** The Product's own machines recorded as up: they cost while they stand, with or without a run. */
  machines_up?: string[];
}

/** POST /api/halt: one run | everything under a thing | everything of a Product (then held until resume) | everything. */
export type HaltBody = { product: string; run: Id } | { product: string; under: Id } | { product: string } | Record<string, never>;
export interface Halted {
  halted: Id[];
  /** The Features an agent was at under the thing halted: parked, and his to set building again. */
  parked?: Id[];
  held: boolean;
  devs_left_up: number;
}

/** POST /api/limit */
export type LimitBody =
  | { product: string; cents: Cents }
  | { product: string; lift: true }
  | { product: string; stall_minutes: number }
  | { machine: string; runs_at_once?: number; memory_floor_mb?: number; disk_floor_mb?: number; lost_minutes?: number };

/** POST /api/move: a whole line of work to another machine. */
export interface MoveBody {
  product: string;
  line: number;
  machine: string;
}

export interface AskRow {
  attempt_review?: AttemptReview;
  id: Id;
  /** "dismissed": he said it does not need him (item 275); it is kept, last in the list, and can be brought back. */
  state: "open" | "parked" | "decided" | "lapsed" | "dismissed";
  holds: boolean;
  /** Among them since variations and bringing in: "remote", "landing", "dev_stop", "dev_cap", "deploy_unasked"; since the last pass: "machine_cap", "no_cap", "agent tool not signed in". */
  kind: string;
  question: string;
  default: string | null;
  means: string | null;
  ran_on_default: boolean;
  line: number;
  raised_ms: Ms;
  raised_by: string;
  thing: { kind: string; id: string; name: string; href: string } | null;
  /** "/p/<product>/needs/<id>" */
  href: string;
  his_alone: boolean;
  answer: string | null;
  decided_ms: Ms | null;
  /** The standing answer that settled it. */
  settled_by: Id | null;
  vetted_ms: Ms | null;
  /** What answers it besides words. */
  gives: "figure" | "date" | "secret" | null;
  secret_name: string | null;
}

/** GET /api/needs; `detail` only when `ask` was given. */
export interface Assignment {
  run?: {id: string; href: string};
  key: string;
  scope: string;
  links: ThingLink[];
  action: string;
  assignee: "user" | "provost" | "agent";
  state: string;
  href: string;
}
export interface Needs {
  assignments?: Assignment[];
  frame: Frame;
  /** Current evidence for the repeated work warning on this line. */
  thrashing?: {
    problem: boolean;
    reason: string;
    cause: string | null;
    idle_sessions: number;
    idle_runs: { id: Id; href: string; at_ms: Ms; result?: string | null }[];
    features: {
      feature: Link;
      reason?: string;
      action?: string;
      open_tasks: number;
      recent: { id: Id; run: Pick<Link, "id" | "href"> | null; at_ms: Ms; made: number; left: number | null }[];
    }[];
  };
  /** Open and holding first, then open, then parked; newest first within each. */
  asks: AskRow[];
  vet: {
    /** Choices that ran on a default and he has not vetted; never counted in the banner. */
    defaults: AskRow[];
    changes: { not_seen: number; not_vetted: number; href: string };
    /** Variations "ready for you to check"; href is line.compare_href; never counted in the banner. */
    variations: { line: LineRow; thing: ThingLink; href: string; ready_ms: Ms }[];
    /** What Provost made of a Product from a spec or brought in, awaiting his vetting. */
    brought: { state: "to_vet"; href: string; since_ms: Ms } | null;
  };
  detail?: NeedDetail;
}

export interface NeedDetail {
  ask: AskRow;
  raised: { by: string; at_ms: Ms; run_href: string | null };
  touches: ThingLink[];
  says: SayRow[];
}

/** POST /api/decide: one of answer / keep_default; always: also a standing answer for that kind of ask. */
export interface DecideBody {
  product: string;
  ask: Id;
  answer?: string;
  keep_default?: boolean;
  always?: boolean;
}
export interface Decided {
  kind: "ask";
  id: Id;
  thing: AskRow;
  standing?: StandingRow;
  change: number;
}

/** POST /api/park; back: a parked one is opened again. */
export interface ParkBody {
  product: string;
  ask: Id;
  back?: boolean;
}
export interface Parked {
  kind: "ask";
  id: Id;
  thing: AskRow;
  change: number;
}

// ---- speaking: his words, Provost's replies, what stands ----

/** What he pointed at on a screen of DEV. */
export interface Pointed {
  screen: string;
  mark: string | null;
  label: string | null;
  text: string | null;
  path: string | null;
}

/** POST /api/say */
export interface SayBody {
  product: Id;
  /** Delivery context for a Product turn. An empty object denotes the list. */
  delivery?: Partial<Pick<Destination, "id" | "name" | "instructions" | "version" | "status_url">>;
  /** Context for questions about repeated work or one specific Run. */
  thrashing?: true;
  view_run?: Id;
  /** Kept exactly, line breaks kept. */
  text: string;
  /** The level; none: the Product. */
  about?: Id;
  /** The thing of the page he is at; none: `about`. */
  at?: Id;
  line?: number;
  /** The row of the list he has open. */
  ask?: Id;
  pointed?: Pointed;
  outside?: boolean;
  /** A text file given with the words: its own name (no folder) and its text, whole. Both or neither. */
  file_name?: string;
  file_text?: string;
}
export interface Said {
  kind: "say";
  id: Id;
  thing: SayRow;
  change: number;
}

export type TurnOfSay = "none" | "waiting" | "working" | "answered" | "failed";

export interface SayRow {
  id: Id;
  focus?: string;
  line: number;
  text: string;
  said_ms: Ms;
  from: "hud" | "window";
  level: ThingLink;
  at: ThingLink | null;
  ask: Id | null;
  pointed: Pointed | null;
  outside: boolean;
  taken_back_ms: Ms | null;
  /** state none: the program answered itself. href: the run's page. */
  turn: { state: TurnOfSay; run: Id | null; href: string | null };
  replies: ReplyRow[];
  /** A file he gave with these words, kept whole as the document `name`. */
  file?: { name: string; bytes: number; revision: number } | null;
}

export type Intervention = "correction" | "change" | "redirection" | "standing" | "answer" | "outside" | "question" | "none";

export interface ReplyRow {
  id: Id;
  at_ms: Ms;
  by: "provost" | "program";
  text: string;
  will: string | null;
  intervention: Intervention;
  placed: ThingLink | null;
  did: DidRow[];
  offers: Offer[];
  can_take_back: boolean;
}

/** A row Provost changed on his words. */
export interface DidRow {
  change: number;
  command: string;
  thing: ThingLink | null;
  field: string | null;
  from: string | null;
  to: string | null;
}

/**
 * Something that is his alone: his press sends POST /api/<command> with `input` exactly.
 * But command "dev" with input { product, variation }: the button opens the confirm (line.href with put=<n>) and never posts.
 */
export interface Offer {
  label: string;
  command: string;
  input: Record<string, unknown>;
  spends: boolean;
}

/** GET /api/conversation: oldest first. */
export interface Conversation {
  frame: Frame;
  about: ThingLink | null;
  says: SayRow[];
  more: boolean;
}

/** POST /api/take/back */
export interface TakeBackBody {
  product: string;
  say: Id;
}
export interface TakenBack {
  kind: "say";
  id: Id;
  thing: SayRow;
  put_back: DidRow[];
  left: { thing: ThingLink | null; why: string }[];
  change: number;
}

export interface StandingRow {
  id: Id;
  kind: "how" | "product" | "answer";
  text: string;
  state: "stands" | "in_spec" | "lifted";
  thing: ThingLink;
  ask_kind: string | null;
  /** The words of his that made it. */
  words: { say: Id | null; text: string; said_ms: Ms } | null;
  made_ms: Ms;
  changed_ms: Ms | null;
  doc: { name: string; revision: number } | null;
}

/** POST /api/standing. id and text: its words change. id and lift: lifted. No id and text: a new one. */
export interface StandingBody {
  product: string;
  id?: Id;
  text?: string;
  lift?: boolean;
  thing?: Id;
  kind?: StandingRow["kind"];
}
export interface Stood {
  kind: "standing";
  id: Id;
  thing: StandingRow;
  change: number;
}

// ---- what changed, seen and vetted ----

export interface ChangeRow {
  /** "c-<12 hex>": a commit on the landing branch. "d-<entry n>": a document. "e-<entry n>": a thing made, moved, dropped, renamed, or a date or cap changed. */
  id: string;
  kind: "commit" | "document" | "thing";
  at_ms: Ms;
  /** A commit's subject; a document's name; a thing's name. Text an agent may have written. */
  title: string;
  by: string;
  run: Id | null;
  run_href: string | null;
  features: ThingLink[];
  tasks: ThingLink[];
  thing: ThingLink | null;
  commit: { name: string; short: string } | null;
  doc: { name: string; revision: number } | null;
  moved: { field: string; from: string | null; to: string | null }[];
  /** Null unless a commit. */
  dev: "on_dev" | "not_on_dev" | "no_dev" | "not_known" | null;
  seen_ms: Ms | null;
  vetted_ms: Ms | null;
  has_difference: boolean;
  /** "/p/<product>/changed?change=<id>" */
  href: string;
  /** On a "thing" row made by an act on a line, and on the commit that landed a variation ("landed"); null otherwise. */
  variation: { n: number; letter: string | null; act: "started" | "chosen" | "landed" | "set_aside" | "brought_back" | "dev_asked" | "dev_off" | "deleted" } | null;
}

export interface ChangeCounts {
  total: number;
  not_seen: number;
  not_vetted: number;
}

/** A commit's patch, or git's difference of a document between two revisions, as plain text; none: a plain sentence in `text`. */
export interface Difference {
  change: string;
  kind: "patch" | "document" | "none";
  text: string;
  cut: boolean;
}

/** GET /api/changed: both groups always present, newest first. `difference` only when `change` was given. */
export interface Changed {
  frame: Frame;
  line: number;
  counts: ChangeCounts;
  dev: Dev;
  groups: [{ key: "product"; changes: ChangeRow[] }, { key: "management"; changes: ChangeRow[] }];
  difference?: Difference;
}

/** POST /api/vetted: exactly one of change / ask. */
export interface VettedBody {
  product: string;
  line?: number;
  change?: string;
  ask?: Id;
  undo?: boolean;
}
/** POST /api/seen: with neither change nor thing, everything on that line up to now. */
export interface SeenBody {
  product: string;
  line?: number;
  change?: string;
  thing?: Id;
}
export interface Marked {
  marked: string[];
  counts: ChangeCounts;
  change: number;
}

// ---- making and configuring ----

/** POST /api/make for what is below a Product. With `words` the name may be left out: it is the first line of his words. */
export interface MakeBelow {
  paused?: true;
  line?: number;
  kind: "outcome" | "release" | "feature" | "task";
  product: string;
  name?: string;
  words?: string;
  text?: string;
  outcome?: Id;
  release?: Id;
  starts?: Day;
  due?: Day;
  cap_cents?: Cents;
  features?: Id[];
  loop?: Id;
  role?: string;
  cause?: string;
}
export interface MadeBelow {
  kind: string;
  id: Id;
  thing: unknown;
  say: Id | null;
  change: number;
}

/** POST /api/change. dev_address, dev_commit_at: only for the Product's own id. */
export type FeedbackPolicy = "collect" | "analyze" | "build";

export interface ChangeBody {
  feedback?: FeedbackPolicy;
  product: string;
  thing: Id;
  name?: string;
  text?: string;
  starts?: Day;
  due?: Day;
  cap_cents?: Cents;
  state?: string;
  role?: string;
  main_branch?: string;
  loop_label?: string;
  dev_address?: string;
  dev_commit_at?: string;
  /** Only for the Product's own id: the coding agent its sessions run on, by its name in Provost's list, and the command it is started by. */
  agent_profile?: string;
  agent?: string;
  agent_model?: string;
  billing?: Billing;
  agent_command?: string;
  clear?: string[];
  rev?: number;
  cause?: string;
}

type WithRev<T> = T & { rev: number };

/** The coding agent a Product's next session starts on. */
export interface AgentConfigured extends AgentShown {
  /** The command it is started by, as it will be run. */
  command: string;
  /** He set no tool: this is Provost's default. */
  default: boolean;
  /** He set no command: this is the tool's own. */
  command_default: boolean;
  /** What differs for a Product on this tool, each a line; none: nothing does. */
  differs: string[];
}

/** One coding agent he may choose. */
export interface AgentChoice extends AgentShown {
  default_billing?: Billing;
  subscription_notes?: string[];
  /** The command it is started by where he sets none. */
  command: string;
  /** The rules files in a repository it loads by itself. */
  loads: string[];
  differs: string[];
}

/** GET /api/configure */
export interface Configure {
  frame: Frame;
  /** `agent`, `agent_command`: as he set them; null where he set none. */
  product: { id: string; name: string; text: string | null; remote: string | null; main_branch: string; agent?: string | null; agent_command?: string | null; agent_model?: string | null; billing?: Billing; feedback?: FeedbackPolicy; rev: number };
  /** The coding agent the next session starts on, and the ones he may choose, Provost's default first. Absent from an older kernel. */
  agent?: AgentConfigured;
  /** The saved command that matches this Product's settings, if any. Missing on older kernels. */
  agent_profile?: string | null;
  profiles?: AgentProfile[];
  agents?: AgentChoice[];
  budget: { cap_cents: Cents | null; capped: Id[]; spent: Spent; starts: Day | null; due: Day | null };
  releases: WithRev<ReleaseRow>[];
  outcomes: WithRev<OutcomeRow>[];
  features: WithRev<FeatureRow>[];
  tasks: WithRev<TaskRow & { features: Id[] }>[];
  stands: StandingRow[];
  lifted: StandingRow[];
  standard: { loop_minutes: number };
  secrets: { name: string; given_ms: Ms }[];
  dev: { address: string | null; commit_at: string | null };
}

// ---- the window on DEV ----

/** POST /api/window/open */
export interface WindowOpenBody {
  product: string;
  line?: number;
  /** A path on DEV beginning "/". */
  path?: string;
}
export interface WindowOpened {
  /** The registered DEV address + path + "#provost=<one-time code>". */
  address: string;
  expires_ms: Ms;
}

/** POST /window/session */
export interface WindowSession {
  token: string;
  product: Id;
  line: number;
  dev_origin: string;
  /** Provost's own origin. */
  hud: string;
  expires_ms: Ms;
}

/** What the DEV page's script tells the frame (window.postMessage, to Provost's origin only). */
export type FromDevPage =
  | { provost: 1; type: "hello" | "screen"; screen: string; title: string; features: string[] }
  | { provost: 1; type: "pointed"; screen: string; mark: string | null; label: string | null; text: string; path: string };

/** What the frame tells the DEV page's script (to `dev_origin` only). */
export type ToDevPage =
  | { provost: 1; type: "reload" }
  | { provost: 1; type: "ready" }
  | { provost: 1; type: "size"; open: boolean; height?: number; left?: boolean }
  | { provost: 1; type: "point"; on: boolean }
  | { provost: 1; type: "marks"; marks: { n: number; mark: string }[] }
  | { provost: 1; type: "go"; address: string }
  | { provost: 1; type: "end" };

export interface Measures {
  frame: Frame;
  velocities: Velocity[];
  trend: TrendPoint[];
  pace: Pace;
  estimate: Estimate;
  outside: { id: Id; name: string; href: string; features: number }[];
  features: FeatureRow[];
  /** A Product's variation with no loop of its own: the read carries no figure of another line. */
  no_figures_yet?: boolean;
  approx_why?: string;
}

export interface FigurePart {
  label: string;
  kind: "model" | "hosting" | "other";
  cents: Cents;
}

export interface Figure {
  id: Id;
  given_ms: Ms;
  as_of_ms: Ms;
  total_cents: Cents;
  parts: FigurePart[];
}

export interface Cost {
  frame: Frame;
  spent: Spent;
  figures: Figure[];
  caps: { release: Id; name: string; cap_cents: Cents; spent_at_start_cents: Cents; room_cents: Cents; nearest: boolean }[];
  /** The Product's own machines (what builds, tests and hosts for it), as its agents recorded them, with what each has cost. Left out by a kernel that does not give it. */
  machines?: ProductMachine[];
}

/** One machine of a Product, by its agents' word: Provost counts what they record and reads no host's bill. */
export interface ProductMachine {
  name: string;
  /** What it is for, in the words it was recorded with. */
  what: string | null;
  /** Where it is hosted, as recorded. */
  host?: string | null;
  /** Recorded as up now. */
  up?: boolean;
  /** Its price by the hour; null: recorded as a plain amount, or price not known. */
  hour_cents: Cents | null;
  /** Up from; null: not said. */
  from_ms: Ms | null;
  /** Down at; null: still up, as far as was said. */
  to_ms: Ms | null;
  /** What it has cost so far: counted in Spent, as hosting. */
  cents: Cents;
  /** True while it rests on an agent's word alone. */
  claimed: boolean;
}

export interface Report {
  frame: Frame;
  at_ms: Ms;
  change: number;
  velocity: Velocity;
  spent: Spent;
  estimate: Estimate;
  progress: {
    done: number;
    of: number;
    outcomes_achieved: number;
    outcomes_total: number;
    releases: { id: Id; name: string; state: "open" | "met"; done: number; of: number; due: Day | null }[];
  };
  outside: { id: Id; name: string; features: number }[];
}

export interface HistoryRow {
  n: number;
  at_ms: Ms;
  happened_ms: Ms | null;
  line: number;
  command: string;
  cause: string | null;
  who: { kind: "owner" | "agent" | "provost" | "kernel"; name: string | null };
  things: { kind: string; id: string; name: string | null; href: string | null }[];
  changed: { kind: string; id: string; field: string; from: string | null; to: string | null }[];
}

export interface History {
  frame: Frame;
  entries: HistoryRow[];
  more: boolean;
  /** What the kernel did or found about this record unasked, and the two ends while the remote's branch stands moved by another hand. */
  record?: RecordSaid;
}

/** One end of a record in question: its last change, its commit (8 characters) and when. */
export interface RecordEnd {
  change: number | null;
  commit: string | null;
  at_ms: Ms | null;
}

export interface RecordSaid {
  /** Oldest first; at most the newest thirty, since the kernel started. */
  said: { at_ms: Ms; text: string }[];
  said_before: number;
  /** Non-null exactly while the banner's record state is "remote_moved". */
  moved: { ours: RecordEnd; theirs: RecordEnd; ours_only: number; theirs_only: number | null } | null;
}

/** POST /api/change with `record`, his alone: which record stands. */
export interface RecordRuled {
  ruled: "ours" | "theirs";
  over: string | null;
  dropped: number;
  record: RecordState;
}

export interface SpecRead {
  doc: DocRef;
  text: string;
}

export interface SpecList {
  docs: DocRef[];
}

export interface Since {
  product: string;
  change: number;
  gap: boolean;
  changes: { n: number; line: number; command: string; things: string[] }[];
}

export interface TokenRow {
  id: string;
  /** A runner's has product "" and line 0. A run's own token is never listed. */
  kind: "agent" | "runner";
  name: string;
  product: string;
  line: number;
  made_ms: Ms;
  last_used_ms: Ms | null;
  struck_ms: Ms | null;
}

export interface Tokens {
  tokens: TokenRow[];
  /** Each Product's live lines, the main line first: what a token may be made for. */
  lines?: { product: string; name: string; lines: { n: number; main: boolean; letter: string | null; of: { kind: string; id: Id } | null; words: string | null }[] }[];
  /** Setup links made since a password existed, newest first: each replaces the password and ends every session when used. */
  setup_links?: { made_ms: Ms; used_ms: Ms | null; good_until_ms: Ms | null }[];
}

/**
 * A new Product. From a spec: `words` (his words or a pasted spec), no bring_in, and no remote asked.
 * Bringing one in: `bring_in` and `words` only (where it is and what he wants); the kernel takes the place from his words.
 */
export interface MakeProduct {
  paused?: true;
  agent_profile?: string;
  kind: "product";
  /** May be left out: the first line of his words, or the last part of the place brought in. */
  name?: string;
  /** His words, kept as a SAY at the new Product. */
  words?: string;
  bring_in?: true;
  text?: string;
  remote?: string;
  /** Optional working branch for API callers. The HUD uses the kernel's default. */
  main_branch?: string;
  take_over?: boolean;
  /** Made halted: its study and its formalizing run, and no work starts until his `resume`. */
  halted?: true;
}

export interface Made {
  change: number;
  product: { id: string; name: string; href: string };
  restored: boolean;
  record: RecordState;
  /** His words, where `words` was given. */
  say: Id | null;
  /** What Provost does with it next; null when restored. */
  bring: Bring | null;
}

/** A Product started from a spec or brought in: Provost studies, formalizes and configures; he vets what was made. */
export interface Bring {
  from: "spec" | "repository";
  where: string | null;
  words: string;
  say: Id | null;
  study_only?: boolean;
  state: "studied" | "studying" | "formalizing" | "to_vet" | "vetted" | "could_not";
  since_ms: Ms;
  /** could_not: why, in plain words. */
  reason: string | null;
  study: { run: Id; href: string; state: RunState } | null;
  formalize: { run: Id; href: string; state: RunState } | null;
  /** "brought in from commit X: N Features as its files had them"; null until the load. */
  brought: { change: number; commit: string | null; short: string | null; outcomes: number; releases: number; features: number; tasks: number; documents: number } | null;
  /** The document that holds the one list of what the agents judged (what, why, and what to say to Provost to change it); null where none was written. A judgement is no ask. */
  judged_doc: string | null;
  /** What only he can give, still open (a login, a secret, dates, a cap, the remote). */
  asks: AskRow[];
  /** A count the Product's own files state, with Provost's figure for the same thing beside it. */
  counts: { what: string; its: number; provosts: number | null; differs: boolean }[];
  /** The documents the study and the loader wrote, read with GET /api/spec/read. */
  found: { name: string; revision: number; bytes: number }[];
  vetted_ms: Ms | null;
  /** It has no remote: the HUD says so loudly. */
  one_machine: boolean;
  /** The branch the Product is worked on. */
  branch: string;
  /** The repository's own main branch, where the Product is worked on another beside it: no run writes there. */
  apart_from: string | null;
  /** Provost made `branch` itself when the Product was brought in. */
  branch_made: boolean;
  /** His halt holds the Product: no work starts until he resumes it. */
  halted: boolean;
  /** The Product was made halted, and that hold has not been lifted: no work has started on it. */
  halted_from_start: boolean;
  /** What its study and the run that formalized it cost together; counted in the Product's Spent. */
  runs_cents: Cents;
  /** The Features that stand ready to be worked, by Release (null: Features of no Release): what a resume starts. */
  ready: { release: Id | null; name: string | null; href: string | null; dated: boolean; features: number }[];
}

/** POST /api/vetted, what was brought in: "It reads right"; `undo` takes it back. Work does not wait on it. */
export interface VettedBrought {
  product: string;
  brought: true;
  undo?: true;
}

export interface BroughtVetted {
  change: number;
  bring: Bring;
}

/** POST /api/change, the remote of a new Product: it settles the open ask of kind "remote". */
export interface ChangeRemote {
  product: string;
  thing: string;
  remote: string;
}

export interface GiveFigure {
  product: string;
  what: "figure";
  as_of_ms?: Ms;
  parts: FigurePart[];
  /** That ask is decided by it. */
  ask?: Id;
}

/** POST /api/give with what: "secret". The value is never in any answer. */
export interface GiveSecret {
  product: string;
  what: "secret";
  name: string;
  value: string;
  ask?: Id;
}
export interface GivenSecret {
  kind: "secret";
  id: string;
  thing: { name: string; given_ms: Ms };
  change: number;
}

export interface Given {
  change: number;
  figure: Figure;
  spent: Spent;
}

export type TokenAct =
  | { act: "make"; kind: "agent"; product: string; line?: number; name: string }
  | { act: "make"; kind: "runner"; name: string }
  | { act: "strike"; id: string };

export interface TokenMade {
  token: TokenRow;
  secret: string;
}

export interface TokenStruck {
  token: TokenRow;
}

/** The events of GET /stream. */
export interface StreamHello {
  provost: string;
  products: Record<string, number>;
  /** The version of a newer Provost that is downloaded and waits for the next start; absent when none does. */
  update?: string;
}
export interface StreamChange {
  product: string;
  n: number;
  line: number;
  command: string;
  things: string[];
}
export interface StreamRecord {
  product: string;
}
/** A run's kept stream grew to `seq`, or (moved) its state, its command in flight or its end changed. */
export interface StreamRun {
  product: string;
  run: Id;
  seq: number;
  moved: boolean;
}

export type ErrorCode =
  | "not_signed_in"
  | "not_allowed"
  | "bad_origin"
  | "not_found"
  | "invalid"
  | "key_missing"
  | "stale"
  | "held_by_another"
  | "busy"
  | "read_only"
  | "remote_failed"
  | "not_built"
  | "locked"
  | "internal";

/** A refusal from the kernel, in the contract's shape; `message` is plain words that may be shown as text. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: ErrorCode | "unreadable",
    message: string,
    readonly detail: Record<string, unknown> = {},
  ) {
    super(message);
    this.name = "ApiError";
  }
}

/** The one place the HUD leaves for another address outright; tests put their own in. */
export const browser = {
  go(address: string): void {
    window.location.assign(address);
  },
  here(): string {
    return window.location.pathname + window.location.search;
  },
};

export type Query = Record<string, string | number | null | undefined>;

function address(name: string, query: Query): string {
  const pairs = new URLSearchParams();
  for (const [key, value] of Object.entries(query)) {
    if (value !== null && value !== undefined && value !== "") pairs.set(key, String(value));
  }
  const tail = pairs.toString();
  return "/api/" + name + (tail ? "?" + tail : "");
}

// A running 0.7.0 server can pick up a new HUD before its next restart.
// Translate its old wire values here so a closed Run never acquires live controls.
// Current kernels already send the final state, including the reason for any hold.
function legacyRun(row: { state: string } & Partial<Pick<RunRow, "warning" | "waiting_for" | "end">>) {
  switch (row.state) {
    case "stalled":
    case "not_heard":
      row.warning = row.state;
      row.state = "running";
      break;
    case "working":
      row.state = "running";
      break;
    case "waiting":
      if (row.waiting_for && ["pause", "halt", "stretch_limit", "product_cap", "due"].includes(row.waiting_for)) row.state = "paused";
      break;
    case "ended": {
      const how = row.end?.how;
      if (how === "finished" || how === "turn") row.state = "finished";
      else if (how === "not_signed_in") row.state = row.end?.at_its_limit ? "stopped" : "failed";
      else if (how && ["crashed", "would_not_start", "stalled", "machine_lost", "said_nothing"].includes(how)) row.state = "failed";
      else row.state = "stopped";
    }
  }
}

function legacyRuns(name: string, body: unknown) {
  if (name === "runs") (body as Runs).runs?.forEach(legacyRun);
  if (name === "run") legacyRun((body as RunRead).run);
  if (name === "leaving") {
    const leaving = body as Leaving;
    leaving.goes_on?.forEach(legacyRun);
  }
  if (name === "place") {
    const page = (body as { page?: Partial<ProductPage> }).page;
    page?.runs?.forEach(legacyRun);
    for (const ref of [page?.bring?.study, page?.bring?.formalize]) {
      if (!ref) continue;
      if (String(ref.state) === "ended") ref.state = page?.runs?.find(row => row.id === ref.run)?.state ?? "stopped";
      legacyRun(ref);
    }
  }
}

async function answer<T>(name: string, response: Response): Promise<T> {
  if (response.status === 401) {
    browser.go("/signin?next=" + encodeURIComponent(browser.here()));
    throw new ApiError(401, "not_signed_in", "You are not signed in.");
  }
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    throw new ApiError(response.status, "unreadable", "The kernel's answer could not be read (status " + response.status + ").");
  }
  if (response.ok) {
    legacyRuns(name, body);
    return body as T;
  }
  const error = (body as { error?: { code?: ErrorCode; message?: string; detail?: Record<string, unknown> } }).error;
  if (!error || typeof error.code !== "string" || typeof error.message !== "string") {
    throw new ApiError(response.status, "unreadable", "The kernel refused without saying why (status " + response.status + ").");
  }
  throw new ApiError(response.status, error.code, error.message, error.detail ?? {});
}

async function send(input: string, init: RequestInit): Promise<Response> {
  try {
    return await fetch(input, { credentials: "same-origin", ...init });
  } catch {
    throw new ApiError(0, "unreadable", "The kernel could not be reached.");
  }
}

/** A read: GET /api/<name> with its query. */
export async function read<T>(name: string, query: Query = {}): Promise<T> {
  return answer<T>(name, await send(address(name, query), { method: "GET", headers: { Accept: "application/json" } }));
}

/** Use a fresh key per change. Pass the same key only to retry an identical request. */
export async function change<T>(name: string, body: object, key: string = crypto.randomUUID()): Promise<T> {
  return answer<T>(
    name,
    await send("/api/" + name, {
      method: "POST",
      headers: {
        Accept: "application/json",
        "Content-Type": "application/json",
        "Idempotency-Key": key,
      },
      body: JSON.stringify(body),
    }),
  );
}
