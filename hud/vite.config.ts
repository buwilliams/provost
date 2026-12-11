import { defineConfig } from "vitest/config";
import preact from "@preact/preset-vite";

// The kernel serves hud/dist at "/": index.html for the HUD's addresses, /assets for the built files.
// Script and style are loaded by file only; the kernel's Content-Security-Policy refuses anything inline.
// A second page, window.html, is the frame the window on DEV is drawn in (the kernel serves it at /window);
// public/dev/provost.js, the plain script a Product's DEV pages load, is copied as it is to dist/dev/provost.js.
export default defineConfig({
  base: "/",
  plugins: [preact()],
  build: {
    outDir: "dist",
    assetsDir: "assets",
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    rollupOptions: { input: { index: "index.html", window: "window.html" } },
  },
  test: {
    environment: "happy-dom",
    include: ["test/**/*.test.ts", "test/**/*.test.tsx"],
  },
});
