import { RecordMenu, useRecordRail } from "../frame/RecordRail";
import { DetailRow as Row } from "../frame/DetailRow";
import { Sources } from "../parts/Sources";
import { read } from "../api";
import type { PlaceAt, TaskPage } from "../api";
import { lineOf } from "../frame/page";
import type { MenuAt, NavDef, PageDef, PageProps } from "../frame/page";
import { stampOf, workNote } from "../format";
import { SeeOnDev } from "../parts/changes";
import { Head, HereLinks, tabOf } from "../parts/head";
import { capital, isJob, taskState } from "../parts/rows";
import { RunsCard } from "../parts/runs";
import { Section } from "../parts/Section";
import type { Route } from "../router";

type At = PlaceAt<"task">;

/** The tabs of a Task, the first first. */
const TABS = ["task", "runs"] as const;

/** "Open · made in loop LOOP-4, which landed 03-20 09:00" / "Finished · made in loop LOOP-4" / "Open · made by you or Provost, in no pass". */
function oneLine(page: TaskPage, label: string, zone: string): string {
  const thing = page.thing;
  const said: string[] = [capital(taskState(thing))];
  if (isJob(thing)) {
    said.push("one of Provost\u2019s own jobs, not a note on a Feature");
    return said.join(" · ");
  }
  const pass = page.loop;
  if (pass === null) said.push("made outside a " + label + ": by you, by Provost on your words, or before agents worked Features");
  else if (pass.landed_ms === null) said.push("made in " + label + " " + pass.id + ", started " + stampOf(pass.launched_ms, zone) + " and not landed");
  else said.push("made in " + label + " " + pass.id + ", which landed " + stampOf(pass.landed_ms, zone));
  return said.join(" · ");
}

function View(props: PageProps<At>) {
  const { frame, page } = props.data;
  const tab = tabOf(props.route.address, TABS);
  const thing = page.thing;
  const product = frame.banner?.product ?? null;
  const label = frame.banner?.pace.label ?? "loop";
  const state = taskState(thing);
  const { rail, panel, spec } = useRecordRail(props);
  if (panel) return panel;
  if (spec) {
    const related = page.features.length ? page.features : thing.linked ? [thing.linked] : [];
    return <>
      <h2>Result</h2>
      <p>{oneLine(page, label, frame.zone)}</p>
      {thing.result && <p>{workNote(thing.result)}</p>}
      {related.length > 0 && <>
        <h2>Related Features</h2>
        <div class="detailGroup">{related.map(item =>
          <Row key={item.id} label={item.name} value={item.id} href={item.href} />)}</div>
      </>}
    </>;
  }
  if (rail && !spec && tab === "task") {
    const linked = page.features.length ? page.features : thing.linked ? [thing.linked] : [];
    return <RecordMenu {...props} status={oneLine(page, label, frame.zone)}>
      {(thing.text || thing.result) && <div class="detailContext">
        {thing.text && <p>{thing.text}</p>}{thing.result && <p>{workNote(thing.result)}</p>}
      </div>}
      {linked.length > 0 && <div class="detailGroup">
        {linked.map(item => <Row key={item.id} label={item.name} value={item.id} href={item.href} />)}
      </div>}
    </RecordMenu>;
  }
  return (
    <>
      {!rail && <Head
        kind={
          <span class="in-of" title={thing.open && page.features.length > 0 ? "It holds \u201cdone\u201d on " + page.features.map((feature) => feature.id).join(", ") + ", until it is finished or dropped with a reason." : undefined}>
            Task &middot;{" "}
            {page.features.length === 0
              ? thing.linked ? <a href={thing.linked.href}>{thing.linked.name}</a> : "of no Feature"
              : page.features.map((feature, i) => (
                  <>
                    {i === 0 ? "of " : i === page.features.length - 1 ? " and " : ", "}
                    <a key={feature.id} href={feature.href} title={feature.name}>
                      {feature.id}
                    </a>
                  </>
                ))}
          </span>
        }
        id={thing.id} name={thing.name} one={oneLine(page, label, frame.zone)}
      >
        <Sources {...props} />
      </Head>}
      {tab === "task" && (
        <Section page="task" name="owed" title="What is owed" fact={state}>
          {thing.text !== null && <p class="q1 asked">{thing.text}</p>}
          {thing.result !== null && (
            <p class="sub2 result">
              <b>{state === "finished" ? "How it was finished:" : "Said of it before:"}</b> {workNote(thing.result)}
            </p>
          )}
          {thing.text === null && thing.result === null && <p class="fine nothing">Nothing is written of what is owed.</p>}
        </Section>
      )}
      {tab === "runs" && product !== null && (
        <Section page="task" name="runs" title="Runs" fact={"of " + thing.id + ", newest first"}>
          <RunsCard bare product={product.id} line={lineOf(props.route)} thing={thing.id} stamp={props.data} now={frame.now_ms} zone={frame.zone} again={props.again} />
        </Section>
      )}
    </>
  );
}

/** Actions for this Task and its related records. */
function menu(data: At, route: Route, at: MenuAt) {
  const { frame, page } = data;
  const banner = frame.banner;
  return (
    <>
      <HereLinks frame={frame} needs={0} thing={page.thing.id} close={at.close} />
      {banner !== null && (
          <SeeOnDev product={banner.product.id} line={lineOf(route)} dev={frame.dev} view={frame.in_view} quiet done={at.close} />
      )}
    </>
  );
}

export const page: PageDef<At> = {
  read: (route) => read<At>("place", { product: route.product, thing: route.thing, f: route.f, line: lineOf(route) }),
  frame: (data) => data.frame,
  menu,
  nav: (): NavDef => ({
    tabs: [
      { key: "task", label: "Task" },
      { key: "runs", label: "Runs" },
    ],
  }),
  View,
};
