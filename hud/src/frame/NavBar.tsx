// Local views of a record. The breadcrumb handles variation selection.
import { tabHref, tabOf } from "../parts/head";
import type { Route } from "../router";
import type { NavDef } from "./page";
import "./navbar.css";

/**
 * The bar. `def` is what the page in view gave (`PageDef.nav`); `route` is the address it was drawn for.
 */
export function NavBar(props: { def: NavDef; route: Route }) {
  const { def } = props;
  const address = (def.address ?? props.route.address).replace(/&record=[A-Z]+-\d+/,"");
  const first = def.tabs[0].key;
  const on = tabOf(address, [first, ...def.tabs.slice(1).map((tab) => tab.key)]);
  return (
    <nav id="navbar" aria-label="This place">
      <div class="tabs" role="tablist">
        {def.tabs.map((tab) => (
          <a key={tab.key} role="tab" aria-selected={tab.key === on} class={tab.key === on ? "on" : undefined} href={tabHref(address, tab.key, def.named === true ? "" : first)}>
            {tab.label}
            {tab.count != null && tab.count > 0 && <span class="n">{tab.count}</span>}
            {tab.loud === true && (
              <span class="dot" title="Something here needs a look">
                <span class="sr">, something here needs a look</span>
              </span>
            )}
          </a>
        ))}
      </div>
    </nav>
  );
}
