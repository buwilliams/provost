import { useContext, useState } from "preact/hooks";
import { SourceDrop } from "./Drafts";
import { needsCount } from "../format";
import { Mark } from "./Mark";
import type { Frame } from "../api";
import type { Route } from "../router";
import { go, withLine, productTab, pageUnder, isRecordTab } from "../router";

export function destinations(base: string) {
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
    Settings: tab("settings"),
  };
}
export function ProductNav({ frame, route }: { frame: Frame; route: Route; runs?: { count: number; attention: boolean } }) {
  const drop = useContext(SourceDrop);
  const [drag, setDrag] = useState(false);
  const b = frame.banner;
  if (!b) return null;
  const count = needsCount(b.needs);
  const items = destinations(withLine(b.product.href, { v: route.line ?? undefined }));
  const tab = new URLSearchParams(route.address.split("?")[1]?.split("#")[0]).get("tab");
  const editor = route.name === "configure" && isRecordTab(tab);
  const key = route.name === "product" || editor
    ? tab
    : route.name === "variations"
      ? (route.thing?.startsWith("OUT-") ? "outcome" : route.thing?.startsWith("FEA-") ? "feature" : "settings")
      : route.name;
  const canReceive = () => drop && !b.record.read_only && !drop.files.length && !drop.holds.size;
  const onFiles = {
    title: "Drop files to save and organize them with the Agent. This can use credits.",
    onDragOver: (event: DragEvent) => {
      if (!event.dataTransfer?.types.includes("Files")) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = canReceive() ? "copy" : "none";
      setDrag(!!canReceive());
    },
    onDragLeave: () => setDrag(false),
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      setDrag(false);
      if (!drop || !canReceive() || !event.dataTransfer?.files.length) return;
      const address = items.Sources + "&sources=add";
      drop.take(address, Array.from(event.dataTransfer.files));
      go(address);
    },
  };
  const active =
    key === "sources" ? "Sources" : key === "needs" || key === "need"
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
    <nav class="productnav" aria-label="Product">
      {Object.entries(items).map(([name, url]) => (
        <a class={"destination" + (name === "Sources" && drag ? " srcDrag" : "")} key={name}
          {...(name === "Sources" ? onFiles : {})} href={url} aria-current={name === active ? "page" : undefined}>
          {name}
          {name === "Needs you" && count > 0 ? " (" + count + ")" : ""}
        </a>
      ))}
      {key && key !== "product" && <Mark banner={b} zone={frame.zone} />}
    </nav>
  );
}
