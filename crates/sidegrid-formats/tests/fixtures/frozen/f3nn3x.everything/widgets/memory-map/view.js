const largest = (w) =>
  (w.get("programs") ?? [])
    .filter((one) => one.memory > 0 && keyOf(one))
    .sort((a, b) => b.memory - a.memory)
    .slice(0, w.set.count);

// One row of a list, as a text names it: {programs.web-browser.memory}. A name is a value too, and could have braces in it.
const keyOf = ({ name }) =>
  name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
const said = (one, field) => `{programs.${keyOf(one)}.${field}}`;

export function view(w) {
  const picked = largest(w).find((one) => keyOf(one) === w.my.picked);
  const note = picked ? `${said(picked, "name")} ${said(picked, "memory")}` : "{programs:count} programs";
  return {
    col: [
      { heading: "Memory map", icon: "memory", note, drop: 1 },
      { draw: "map", grow: 1 },
    ],
  };
}

// Cuts a box in two again and again, always across its longer side.
function share(list, x, y, w, h) {
  if (list.length < 2) return list.map((one) => ({ one, x, y, w, h }));
  const all = list.reduce((sum, one) => sum + one.memory, 0);
  let [count, first] = [1, list[0].memory];
  while (count < list.length - 1 && first + list[count].memory / 2 < all / 2) first += list[count++].memory;
  const [part, a, b] = [first / all, list.slice(0, count), list.slice(count)];
  return w > h
    ? [...share(a, x, y, w * part, h), ...share(b, x + w * part, y, w * (1 - part), h)]
    : [...share(a, x, y, w, h * part), ...share(b, x, y + h * part, w, h * (1 - part))];
}

export const draw = {
  map(g, box, w) {
    return share(largest(w), 0, 0, box.w, box.h).map(({ one, x, y, w: wide, h: high }) => {
      const at = { x: x + 2, y: y + 2, w: Math.max(wide - 4, 0), h: Math.max(high - 4, 0) };
      const busy = (at.h * Math.min(one.cpu ?? 0, 100)) / 100;
      g.rect(at.x, at.y, at.w, at.h, { fill: "track", round: 4 });
      g.rect(at.x, at.y + at.h - busy, at.w, busy, { fill: "lit", alpha: 0.2, round: 4 });
      if (keyOf(one) === w.my.picked) g.rect(at.x, at.y, at.w, at.h, { stroke: "accent", width: 2, round: 4 });
      const texts = [{ text: said(one, "name") }, { text: said(one, "memory"), style: "label" }].slice(0, at.h < 44 ? 1 : 2);
      const view = at.w < 64 || at.h < 24 ? null : { col: texts, gap: 0, justify: "center", align: "center" };
      return { ...at, on: "track", view, tap: { remember: { picked: keyOf(one) } } };
    });
  },
};
