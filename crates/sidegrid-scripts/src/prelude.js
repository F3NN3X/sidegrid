// Runs before the plugin, in the same context. It shuts what the plugin could reach and returns `start`, which runs one function.
// Everything it uses later is copied here first, so a plugin that changes JSON, Array or Object cannot change what this does.
// The same limits are enforced again in Rust, on the text this makes. Neither is what stops a script that never comes back:
// that is the helper process the script runs in.
(function () {
  "use strict";

  const uncurry = Function.prototype.bind.bind(Function.prototype.call);
  const stringify = JSON.stringify;
  const parse = JSON.parse;
  const isArray = Array.isArray;
  const keys = Object.keys;
  const freeze = Object.freeze;
  const defineProperty = Object.defineProperty;
  const getPrototypeOf = Object.getPrototypeOf;
  const isFinite = Number.isFinite;
  const Text = String;
  const Num = Number;
  const Fail = Error;
  const Wrong = TypeError;
  const Later = Promise;
  const Table = Map;
  const push = uncurry(Array.prototype.push);
  const splice = uncurry(Array.prototype.splice);
  const slice = uncurry(String.prototype.slice);
  const join = uncurry(Array.prototype.join);
  const get = uncurry(Map.prototype.get);
  const set = uncurry(Map.prototype.set);
  const drop = uncurry(Map.prototype.delete);
  const size = uncurry(Object.getOwnPropertyDescriptor(Map.prototype, "size").get);

  // Code from text is not possible: eval and every way to the Function constructors give an error.
  const refuse = function () {
    throw new Fail("code made from text is not allowed");
  };
  const shut = (object, key) => defineProperty(object, key, { value: refuse, writable: false, configurable: false });
  shut(globalThis, "eval");
  shut(globalThis, "Function");
  for (const sample of [function () {}, async function () {}, function* () {}, async function* () {}]) {
    shut(getPrototypeOf(sample), "constructor");
  }
  // No clock but Date, nothing to wait on, and nothing shared with another thread.
  for (const name of ["performance", "Atomics", "SharedArrayBuffer"]) delete globalThis[name];

  const MOST_LINES = 200;
  const LONGEST_LINE = 500;
  const MOST_NOTES = 64 * 1024;
  const MOST_KEPT = 1024 * 1024;
  const MOST_READINGS = 10000;
  const MOST_WAITING = 64;
  const MOST_NODES = 1000000;
  const DEEPEST = 64;

  /** Where a value holds something that cannot be sent as it is: a number that is not one. Looks at every part once. */
  function unfit(value) {
    const todo = [["", value, 0]];
    let seen = 0;
    while (todo.length > 0) {
      const [at, part, depth] = todo.pop();
      if (++seen > MOST_NODES) return "the answer has too many parts";
      if (typeof part === "number") {
        if (!isFinite(part)) return `${at || "the answer"} is ${Text(part)}, not a number`;
      } else if (part !== null && typeof part === "object") {
        if (depth > DEEPEST) return `${at || "the answer"} goes deeper than ${DEEPEST} levels`;
        if (isArray(part)) {
          for (let i = 0; i < part.length; i++) push(todo, [`${at}[${i}]`, part[i], depth + 1]);
        } else {
          const names = keys(part);
          for (let i = 0; i < names.length; i++) push(todo, [at ? `${at}.${names[i]}` : names[i], part[names[i]], depth + 1]);
        }
      }
    }
    return null;
  }

  return function start(namespace, name, inputText) {
    const input = parse(inputText);
    const notes = input.notes && typeof input.notes === "object" ? input.notes : {};
    const kept = input.kept && typeof input.kept === "object" ? input.kept : undefined;
    const lines = [];
    const readings = {};
    const asks = [];
    const waiting = new Table();
    let counter = 0;

    function ask(what, params) {
      return new Later((resolve, reject) => {
        if (typeof what !== "string") throw new Wrong("ask takes the name of what to ask");
        if (size(waiting) >= MOST_WAITING) throw new Fail("too many asks wait for an answer");
        const id = counter++;
        push(asks, { id, name: what, params: stringify(params === undefined ? null : params) });
        set(waiting, id, { resolve, reject });
      });
    }

    function log(...parts) {
      if (lines.length >= MOST_LINES) return;
      const texts = [];
      for (let i = 0; i < parts.length; i++) {
        const part = parts[i];
        let text;
        if (typeof part === "string") text = part;
        else {
          try {
            text = stringify(part);
          } catch {
            text = undefined;
          }
          if (text === undefined) text = Text(part);
        }
        push(texts, slice(text, 0, LONGEST_LINE));
      }
      push(lines, slice(join(texts, " "), 0, LONGEST_LINE));
    }

    function earlier(what, older) {
      if (typeof what !== "string" || !isArray(older)) throw new Wrong("earlier takes a name and [[time, value], …]");
      const kept = [];
      for (let i = 0; i < older.length && kept.length < MOST_READINGS; i++) {
        const reading = older[i];
        const time = Num(reading == null ? undefined : reading[0]);
        const value = Num(reading == null ? undefined : reading[1]);
        if (isFinite(time) && isFinite(value)) push(kept, [time, value]);
      }
      readings[what] = kept;
    }

    const done = (async () => {
      const run = namespace[name];
      if (typeof run !== "function") return stringify({ missing: true });
      const answer = await run(input.args, freeze({ ask, last: input.last, fields: input.fields, watched: input.watched, notes, kept, earlier, log }));
      const value = answer === undefined ? null : answer;
      const wrong = unfit(value);
      if (wrong) return stringify({ bad: wrong });
      const noted = stringify(notes);
      if (noted !== undefined && noted.length > MOST_NOTES) return stringify({ notesTooBig: noted.length });
      const held = kept && stringify(kept);
      if (held !== undefined && held.length > MOST_KEPT) return stringify({ keptTooBig: held.length });
      return stringify({ value, log: lines, earlier: readings, notes, kept });
    })();

    return {
      done,
      /** The asks made since the last time, which the host answers. */
      take: () => stringify(splice(asks, 0, asks.length)),
      answer(id, text, failure) {
        const one = get(waiting, id);
        drop(waiting, id);
        if (!one) return;
        if (failure != null) one.reject(new Fail(failure));
        else one.resolve(parse(text));
      },
    };
  };
})()
