// Everything a script can do, in a few lines: a view with a text of its own, and a drawing that gives back a place for an element.
export function view(w) {
  const load = w.get("cpu.load");
  return {
    col: [
      { heading: "Drawn", note: load === null ? "" : `${Math.round(load)} %` },
      { draw: "spark", grow: 1 },
    ],
  };
}

export const draw = {
  spark(g, box, w) {
    const load = w.get("cpu.load") ?? 0;
    const wide = (box.w * Math.min(Math.max(load, 0), 100)) / 100;
    g.rect(0, 0, box.w, box.h, { fill: "track", round: 4 });
    g.rect(0, 0, wide, box.h, { fill: load > 90 ? "danger" : "lit", round: 4, alpha: 0.2 });
    const curve = Array.from({ length: 9 }, (_, i) => [(i * box.w) / 8, box.h * (0.5 - 0.4 * Math.sin(i))]);
    g.curve(curve.flat(), { stroke: "text", width: 2, alpha: 0.6 });
    if (box.w < 80 || box.h < 30) return [];
    return [{ x: 0, y: 0, w: box.w, h: box.h, on: "track", view: { number: "cpu.load", align: "center" } }];
  },
};
