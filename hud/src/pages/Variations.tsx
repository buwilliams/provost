import { createContext } from "preact";
import { useContext } from "preact/hooks";
import { read, type Compared } from "../api";
import { lineOf, type PageDef, type PageProps } from "../frame/page";
import { VariationManager } from "../frame/VariationManager";
import type { WorkspaceState } from "../frame/useWorkspace";
import { addressOf, recordOf } from "../frame/workspaceTabs";
import { go } from "../router";

export const VariationActions = createContext<Pick<WorkspaceState, "select" | "removed" | "hasDraft"> | null>(null);

function View({ data, route, again }: PageProps<Compared>) {
  const actions = useContext(VariationActions);
  const product = data.frame.banner!.product;
  return (
    <VariationManager
      data={data}
      put={route.put}
      again={again}
      select={actions?.select ?? (line => go(addressOf(product.id, line.n, recordOf(route))))}
      compare={!!actions}
      removed={
        actions?.removed ??
        (line => {
          if (line.n === data.frame.line) go(product.href);
        })
      }
      hasDraft={actions?.hasDraft ?? (() => false)}
    />
  );
}

export const page: PageDef<Compared> = {
  // The rail's record is a return address. All copies belong to the Product.
  read: route => read<Compared>("place", { product: route.product, line: lineOf(route), compare: "true" }),
  frame: data => data.frame,
  nav: () => ({ tabs: [{ key: "variations", label: "Variations" }] }),
  View,
};
