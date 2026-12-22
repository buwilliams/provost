// The palette (items 152 and 153): the colours are named once, at the head of src/style.css, and nowhere else.
// No colour is written out in any other sheet, component or page of the HUD; the three files that cannot read that
// sheet (the sign-in pages' sheet, the script a Product's DEV page loads, the mark) carry its values and no others;
// and every text and border role keeps the contrast the table at the head of the palette says it has.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const HUD = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (path: string): string => readFileSync(join(HUD, path), "utf8");
const SHEET = read("src/style.css");

/** The website's own colours and faces, as its own stylesheet names them. */
const WEBSITE: Record<string, string> = {
  "--night": "#120b08",
  "--walnut-deep": "#1c110b",
  "--walnut": "#2b1a11",
  "--walnut-mid": "#4a2e1c",
  "--wood": "#6a4429",
  "--wall": "#a87a4b",
  "--paper": "#f4e7cf",
  "--paper-warm": "#ecd9b6",
  "--card": "#fbf3e2",
  "--kraft": "#c39a62",
  "--ink": "#1a100b",
  "--ink2": "#4a3a2c",
  "--lamp": "#ffd27a",
  "--lamp-hot": "#fff0c4",
  "--amber": "#f5a83a",
  "--acc": "#b83c08",
  "--serif": 'Georgia,"Iowan Old Style","Times New Roman",serif',
  "--sans": 'system-ui,-apple-system,"Segoe UI",Roboto,Helvetica,Arial,sans-serif',
};

/** A colour written out: #abc, #aabbcc, rgb(...), hsl(...). A character written as &#9662; is not one. */
const LITERAL = /(?<![&\w])#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/g;

/** The block that opens with `:root{`: where it starts and ends in the text. */
function rootBlock(text: string): { from: number; to: number } {
  const from = text.indexOf(":root{");
  if (from < 0) throw new Error("no :root block");
  return { from, to: text.indexOf("}", from) + 1 };
}

/** The custom properties a :root block declares, as written. */
function declared(text: string): Map<string, string> {
  const { from, to } = rootBlock(text);
  const body = text.slice(from + ":root{".length, to - 1).replace(/\/\*[\s\S]*?\*\//g, "");
  const found = new Map<string, string>();
  for (const part of body.split(";")) {
    const at = part.indexOf(":");
    if (at < 0) continue;
    found.set(part.slice(0, at).trim(), part.slice(at + 1).trim());
  }
  return found;
}

/** A property's value with every var() it names replaced by what that names. */
function resolved(names: Map<string, string>, name: string): string {
  let value = names.get(name);
  if (value === undefined) throw new Error("the palette has no " + name);
  for (let turn = 0; turn < 8 && value.includes("var("); turn++) {
    value = value.replace(/var\((--[\w-]+)\)/g, (_, inner: string) => {
      const next = names.get(inner);
      if (next === undefined) throw new Error(name + " names " + inner + ", which the palette has not");
      return next;
    });
  }
  return value;
}

const PALETTE = declared(SHEET);
const role = (name: string): string => resolved(PALETTE, name);

function luminance(hex: string): number {
  if (!/^#[0-9a-f]{6}$/.test(hex)) throw new Error("not a colour of six digits: " + hex);
  const [r, g, b] = [1, 3, 5].map((at) => {
    const part = parseInt(hex.slice(at, at + 2), 16) / 255;
    return part <= 0.03928 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG's contrast of one role on another. */
function contrast(of: string, on: string): number {
  const a = luminance(role(of));
  const b = luminance(role(on));
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

function files(folder: string, ends: string[]): string[] {
  const found: string[] = [];
  for (const name of readdirSync(join(HUD, folder))) {
    const path = join(folder, name);
    if (statSync(join(HUD, path)).isDirectory()) found.push(...files(path, ends));
    else if (ends.some((end) => name.endsWith(end))) found.push(path);
  }
  return found;
}

/** A colour written by its name where a colour goes: `color:white`, `fill="black"`, `stroke: "red"`. */
const NAMED = /(?:color|background|border(?:-\w+)*|outline|fill|stroke|box-shadow|text-shadow|caret-color)["']?\s*[:=]\s*["']?[^;{}"']*?(?<![\w-])(white|black|red|blue|green|gr[ae]y|silver|orange|yellow|gold|brown|tan|beige|ivory)(?![\w-])/gi;

/** Every colour written out in a text, each with its line. */
function literals(text: string): string[] {
  const found: string[] = [];
  text.split("\n").forEach((line, i) => {
    for (const hit of line.matchAll(LITERAL)) found.push(i + 1 + ": " + line.slice(hit.index, hit.index + 24));
    for (const hit of line.matchAll(NAMED)) found.push(i + 1 + ": " + hit[0].slice(-24));
  });
  return found;
}

/** A sheet's rules, innermost first: each selector list with what it declares. Comments are dropped. */
function rules(text: string): { selectors: string[]; body: string }[] {
  const bare = text.replace(/\/\*[\s\S]*?\*\//g, "");
  return [...bare.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((hit) => ({ selectors: hit[1]!.split(",").map((one) => one.trim()), body: hit[2]! }));
}

describe("the palette is the website's", () => {
  it("names the website's colours and faces with the website's values", () => {
    for (const [name, value] of Object.entries(WEBSITE)) expect(PALETTE.get(name), name).toBe(value);
  });

  it("keeps the one loud accent as it was", () => {
    expect(role("--acc")).toBe("#b83c08");
  });

  it("defines every role it uses, down to a colour", () => {
    for (const name of PALETTE.keys()) expect(resolved(PALETTE, name), name).not.toContain("var(");
  });
});

describe("no colour is written out outside the palette", () => {
  // The files that cannot read the HUD's sheet are held to it below. hud/dev/made-up-dev is a made-up Product's own
  // page, not Provost's: its colours are its own, so that the window is plainly seen over another's page.
  const elsewhere = ["public/public/sign.css", "public/dev/provost.js", "src/mark.svg"];
  const all = [...files("src", [".css", ".ts", ".tsx", ".svg"]), ...files("public", [".css", ".js", ".html", ".svg"]), "index.html", "window.html"];

  it("in the HUD's own sheet, past the palette's block", () => {
    const { from, to } = rootBlock(SHEET);
    expect(literals(SHEET.slice(0, from) + SHEET.slice(to))).toEqual([]);
  });

  it("in any other sheet, component, script or page", () => {
    const found: string[] = [];
    for (const path of all) {
      if (path === join("src", "style.css") || elsewhere.includes(path)) continue;
      for (const hit of literals(read(path))) found.push(path + ":" + hit);
    }
    expect(found).toEqual([]);
  });

  it("and every custom property a sheet or component names is one the palette defines", () => {
    // Set where they are used, by the element itself, and not colours of the palette.
    const local = new Set(["--g1", "--g2", "--g3", "--plate", "--talk-w",
      "--edge", "--inset", "--row", "--left-width", "--rail-width", "--group", "--toggle-width", "--divider"]);
    const missing: string[] = [];
    for (const path of all) {
      if (elsewhere.includes(path)) continue;
      for (const hit of read(path).matchAll(/var\((--[\w-]+)/g)) {
        const name = hit[1]!;
        if (!PALETTE.has(name) && !local.has(name)) missing.push(path + ": " + name);
      }
    }
    expect(missing).toEqual([]);
  });
});

describe("what cannot read the HUD's sheet agrees with it", () => {
  it("the sign-in and setup pages' sheet: every name it declares has the palette's value, and nothing is written out past them", () => {
    const sign = read("public/public/sign.css");
    const names = declared(sign);
    expect(names.size).toBeGreaterThan(8);
    for (const name of names.keys()) expect(resolved(names, name), name).toBe(role(name));
    const { from, to } = rootBlock(sign);
    expect(literals(sign.slice(0, from) + sign.slice(to))).toEqual([]);
    // The page's title is set in the headings' face, as the HUD's are.
    expect(sign).toMatch(/h1\{font-family:var\(--serif\)/);
  });

  it("the script a Product's DEV page loads: its five colours are the palette's, and it writes no other", () => {
    const script = read("public/dev/provost.js");
    const named: Record<string, string> = { PAPER: "--paper", FRAME: "--frame", ON: "--on", ACC: "--acc", SHADE: "--shade" };
    for (const [constant, name] of Object.entries(named)) {
      const found = new RegExp("var " + constant + ' = "([^"]+)";').exec(script);
      expect(found?.[1], constant).toBe(role(name));
    }
    const other = script.split("\n").filter((line) => !/^\s*var (PAPER|FRAME|ON|ACC|SHADE) = /.test(line)).join("\n");
    expect(literals(other).filter((hit) => !hit.includes('rgba(" + SHADE'))).toEqual([]);
  });

  it("the mark: a walnut square with the lamp's disc", () => {
    const mark = read("src/mark.svg");
    expect([...mark.matchAll(/fill="([^"]+)"/g)].map((hit) => hit[1])).toEqual([role("--walnut"), role("--lamp")]);
  });
});

describe("contrast", () => {
  // Each line of the table at the head of the palette: `--role on --surface  12.34  (at least 7)`.
  const table = [...SHEET.slice(0, rootBlock(SHEET).from).matchAll(/^\s+(--[\w-]+) on (--[\w-]+)\s+([\d.]+)\s+\(at least ([\d.]+)\)/gm)].map((hit) => ({
    of: hit[1]!,
    on: hit[2]!,
    said: hit[3]!,
    least: Number(hit[4]),
  }));

  it("the table covers every text and border role on the surfaces it sits on", () => {
    expect(table.length).toBeGreaterThanOrEqual(60);
    const has = (of: string, on: string): boolean => table.some((row) => row.of === of && row.on === on);
    for (const surface of ["--sur", "--bg", "--tint", "--hover", "--cur", "--cur2", "--you", "--accbg"]) {
      for (const text of ["--ink", "--ink2", "--mut"]) expect(has(text, surface), text + " on " + surface).toBe(true);
    }
    for (const surface of ["--sur", "--bg", "--tint", "--hover", "--cur", "--cur2", "--accbg", "--accbg2"]) expect(has("--acc", surface), "--acc on " + surface).toBe(true);
    for (const text of ["--ft", "--fm", "--fdim", "--hot", "--fmark", "--lamp"]) expect(has(text, "--frame"), text + " on --frame").toBe(true);
    for (const surface of ["--sur", "--bg", "--tint"]) expect(has("--ctl", surface), "--ctl on " + surface).toBe(true);
  });

  it("says what is so, and no role falls under its floor", () => {
    for (const row of table) {
      const is = contrast(row.of, row.on);
      expect(is.toFixed(2), row.of + " on " + row.on).toBe(row.said);
      expect(is, row.of + " on " + row.on + " is " + is.toFixed(2)).toBeGreaterThanOrEqual(row.least);
    }
  });

  it("holds the floors: 7 for the text he reads, 4.5 for any text, 3 for a control's edge and the rail's marks", () => {
    const floor = (of: string, on: string): number => table.find((row) => row.of === of && row.on === on)?.least ?? 0;
    for (const surface of ["--sur", "--bg", "--tint", "--hover", "--cur", "--cur2", "--you", "--accbg"]) {
      expect(floor("--ink", surface)).toBe(7);
      expect(floor("--ink2", surface)).toBe(7);
      expect(floor("--mut", surface)).toBe(4.5);
    }
    for (const row of table) expect(row.least, row.of + " on " + row.on).toBeGreaterThanOrEqual(3);
    expect(floor("--ft", "--frame")).toBe(7);
    expect(floor("--fm", "--frame")).toBe(4.5);
    expect(floor("--fdim", "--frame")).toBe(4.5);
    expect(floor("--fmark", "--frame")).toBe(3);
    expect(floor("--ctl", "--sur")).toBe(3);
  });

  it("keeps the accent the only loud colour on the paper: the lamp and the amber colour nothing there", () => {
    // The lamp is the frame's light. On the paper it would read as a second alarm beside the accent.
    const paperSide = ["--ink", "--ink2", "--mut", "--bg", "--sur", "--tint", "--line", "--line2", "--ctl", "--und", "--focus2", "--hover", "--cur", "--cur2", "--you", "--on", "--accbg", "--accbg2", "--added", "--removed", "--chart-soft"];
    const lamps = [role("--lamp"), role("--lamp-hot"), role("--amber")];
    for (const name of paperSide) expect(lamps, name).not.toContain(role(name));
  });

  it("and no rule reaches past the roles for the frame's light: it is named only on the frame", () => {
    // A rule on the paper that wrote var(--lamp) itself would pass the test above. The frame is the top bar, the
    // rail and its scale, the zoom buttons, the crumbs, the Menu button and the head of the window.
    const light = /var\(--(lamp|lamp-hot|amber|hot)\)/;
    const onFrame = /(^|[\s>+~])(#where|#rail|#stops|\.scale|\.zb|\.crumbs|\.win-h)(?![\w-])/;
    const found: string[] = [];
    let seen = 0;
    for (const path of files("src", [".css"])) {
      const text = path === join("src", "style.css") ? SHEET.slice(0, rootBlock(SHEET).from) + SHEET.slice(rootBlock(SHEET).to) : read(path);
      for (const rule of rules(text)) {
        if (!light.test(rule.body)) continue;
        seen++;
        for (const selector of rule.selectors) if (!onFrame.test(selector)) found.push(path + ": " + selector);
      }
    }
    expect(seen).toBeGreaterThan(10);
    expect(found).toEqual([]);
    const named: string[] = [];
    for (const path of [...files("src", [".ts", ".tsx"]), "index.html", "window.html"]) if (/--(lamp|lamp-hot|amber|hot)\b/.test(read(path))) named.push(path);
    expect(named).toEqual([]);
  });

  it("a box's waiting words are the muted tone everywhere: one rule, and none beside it", () => {
    // Without it Chrome draws them in its own grey, 4.17 to 1 on the card. --mut on every surface is in the table.
    expect(SHEET).toContain("\n::placeholder{color:var(--mut);opacity:1}\n");
    const others: string[] = [];
    for (const path of files("src", [".css"])) {
      for (const rule of rules(read(path))) {
        for (const selector of rule.selectors) if (selector.includes("::placeholder") && selector !== "::placeholder") others.push(path + ": " + selector);
      }
    }
    expect(others).toEqual([]);
    // The boxes that had no rule of their own: the cost page's amounts and dates, the limits', a secret's.
    for (const surface of ["--sur", "--bg", "--tint", "--accbg"]) expect(contrast("--mut", surface), surface).toBeGreaterThanOrEqual(4.5);
  });

  it("the edges of the talk box, the tabs and a chip, and the bars a page scrolls by, are a control's tone", () => {
    const of = (selector: string): string => rules(SHEET).find((rule) => rule.selectors.includes(selector))?.body ?? "";
    expect(of(".sayrow textarea")).toContain("border:1px solid var(--ctl)");
    expect(of(".seg")).toContain("border:1px solid var(--ctl)");
    expect(of(".seg button")).toContain("border-left:1px solid var(--ctl)");
    expect(of(".chip")).toContain("border:1px solid var(--ctl)");
    expect(SHEET).toContain("\nhtml{scrollbar-color:var(--ctl) transparent}\n");
  });
});


describe("workspace theme contrast", () => {
  const workspace = rules(read("src/frame/workspace.css"));
  function properties(selector: string) {
    const rule = workspace.find(entry => entry.selectors.includes(selector));
    return declared(":root{" + rule?.body + "}");
  }
  const shared = properties(":root[data-workspace-theme]");
  it.each(["walnut", "paper", "pine", "dusk", "mocha", "tokyo", "nord", "dracula", "gruvbox", "rose", "solarized", "latte"])("keeps %s legible on the rails and terminal", theme => {
    const colors = new Map([...PALETTE, ...shared, ...properties(":root[data-workspace-theme=" + theme + "]")]);
    // Agent Runs and other collections share these table headings and chevrons.
    expect(resolved(colors, "--paper-warm")).toBe(role("--" + theme + "-side"));
    expect(resolved(colors, "--wood")).toBe(role("--" + theme + "-hot"));
    const check = (text: string, background: string) => {
      const key = (name: string) => "--" + theme + "-" + name;
      expect(contrast(key(text), key(background)), text + " on " + background).toBeGreaterThanOrEqual(4.5);
    };
    for (const surface of ["surface", "side"]) {
      for (const text of ["type", "faint", "hot", "ready"]) check(text, surface);
    }
    const terminal = PALETTE.has("--" + theme + "-term-ink") ? ["term-ink", "term-cursor", "quiet"] : ["type", "hot", "faint"];
    for (const text of terminal) check(text, "term");
  });
});
