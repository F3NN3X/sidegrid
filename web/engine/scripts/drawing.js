// Runs in the closed room of a script before the script does, and makes what it draws with. What is drawn is only written down. Nothing
// of that is trusted outside: a script that changes something here changes only its own answer.
export default (most) => {
  const { freeze } = Object;
  let [marks, isOver] = [[], false];
  const mark = (...one) => {
    if (marks.length < most) marks[marks.length] = one;
    else isOver = true;
  };
  const look = (o) => {
    const { fill, stroke, width, alpha, glow, round, dash, phase, turn, close, flip } = o ?? {};
    return { fill, stroke, width, alpha, glow, round, dash, phase, turn, close, flip };
  };
  const shapes = freeze({
    rect: (x, y, w, h, o) => mark("rect", [x, y, w, h], look(o)),
    circle: (x, y, r, o) => mark("circle", [x, y, r], look(o)),
    ellipse: (x, y, rx, ry, o) => mark("ellipse", [x, y, rx, ry], look(o)),
    path: (points, o) => mark("path", points, look(o)),
    curve: (points, o) => mark("curve", points, look(o)),
  });
  /** Those of an effect, which has the pictures of its theme and the cards of the page. */
  const more = freeze({
    image: (name, x, y, w, h, o) => mark("image", [x, y, w, h], look(o), name),
    inside: (card, draw) => {
      const { id, x, y, w, h } = card;
      mark("in", [x, y, w, h], id);
      try {
        draw();
      } finally {
        mark("out");
      }
    },
  });
  /** What was drawn since the last time, and whether it was more than may be. */
  const drawn = () => {
    const made = [marks, isOver];
    [marks, isOver] = [[], false];
    return made;
  };
  return { shapes, more, drawn };
};
