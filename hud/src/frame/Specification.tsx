import type { ComponentChildren } from "preact";
import type { PlaceAt } from "../api";
import { deletionReview, pageUnder, productTab } from "../router";
import { Doc } from "../parts/Doc";
import { WorkControl, WorkStrip } from "../parts/work";
import { SeeOnDev } from "../parts/changes";
import { addressOf } from "./workspaceTabs";
import { InSpecification } from "./detailContext";

type Contract = PlaceAt<"product" | "feature" | "release" | "outcome" | "task">;
export function specName(id?: string) {
  if (!id) return "spec.md";
  const group = { OUT: "outcomes", REL: "releases", FEA: "features", TSK: "tasks", FND: "tasks" }[id.slice(0, 3)];
  return group + "/" + id + "/spec.md";
}

export function Specification({ data, again, children }: { data: Contract; again(): void; children: ComponentChildren }) {
  const { frame, page, stop } = data;
  const banner = frame.banner!;
  const product = banner.product.id;
  const id = stop === "product" ? undefined : page.thing.id;
  const base = addressOf(product, frame.line);
  const configure = pageUnder(base, "configure");
  const locked = banner.record.read_only;
  const name = specName(id);
  const doc = page.doc ?? { name, revision: 0, bytes: 0, changed_ms: frame.now_ms };
  const remove = id && deletionReview(product, id, frame.line);
  return (
    <article class="wsSpec">
      <header>
        <h1>{page.thing.name}</h1>
        {"control" in page && page.control && (
          <WorkControl product={product} thing={id} line={frame.line} locked={locked} control={page.control} again={again} />
        )}
      </header>
      <Doc key={name} product={product} doc={doc} line={frame.line} zone={frame.zone} edit={!locked} again={again} />
      {data.stop === "product" ? (
        <>
          <h2>Current work</h2>
          <WorkStrip productHref={base} work={data.page.work} zone={frame.zone} />
          <div class="wsLinks">
            <a href={productTab(base, "settings")}>Product settings</a>
            <a href={pageUnder(base, "limits")}>Run limits</a>
            <a href={pageUnder(base, "leaving")}>Work details</a>
            {data.page.bring && <a href={pageUnder(base, "brought")}>Product setup</a>}
          </div>
        </>
      ) : (
        <InSpecification.Provider value>{children}</InSpecification.Provider>
      )}
      {id && (
        <div class="wsLinks">
          {!locked && <a href={productTab(configure, stop + "s") + "&record=" + id}>Change {id}</a>}
          {(stop === "feature" || stop === "task") && (
            <SeeOnDev product={product} line={frame.line} dev={frame.dev} view={frame.in_view} />
          )}
          {!locked && remove && <a href={remove}>Delete {id}…</a>}
        </div>
      )}
    </article>
  );
}
