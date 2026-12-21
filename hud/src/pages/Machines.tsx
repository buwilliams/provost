// Machines: where runs work. The page is the list: this machine first, then each other machine whose runner calls
// this kernel, one row each (its name, whether it is heard, its runs). A row leads to a dedicated screen
// (`/machines?machine=<id>`): what it has free, the lines on it, its limits, and End. "+ Add a machine" at the list's
// head opens the form in place. A machine's token is shown once, inside the command that starts its runner, and is
// never kept by this page.

import { useContext, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { MachineRow, Machines, PlaceAt, TokenMade, TokenStruck } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import type { Route } from "../router";
import { stampOf, timeOf } from "../format";
import { Boxes, asNumber, refusalOf } from "../parts/boxes";
import "./figures.css";
import { Section } from "../parts/Section";
import "./away.css";
import "./sections-c.css";
import { usePagination } from "../parts/Collection";
import "./detailPages.css";
import "./installation.css";

interface MachinesRead {
  machines: MachineRow[];
  /** The glance's read, for its frame. */
  glance: PlaceAt<"products">;
}

/**
 * Whether a machine is heard, in words. A machine whose runner's calls stopped is "not heard from since HH:MM";
 * that is never worded as a run that is silent on a machine that is heard.
 */
export function machineWords(machine: MachineRow, zone: string): { text: string; loud: boolean } {
  const since = machine.heard_ms !== null ? " since " + timeOf(machine.heard_ms, zone) : "";
  switch (machine.state) {
    case "heard":
      return { text: machine.here ? "the kernel's own" : "heard" + (machine.heard_ms !== null ? " " + timeOf(machine.heard_ms, zone) : ""), loud: false };
    case "not_heard":
      return { text: "not heard from" + since, loud: true };
    case "lost":
      return { text: "lost: not heard from" + since + "; its lines are paused until you move them", loud: true };
    case "never":
      return { text: "never heard from: its runner has not been started", loud: false };
    case "refused_version":
      return { text: "refused: its runner is version " + (machine.version ?? "unknown") + ", which is not this Provost's", loud: true };
    case "ended":
      return { text: "ended by you" + (machine.token?.struck_ms != null ? " " + stampOf(machine.token.struck_ms, zone) : ""), loud: false };
  }
}

/** Megabytes as he reads them: "8,000 MB", and above 10,000 MB in GB ("45 GB"). */
export function mb(value: number | null): string {
  if (value === null) return "not known";
  const grouped = (n: number): string => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return value > 10000 ? grouped(Math.round(value / 1024)) + " GB" : grouped(value) + " MB";
}

/** The start command with the secret put where the kernel left `<the token>`. */
export function startCommand(command: string, secret: string): string {
  return command.split("<the token>").join(secret);
}

/** The machine selected by the address `?machine=<id>`. */
export function openedOf(route: Route): string | null {
  const at = route.address.indexOf("?");
  return at < 0 ? null : new URLSearchParams(route.address.slice(at)).get("machine");
}

/** This page's address with one machine opened, or none. */
function addressWith(route: Route, opened: string | null): string {
  const at = route.address.indexOf("?");
  const path = at < 0 ? route.address : route.address.slice(0, at);
  const query = new URLSearchParams(at < 0 ? "" : route.address.slice(at));
  if (opened === null) query.delete("machine");
  else query.set("machine", opened);
  const tail = query.toString();
  return path + (tail ? "?" + tail : "");
}

/** One line on a machine, and the small select that moves it to another. */
function LineRow(props: { line: MachineRow["lines"][number]; others: MachineRow[]; again: () => void }) {
  const rail = useContext(InDetailsRail);
  const [to, setTo] = useState("");
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);

  async function move(): Promise<void> {
    if (busy || to === "") return;
    setBusy(true);
    setRefused(null);
    try {
      await change<{ change: number }>("move", { product: props.line.product, line: props.line.line, machine: to });
      setTo("");
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      const said = refusalOf(error);
      setRefused(error instanceof ApiError && error.detail["reason"] === "no_remote" ? said.words + " Attach a remote to the Product first: a line is moved by what it pushed." : said.words);
    } finally {
      setBusy(false);
    }
  }

  const moveTo = props.others.length > 0 && (
    <div class={rail ? "detailActions" : "mv"}>
      <select aria-label={"Move " + props.line.product_name + " line " + props.line.line + " to"} value={to} onChange={(e) => setTo(e.currentTarget.value)}>
        <option value="">Move it to&hellip;</option>
        {props.others.map((machine) => (
          <option key={machine.id} value={machine.id}>{machine.name}</option>
        ))}
      </select>
      <button class="btn sm move" type="button" disabled={busy || to === ""} onClick={() => void move()}>Move</button>
    </div>
  );
  const error = refused !== null && <span class="err" role="alert">{refused}</span>;
  const title = props.line.product_name + ", line " + props.line.line;
  if (rail) return <>
    <div class="detailGroup"><DetailRow label={title} href={props.line.href} note="Open Product" /></div>
    {moveTo && <p class="fine">Moving this line stops its agents and pushes its work. Its next session starts on the new machine.</p>}
    {error}
    {moveTo}
  </>;
  return <li><a href={props.line.href}>{title}</a>{moveTo}{error}</li>;
}

/** A list row or the selected machine's details, including its limits and End action. */
function Machine(props: { machine: MachineRow; all: MachineRow[]; zone: string; detail: boolean; route: Route; again: () => void }) {
  const rail = useContext(InDetailsRail);
  const m = props.machine;
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const said = machineWords(m, props.zone);
  const ended = m.state === "ended";
  // A machine that is not heard from now shows what it last said, and says so: it may no longer be true.
  const stale = !m.here && (m.state === "not_heard" || m.state === "lost");
  const last = stale && m.heard_ms !== null ? "when last heard, " + timeOf(m.heard_ms, props.zone) + ": " : "";
  // A line can be moved to any other machine that has not been ended; "this machine" is one of them.
  const others = props.all.filter((other) => other.id !== m.id && other.state !== "ended");

  async function end(): Promise<void> {
    if (busy || m.token === null) return;
    setBusy(true);
    setRefused(null);
    try {
      await change<TokenStruck>("token", { act: "strike", id: m.token.id });
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setRefused(m.name + " was not ended. " + refusalOf(error).words);
    } finally {
      setBusy(false);
    }
  }

  const row = (
    <>
      <span class="nm">{m.name}</span>
      <span class={said.loud ? "ms loud" : "ms"}>{said.text}</span>
      {!ended && (
        <span class="runs">
          {m.running} at work, {m.waiting} waiting
        </span>
      )}
    </>
  );
  if (rail && !props.detail) {
    return <DetailRow href={addressWith(props.route, m.id)} label={m.name} attention={said.loud}
      note={ended ? said.text : said.text + " · " + m.running + " at work · " + m.waiting + " waiting"} />;
  }
  if (rail && ended) return <p class="fine">{said.text}</p>;
  // On the standalone page an ended machine has no detail.
  if (ended) {
    return (
      <li class="mach gone" data-machine={m.id}>
        <div class="mrow">{row}</div>
      </li>
    );
  }
  if (!props.detail) {
    return (
      <li class="mach" data-machine={m.id}>
        <a class="mrow" href={addressWith(props.route, m.id)} title={"Open " + m.name + ": what it has free, its lines, its limits"}>
          {row}
          <span class="chev" aria-hidden="true">
            &rsaquo;
          </span>
        </a>
      </li>
    );
  }
  const endButton = !m.here && m.token !== null && (
    <button class="btn sm end" type="button" disabled={busy} onClick={() => void end()} title="Strike its token: its runner is refused from then on">
      End
    </button>
  );
  const facts = <dl class={rail ? "installFacts" : "form mc num"}>
    <dt>Free</dt>
    <dd class={stale ? "free stale" : "free"}>
      {last}memory {mb(m.free_memory_mb)} &middot; disk {mb(m.free_disk_mb)}
    </dd>
    <dt>Not pushed</dt>
    <dd class={stale ? "unpushed stale" : "unpushed"}>{stale ? "not known since then" : m.unpushed_commits === null ? "not known" : m.unpushed_commits === 0 ? "nothing: every commit is on the remote" : m.unpushed_commits + (m.unpushed_commits === 1 ? " commit" : " commits") + (m.here ? " on this machine only" : " on that machine only")}</dd>
    <dt>Version</dt>
    <dd class={m.state === "refused_version" ? "version loud" : stale ? "version stale" : "version"}>
      {m.version !== null ? last : ""}
      {m.version ?? "not known"}
    </dd>
  </dl>;
  const limits = <Boxes
    command="limit"
    base={{ machine: m.id }}
    button={rail ? "Change limits" : "Change them"}
    again={props.again}
    boxes={[
      { field: "runs_at_once", label: "Runs at once (0: no limit)", was: String(m.limits.runs_at_once), read: asNumber },
      { field: "memory_floor_mb", label: "Memory kept free (0: none)", was: String(m.limits.memory_floor_mb), unit: "MB", read: asNumber },
      { field: "disk_floor_mb", label: "Disk kept free", was: String(m.limits.disk_floor_mb), unit: "MB", read: asNumber },
      ...(m.here ? [] : [{ field: "lost_minutes", label: "Lost after", was: String(m.limits.lost_minutes), unit: "min not heard", read: asNumber }]),
    ]}
  />;
  if (rail) {
    const query = new URLSearchParams(props.route.address.split("?")[1]);
    if (query.get("limits") === "1") return <>
      <h2>Limits</h2>
      {!m.here && <p class="fine">If this machine stays unreachable past its limit, its lines pause until you move them.</p>}
      <div class="detailActions machineLimits">{limits}</div>
    </>;
    const selected = m.lines.find(line => line.product === query.get("product") && String(line.line) === query.get("line"));
    if (selected) return <LineRow key={selected.product + "/" + selected.line} line={selected} others={others} again={props.again} />;
    if (query.has("line")) return <p role="status">This line is no longer on {m.name}.</p>;
    return <>
      <p class="fine">{said.text} · {m.running} at work · {m.waiting} waiting</p>
      {facts}
      {m.lines.length ? <nav class="detailGroup" aria-label="Lines">
        {m.lines.map(line => <DetailRow key={line.product + "/" + line.line} label={line.product_name} value={"Line " + line.line}
          href={"/machines?" + new URLSearchParams({ machine: m.id, product: line.product, line: String(line.line) })} />)}
      </nav> : <p class="fine">No lines on this machine.</p>}
      <div class="detailGroup">
        <DetailRow label="Limits" href={"/machines?" + new URLSearchParams({ machine: m.id, limits: "1" })} />
      </div>
      {refused && <p class="err" role="alert">{refused}</p>}
      {endButton && <div class="detailActions">{endButton}</div>}
    </>;
  }
  return (
    <li class="mach detail" data-machine={m.id}>
      <div class="mhead">
        <div class="mrow">{row}</div>
        {endButton}
      </div>
      {refused !== null && (
        <p class="err" role="alert">
          {refused}
        </p>
      )}
      {facts}
      <p class="fine moving">
        Moving a line to another machine: its agents are stopped, its work is pushed, and its next session starts there. A machine not heard from is said so, with the time; if it stays so past its limit it is lost, and each of its
        lines is paused until you move it.
      </p>
      <dl class="form mc num">
        <dt>Lines</dt>
        <dd class="lines">
          {m.lines.length === 0 ? (
            "none works here"
          ) : (
            <ul class="plain">
              {m.lines.map((line) => (
                <LineRow key={line.product + "/" + line.line} line={line} others={others} again={props.again} />
              ))}
            </ul>
          )}
        </dd>
        <dt>Its limits</dt>
        <dd class="limits">
          {limits}
        </dd>
      </dl>
    </li>
  );
}

function Add(props: { made: TokenMade | null; machines: MachineRow[]; setMade: (made: TokenMade | null) => void; close: () => void; again: () => void }) {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);

  const add = async (event: Event) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setRefused(null);
    try {
      props.setMade(await change<TokenMade>("token", { act: "make", kind: "runner", name: name.trim() }));
      setName("");
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setRefused(refusalOf(error).words);
    } finally {
      setBusy(false);
    }
  };

  const made = props.made;
  const row = made !== null ? (props.machines.find((machine) => machine.token?.id === made.token.id) ?? null) : null;
  return (
    <form class="nf tk addm" onSubmit={add} noValidate>
      <h3>Add a machine</h3>
      <p class="h">Another machine runs the same program as "provost runner". It calls this kernel, holds no record and listens on nothing.</p>
      <dl class="form">
        <dt>Name</dt>
        <dd>
          <input class="in" type="text" aria-label="The machine's name" placeholder="the loft" value={name} onInput={(e) => setName(e.currentTarget.value)} />
        </dd>
      </dl>
      <div class="btns">
        <button class="btn p" type="submit" disabled={busy}>
          Add it
        </button>
        {made === null && (
          <button class="btn sm cancel" type="button" onClick={props.close}>
            Cancel
          </button>
        )}
      </div>
      {refused !== null && (
        <p class="err" role="alert">
          {refused}
        </p>
      )}
      {made !== null && (
        <div class="made" role="status">
          <p class="then">
            <b>{made.token.name}</b> is added. {row?.start_command != null ? "Start its runner there with this line; the machine's token is in it:" : "This is its token, for the setting PROVOST_TOKEN of its runner:"}
          </p>
          <code class="secret">{row?.start_command != null ? startCommand(row.start_command, made.secret) : made.secret}</code>
          <p class="then">
            <b>The token is shown this once and never again.</b> Copy the line now.
          </p>
          <p class="then">
            That machine needs this program at this Provost's version, the coding agent its Products use with its sign-in, the Product's tools, and access to the Product's remote.
            <br />
            It must reach this Provost's address; over a network that is not yours alone, through a private tunnel that encrypts, since the token passes over it.
          </p>
          <button
            class="go btn sm"
            type="button"
            onClick={() => {
              props.setMade(null);
              props.close();
            }}
          >
            I have it; take it off the page
          </button>
        </div>
      )}
    </form>
  );
}

function View(props: PageProps<MachinesRead>) {
  const rail = useContext(InDetailsRail);
  const { machines, glance } = props.data;
  const [made, setMade] = useState<TokenMade | null>(null);
  const [adding, setAdding] = useState(false);
  const zone = glance.frame.zone;
  // This machine first, as the kernel gives it; a machine he ended goes last.
  const rows = [...machines.filter((m) => m.state !== "ended"), ...machines.filter((m) => m.state === "ended")];
  const others = machines.filter((m) => !m.here && m.state !== "ended").length;
  const selected = openedOf(props.route);
  const detail = rows.find((machine) => machine.id === selected && (rail || machine.state !== "ended"));
  // The form stays on the page while a token it made is still shown: that is shown once.
  const form = adding || made !== null;
  const { visible, pager } = usePagination(rows);
  const addButton = <button class="add addmach" type="button" aria-expanded={form} onClick={() => setAdding(true)}>
    + Add a machine
  </button>;
  const addForm = form && <Add made={made} machines={machines} setMade={setMade} close={() => setAdding(false)} again={props.again} />;
  const list = (detail ? [detail] : visible).map((machine) => (
    <Machine key={machine.id} machine={machine} all={machines} zone={zone} detail={!!detail} route={props.route} again={props.again} />
  ));
  if (rail) return <>
    <h1>{detail?.name ?? "Machines"}</h1>
    {addForm}
    {detail ? list : <>
      <nav class="detailGroup" aria-label="Machines">{list}</nav>
      {pager}
      <div class="detailGroup"><DetailRow label="Tokens" href="/tokens" /></div>
      <div class="detailActions">{addButton}</div>
    </>}
  </>;
  return (
    <>
      <div class="overviewHead">
        <h1>{detail ? "Machine details" : "Machines"}</h1>
        <div class="tools">
          {detail ? (
            <a class="btn sm" href={addressWith(props.route, null)}>All machines</a>
          ) : (
            <>
              <a class="btn sm" href="/tokens">Tokens</a>
              {addButton}
            </>
          )}
        </div>
      </div>
      <Section
        page="machines"
        name="machines"
        title={detail ? "Runner" : "Runners"}
        fact={detail ? null : machines.length + " · " + (others === 0 ? "this machine only" : others + (others === 1 ? " other machine" : " other machines"))}
      >
        {addForm}
        <ul class="machs">
          {list}
        </ul>
        {!detail && pager}
      </Section>
    </>
  );
}

export const page: PageDef<MachinesRead> = {
  read: async () => {
    const [list, glance] = await Promise.all([read<Machines>("machines"), read<PlaceAt<"products">>("place")]);
    return { machines: list.machines, glance };
  },
  frame: (data) => data.glance.frame,
  View,
};
