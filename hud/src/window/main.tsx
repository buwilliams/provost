// The frame's page: Provost's window, drawn over a Product's own screen on DEV by the script that page loads.

import { render } from "preact";
import "../style.css";
import "./window.css";
import { Window } from "./Window";

// The frame holds one page. A link in it opens the HUD in a tab of its own: the HUD's pages are never framed.
document.addEventListener("click", (event) => {
  const target = event.target;
  if (!(target instanceof Element)) return;
  const link = target.closest("a[href]");
  if (!(link instanceof HTMLAnchorElement)) return;
  event.preventDefault();
  window.open(link.href, "_blank", "noopener");
});

const root = document.getElementById("win");
if (root === null) throw new Error("window.html holds no #win to draw in");
render(<Window />, root);
