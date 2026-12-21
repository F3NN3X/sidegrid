// The smallest script there is: a view that shows a drawing, and the drawing.
export function view() {
  return { draw: "map", grow: 1 };
}

export const draw = {
  map(g, box) {
    g.rect(0, 0, box.w, box.h, { fill: "track", round: 4 });
  },
};
