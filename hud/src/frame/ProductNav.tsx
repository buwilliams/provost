import { useLayoutEffect, useRef } from "preact/hooks";
import { useFileDrop } from "./Drafts";
import { needsCount } from "../format";
import { Mark } from "./Mark";
import type { Frame } from "../api";
import type { Route } from "../router";
import { withLine, productTab, pageUnder, isRecordTab } from "../router";

export function destinations(base: string, of: string | null = null) {
  const tab = (key: string) => productTab(base, key);
  return {
    Overview: base,
    "Needs you": tab("needs"),
    Sources: tab("sources"),
    Outcomes: tab("outcomes"),
    Releases: tab("releases"),
    Features: tab("features"),
    Tasks: tab("tasks"),
    Runs: tab("runs"),
    Activity: pageUnder(base, "history"),
    Variations: pageUnder(base, of ? "variations?of=" + encodeURIComponent(of) : "variations"),
    Settings: tab("settings"),
  };
}
export function ProductNav({ frame, route }: { frame: Frame; route: Route; runs?: { count: number; attention: boolean } }) {
  const accept = useFileDrop();
  const bar = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const nav = bar.current;
    if (!nav) return;
    const showCurrent = () => {
      if (nav.scrollWidth > nav.clientWidth) {
        nav.querySelector('[aria-current="page"]')?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
      }
    };
    showCurrent();
    if (typeof ResizeObserver === "undefined") return;
    const resize = new ResizeObserver(showCurrent);
    resize.observe(nav);
    return () => resize.disconnect();
  }, [route.address]);
  const b = frame.banner;
  if (!b) return null;
  const count = needsCount(b.needs);
  const of = route.thing && /^(OUT|FEA)-\d+$/.test(route.thing) ? route.thing : null;
  const items = destinations(withLine(b.product.href, { v: route.line ?? undefined }), of);
  const tab = new URLSearchParams(route.address.split("?")[1]?.split("#")[0]).get("tab");
  const editor = route.name === "configure" && isRecordTab(tab);
  const key = route.name === "product" || editor ? tab : route.name;
  const files = (event: DragEvent) => accept(event, b.record.read_only ? null : items.Sources + "&sources=add");
  const active =
    key === "variations" ? "Variations" : key === "sources" ? "Sources" : key === "needs" || key === "need"
      ? "Needs you"
      : ["outcome", "outcomes"].includes(key || "")
        ? "Outcomes"
        : ["release", "releases", "deploy"].includes(key || "")
          ? "Releases"
          : (key === "task" || key === "tasks") && route.name !== "feature" ? "Tasks"
          : ["feature", "features", "tasks"].includes(key || "")
            ? "Features"
            : ["runs", "run", "leaving"].includes(key || "")
              ? "Runs"
              : ["history", "changed", "outside", "report"].includes(key || "")
                ? "Activity"
                : ["settings", "delivery", "configure", "cost", "limits"].includes(key || "")
                  ? "Settings"
                  : "Overview";
  return (
    <nav ref={bar} class="productnav" aria-label="Product">
      {Object.entries(items).map(([name, url]) => (
        <a class="destination" key={name}
          {...(name === "Sources" ? { onDragOver: files, onDrop: files } : {})} href={url} aria-current={name === active ? "page" : undefined}>
          {name}
          {name === "Needs you" && count > 0 ? " (" + count + ")" : ""}
        </a>
      ))}
      {key && key !== "product" && <Mark banner={b} zone={frame.zone} />}
    </nav>
  );
}
