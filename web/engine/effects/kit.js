// Runs in the closed room of an effect before the effect does, and makes the two things it has: fx, to hear and ask, and g, to draw.
// What is drawn is only written down and handed out as a text. Nothing of that is trusted outside: an effect that changes something
// here changes only its own answer.
export default (given) => {
  const { parse, stringify } = JSON;
  const { freeze, assign } = Object;
  const { imul } = Math;
  const { level, options, most, seed } = parse(given);
  const heard = { __proto__: null, arrive: [], state: [], change: [], page: [], alert: [], touch: [] };
  const frames = [];
  let [marks, isOver, cards, size] = [[], false, [], { w: 0, h: 0 }];

  let at = seed;
  const rand = () => {
    at = (at + 0x6d2b79f5) | 0;
    let t = imul(at ^ (at >>> 15), 1 | at);
    t = (t + imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  // The same numbers again each time the effect begins, whichever way it asks for them.
  Math.random = rand;

  const mark = (...one) => {
    if (marks.length < most) marks[marks.length] = one;
    else isOver = true;
  };
  const look = (o) => {
    const { fill, stroke, width, alpha, glow, round, dash, phase, turn, close, flip } = o ?? {};
    return { fill, stroke, width, alpha, glow, round, dash, phase, turn, close, flip };
  };
  const g = freeze({
    rect: (x, y, w, h, o) => mark("rect", [x, y, w, h], look(o)),
    circle: (x, y, r, o) => mark("circle", [x, y, r], look(o)),
    ellipse: (x, y, rx, ry, o) => mark("ellipse", [x, y, rx, ry], look(o)),
    path: (points, o) => mark("path", points, look(o)),
    curve: (points, o) => mark("curve", points, look(o)),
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
  const fx = freeze({
    on: (event, hear) => {
      if (!heard[event]) throw new TypeError(`there is no event called "${event}"`);
      heard[event].push(hear);
    },
    frame: (draw) => void frames.push(draw),
    rand,
    level,
    option: (id) => options[id],
    get size() {
      return { ...size };
    },
    get cards() {
      return [...cards];
    },
  });

  /** One frame: what happened since the last one, and then what is drawn. */
  const step = (told) => {
    const now = parse(told);
    [marks, isOver] = [[], false];
    if (now.size) size = now.size;
    if (now.isNew) {
      // An effect may still hold a card of the page before: what it draws there is nowhere.
      for (const card of cards) assign(card, { x: -8000, y: -8000, w: 0, h: 0, texts: [] });
      cards = [];
      for (const hear of heard.page) hear({});
    }
    if (now.cards) cards = now.cards.map((card) => assign(cards[card.id] ?? {}, card));
    for (const { name, card, ...more } of now.events ?? []) {
      const about = card === undefined ? more : { card: cards[card], ...more };
      if (card === undefined || about.card) for (const hear of heard[name]) hear(about);
    }
    for (const draw of frames) draw(now.t, now.dt, g);
    return stringify([marks, isOver]);
  };
  return { fx, step };
};
