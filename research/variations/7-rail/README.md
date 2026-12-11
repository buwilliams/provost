# 7. The rail of the zoom: treatments to choose from

Open `index.html`. It shows the left rail as it is today beside three ways to finish it, all standing at the same place. Nothing here is built into the HUD: these are pictures for you to choose from.

These are the pictures the left rail was chosen from; treatment A, the scale, was chosen and is built. The page is kept as it was written for the author at the time: "you" is the author, and "the session" is the working session that drew them.

The record of decisions that the item numbers point to is kept privately.

## Your words

> "Also, the left rail zoom bar isn't very cool visually. I like it's simplicity, but could we spruce it up a bit? I mean this is the result of three years of work. The quality should reflect my effort." (item 139)

The session's reading, not your words: this is about how the rail looks, not what it does.

## The treatments

| | Page | In a line |
|---|---|---|
| Today | `today.html` | The rail as built: a line with a dot at each stop, the one you stand at filled white. Drawn with the rules of `hud/src/style.css` as they stand. |
| A | `a-scale.html` | The scale: one fine line with a long tick at each stop and finer ticks the further in you go, and one pointed marker that slides to where you stand. |
| C | `c-type.html` | Type alone: the stop you stand at is set large and white, the others step down in size and tone, and one small mark stands beside your place on a hairline. |
| D | `d-path.html` | The path: today's line and dots, finished. One thread that thins from top to bottom, dots that get smaller as the thing does, filled down to where you stand, a thin ring on your place. |
| B, set aside | `b-nesting.html` | The nesting: each stop a box inside the one above it, the one you stand at lit. |

B was drawn and left out of the side-by-side row; it can still be opened. The session's reasons: it is the busiest of the four and you like the rail's simplicity; the lit box holds the stops below where you stand, so it reads as if you stood at them too; and "Screen on DEV" does not fit the innermost box on one line.

The session would pick A, and says why on `index.html`. That is the session's view; the choice is yours.

## The same in all of them

- The seven stops of the HUD in their order: Products, Product, Outcome, Release, Feature, Task, Screen on DEV.
- Zoom out above, Zoom in below, the minus and plus keys, and what a press does.
- You stand at one of the first six stops. Screen on DEV opens the product in a new tab and so does Zoom in from a Task, as `hud/src/frame/Rail.tsx` does now. In these pictures that tab is a stand-in page, `screen.html`: the product's own screen is not drawn here.
- The rail's width (156px), and the hybrid's type and colours. No figures added and no new control.
- The place changes in 160 ms, and at once when the system asks for reduced motion.
- One frame, one made-up Product (Lantern) and one clock behind every rail, so only the rail differs.
- Plain HTML, CSS and inline SVG. Nothing is fetched from the network.

## How it was checked

Each page was opened in headless Chrome at 1440 wide and driven: every stop pressed, Zoom out and Zoom in, the minus and plus keys, Enter on a focused stop, a breadcrumb, a row, a stop with nothing to go to, and Screen on DEV. All moved the place as they should, with no page errors and no rail text clipped at any of the six places. The pointer over a stop and keyboard focus were photographed. The 160 ms movement was not watched: a still picture cannot show it.

The PNGs beside the pages are the rail alone at Products, at a Feature and at a Task, at twice the density. They were taken on this machine, so the type is this machine's font; in your Chrome it is your system's, as in the HUD.

## Where the pictures differ from the HUD as built

- **A stop below where you stand.** In the HUD today such a stop is plain words; only Screen on DEV can be pressed there. In these pictures the next stop down, and any stop you have already opened on this path, can be pressed too. Building that is a change to what the rail does, so it is yours to decide and is not part of choosing a look.
- **The arrow keys.** The pictures let the arrow keys walk the rail's stops. The HUD does not; it can be left out.
- **The longer words under a stop.** The HUD puts more under a stop than a number: the variation in view, "not on DEV", a refusal, "your words". None of the pictures draws those.
- **The task that asked for these named the last stop "Run".** The HUD's last stop, and the hybrid's, is Screen on DEV, so that is what is drawn.

## What building one into the HUD touches

Nothing in the kernel for any of them. `hud/test/frame_draws.test.tsx` reads the rail's markup and would need a look.

- **A, the scale.** `hud/src/frame/Rail.tsx`: one drawn scale (an SVG) inside the list of stops, placed by measuring the seven rows and drawn again when the window changes size. `hud/src/style.css`: the `#rail`, `.zb` and `#stops` rules. The dearest of the three.
- **C, type alone.** `hud/src/style.css`: the `#rail`, `.zb` and `#stops` rules, about forty lines. `hud/src/frame/Rail.tsx`: each stop is given its distance from where you stand, and the one mark is added. Zoom out and Zoom in lose their outline.
- **D, the path.** `hud/src/style.css`: about forty lines under "the stops of the rail". `hud/src/frame/Rail.tsx`: two empty elements in the list (the thread and the ring), and the place and each stop's number given to the CSS. The cheapest.
