// The studio without a mouse: node tools/look.mjs keys [section, or section-state, or several of them]
// Walks each state with Tab, and lists what has no name or no state for a screen reader, what isn't reached, where the focus isn't seen or
// is lost, and what can't be told from what it lies on. Then each is looked at with a zoom of 200 % and in Windows' high contrast.
// The pictures go to target/look-keys/: one of each kind of control with the focus on it, in dark, light and high contrast.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { findings } from "./findings.mjs";

export const OUT = "target/look-keys";
const USUAL = { viewport: { width: 1600, height: 940 }, reducedMotion: "reduce" };
/** The usual window, and the usual one of those beside the studio, at 200 %. */
const ZOOMED = { width: 800, height: 470 };
const BESIDE = { viewport: { width: 1000, height: 720 }, reducedMotion: "reduce" };
const BESIDE_ZOOMED = { width: 500, height: 360 };
/** No state has as many places to stop at. */
const MOST = 400;

/** What a screen reader has to have a name for. */
const NAMED = new Set(
  (
    "button checkbox switch radio textbox searchbox combobox spinbutton slider link menuitem menuitemradio menuitemcheckbox tab option " +
    "treeitem listbox tree tablist radiogroup dialog alertdialog menu ColorWell DisclosureTriangle img image"
  ).split(" "),
);
/** What each of them has to say of itself. */
const SAYS = {
  ...{
    checkbox: "checked",
    switch: "checked",
    radio: "checked",
    menuitemradio: "checked",
    menuitemcheckbox: "checked",
  },
  ...{ tab: "selected", option: "selected", DisclosureTriangle: "expanded" },
};

/** Runs in the page before anything is pressed: what helps to look at one control. */
function helpers() {
  const brush = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  const known = new Map();
  const numbers = (color) => {
    if (!known.has(color)) known.set(color, read(color));
    return known.get(color);
  };
  const read = (color) => {
    brush.clearRect(0, 0, 1, 1);
    brush.fillStyle = color;
    brush.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = brush.getImageData(0, 0, 1, 1).data;
    return [r, g, b, a / 255];
  };
  const over = ([r, g, b, a], under) => [r, g, b].map((c, i) => c * a + under[i] * (1 - a));
  const behind = (e) => {
    const layers = [];
    for (let at = e; at; at = at.parentElement) {
      const color = numbers(getComputedStyle(at).backgroundColor);
      if (color[3] > 0) layers.push(color);
      if (color[3] === 1) break;
    }
    return layers.reduceRight((under, layer) => over(layer, under), [255, 255, 255]);
  };
  const light = (color) => {
    const [r, g, b] = color.map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const contrast = (color, back) => {
    const [a, b] = [light(over(numbers(color), back)), light(back)].sort((x, y) => y - x);
    return (a + 0.05) / (b + 0.05);
  };
  const isSeen = (e) => e.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  const nameOf = (e) => {
    const text = e.ariaLabel || e.labels?.[0]?.textContent || e.textContent || e.placeholder || e.title || "";
    const kind = e.getAttribute("role") ?? e.type ?? e.localName;
    return `${kind} “${text.trim().replace(/\s+/g, " ").slice(0, 40)}” .${String(e.className).split(" ").pop()}`;
  };
  /** One that is transparent is only there for high contrast. */
  const isDrawn = (s) =>
    s.outlineStyle !== "none" && Number.parseFloat(s.outlineWidth) > 0 && numbers(s.outlineColor)[3] > 0;
  /** All that can show that something has the focus: on it, in it or round it. */
  const drawn = (e) => {
    const near = [e.parentElement, e, ...[...e.querySelectorAll("*")].slice(0, 12), e.nextElementSibling].filter(
      Boolean,
    );
    return near
      .flatMap((one) => [undefined, "::before", "::after"].map((part) => getComputedStyle(one, part)))
      .map((s) =>
        [isDrawn(s) && s.outline, s.outlineOffset, s.boxShadow, s.borderColor, s.backgroundColor, s.opacity].join(),
      )
      .join("|");
  };
  const CONTROLS =
    "button, input:not([type=hidden]), select, textarea, a[href], summary, [tabindex], [contenteditable], [role=button], [role=tab], " +
    "[role=option], [role=menuitem], [role=switch], [role=slider]";
  const GROUPS =
    "[role=radiogroup], [role=listbox], [role=tree], [role=menu], [role=tablist], [role=grid], [role=toolbar]";
  const met = new Set();
  let last;
  let isRing = false;
  let before = "";
  const active = () => {
    let at = document.activeElement;
    while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement;
    return at;
  };
  /** What of a box is cut by what scrolls or cuts round it. */
  const cutSides = (e, rim) => {
    const box = e.getBoundingClientRect();
    const sides = new Set();
    let isFixed = false;
    for (let at = e; at && at !== document.body; at = at.parentElement) {
      const style = getComputedStyle(at);
      if (at !== e && !isFixed && (style.overflowX !== "visible" || style.overflowY !== "visible")) {
        const edge = at.getBoundingClientRect();
        if (box.top - rim < edge.top - 0.5) sides.add("top");
        if (box.bottom + rim > edge.bottom + 0.5) sides.add("bottom");
        if (box.left - rim < edge.left - 0.5) sides.add("left");
        if (box.right + rim > edge.right + 0.5) sides.add("right");
      }
      if (style.position === "fixed") isFixed = true;
    }
    return [...sides];
  };
  window.keysLook = {
    /** What has the focus now, and what is wrong with it. */
    step() {
      const said = [];
      const now = active();
      if (isRing && last?.isConnected && last !== now) {
        if (drawn(last) === before) said.push(`the focus isn't seen: ${nameOf(last)}`);
      }
      const isBody = !now || now === document.body || now === document.documentElement;
      last = isBody ? undefined : now;
      // What a press gave the focus to shows none.
      isRing = !isBody && now.matches(":focus-visible");
      if (isBody) return { said, isBody, isKnown: false };
      const isKnown = met.has(now);
      met.add(now);
      before = drawn(now);
      const box = now.getBoundingClientRect();
      if (!isKnown) {
        const name = nameOf(now);
        if (now.getRootNode() !== document) said.push(`the focus is in a card: ${name}`);
        // Of a file field its label is what is seen, and has the line.
        if (!isSeen(now) && now.type !== "file") said.push(`has the focus and isn't seen: ${name}`);
        const isOut = box.bottom <= 0 || box.right <= 0 || box.top >= innerHeight || box.left >= innerWidth;
        // Where it began is where the state left it.
        const isLed = met.size > 1;
        if (isOut && isLed) said.push(`has the focus out of the window: ${name}`);
        const look = document.documentElement.dataset.look;
        const style = getComputedStyle(now);
        if (isDrawn(style)) {
          const rim = Number.parseFloat(style.outlineWidth) + Number.parseFloat(style.outlineOffset);
          for (const one of ["light", "dark"]) {
            document.documentElement.dataset.look = one;
            const lies = behind(rim > 0 ? now.parentElement : now);
            const much = contrast(getComputedStyle(now).outlineColor, lies);
            if (much < 3) said.push(`its focus line is ${much.toFixed(1)}:1 in ${one}: ${name}`);
          }
          document.documentElement.dataset.look = look;
          const cut = isLed && box.height < innerHeight * 0.8 && rim > 0 ? cutSides(now, rim) : [];
          if (cut.length > 0) said.push(`its focus line is cut at the ${cut.join(" and ")}: ${name}`);
        }
        const [x, y] = [box.left + box.width / 2, box.top + box.height / 2];
        const top = now.getRootNode().elementFromPoint(x, y);
        const isUnder = top && !now.contains(top) && !top.contains(now) && !top.closest("label")?.contains(now);
        if (isLed && isUnder && !isOut && box.height < innerHeight / 2 && box.width > 0)
          said.push(`has the focus under ${nameOf(top)}: ${name}`);
      }
      const kind = `${now.localName} ${now.getAttribute("role") ?? now.type ?? ""} ${now.className}`;
      return {
        said,
        isKnown,
        kind,
        name: nameOf(now),
        box: { x: box.x, y: box.y, width: box.width, height: box.height },
      };
    },
    /** What the walk never came by. */
    rest() {
      const top = [...document.querySelectorAll("dialog[open]")].filter((d) => d.matches(":modal")).pop();
      const missed = [];
      for (const e of (top ?? document).querySelectorAll(CONTROLS)) {
        if (met.has(e) || e.matches(":disabled, [aria-hidden=true], [aria-hidden=true] *") || !isSeen(e)) continue;
        const box = e.getBoundingClientRect();
        if (box.width === 0 || box.height === 0 || e.closest("[inert]")) continue;
        // What only the script gives the focus to, such as the middle.
        const isControl = e.matches(
          "button, input, select, textarea, a[href], summary, [role]:not([role=dialog], [role=region], [role=group])",
        );
        if (e.tabIndex < 0 && !isControl) continue;
        // The arrows go on from the one of a group that Tab leads to.
        const group = e.closest(GROUPS);
        if (group && (met.has(group) || [...met].some((one) => group.contains(one)))) continue;
        // So do the tiles and the lines that are led through by the arrows without being a list to choose from.
        const lines = e.tabIndex < 0 && e.closest("ul, ol, table")?.closest("div, section");
        const isLine = (one) => one.localName === e.localName && one.className === e.className;
        if (lines && [...met].some((one) => isLine(one) && lines.parentElement.contains(one))) continue;
        if (e.type === "radio" && [...met].some((one) => one.type === "radio" && one.name === e.name)) continue;
        // A list that says which of its lines is on by itself (aria-activedescendant).
        if ([...met].some((one) => one.ariaActiveDescendantElement?.closest(GROUPS)?.contains(e))) continue;
        missed.push(`isn't reached: ${nameOf(e)}`);
      }
      return missed;
    },
    /** Edges and signs that say something by themselves, and are hard to tell from what they lie on. */
    faint() {
      const said = new Set();
      const top = [...document.querySelectorAll("dialog[open]")].pop() ?? document.body;
      for (const e of top.querySelectorAll("*")) {
        if (!isSeen(e) || e.closest(":disabled, [data-off]")) continue;
        const style = getComputedStyle(e);
        const lies = () => behind(e.parentElement);
        if (e.matches("input:not([type=range], [type=checkbox], [type=radio], [type=color], [type=file]), textarea")) {
          const edge = Math.max(contrast(style.borderTopColor, lies()), contrast(style.backgroundColor, lies()));
          if (Number.parseFloat(style.borderTopWidth) > 0 && edge < 3)
            said.add(`its edge is ${edge.toFixed(1)}:1: ${nameOf(e)}`);
          const words = contrast(getComputedStyle(e, "::placeholder").color, behind(e));
          if (e.placeholder && words < 4.5) said.add(`what it asks for is ${words.toFixed(1)}:1: ${nameOf(e)}`);
        }
        if (e.localName === "svg" && e.closest("button, [role=button]")?.textContent.trim() === "") {
          const much = contrast(style.color, behind(e));
          if (much < 3) said.add(`its sign is ${much.toFixed(1)}:1: ${nameOf(e.closest("button, [role=button]"))}`);
        }
      }
      return [...said];
    },
  };
}

/** What a screen reader is told, from the browser's own tree. */
async function told(page) {
  const said = [];
  const way = await page.context().newCDPSession(page);
  const { nodes } = await way.send("Accessibility.getFullAXTree");
  for (const { ignored, role, name, properties = [], backendDOMNodeId } of nodes) {
    const kind = role?.value;
    if (ignored || !NAMED.has(kind)) continue;
    const words = name?.value ?? "";
    const what = async () => {
      const { node } = await way.send("DOM.describeNode", { backendNodeId: backendDOMNodeId });
      const all = node.attributes ?? [];
      const given = all.flatMap((a, i) => (i % 2 === 0 && /class|type|title|id/.test(a) ? `${a}=${all[i + 1]}` : []));
      return `${node.localName} ${given.join(" ")}`;
    };
    if (!/[\p{L}\p{N}]/u.test(words)) said.push(`has no name: ${kind} “${words}” (${await what()})`);
    if (SAYS[kind] && !properties.some((one) => one.name === SAYS[kind]))
      said.push(`doesn't say whether it is ${SAYS[kind]}: ${kind} “${words}” (${await what()})`);
  }
  await way.detach();
  return said;
}

/** One picture of each kind of control with the focus on it. */
const kinds = new Map();
async function picture(page, { kind, box }, state) {
  if (kinds.has(kind) || box.width === 0) return;
  kinds.set(kind, undefined);
  const { width, height } = page.viewportSize();
  const x = Math.max(0, box.x - 14);
  const y = Math.max(0, box.y - 10);
  const clip = {
    x,
    y,
    width: Math.min(width - x, box.width + 28, 360),
    height: Math.min(height - y, box.height + 20, 130),
  };
  if (clip.width <= 0 || clip.height <= 0) return;
  const shots = [];
  const take = async () => shots.push((await page.screenshot({ clip })).toString("base64"));
  for (const look of ["dark", "light"]) {
    await page.evaluate((one) => {
      document.documentElement.dataset.look = one;
    }, look);
    await take();
  }
  await page.emulateMedia({ forcedColors: "active" });
  await take();
  await page.emulateMedia({ forcedColors: "none" });
  await page.evaluate(() => {
    document.documentElement.dataset.look = "dark";
  });
  kinds.set(kind, { state, shots });
}

/** Goes through one state. `open` is look.mjs's. */
export async function walk(state, open) {
  const name = `${state.section}-${state.name}`;
  const found = new Set();
  const add = (list) => {
    for (const what of list) found.add(what);
  };
  let stops = 0;
  try {
    const { page, wrong } = await open(state, state.window ? BESIDE : USUAL);
    await state.open?.(page);
    // What is held by the pointer is let go: the keys can't go on before that.
    await page.mouse.up();
    await page.addStyleTag({ content: "*, ::before, ::after { transition: none !important }" });
    await page.evaluate(helpers);
    add(await told(page));
    for (const look of ["light", "dark"]) {
      await page.evaluate((one) => {
        document.documentElement.dataset.look = one;
      }, look);
      add((await page.evaluate(() => window.keysLook.faint())).map((what) => `${what} (${look})`));
    }
    // A menu goes away with Tab: its lines are gone through with the arrows.
    const isMenu = await page.evaluate(() => document.activeElement?.closest("[role=menu]") !== null);
    let isTwice = 0;
    for (; stops < MOST && isTwice < 3; stops += 1) {
      // What is scrolled for it is scrolled.
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      const at = await page.evaluate(() => window.keysLook.step());
      add(at.said);
      if (process.env.KEYS_TRACE) console.log("   ", stops, at.isBody ? "nothing" : at.name, at.isKnown ? "again" : "");
      if (at.isKnown) isTwice += 1;
      else if (!at.isBody) {
        isTwice = 0;
        await picture(page, at, name);
      }
      if (stops > 0 && at.isBody) isTwice += 1;
      await page.keyboard.press(isMenu ? "ArrowDown" : "Tab");
    }
    if (stops === MOST) found.add(`has more than ${MOST} stops, so not all of it was walked`);
    else if (!isMenu) add(await page.evaluate(() => window.keysLook.rest()));
    await page.close();
    add(wrong);

    // What is pressed for it is pressed in the usual window.
    const zoomed = await open(state, { ...(state.window ? BESIDE : USUAL), deviceScaleFactor: 2 });
    await zoomed.page.setViewportSize(state.window ? BESIDE_ZOOMED : ZOOMED);
    await state.open?.(zoomed.page);
    await zoomed.page.screenshot({ path: `${OUT}/${name}-200.png` });
    const isCut = (what) => /^(cut off: (?!main)|sticks out|scrolls sideways: (main|div|section|dialog))/.test(what);
    add((await zoomed.page.evaluate(findings)).filter(isCut).map((what) => `at 200 %: ${what}`));
    await zoomed.page.setViewportSize((state.window ? BESIDE : USUAL).viewport);
    await zoomed.page.emulateMedia({ forcedColors: "active" });
    await state.open?.(zoomed.page);
    await zoomed.page.screenshot({ path: `${OUT}/${name}-high.png`, scale: "css" });
    await zoomed.page.close();
  } catch (error) {
    found.add(`it can't be walked: ${error.message.split("\n")[0]}`);
  }
  console.log(`${found.size > 0 ? "look" : "ok  "}  ${name}, ${stops} stops`);
  for (const what of found) if (!AS_WINDOWS.test(what)) where.set(what, [...(where.get(what) ?? []), name]);
}

/** The window's own buttons are no stops of Tab in any window: Alt+F4 and the Windows key do the same (frame/window-buttons.tsx). */
const AS_WINDOWS = /^isn't reached: button “(Minimise|Maximise|Restore|Close)” \.(_close.*)?$/;

/** What was found, with the states it is in: most of it is in several. */
const where = new Map();
function tell() {
  const all = [...where].sort(([a], [b]) => a.localeCompare(b));
  const lines = all.map(([what, names]) => {
    const more = names.length > 3 ? ` and ${names.length - 3} more` : "";
    return `${what} (${names.slice(0, 3).join(", ")}${more})`;
  });
  writeFileSync(`${OUT}/found.txt`, `${lines.join("\n")}\n`);
  console.log(`\n${lines.join("\n")}\n\n${lines.length} to look at, also in ${OUT}/found.txt`);
}

export function begin() {
  rmSync(OUT, { recursive: true, force: true });
  mkdirSync(OUT, { recursive: true });
}

/** All kinds of controls on one page, each with the focus on it. */
export async function end(browser) {
  tell();
  const rows = [...kinds].flatMap(([kind, one]) =>
    one
      ? `<tr><td>${kind}<br><i>${one.state}</i></td>${one.shots.map((shot) => `<td><img src="data:image/png;base64,${shot}"></td>`).join("")}</tr>`
      : [],
  );
  const each = 24;
  const page = await browser.newPage({ viewport: { width: 1500, height: 900 } });
  for (let i = 0; i * each < rows.length; i += 1) {
    const html = `<style>body{font:11px sans-serif;background:#888}td{max-width:370px;overflow-wrap:anywhere;padding:3px}</style><table>${rows.slice(i * each, (i + 1) * each).join("")}</table>`;
    writeFileSync(`${OUT}/focus-${i + 1}.html`, html);
    await page.setContent(html);
    await page.screenshot({ path: `${OUT}/focus-${i + 1}.png`, fullPage: true });
  }
  await page.close();
  console.log(`\n${kinds.size} kinds of controls with the focus in ${OUT}/focus-*.png`);
}
