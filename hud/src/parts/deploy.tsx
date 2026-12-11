// The Product's Deploy tab (items 264, 266, 267): what is deployed and how good it is. Three Sections: the bars
// (MAIN, DEV, PROD: always the three, one mark each, the commit it was said of, what is there now and what is next,
// with the Product's variations and his decisions about them under DEV), the Product's machines, and what each bar
// asks. A bar is a question about quality, not a place: nothing here is drawn as a pipeline.
// Everything is the kernel's (`page.deploy`, read only for this tab): Provost judges nothing, and a mark is what the
// newest checks the agents recorded against the bar found. The acts on a variation are the parts every other page
// draws (lines.tsx); none is new.

import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import type { BarCheck, BarMark, BarName, Deploy, DeployBar, DeployPass, Frame, LineRow, Ms, ProductMachine, ReleaseRow } from "../api";
import { money, stampOf, timeOf } from "../format";
import { pageUnder, withLine } from "../router";
import { Approx } from "./Approx";
import { SeeOnDev, devUp } from "./changes";
import { Choose, ChosenState, DevSlot, PutNotHere, SaidLine, Undo, actsOf, triesWords } from "./lines";
import type { LineActs, Said } from "./lines";
import { Markdown } from "./Markdown";
import { Section } from "./Section";
import "./deploy.css";

/** The Section an address ending "#asks" opens: what each bar asks. "#asks-dev" opens it at DEV's words. */
const ASKS = "asks";
const asksAt = (bar: BarName): string => ASKS + "-" + bar;
/** The Section an address ending "#machines" opens: where the Cost page's old Machines tab leads. */
const MACHINES = "machines";

/** The Product's own document of its bars. */
const OWN_DOC = "way/bars.md";

const NAME: Record<BarName, string> = { main: "MAIN", dev: "DEV", prod: "PROD" };
const GLYPH: Record<BarMark, string> = { pass: "●", red: "✕", none: "○" };
const WORD: Record<BarMark, string> = { pass: "pass", red: "red", none: "no check recorded" };

/** One mark: a filled dot for a pass, a cross for a red, a ring where no check is recorded. The shape differs, not only the tone. */
function BarDot(props: { bar: BarName; mark: BarMark; named?: boolean }) {
  const said = NAME[props.bar] + ": " + WORD[props.mark];
  return (
    <span class={"bmk " + props.mark} data-bar={props.bar} title={said}>
      {props.named === true && <i>{NAME[props.bar]}</i>}
      <span role="img" aria-label={said}>
        {GLYPH[props.mark]}
      </span>
    </span>
  );
}

/** The three marks in a row, each under its bar's name: a Section's fact, and a variation's row. */
function ThreeMarks(props: { main: BarMark; dev: BarMark; prod: BarMark }) {
  return (
    <span class="bmks">
      <BarDot bar="main" mark={props.main} named />
      <BarDot bar="dev" mark={props.dev} named />
      <BarDot bar="prod" mark={props.prod} named />
    </span>
  );
}

/** A moment as the row says it: the time of day when it is today in the kernel's zone, else the day and the time. */
export function whenOf(ms: Ms, now: Ms, zone: string): string {
  const stamp = stampOf(ms, zone);
  return stamp.slice(0, 5) === stampOf(now, zone).slice(0, 5) ? timeOf(ms, zone) : stamp;
}

const plural = (n: number, one: string, many: string = one + "s"): string => n + " " + (n === 1 ? one : many);

/** One check's own count: "212 passed" where nothing failed or went unmeasured, else "209 of 212". */
export function countOf(check: BarCheck): string {
  const short = check.failed + check.not_measured;
  const said = short === 0 ? check.passed + " passed" : check.passed + " of " + (check.passed + short);
  return check.complete ? said : said + ", not complete";
}

/** What the checks a bar stands on found, in a few words: by the bar, since each asks a different thing. */
export function foundWords(bar: DeployBar): string[] {
  const checks = bar.checks;
  if (checks.length === 0) return [];
  const met = checks.filter((check) => check.met).length;
  if (bar.bar === "dev") {
    // DEV is asked job by job, one check for each: how many passed, and the first that did not, by its name.
    const said = [met + " of " + plural(checks.length, "job")];
    const red = checks.filter((check) => !check.met);
    if (red.length > 0) said.push("“" + red[0]!.name + "”" + (red.length > 1 ? " and " + (red.length - 1) + " more" : "") + " did not pass");
    return said;
  }
  if (bar.bar === "prod") {
    // The whole suite first, whenever it was recorded: it is what the bar asks before anything else.
    const whole = [...checks.filter((check) => check.kind === "full"), ...checks.filter((check) => check.kind !== "full")];
    const said = whole.slice(0, 3).map((check) => (check.kind === "full" ? "whole suite" : check.kind === "speed" ? "speed" + (check.speed_kind !== null && checks.filter((other) => other.kind === "speed").length > 1 ? " (" + check.speed_kind + ")" : "") : check.name) + " " + countOf(check));
    if (checks.length > 3) said.push(checks.length - 3 + " more");
    return said;
  }
  return checks.length === 1 ? [countOf(checks[0]!)] : [met + " of " + plural(checks.length, "check") + " passed"];
}

/** How long the checks a bar stands on took, where one says: "38 min". */
function minutesOf(bar: DeployBar): string | null {
  // The whole suite's own time where it says one: the first check that names minutes may be a small one's.
  const said = bar.checks.find((check) => check.kind === "full" && check.minutes !== null) ?? bar.checks.find((check) => check.minutes !== null);
  return said !== undefined && said.minutes !== null ? Math.round(said.minutes) + " min" : null;
}

/** An address as he reads it: without its scheme and a bare trailing slash. */
function hostOf(address: string): string {
  return address.replace(/^[a-z]+:\/\//, "").replace(/\/$/, "");
}

/** What the tab needs of the Product's page. */
export interface DeployProps {
  /** The route's name: what the Sections are remembered by. */
  page: string;
  product: { id: string; name: string; href: string };
  frame: Frame;
  deploy: Deploy;
  /** The page's own lines: the base line first, then every variation of the Product. */
  lines: LineRow[];
  releases: ReleaseRow[];
  /** Where a Feature is read, by its number. */
  featureHref: (id: string) => string | null;
  /** The variations that are ready for him to check, by line. */
  ready: number[];
  /** The address the tab is drawn at, and `?put=` of it. */
  address: string;
  put: number | null;
  locked: boolean;
  again: () => void;
}

/** A second line of a bar: a small label ("next", "on DEV"), what it says, and at most one act at its right. */
function Sub(props: { label: string; cls: string; act?: ComponentChildren; children: ComponentChildren }) {
  return (
    <div class={"sub " + props.cls}>
      <span class="sl">{props.label}</span>
      <span class="sd">{props.children}</span>
      {props.act !== undefined && props.act !== null && <span class="sa">{props.act}</span>}
    </div>
  );
}

const joined = (parts: ComponentChildren[]): ComponentChildren =>
  parts.map((part, i) => (
    <>
      {i > 0 && <span class="sep"> &middot; </span>}
      {typeof part === "string" ? <span class="pt">{part}</span> : part}
    </>
  ));

/**
 * One bar: its name and, under it, the question it asks (a bar is a question about quality, not a place); its mark,
 * the commit it was said of and what was found; then what is there now and what is next.
 */
function Bar(props: { bar: DeployBar; commit?: string | null; first: ComponentChildren[]; right?: ComponentChildren; asksHref: string; children?: ComponentChildren }) {
  const { bar } = props;
  return (
    <div class={"bar " + bar.standing} data-bar={bar.bar}>
      <span class="bn">{NAME[bar.bar]}</span>
      <BarDot bar={bar.bar} mark={bar.standing} />
      <span class="b1">
        <span class="bs">{WORD[bar.standing]}</span>
        <span class="bd">
          <Commit short={props.commit ?? null} />
          {joined(props.first)}
        </span>
      </span>
      <span class="br">
        {props.right}
        <a class="asks" href={props.asksHref} aria-label={"What " + NAME[bar.bar] + " asks"}>
          asks &rsaquo;
        </a>
      </span>
      <span class="bq">{bar.question}</span>
      {props.children}
    </div>
  );
}

const Commit = (props: { short: string | null }) => (props.short === null ? null : <code class="cm">{props.short}</code>);

/** One variation of the Product, under DEV: its letter and words, its own three marks, where its DEV stands, and his decisions. */
function VariationRow(props: { line: LineRow; marks: Deploy["marks"][number] | null; ready: boolean; acts: LineActs; address: string }) {
  const { line, acts } = props;
  const canChoose = line.state === "live" && line.chosen === null && !acts.locked;
  const said: string[] = [];
  if (line.waiting_for_room) said.push("waiting for room");
  if (line.running > 0) said.push(plural(line.running, "run") + " at work");
  // What its DEV has cost so far, where it has cost anything: his decision to put it there is what spends.
  const spent = line.dev.his && line.dev.spent_cents > 0 ? money(line.dev.spent_cents) + " so far on DEV" : null;
  return (
    <li class={line.in_view ? "dvar on" : "dvar"} data-line={line.n}>
      <a class="vl" href={withLine(props.address.split("#")[0]!, { v: line.n, put: null })} aria-current={line.in_view ? "true" : undefined} title={line.in_view ? "In view: the three bars above are its own" : "See its own three bars"}>
        {line.letter ?? "Earlier"}
      </a>
      <span class="vw" title={line.words ?? undefined}>
        {line.words !== null ? triesWords(line.words) : "the line as it stood"}
        {line.in_view && <span class="tag q inview">in view</span>}
        {props.ready && <span class="tag q ready">ready to check</span>}
        {(said.length > 0 || spent !== null) && (
          <span class="vs">
            {[...said, ...(spent !== null ? [spent] : [])].join(" · ")}
            {spent !== null && <Approx why="a price is an estimate" />}
          </span>
        )}
      </span>
      {props.marks !== null ? <ThreeMarks main={props.marks.main} dev={props.marks.dev} prod={props.marks.prod} /> : <span class="bmks"></span>}
      <DevSlot line={line} acts={acts} see={line.letter !== null ? "See " + line.letter + " on DEV" : undefined} />
      {line.chosen !== null && (
        <span class="chh">
          <ChosenState line={line} acts={acts} />
          {line.chosen.state === "not_landed" && !acts.locked && <Undo line={line} acts={acts} />}
        </span>
      )}
      {canChoose && <Choose line={line} acts={acts} quiet />}
    </li>
  );
}

function Bars(props: DeployProps) {
  const { deploy, frame, lines } = props;
  const [said, setSaid] = useState<Said | null>(null);
  const acts = actsOf(frame, props.put, setSaid, props.again, props.locked);
  const zone = frame.zone;
  const when = (ms: Ms): string => whenOf(ms, frame.now_ms, zone);
  const at = props.address.split("#")[0]!;
  const asksHref = (bar: BarName): string => at + "#" + asksAt(bar);
  const [main, dev, prod] = deploy.bars as [DeployBar, DeployBar, DeployBar];
  const view = lines.find((row) => row.in_view) ?? lines[0] ?? null;
  const base = lines[0] ?? null;
  // The Product's variations that are still his to decide about: the live ones, and the one in view whatever became of it.
  const variations = lines.slice(1).filter((row) => row.state === "live" || row.in_view);
  const compare = base !== null && lines.length > 1 ? base.compare_href : null;
  const release = props.releases.find((row) => row.current) ?? null;
  const landedSince = (n: number): string => plural(n, "pass", "passes") + " landed since it was asked";

  /** The Feature a pass is over, by its number and name: a commit said in his words. A link where the page knows where it is read. */
  const featureOf = (pass: { feature: string | null; name: string | null } | null | undefined): ComponentChildren => {
    if (pass === null || pass === undefined || pass.feature === null) return null;
    const words = pass.feature + (pass.name !== null ? " " + pass.name : "");
    const href = props.featureHref(pass.feature);
    return href !== null ? (
      <a class="thing" href={href}>
        {words}
      </a>
    ) : (
      <span class="thing">{words}</span>
    );
  };

  // First sight, and any time no bar has a check: one line says why every mark is empty, and how one fills.
  const empty = main.standing === "none" && dev.standing === "none" && prod.standing === "none";
  const noBar = deploy.no_bar ?? 0;

  // MAIN: the pass it was last asked of. With no check, what is known is still said: the last landing.
  const landed = deploy.landed;
  const asked: DeployPass | null = main.pass ?? null;
  const mainFirst: ComponentChildren[] = [];
  if (main.standing === "none") {
    if (landed === null) mainFirst.push(<span class="quiet">{deploy.line.main ? "Nothing has landed yet" : "Nothing has landed on it yet"}</span>);
    else {
      const feature = featureOf(landed);
      if (feature !== null) mainFirst.push(feature);
      mainFirst.push("landed " + when(landed.at_ms));
      if ((landed.no_bar ?? 0) > 0) mainFirst.push(landed.no_bar === 1 ? "its check named no bar" : "its " + landed.no_bar + " checks named no bar");
    }
  } else {
    const feature = featureOf(asked ?? landed);
    if (feature !== null) mainFirst.push(feature);
    mainFirst.push(...foundWords(main));
    if (main.at_ms !== null) mainFirst.push(when(main.at_ms));
  }
  // What is coming up at MAIN: the passes landed since it was asked, the passes at work it has been asked of (a
  // pass turned back at MAIN never joins the line, so it shows here), and the runs at work.
  const mainNext: ComponentChildren[] = [];
  if (main.since !== null && main.since > 0) mainNext.push(landedSince(main.since));
  const coming = deploy.coming ?? [];
  for (const pass of coming.slice(0, 2)) {
    const found = pass.checks.length === 1 ? countOf(pass.checks[0]!) : pass.checks.filter((check) => check.met).length + " of " + plural(pass.checks.length, "check") + " passed";
    mainNext.push(
      <span class={"coming " + pass.standing} data-loop={pass.loop}>
        {featureOf(pass) ?? "a pass"} {pass.standing === "red" ? <b class="red">red at MAIN</b> : "passed MAIN"}, {found}, not landed
      </span>,
    );
  }
  if (coming.length > 2) mainNext.push(coming.length - 2 + " more asked");
  if (view !== null && view.running > 0) mainNext.push(plural(view.running, "run") + " at work");
  if (view !== null && view.waiting_for_room) mainNext.push("waiting for room");
  const branch = deploy.line.branch !== null && (
    <span class="branch" title={deploy.line.apart_from !== null ? "This Product is worked on " + deploy.line.branch + ", beside the repository’s own " + deploy.line.apart_from : undefined}>
      branch {deploy.line.branch}
      {deploy.line.apart_from !== null && <span class="beside">, beside the repository&rsquo;s own {deploy.line.apart_from}</span>}
    </span>
  );

  // DEV: what the checks found, then what DEV serves now, then what has not been asked or put there yet.
  const devFirst: ComponentChildren[] = [];
  if (dev.standing !== "none") {
    const feature = featureOf(dev.pass);
    if (feature !== null) devFirst.push(feature);
    devFirst.push(foundWords(dev)[0]);
    if (dev.at_ms !== null) devFirst.push(when(dev.at_ms));
    devFirst.push(...foundWords(dev).slice(1));
  }
  const serves = deploy.dev !== null && deploy.dev.state !== "no_dev" ? deploy.dev : null;
  // A variation in view has its own "See it" on its row just below: one button for one DEV.
  const seeIt = view !== null && (view.main || (acts === null && devUp(view))) ? <SeeOnDev product={props.product.id} line={view.main ? null : view.n} dev={serves ?? frame.dev} view={frame.in_view} /> : null;
  const devNext: string[] = [];
  if (dev.since !== null && dev.since > 0) devNext.push(landedSince(dev.since));
  if (deploy.not_on_dev !== null && deploy.not_on_dev.commits > 0) devNext.push(plural(deploy.not_on_dev.commits, "commit") + " not on DEV");

  // PROD: no place, so nothing about one; the checks, and the Release that waits on it.
  const prodFirst: ComponentChildren[] = [];
  if (prod.standing !== "none") {
    const feature = featureOf(prod.pass);
    if (feature !== null) prodFirst.push(feature);
    prodFirst.push(...foundWords(prod));
    const took = minutesOf(prod);
    if (prod.at_ms !== null) prodFirst.push(when(prod.at_ms) + (took !== null ? ", " + took : ""));
  }
  const prodNext: ComponentChildren[] = [];
  if (prod.since !== null && prod.since > 0) prodNext.push(landedSince(prod.since));
  if (release !== null) {
    prodNext.push(
      <>
        <a class="thing" href={release.href}>
          {release.id} {release.name}
        </a>
        : {release.features_done} of {plural(release.features_total, "Feature")} done
      </>,
    );
  }

  return (
    <Section page={props.page} name="bars" title="Bars" fact={<ThreeMarks main={main.standing} dev={dev.standing} prod={prod.standing} />} foldedFact first>
      <div class="dq"><div class="bars">
        {empty && (
          <p class="fine nobar">
            {noBar > 0 && (noBar === 1 ? "The 1 check recorded so far names no bar, so it is on none. " : "The " + noBar + " checks recorded so far name no bar, so they are on none. ")}A mark fills when an agent records a check against its bar.
          </p>
        )}
        <Bar bar={main} commit={main.standing === "none" ? (landed?.short ?? null) : (main.short ?? asked?.short ?? null)} first={mainFirst} right={branch} asksHref={asksHref("main")}>
          {mainNext.length > 0 && (
            <Sub label="next" cls="next">
              {joined(mainNext)}
            </Sub>
          )}
        </Bar>
        <Bar bar={dev} commit={dev.short} first={devFirst} asksHref={asksHref("dev")}>
          {serves === null ? (
            <Sub
              label="on DEV"
              cls="serves none"
              act={
                deploy.line.main &&
                !props.locked && (
                  <a class="go giveaddr" href={pageUnder(props.product.href, "configure?tab=stands") + "#dev"}>
                    Give its address &rsaquo;
                  </a>
                )
              }
            >
              <span class="quiet">{deploy.line.main ? "No DEV address is recorded" : "nothing: it is not on DEV"}</span>
            </Sub>
          ) : serves.state === "not_known" ? (
            <Sub label="on DEV" cls="serves silent" act={seeIt}>
              DEV did not answer{serves.said !== null ? ": " + serves.said : ""}
              {serves.asked_ms !== null ? " · asked " + when(serves.asked_ms) : ""}
            </Sub>
          ) : (
            <Sub label="on DEV" cls="serves" act={seeIt}>
              <Commit short={serves.short} />
              {joined([
                ...(featureOf(serves.pass) !== null ? [featureOf(serves.pass)] : []),
                ...(serves.since_ms !== null ? ["since " + when(serves.since_ms)] : []),
                ...(serves.address !== null ? [<span class="addr">{hostOf(serves.address)}</span>] : []),
                // DEV can serve a commit its bar was never asked of: said in words, so no one compares two hashes.
                ...(serves.asked === false ? [<b class="notasked">not the commit the bar was asked of</b>] : []),
              ])}
            </Sub>
          )}
          {devNext.length > 0 && (
            <Sub label="next" cls="next">
              {devNext.join(" · ")}
            </Sub>
          )}
          {acts !== null && (variations.length > 0 || said !== null || props.put !== null || (base !== null && base.main && base.letter !== null)) && (
            <div class="dvars">
              <SaidLine said={said} acts={acts} />
              <PutNotHere lines={lines} put={acts.put} />
              {variations.length > 0 && (
                <ul class="plain">
                  {variations.map((line) => (
                    <VariationRow key={line.n} line={line} marks={deploy.marks.find((row) => row.line === line.n) ?? null} ready={props.ready.includes(line.n)} acts={acts} address={at} />
                  ))}
                </ul>
              )}
              {compare !== null && (
                <a class="go cmpl" href={compare} title="The lines side by side: these, and any set aside or landed, with Undo">
                  {base !== null && base.main && base.letter !== null ? "The main line was variation " + base.letter + ": see the lines, or undo" : "Compare side by side"} &rsaquo;
                </a>
              )}
            </div>
          )}
        </Bar>
        <Bar bar={prod} commit={prod.short} first={prodFirst} asksHref={asksHref("prod")}>
          {prodNext.length > 0 && (
            <Sub label="next" cls="next">
              {joined(prodNext)}
            </Sub>
          )}
        </Bar>
      </div></div>
    </Section>
  );
}

/** Whether a machine is up, and since when, as it was recorded. */
export function upWords(machine: ProductMachine, when: (ms: Ms) => string): string {
  if (machine.to_ms !== null) return machine.from_ms !== null ? "up " + when(machine.from_ms) + " to " + when(machine.to_ms) : "down since " + when(machine.to_ms);
  if (machine.from_ms !== null) return "up since " + when(machine.from_ms);
  return machine.up === true ? "up" : machine.up === false ? "down" : "";
}

const isUp = (machine: ProductMachine): boolean => machine.up ?? (machine.to_ms === null && machine.from_ms !== null);

/** The one short fact of Machines: how many are up, how many down, and what they have cost so far by the agents' word. */
export function machinesFact(machines: ProductMachine[]): string {
  if (machines.length === 0) return "none recorded";
  const up = machines.filter(isUp).length;
  const cents = machines.reduce((sum, machine) => sum + machine.cents, 0);
  return [up > 0 ? up + " up" : null, machines.length - up > 0 ? machines.length - up + " down" : null, cents > 0 ? "~" + money(cents) + " so far" : null].filter((part) => part !== null).join(" · ");
}

/**
 * The Product's machines: what builds, checks and hosts for it, as its agents recorded them. Nothing here starts or
 * stops one. Drawn by itself too, where an older Provost gives the machines and not the bars.
 */
export function Machines(props: { page: string; machines: ProductMachine[]; frame: Frame }) {
  const machines = props.machines;
  const when = (ms: Ms): string => whenOf(ms, props.frame.now_ms, props.frame.zone);
  return (
    <Section page={props.page} name="machines" id={MACHINES} title="Machines" fact={machinesFact(machines)}>
      {machines.length === 0 ? (
        <p class="fine none">No machine is recorded. Its agents record the machines that build, check and host for it; Provost keeps no record of a build.</p>
      ) : (
        <div class="dq"><table class="mt num pmach">
          <tbody>
            {machines.map((machine, i) => (
              <tr key={machine.name + i} class={isUp(machine) ? "up" : "down"}>
                <td class="nm">
                  <span class={isUp(machine) ? "st done" : "st"} title={isUp(machine) ? "up" : "down"}></span>
                  {machine.name}
                </td>
                <td class="q upw">{upWords(machine, when)}</td>
                <td class="q what">{machine.what ?? ""}</td>
                <td class="q host">{machine.host ?? ""}</td>
                <td class="n price">{machine.hour_cents !== null ? money(machine.hour_cents) + " an hour" : "price not known"}</td>
                <td class="n cost" title="What it has cost so far: counted in Spent, as hosting">
                  {money(machine.cents)}
                  {machine.claimed && <Approx why="as its agents recorded it, not from the host's bill" />}
                </td>
              </tr>
            ))}
          </tbody>
        </table></div>
      )}
    </Section>
  );
}

/** The one short fact of "What each bar asks": how many are Provost's default and how many the Product's own. */
export function asksFact(bars: DeployBar[]): string {
  const own = bars.filter((bar) => bar.own).length;
  if (own === 0) return "default";
  if (own === bars.length) return "its own";
  return bars.length - own + " default · " + own + " its own";
}

/** What each bar asks, and what a red costs: Provost's default, or the Product's own words from its `way/bars.md`. */
function Asks(props: DeployProps) {
  const bars = props.deploy.bars;
  // The Product's own words are one document: the link opens it, not only the list it is in.
  const docs = pageUnder(props.product.href, "configure?tab=documents&doc=" + encodeURIComponent(OWN_DOC));
  return (
    <Section page={props.page} name="asks" id={ASKS} inside={bars.map((bar) => asksAt(bar.bar))} title="What each bar asks" fact={asksFact(bars)}>
      <div class="dq"><dl class="basks">
        {bars.map((bar) => (
          <div key={bar.bar} id={asksAt(bar.bar)} class={bar.own ? "own" : "default"} data-bar={bar.bar}>
            <dt>
              <b>{NAME[bar.bar]}</b>
              <span class="q">{bar.question}</span>
              <span class="src">
                {bar.own ? (
                  <a class="go" href={docs} title="The Product's own words, in its way-of-working document way/bars.md">
                    its own &middot; way/bars.md &rsaquo;
                  </a>
                ) : (
                  "default"
                )}
              </span>
            </dt>
            <dd>
              {bar.own ? <Markdown text={bar.asks} whole /> : <p class="a">{bar.asks}</p>}
              {bar.red !== "" && (
                <p class="r">
                  <i>Red</i> {bar.red}
                </p>
              )}
            </dd>
          </div>
        ))}
      </dl></div>
    </Section>
  );
}

/** The tab: the bars open, the machines and the bars' words folded. */
export function DeployTab(props: DeployProps) {
  return (
    <>
      <Bars {...props} />
      <Machines page={props.page} machines={props.deploy.machines} frame={props.frame} />
      <Asks {...props} />
    </>
  );
}
