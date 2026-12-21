import type { ComponentChildren } from "preact";
import { useContext } from "preact/hooks";
import type { PlaceAt } from "../api";
import { deletionReview, pageUnder, productTab, withLine } from "../router";
import { historyHref } from "../parts/head";
import { WorkControl } from "../parts/work";
import { SeeOnDev } from "../parts/changes";
import { Sources } from "../parts/Sources";
import { sourceHref } from "../parts/sourceData";
import { DetailRow as Row } from "./DetailRow";
import { InDetailsRail } from "./detailContext";
import { railHref, railRoot, railView } from "./detailLinks";
import type { PageProps } from "./page";
import { LineMenu } from "./LineMenu";

type RecordPlace = PlaceAt<"outcome" | "release" | "feature" | "task">;
type Props = PageProps<RecordPlace>;

function Actions({ data, route, again }: Props) {
  const { frame, page, stop } = data;
  const banner = frame.banner!;
  const { id } = page.thing;
  const base = withLine(banner.product.href, { v: route.line });
  const configure = pageUnder(base, "configure");
  const locked = banner.record.read_only;
  const remove = deletionReview(banner.product.id, id, route.line);
  const scope = "control" in page && page.control;
  return <>
    <h1>Record actions</h1>
    <p class="detailContext">{page.thing.name}</p>
    {!locked && <div class="detailGroup">
      <Row label={"Change " + id} href={productTab(configure, stop + "s") + "&record=" + id} />
      <Row label="Documents" href={productTab(configure, "documents")} />
      {remove && <Row label={"Delete " + id + "…"} href={remove} />}
    </div>}
    <div class="detailActions">
      {scope && <WorkControl control={scope} product={banner.product.id} thing={id} line={route.line} locked={locked} again={again} />}
      {(stop === "feature" || stop === "task") &&
        <SeeOnDev product={banner.product.id} line={route.line} dev={frame.dev} view={frame.in_view} />}
    </div>
  </>;
}

/** Common destinations follow the record's own details. All record actions
 * are reached from the last row so a list selection never mutates work. */
export function RecordMenu({ data, route, status, children }: Pick<Props, "data" | "route"> & {
  status: string; children: ComponentChildren;
}) {
  const { page, frame, stop } = data;
  const banner = frame.banner!;
  const root = railRoot(route.address);
  const thing = page.thing;
  const needs = "needs" in thing ? thing.needs : 0;
  const scope = "control" in page ? page.control : null;
  const history = historyHref(frame, thing.id);
  const pause = scope?.paused ? "Paused" : scope?.inherited ? "Paused by " + scope.inherited : null;
  return <nav aria-label={stop.charAt(0).toUpperCase() + stop.slice(1)}>
    <header class="detailIdentity"><h1>{thing.name}</h1><p>{[status, pause].filter(Boolean).join(" · ")}</p></header>
    {needs > 0 && banner.needs?.href && <div class="detailGroup">
      <Row label="Needs you" icon="info" value={needs} attention href={banner.needs.href} />
    </div>}
    {children}
    <div class="detailGroup">
      {"doc" in page && <Row label="Specification" icon="report" href={railHref(root,"document")} />}
      <Row label="Sources" icon="sources" value={page.source_count || undefined} href={sourceHref(root,"here")} />
      {history && <Row label="Activity" icon="activity" href={withLine(history, { v: route.line })} />}
      {frame.changed && frame.changed.total > 0 &&
        <Row label="Change details" icon="layers" href={frame.changed.href} value={frame.changed.total} attention={frame.changed.not_seen > 0} />}
      <Row label="Runs" icon="runs" href={productTab(root, "runs")} value={data.stop === "feature" ? data.page.runs.length || undefined : undefined} />
      {"lines" in page && <LineMenu route={route} lines={page.lines} of={thing.id} />}
    </div>
    {(!banner.record.read_only || stop === "task" || stop === "feature") && <div class="detailGroup">
      <Row label="Record actions" attention={data.stop === "feature" && data.page.thing.status === "parked"} icon="sliders" href={railHref(root,"actions")} />
    </div>}
  </nav>;
}

export function useRecordRail(props: Props) {
  const rail = useContext(InDetailsRail) && !!props.data.frame.banner;
  const view = rail ? railView(props.route) : null;
  const page = props.data.page;
  let panel = null;
  if (rail && new URLSearchParams(props.route.address.split("?")[1]).has("sources")) panel = <Sources {...props} />;
  else if (view === "actions") panel = <Actions {...props} />;
  else if (view === "lines" && "lines" in page) panel = <LineMenu route={props.route} lines={page.lines} of={page.thing.id} />;
  return { rail, view, panel, root: railRoot(props.route.address) };
}
