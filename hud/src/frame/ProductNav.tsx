import { Mark } from "./Mark";
import type { Frame } from "../api";
import type { Route } from "../router";
import { withLine, productTab, pageUnder } from "../router";

export function destinations(base: string) {
  const tab = (key: string) => productTab(base, key);
  return {
    Overview: base,
    "Needs you": tab("needs"),
    Outcomes: tab("outcomes"),
    Releases: tab("releases"),
    Features: tab("features"),
    Runs: tab("runs"),
    Activity: pageUnder(base, "history"),
    Settings: tab("settings"),
  };
}
export function ProductNav({ frame, route, runs }: { frame: Frame; route: Route; runs?: { count: number; attention: boolean } }) {
  const b = frame.banner;
  if (!b) return null;
  const items = destinations(withLine(b.product.href, { v: route.line ?? undefined }));
  const tab = new URLSearchParams(route.address.split("?")[1]?.split("#")[0]).get("tab");
  const key =
    route.name === "product" ? tab : route.name === "variations" ? (route.thing?.startsWith("OUT-") ? "outcome" : route.thing?.startsWith("FEA-") ? "feature" : null) : route.name;
  const active =
    key === "needs" || key === "need"
      ? "Needs you"
      : ["outcome", "outcomes"].includes(key || "")
        ? "Outcomes"
        : ["release", "releases", "deploy"].includes(key || "")
          ? "Releases"
          : ["feature", "features", "task", "tasks"].includes(key || "")
            ? "Features"
            : ["runs", "run", "terminal"].includes(key || "")
              ? "Runs"
              : ["history", "changed", "outside"].includes(key || "")
                ? "Activity"
                : ["settings", "configure", "cost", "limits", "leaving"].includes(key || "")
                  ? "Settings"
                  : "Overview";
  return (
    <nav class="productnav" aria-label="Product">
      {Object.entries(items).map(([name, url]) => (
        <a class="destination" key={name} href={url} aria-current={name === active ? "page" : undefined}>
          {name}
          {name === "Runs" && runs && (
            <>
              {runs.count > 0 && <span class="n"> ({runs.count})</span>}
              {runs.attention && (
                <span class="dot" aria-label="Work needs attention">
                  {" "}
                  •
                </span>
              )}
            </>
          )}
          {name === "Needs you" && b.needs.open > 0 ? " (" + b.needs.open + ")" : ""}
        </a>
      ))}
      {key && key !== "product" && <Mark banner={b} zone={frame.zone} />}
    </nav>
  );
}
