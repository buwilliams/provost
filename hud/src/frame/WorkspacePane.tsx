import type { ComponentChildren } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import type { Place, Session } from "../api";
import { pageUnder, productTab, withLine } from "../router";
import { Sources } from "../parts/Sources";
import { AgentTerminal } from "../terminal/AgentTerminal";
import { DetailsRail } from "./DetailsRail";
import { PendingWork } from "./PendingWork";
import { InDetailsRail, PageFragment } from "./detailContext";
import { railHref, railView } from "./detailLinks";
import { runsHref, sessionDescription } from "./SessionMenu";
import { runHref, sessionHref, type Dock } from "./SessionDock";
import { Specification } from "./Specification";
import { VariationActions } from "../pages/Variations";
import { activeTab, destination, type WorkspaceTab } from "./workspaceTabs";
import type { WorkspaceState } from "./useWorkspace";
import { Icon } from "./WorkspaceIcon";

const icons = {
  Specification: "spec",
  Session: "agent",
  Sources: "sources",
  Activity: "activity",
  Runs: "runs",
  Variations: "variation",
  Velocity: "activity",
  Pace: "clock",
  Delivery: "upload",
} as const;
const dragType = "application/x-provost-tab";
type Props = {
  state: WorkspaceState;
  index: number;
  dock: Dock;
  showRail?: () => void;
  start: ComponentChildren;
  startView?: ComponentChildren;
};
function Page({ state, tab, focused }: { state: WorkspaceState; tab: WorkspaceTab; focused: boolean }) {
  const page = state.document(tab);
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const node = ref.current;
    if (!node) return;
    node.scrollTop = state.scroll.get(tab.key) ?? 0;
    return () => {
      state.scroll.set(tab.key, node.scrollTop);
    };
  }, [tab.key, !!page]);
  if (!page)
    return (
      <p class="sessionMessage" role="status">
        Opening {tab.label}…
      </p>
    );
  const { frame, route, data, children } = page;
  const again = page.again ?? (() => {});
  const fragment = new URL(tab.href, location.origin).hash;
  const at = destination(route, fragment);
  const base = frame.banner && withLine(frame.banner.product.href, { v: frame.line });
  let body: ComponentChildren;
  if (at.spec && frame.banner && data && "stop" in (data as Place)) {
    body = (
      <InDetailsRail.Provider value>
        <div class="detailRail">
          <Specification data={data as Exclude<Place, { stop: "products" }>} again={again}>
            {children}
          </Specification>
        </div>
      </InDetailsRail.Provider>
    );
  } else if (route.name === "variations") {
    body = (
      <InDetailsRail.Provider value>
        <div class="detailRail">
          <VariationActions.Provider value={state}>{children}</VariationActions.Provider>
        </div>
      </InDetailsRail.Provider>
    );
  } else if (route.name === "products" && route.address.includes("sources=")) {
    body = <Sources data={data as Place} route={route} again={again} />;
  } else if (route.name === "products" && railView(route) === "decisions") {
    body = (
      <div class="detailRail">
        <PendingWork overview open toggle={() => {}} portfolio={(data as Place & { stop: "products" }).page} />
      </div>
    );
  } else
    body = (
      <PageFragment.Provider value={fragment}>
        <DetailsRail frame={frame} fragment={fragment} route={route} data={data} again={again}>
          {children}
        </DetailsRail>
      </PageFragment.Provider>
    );
  return (
    <div ref={ref} class="main wsDocument" data-focused={focused}>
      {body}
      {base && at.tab === "velocity" && (
        <div class="wsLinks">
          <a href={productTab(pageUnder(base, "configure"), "budget")}>Budget and dates</a>
          <a href={productTab(pageUnder(base, "cost"), "comes")}>Costs</a>
          <a href={productTab(base, "estimate")}>Estimate</a>
          <a href={railHref(base, "summary")}>Product summary</a>
          <a href={pageUnder(base, "report")}>Report</a>
        </div>
      )}
      {base && at.tab === "deploy" && (
        <div class="wsLinks">
          <a href={productTab(base, "delivery")}>Delivery settings</a>
        </div>
      )}
    </div>
  );
}
function Terminal({ dock, row, focused }: { dock: Dock; row?: Session; focused: boolean }) {
  if (!row)
    return (
      <p class="sessionMessage" role="status">
        This session is no longer available.
      </p>
    );
  if (!row.live)
    return (
      <p class="sessionMessage" role="status">
        {row.detail || "Session closed."}{" "}
        {row.kind === "agent" && (
          <button class="go" disabled={dock.busy} onClick={() => dock.visit(row)}>
            Resume session
          </button>
        )}
      </p>
    );
  return dock.visiblePage ? (
    <AgentTerminal
      id={row.id}
      positions={dock.offsets}
      refresh={dock.refresh}
      focus={focused && dock.chosen?.id === row.id ? dock.focus : 0}
    />
  ) : null;
}
export function WorkspacePane({ state, index, dock, showRail, start, startView }: Props) {
  const { layout } = state;
  const focused = layout.focus === index;
  const group = layout.groups[index]!;
  const active = activeTab(layout, index);
  const row = active?.session ? state.session(active.session) : focused ? state.inline : undefined;
  const tab = row ? state.describe(row) : active;
  const strip = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    strip.current
      ?.querySelector("[aria-selected=true]")
      ?.parentElement?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [active?.key]);
  const two = layout.groups.length > 1;
  const other = activeTab(layout, 1 - index);
  const comparing = tab?.product && tab.product === other?.product && tab.line !== other?.line;
  const duplicate = !focused && !!tab?.session && state.active?.session === tab.session;
  const show = showRail && (
    <button type="button" class="wsPanel" onClick={showRail} title="Show rail" aria-label="Show rail">
      <Icon name="left" />
    </button>
  );
  const sessionActions = row && (
    <>
      {!dock.linked && (
        <a class="wsJump" href={sessionHref(row)}>
          Go to session record
        </a>
      )}
      {row.run && <a href={runHref(row, row.run)}>Current Run</a>}
      {row.kind === "agent" && row.run && <a href={runsHref(row)}>View Runs</a>}
    </>
  );
  return (
    <section
      class="wsPane"
      data-focus={focused}
      data-empty={!group.tabs.length}
      data-terminal={!!tab?.session}
      aria-label={"Pane " + (index + 1)}
      onPointerDownCapture={e => {
        if (!focused && !(e.target as Element).closest(".wsTabs")) state.focus(index);
      }}
      onFocusIn={e => {
        if (!focused && !(e.target as Element).closest(".wsTabs")) state.focus(index);
      }}
    >
      {group.tabs.length ? (
        <header
          class="wsTabs"
          onDragOver={e => {
            if (e.dataTransfer?.types.includes(dragType)) {
              e.preventDefault();
              e.dataTransfer.dropEffect = "move";
            }
          }}
          onDrop={e => {
            const text = e.dataTransfer?.getData(dragType);
            if (!text) return;
            e.preventDefault();
            const [from, key] = text.split("\n");
            state.move(Number(from), key!, index, (e.target as Element).closest<HTMLElement>(".wsTab")?.dataset.key);
          }}
        >
          {show}
          <div
            role="tablist"
            aria-label={"Open tabs in pane " + (index + 1)}
            ref={strip}
            onKeyDown={event => {
              const button = event.target as HTMLButtonElement;
              if (!button.matches('[role="tab"]') || !["ArrowLeft", "ArrowRight", "Home", "End", "Delete"].includes(event.key))
                return;
              const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("[role=tab]")];
              const i = items.indexOf(button);
              event.preventDefault();
              if (event.key === "Delete") {
                if (!event.repeat) state.close(index, group.tabs[i]!);
                return;
              }
              const next =
                event.key === "Home"
                  ? 0
                  : event.key === "End"
                    ? items.length - 1
                    : (i + items.length + (event.key === "ArrowLeft" ? -1 : 1)) % items.length;
              items[next]?.click();
              items[next]?.focus();
            }}
          >
            {group.tabs.map((item, i) => {
              const s = state.session(item.session);
              const t = s ? state.describe(s) : item;
              const title = state.breadcrumb(t) + (s ? " · " + sessionDescription(s) : "");
              const chosen = t.key === active?.key;
              return (
                <div
                  class="wsTab"
                  data-key={t.key}
                  key={t.key}
                  role="presentation"
                  draggable
                  onDragStart={e => {
                    if (e.dataTransfer) {
                      e.dataTransfer.effectAllowed = "move";
                      e.dataTransfer.setData(dragType, index + "\n" + t.key);
                    }
                  }}
                >
                  <button
                    role="tab"
                    type="button"
                    title={title}
                    aria-label={title}
                    aria-selected={chosen}
                    aria-controls={"wsPanel" + index}
                    tabIndex={chosen || (!i && !active) ? 0 : -1}
                    onClick={() => state.focus(index, t.key)}
                  >
                    <Icon name={icons[t.view as keyof typeof icons] ?? "layers"} />
                    <span>{t.label}</span>
                    {state.dirty(t) && <i aria-label="Unsaved changes" />}
                  </button>
                  <button
                    type="button"
                    class="wsClose"
                    title={"Close " + title}
                    aria-label={"Close " + title}
                    disabled={!!t.session && dock.busy}
                    onClick={() => state.close(index, item)}
                  >
                    ×
                  </button>
                </div>
              );
            })}
          </div>
          {focused && (
            <div class="wsTools">
              {two && (
                <button type="button" title="Merge panes" aria-label="Merge panes" onClick={state.merge}>
                  <Icon name="merge" />
                </button>
              )}
              {(["right", "below"] as const).map(axis => (
                <button
                  type="button"
                  title={"Split " + axis}
                  aria-label={"Split " + axis}
                  disabled={!active}
                  onClick={() => state.split(axis)}
                >
                  <Icon name={axis} />
                </button>
              ))}
            </div>
          )}
        </header>
      ) : (
        show
      )}
      <div
        class="wsContent"
        id={"wsPanel" + index}
        role={group.tabs.length ? "tabpanel" : undefined}
        aria-label={tab ? state.breadcrumb(tab, !!comparing) : "Provost Agent"}
      >
        {tab && (
          <div class="wsCrumb">
            <span>{state.breadcrumb(tab, !!comparing)}</span>
            <div>
              {sessionActions}
              {focused && !tab.session && startView}
            </div>
          </div>
        )}
        {duplicate ? (
          <button class="wsMirror" onClick={() => state.focus(index)}>
            Focus {tab!.label} session here
          </button>
        ) : tab?.session ? (
          <Terminal dock={dock} row={row} focused={focused} />
        ) : tab ? (
          <Page state={state} tab={tab} key={tab.key} focused={focused} />
        ) : (
          start
        )}
      </div>
    </section>
  );
}
