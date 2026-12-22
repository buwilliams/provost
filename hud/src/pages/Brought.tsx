// What Provost is doing with, or made of, a Product started from a spec or brought in. He did his part when he said
// where it is and what he wants; Provost studies, formalizes and configures; what it made comes back here for him
// to confirm. His answer appears first, followed by the information he needs to decide.

import { useContext, useState } from "preact/hooks";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { startAdvice } from "../frame/detailLinks";
import { change, read } from "../api";
import type { AskRow, Bring, PlaceAt, RunState, VettedBrought } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { money, stampOf } from "../format";
import { pageUnder, productTab, withLine } from "../router";
import { DeleteProduct } from "../parts/Delete";
import { documentHref } from "../parts/Docs";
import { Head } from "../parts/head";
import { questionPreview } from "../parts/question";
import { stateLabel } from "../parts/runs";
import { Section } from "../parts/Section";
import { Tell } from "../parts/tell";
import "../parts/bring.css";
import "./sectioned.css";

type At = PlaceAt<"product">;

const count = (n: number, one: string, many: string) => n + " " + (n === 1 ? one : many);

function StartAdvice() {
  return <>{startAdvice(useContext(InDetailsRail))} when ready.</>;
}

function RunLink(props: { run: { run: string; href: string; state: RunState } | null }) {
  const rail = useContext(InDetailsRail);
  if (props.run === null) return null;
  if (rail) return <DetailRow label={props.run.run} href={props.run.href} note={stateLabel(props.run)} />;
  return (
    <a class="run" href={props.run.href}>
      {props.run.run} &middot; {stateLabel(props.run)}
    </a>
  );
}

/** While Provost studies or formalizes: nothing is asked of him. The step at work is marked, with its run. */
/** Where it is worked and whether his halt holds it: one quiet line, drawn only where there is something to say. */
function Standing(props: { bring: Bring }) {
  const { bring } = props;
  if (bring.apart_from === null && !bring.halted) return null;
  return (
    <p class="fine standing">
      {bring.apart_from !== null && (
        <span>
          Agents work on <b>{bring.branch}</b>{bring.branch_made ? ", created from " + bring.apart_from : ""}.{" "}
        </span>
      )}
      {bring.halted && <span>{bring.halted_from_start ? "Work is on hold." : "Paused by you."} <StartAdvice /></span>}
    </p>
  );
}

function AtWork(props: { name: string; bring: Bring; paused: boolean }) {
  const rail = useContext(InDetailsRail);
  const { bring, name } = props;
  const inn = bring.from === "repository";
  const studying = bring.state === "studying";
  if (bring.halted || props.paused) return <>
    <Head kind="Product · Paused" name={name} />
    {bring.halted ? <Standing bring={bring} /> : <p class="fine standing"><StartAdvice /></p>}
    <p class="quote said">{bring.words}</p>
  </>;
  // A Product from a spec has no study of its own: the run that formalizes it reads his spec.
  const first = studying ? "now" : bring.study === null ? "in the same run" : "done";
  return (
    <>
      <Head
        kind={"Product · " + (inn ? "being brought in" : "being started")}
        name={"Provost is " + (studying ? "studying " : "formalizing ") + name}
        one={
          inn
            ? "You have done your part: you said where it is and what you want. Nothing is asked of you meanwhile, and nothing in the product itself is changed."
            : "You have done your part: you said what it is. Nothing is asked of you meanwhile."
        }
      />
      <p class="quote said">You said: &ldquo;{bring.words}&rdquo;</p>
      <Standing bring={bring} />
      <div class="steps3">
        <div class={studying ? "now" : undefined} data-step="study">
          <span class="k">{first}</span>
          <b>{inn ? "Studies it" : "Reads your spec"}</b>
          {inn ? "Reads its code, its documents and its history, changing none of it, and says how it works today." : "Reads the spec, and asks only what it cannot work out."}
          {!rail && <RunLink run={bring.study} />}
        </div>
        <div class={studying ? undefined : "now"} data-step="formalize">
          <span class="k">{studying ? "then" : "now"}</span>
          <b>Formalizes it</b>
          Puts {inn ? "what it finds" : "it"} into Product, Outcomes, Releases, Features and Tasks.
          {!rail && <RunLink run={bring.formalize} />}
        </div>
        <div data-step="configure">
          <span class="k">then</span>
          <b>Configures it</b>
          Its budget, its dates and its documents, as far as {inn ? "it can find them" : "your words give them"}.
        </div>
      </div>
      {rail ? <div class="detailGroup"><RunLink run={bring.study} /><RunLink run={bring.formalize} /></div>
        : <p class="btns"><span>It is a row among your Products meanwhile.</span></p>}
    </>
  );
}

function CouldNot(props: { name: string; product: string; remote: boolean; bring: Bring }) {
  const rail = useContext(InDetailsRail);
  const { bring, name } = props;
  const inn = bring.from === "repository";
  return (
    <>
      <Head kind={"Product · " + (inn ? "being brought in" : "being started")} name={"Provost could not finish " + (inn ? "bringing in " : "starting ") + name} one="Nothing in the product itself was changed." />
      <p class="quote said">You said: &ldquo;{bring.words}&rdquo;</p>
      <Standing bring={bring} />
      <div class="card cannot">
        <div class="fh">
          <b>Why</b>
        </div>
        <p class="why" role="alert">
          {bring.reason ?? "Provost gave no reason."}
        </p>
        <div class={rail ? "detailGroup" : "fine runs"}>
          <RunLink run={bring.study} /> <RunLink run={bring.formalize} />
        </div>
      </div>
      <Asks asks={bring.asks} none="Nothing is asked of you about it. To try again, delete it here and bring it in again." />
      <div class={rail ? "detailActions" : undefined}>
        <DeleteProduct product={props.product} name={name} remote={props.remote} running={0} />
      </div>
    </>
  );
}

/** What only he can give, each one a row in what needs him. */
function Asks(props: { asks: AskRow[]; none: string; bare?: boolean }) {
  if (useContext(InDetailsRail)) return <>
    <h2>Needs you</h2>
    {!props.asks.length && <p class="fine">{props.none}</p>}
    <nav class="detailGroup" aria-label="Needs you">
      {props.asks.map(ask => <DetailRow key={ask.id} label={questionPreview(ask.question)} href={ask.href}
        note={ask.id + " · " + (ask.holds ? "Pauses work" : "Does not pause work")} attention={ask.holds} />)}
    </nav>
  </>;
  return (
    <div class="card rows asks">
      {props.bare !== true && (
        <div class="fh">
          <b>What only you can give</b>
          <span>{props.asks.length === 0 ? "" : "each a row in what needs you"}</span>
        </div>
      )}
      {props.asks.length === 0 && <p class="fine">{props.none}</p>}
      {props.asks.map((ask) => (
        <div class="vdr" key={ask.id}>
          <b>{ask.id}</b>
          <span>
            <a href={ask.href}>{ask.question}</a>
          </span>
          <span class="ok">{ask.holds ? "pauses work" : "pauses nothing"}</span>
        </div>
      ))}
    </div>
  );
}

/** A document by a plain title: the ones Provost writes by name, any other by its file's own words. */
export function docTitle(name: string): string {
  const known: Record<string, string> = {
    "way/how-it-works-today.md": "How it works today",
    "study.md": "The study",
    "spec.md": "Specification",
  };
  if (known[name] !== undefined) return known[name];
  if (name.endsWith("/spec.md")) return name.split("/").at(-2)!;
  const last = (name.split("/").pop() ?? name).replace(/\.md$/, "");
  if (/^[A-Z]+-[0-9]+$/.test(last)) return last;
  const words = last.replace(/[-_]+/g, " ").trim();
  return words === "" ? name : words.charAt(0).toUpperCase() + words.slice(1);
}

/** What a count of the Product's own files counts, in words: "features_done" is "Features done". */
export function countWords(what: string): string {
  const words = what.replace(/_+/g, " ").trim();
  return words === "" ? what : words.charAt(0).toUpperCase() + words.slice(1);
}

/** The folders that hold one document for each thing of the tree: carried over as the Product's files had them. */
const TREE: [string, string, string][] = [
  ["outcomes/", "Outcome", "Outcomes"],
  ["releases/", "Release", "Releases"],
  ["features/", "Feature", "Features"],
  ["tasks/", "Task", "Tasks"],
];

/** A document of the tree, one for each thing, or one Provost wrote about the Product. */
export function ofTree(name: string): boolean {
  return TREE.some(([folder]) => name.startsWith(folder));
}

/** The Features that stand ready to be worked, by Release: what his resume, or the first wake, starts. Said before he is asked whether it reads right. */
function Ready(props: { bring: Bring }) {
  const rail = useContext(InDetailsRail);
  const { bring } = props;
  const all = bring.ready.reduce((sum, group) => sum + group.features, 0);
  if (all === 0) return null;
  return (
    <Section page="brought" name="ready" title="The work that stands ready" fact={count(all, "Feature", "Features")}>
    <div class="card rows ready">
      <p class="fine">The coordinator chooses where to start. {bring.halted ? <StartAdvice /> : "Work can begin before you confirm it."}</p>
      {rail && <nav class="detailGroup" aria-label="Ready Features by Release">
        {bring.ready.map(group => group.release && group.href
          ? <DetailRow key={group.release} label={group.name} value={count(group.features, "Feature", "Features")}
              note={group.dated ? group.release : group.release + " · Missing dates, excluded from measures"} href={group.href} />
          : <p key="none" class="detailNote">{count(group.features, "Feature", "Features")} outside a Release</p>)}
      </nav>}
      {!rail && bring.ready.map((group) => (
        <div class="vdr" key={group.release ?? "none"} data-ready={group.release ?? "none"}>
          <b>{group.release ?? "No Release"}</b>
          <span>
            {group.release !== null && group.href !== null ? <a href={group.href}>{group.name}</a> : "Features in no Release"}
            {group.release !== null && !group.dated && <span class="dflt">This Release does not have both its dates, a start and a due date: until it does it is outside every figure.</span>}
          </span>
          <span class="ok">{count(group.features, "Feature", "Features")}</span>
        </div>
      ))}
    </div>
    </Section>
  );
}

/** Link to the documents without requesting every file in a large Product. */
function Found(props: { product: string; line: number | null; found: Bring["found"]; fromSpec: boolean }) {
  const rail = useContext(InDetailsRail);
  const one = (doc: Bring["found"][number]) => rail
    ? <DetailRow key={doc.name} label={docTitle(doc.name)} note={doc.name} href={documentHref(props.product, props.line, doc.name)} />
    : (
    <a class="vdr" key={doc.name} href={documentHref(props.product, props.line, doc.name)}>
      <b>{docTitle(doc.name)}</b>
      <span class="file">{doc.name}</span>
      <span aria-hidden="true">&rsaquo;</span>
    </a>
  );
  return (
    <div class="card rows found">
      <p class="fine">{props.fromSpec ? "What Provost wrote from your spec." : "How it works today, as Provost wrote it down."}</p>
      {props.found.length === 0 && <p class="fine">No document was written.</p>}
      <div class={rail ? "detailGroup" : undefined}>{props.found.filter((doc) => !ofTree(doc.name)).map(one)}</div>
      {TREE.map(([folder, single, many]) => {
        const files = props.found.filter((doc) => doc.name.startsWith(folder));
        if (!files.length) return null;
        return (
          <div key={folder}>
            <h3>{count(files.length, single, many)}</h3>
            <div class={rail ? "detailGroup" : undefined}>{files.map(one)}</div>
          </div>
        );
      })}
    </div>
  );
}

/** What Provost made of it, for him to vet. */
function Made(props: { setup: string | null; line: number | null; name: string; product: string; href: string; bring: Bring; zone: string; locked: boolean; again: () => void }) {
  const rail = useContext(InDetailsRail);
  const { bring, name, product, href } = props;
  const inn = bring.from === "repository";
  const made = bring.brought;
  const vetted = bring.state === "vetted";
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);

  async function act(body: VettedBrought | { product: string; ask: string }): Promise<void> {
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    try {
      await change("vetted", body);
      props.again();
    } catch (error) {
      setRefusal(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  const documents = productTab(pageUnder(href, "configure"), "documents");
  const differ = bring.counts.filter((row) => row.differs).length;
  const counts = (inn || bring.counts.length > 0) && (
    <Section page="brought" name="counts" title="Its own counts beside Provost's" fact={bring.counts.length === 0 ? "its files state none" : differ === 0 ? "none differs" : differ + (differ === 1 ? " differs" : " differ")} loud={differ > 0}>
      <div class="card rows counts">
        <p class="fine">What its files state, and what Provost counts for the same thing.</p>
        {bring.counts.length === 0 && <p class="fine">Its files state no count of their own.</p>}
        {bring.counts.map((row) => (
          <div class={row.differs ? "vdr differs" : "vdr"} key={row.what}>
            <b>{countWords(row.what)}</b>
            <span>
              its files say {row.its} &middot; {row.provosts === null ? "Provost has no figure for this" : "Provost counts " + row.provosts}
            </span>
            {/* With no figure of Provost's beside it, nothing was compared: it is not "the same". */}
            <span class={row.differs ? "mark" : "ok"}>{row.differs ? "differs" : row.provosts === null ? "not compared" : "the same"}</span>
          </div>
        ))}
      </div>
    </Section>
  );
  if (rail) {
    const ready = bring.ready.reduce((n, group) => n + group.features, 0);
    const to = (view: string) => pageUnder(href, "brought?setup=" + view);
    if (props.setup === "questions") return <Asks asks={bring.asks} none="Nothing is asked of you now." />;
    if (props.setup === "documents") return <Found line={props.line} product={product} found={bring.found} fromSpec={!inn} />;
    if (props.setup === "ready" && ready) return <Ready bring={bring} />;
    if (props.setup === "counts" && counts) return counts;
    return <>
      <h1>{name}</h1>
      <p class="fine">{vetted ? "Confirmed" + (bring.vetted_ms !== null ? " " + stampOf(bring.vetted_ms, props.zone) : "")
        : "Review what Provost made and tell the Agent what to change."}</p>
      <Standing bring={bring} />
      {bring.asks.length > 0 && <div class="detailGroup">
        <DetailRow label="Needs you" href={to("questions")} value={bring.asks.length} attention />
      </div>}
      {made ? <>
        <p class="fine">{inn ? "Brought in" + (made.short ? " from " + made.short : "") : "From your specification"}
          {bring.runs_cents > 0 && " · " + money(bring.runs_cents) + " spent"}</p>
        <div class="detailGroup">
          <DetailRow label="Outcomes" href={productTab(href, "outcomes")} value={made.outcomes} />
          <DetailRow label="Releases" href={productTab(href, "releases")} value={made.releases} />
          <DetailRow label="Features" href={productTab(href, "features")} value={made.features} />
          <DetailRow label="Tasks" href={productTab(href, "tasks")} value={made.tasks} />
          <DetailRow label="Documents" href={documents} value={made.documents} />
        </div>
      </> : <p class="fine">Nothing was loaded yet.</p>}
      <nav class="detailGroup" aria-label="Review Product">
        {ready > 0 && <DetailRow label="Ready to work" href={to("ready")} value={ready} />}
        {bring.found.length > 0 && <DetailRow label="What Provost wrote" href={to("documents")} value={bring.found.length} />}
        {bring.judged_doc && <DetailRow label="What was judged" href={documentHref(product, props.line, bring.judged_doc)} note={bring.judged_doc} />}
        {bring.counts.length > 0 && <DetailRow label="Compare counts" href={to("counts")} note={differ === 1 ? "1 difference" : (differ || "No") + " differences"} attention={!!differ} />}
      </nav>
      {refusal && <p class="err" role="alert">{refusal}</p>}
      <div class="detailActions">
        {vetted ? <button class="btn unvet" type="button" disabled={busy || props.locked}
          onClick={() => void act({ product, brought: true, undo: true })}>Undo confirmation</button> : <>
          <button class="btn p right" type="button" disabled={busy || props.locked}
            onClick={() => void act({ product, brought: true })}>It reads right</button>
          <Tell class="btn tell">Ask Provost Agent</Tell>
        </>}
      </div>
    </>;
  }
  return (
    <>
      <Head
        kind={"Product · " + (inn ? "brought in" : "started")}
        name={"What Provost made of " + name + ", for you to confirm"}
        one={(inn ? "Studied, formalized and configured." : "Formalized and configured from your spec.") + " Read each part; say what is wrong to the Provost Agent and it is changed."}
      />
      <Section page="brought" name="reads-right" title="Does it read right?" fact={vetted ? "confirmed" + (bring.vetted_ms !== null ? " " + stampOf(bring.vetted_ms, props.zone) : "") : "to confirm"}>
        <div class="dec top0">
          {vetted ? (
            <>
              <b>It reads right to you.</b>
              <span class="was">confirmed {bring.vetted_ms !== null ? stampOf(bring.vetted_ms, props.zone) : ""}</span>
              <button class="back unvet" type="button" disabled={busy || props.locked} onClick={() => void act({ product, brought: true, undo: true })}>
                take it back
              </button>
              <span>You can ask the Provost Agent for changes later.</span>
            </>
          ) : (
            <>
              <b>Your answer:</b>
              <button class="btn p right" type="button" disabled={busy || props.locked} onClick={() => void act({ product, brought: true })}>
                It reads right
              </button>
              <Tell class="btn tell">Tell the Provost Agent what is wrong</Tell>
              <span>Nothing waits on this. You can ask the Provost Agent for changes later.</span>
            </>
          )}
        </div>
        {refusal !== null && (
          <p class="err" role="alert">
            Provost did not take it: {refusal}
          </p>
        )}
        <Standing bring={bring} />
      </Section>
      <Section page="brought" name="made" title="What Provost made" fact={made === null ? "nothing was loaded yet" : count(made.features, "Feature", "Features") + (made.short !== null && inn ? " \u00b7 from commit " + made.short : "")}>
        <div class="card rows made">
          {made === null ? (
            <p class="lead">Nothing was loaded yet.</p>
          ) : (
            <>
              <p class="lead">
                {inn ? (made.short !== null ? "Brought in from commit " + made.short + ": " : "Brought in: ") : "Made from your spec: "}
                {count(made.features, "Feature", "Features")}
                {inn ? " as its files had them." : "."}
              </p>
              <div class="vdr" data-count="outcomes">
                <b>Outcomes</b>
                <span>{made.outcomes}</span>
                <a href={productTab(href, "outcomes")}>View Outcomes</a>
              </div>
              <div class="vdr" data-count="releases">
                <b>Releases</b>
                <span>{made.releases}</span>
                <a href={productTab(href, "releases")}>View Releases</a>
              </div>
              <div class="vdr" data-count="features">
                <b>Features</b>
                <span>{made.features}</span>
                <a href={productTab(href, "features")}>View Features</a>
              </div>
              <div class="vdr" data-count="tasks">
                <b>Tasks</b>
                <span>{made.tasks}</span>
                <a href={productTab(href, "tasks")}>View Tasks</a>
              </div>
              <div class="vdr" data-count="documents">
                <b>Documents</b>
                <span>{made.documents}</span>
                <a href={documents}>View documents</a>
              </div>
            </>
          )}
        </div>
        {bring.judged_doc !== null && (
          <p class="fine judged">
            What the agents had to judge is one list, with why and what to say to change it: <a href={documents}>{bring.judged_doc}</a>, under &ldquo;What was judged&rdquo;. It is not asked of you: tell Provost what you want changed.
          </p>
        )}
        {bring.runs_cents > 0 && (
          <p class="fine cost">
            {inn ? "Studying and formalizing it" : "Formalizing it"} cost {money(bring.runs_cents)}, by the agent tool's own figures. That is counted in the Product&rsquo;s Spent.
          </p>
        )}
      </Section>
      <Section page="brought" name="only-you" title="What only you can give" fact={bring.asks.length === 0 ? "nothing now" : bring.asks.length}>
        <Asks asks={bring.asks} none="Nothing is asked of you now." bare />
      </Section>
      <Ready bring={bring} />
      <Section page="brought" name="wrote" title="What Provost wrote" fact={count(bring.found.length, "document", "documents")}>
        {() => <Found line={props.line} product={product} found={bring.found} fromSpec={!inn} />}
      </Section>
      {counts}
    </>
  );
}

function View(props: PageProps<At>) {
  const rail = useContext(InDetailsRail);
  const { frame, page } = props.data;
  const bring = page.bring;
  const name = page.thing.name;
  const href = withLine("/p/" + encodeURIComponent(page.thing.id), { v: props.route.line });
  if (bring === null) {
    return (
      <div class="brought">
        <Head kind="Product" name={name} one={name + " was not started from a spec or brought in: there is nothing here to confirm."} />
        {rail ? <div class="detailGroup"><DetailRow label={name} href={href} /></div>
          : <p class="btns"><a class="btn" href={href}>Open {name}</a></p>}
      </div>
    );
  }
  return (
    <div class="brought" data-state={bring.state}>
      {bring.study_only && bring.state !== "could_not" ? (
        <>
          <p>{bring.state === "studied" ? "Repository study saved." : "Studying the repository. The Agent will save its findings in Sources."}
            {!rail && <> <a href={productTab(href, "sources")}>Open Sources</a></>}</p>
          {rail && <div class="detailGroup"><DetailRow label="Sources" href={productTab(href, "sources")} /></div>}
        </>
      ) : bring.state === "studying" || bring.state === "formalizing" ? (
        <AtWork name={name} bring={bring} paused={frame.banner?.product.paused ?? false} />
      ) : bring.state === "could_not" ? (
        <CouldNot name={name} product={page.thing.id} remote={page.thing.remote !== null} bring={bring} />
      ) : (
        <Made setup={new URLSearchParams(props.route.address.split("?")[1]).get("setup")} line={props.route.line} name={name} product={page.thing.id} href={href} bring={bring} zone={frame.zone} locked={frame.banner?.record.read_only ?? false} again={props.again} />
      )}
    </div>
  );
}

export const page: PageDef<At> = {
  read: (route) => read<At>("place", { product: route.product }),
  frame: (data) => data.frame,
  nav: () => ({ tabs: [{ key: "brought", label: "What Provost made of it" }] }),
  View,
};
