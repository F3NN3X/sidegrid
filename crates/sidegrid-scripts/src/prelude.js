// Runs before the plugin, in the same context. It shuts what the plugin could reach and returns `start`, which runs one function.
(function () {
  "use strict";

  // Code from text is not possible: eval and every way to the Function constructors give an error.
  const refuse = function () {
    throw new Error("code made from text is not allowed");
  };
  const shut = (object, key) =>
    Object.defineProperty(object, key, { value: refuse, writable: false, configurable: false });
  shut(globalThis, "eval");
  shut(globalThis, "Function");
  for (const sample of [function () {}, async function () {}, function* () {}, async function* () {}]) {
    shut(Object.getPrototypeOf(sample), "constructor");
  }
  // No clock but Date, nothing to wait on, and nothing shared with another thread.
  for (const name of ["performance", "Atomics", "SharedArrayBuffer"]) delete globalThis[name];

  const MOST_LINES = 200;
  const LONGEST_LINE = 500;
  const MOST_NOTES = 64 * 1024;
  const MOST_READINGS = 10000;
  const DEEPEST = 64;

  /** Where a value holds something that cannot be sent as it is: a number that is not one. */
  function unfit(value, at, depth) {
    if (typeof value === "number") return Number.isFinite(value) ? null : `${at || "the answer"} is ${String(value)}, not a number`;
    if (value === null || typeof value !== "object") return null;
    if (depth > DEEPEST) return `${at || "the answer"} goes deeper than ${DEEPEST} levels`;
    const parts = Array.isArray(value) ? value.map((v, i) => [`${at}[${i}]`, v]) : Object.keys(value).map((k) => [at ? `${at}.${k}` : k, value[k]]);
    for (const [where, part] of parts) {
      const wrong = unfit(part, where, depth + 1);
      if (wrong) return wrong;
    }
    return null;
  }

  return function start(namespace, name, inputText) {
    const input = JSON.parse(inputText);
    const notes = input.notes && typeof input.notes === "object" ? input.notes : {};
    const lines = [];
    const readings = {};
    const asks = [];
    const waiting = new Map();
    let counter = 0;

    function ask(what, params) {
      return new Promise((resolve, reject) => {
        if (typeof what !== "string") throw new TypeError("ask takes the name of what to ask");
        const id = counter++;
        asks.push({ id, name: what, params: JSON.stringify(params === undefined ? null : params) });
        waiting.set(id, { resolve, reject });
      });
    }

    function log(...parts) {
      if (lines.length >= MOST_LINES) return;
      const text = parts
        .map((part) => {
          if (typeof part === "string") return part;
          try {
            return JSON.stringify(part) ?? String(part);
          } catch {
            return String(part);
          }
        })
        .join(" ");
      lines.push(Array.from(text).slice(0, LONGEST_LINE).join(""));
    }

    function earlier(what, older) {
      if (typeof what !== "string" || !Array.isArray(older)) throw new TypeError("earlier takes a name and [[time, value], …]");
      const kept = [];
      for (const reading of older) {
        if (kept.length >= MOST_READINGS) break;
        const time = Number(reading?.[0]);
        const value = Number(reading?.[1]);
        if (Number.isFinite(time) && Number.isFinite(value)) kept.push([time, value]);
      }
      readings[what] = kept;
    }

    const done = (async () => {
      const run = namespace[name];
      if (typeof run !== "function") return JSON.stringify({ missing: true });
      const answer = await run(input.args, { ask, last: input.last, fields: input.fields, notes, earlier, log });
      const value = answer === undefined ? null : answer;
      const wrong = unfit(value, "", 0);
      if (wrong) return JSON.stringify({ bad: wrong });
      const kept = JSON.stringify(notes) ?? "{}";
      if (kept.length > MOST_NOTES) return JSON.stringify({ notesTooBig: kept.length });
      return JSON.stringify({ value, log: lines, earlier: readings, notes });
    })();

    return {
      done,
      /** The asks made since the last time, which the host answers. */
      take: () => JSON.stringify(asks.splice(0)),
      answer(id, text, failure) {
        const one = waiting.get(id);
        waiting.delete(id);
        if (!one) return;
        if (failure != null) one.reject(new Error(failure));
        else one.resolve(JSON.parse(text));
      },
    };
  };
})()
