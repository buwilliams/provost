import { createContext, type ComponentChildren } from "preact";

// Keep the page, its draft providers and its error boundary in place while
// changing the menu. A standalone page still renders its full overview.
export const InDetailsRail = createContext(false);
export const DetailMenu = createContext<ComponentChildren>(null);

export const PageFragment = createContext<string | null>(null);
export const InSpecification = createContext(false);
