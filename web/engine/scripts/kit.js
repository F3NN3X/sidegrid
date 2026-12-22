// Runs in the closed room of a widget's script before the script does. The script exports `view`, which gives its elements, and `draw` with a
// function for each of its drawings. Both are given `w`: what it reads, its settings, its memory and the size of its card. Nothing that
// comes out is trusted outside (answer.ts).
export default (given, drawing) => {
  const { parse, stringify } = JSON;
  const { freeze, hasOwn } = Object;
  const { imul } = Math;
  const { set, reads, most } = parse(given);
  const { shapes: g, drawn } = drawing(most);
  const listed = { __proto__: null };
  for (const name of reads) listed[name] = true;
  /** What each value is now, as text: one that is changed by the script is whole again the next time. */
  const texts = { __proto__: null };
  let [all, read, foreign] = [{}, {}, undefined];

  const get = (name) => {
    if (!listed[name]) {
      foreign ??= `${name}`.slice(0, 100);
      throw new TypeError(`it reads "${foreign}", which isn't in "reads"`);
    }
    if (!hasOwn(read, name)) read[name] = texts[name] === undefined ? null : parse(texts[name]);
    return read[name];
  };

  let at = 1;
  // The same numbers each time, so that nothing jumps.
  Math.random = () => {
    at = (at + 0x6d2b79f5) | 0;
    let t = imul(at ^ (at >>> 15), 1 | at);
    t = (t + imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };

  const step = (told) => {
    const { values, my, width, height, draws } = parse(told);
    for (const name in values) texts[name] = values[name];
    [read, foreign, at] = [{}, undefined, 1];
    const w = freeze({ get, set: parse(set), my, width, height });
    // null says that there is no such function. What the function itself gives is a view or wrong.
    const view = typeof all.view === "function" ? (all.view(w) ?? undefined) : null;
    const made = {};
    for (const { key, name, w: wide, h: high } of draws) {
      const own = all.draw;
      if (!own || typeof own[name] !== "function") throw new TypeError(`it has no drawing called "${name}"`);
      drawn();
      const places = own[name](g, { w: wide, h: high }, w) ?? [];
      made[key] = { marks: drawn(), places };
    }
    // Also when the script caught it.
    if (foreign !== undefined) throw new TypeError(`it reads "${foreign}", which isn't in "reads"`);
    return stringify({ view, draws: made });
  };
  const begin = (module) => {
    all = module;
  };
  return { begin, step };
};
