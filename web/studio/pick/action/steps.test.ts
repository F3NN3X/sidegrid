// Nothing of an action is lost: each one there is, is written back as it was, and a change in it changes nothing beside.
import { expect, it } from "vitest";
import type { Actions, Source } from "../../../formats/types.ts";
import { changeItem, GONE, isItem, removeItem } from "../../form/settings.ts";
import { allIn } from "../all.test-files.ts";
import { begin, changed, givenTo, isKey, kindOf, stepsOf, type Word, type Words, withWord } from "./steps.ts";

/** Of a newer version, or deeper than it is drawn. */
const deep = { keys: [{ title: "a", tap: { keys: [{ tap: { page: "b" } }] } }] };
const OTHERS = [
  { wave: { hard: true } },
  { do: "obs.mic", with: { a: 1 }, later: 5 },
  { page: "one", how: "slowly" },
  { do: "obs.mic", with: { a: { b: 1 } } },
  { keys: { a: 1 } },
  3,
];

// A command in `do` is a word, and one of a source's own is no action.
const KINDS = ["page", "screen", "remember", "do", "keys"];
const FIELDS = ["tap", "hold", "left", "right", "do"];
const files = allIn((key, value, of) => {
  if (key === "default") return of.type === "action";
  // The same word can be something else, such as how full a battery is.
  return FIELDS.includes(key) && [value].flat().some((one) => isItem(one) && KINDS.some((kind) => kind in one));
});
const named = allIn((key, value) => ["tap", "hold"].includes(key) && typeof value === "string");
const all = [...files, ...named, ...[deep, ...OTHERS].map((one): [string, unknown] => [JSON.stringify(one), one])];

const text = (value: unknown) => JSON.stringify(value);

it("finds the actions there are", () => {
  expect(files.length).toBeGreaterThan(30);
  // All of them can be shown whole.
  for (const [said, value] of files)
    for (const one of [value].flat()) expect(typeof one === "string" || kindOf(one), said).toBeTruthy();
  for (const kind of KINDS)
    expect(files.some(([, value]) => [value].flat().some((one) => kindOf(one) === kind))).toBe(true);
});

/** Each change that can be made to a step, with what takes it back. */
function* changesTo(step: unknown, depth = 0): Generator<[unknown, back: (now: never) => unknown]> {
  const kind = kindOf(step, depth);
  if (kind === "page" || kind === "screen") yield [{ [kind]: "other" }, () => step];
  if (kind === "do") {
    const own = step as { do: string; with?: Words };
    for (const [key, word] of Object.entries(own.with ?? {}))
      yield [withWord(own, key, "else"), (now) => withWord(now, key, word)];
  }
  if (kind === "keys") {
    const { keys } = step as { keys: unknown[] };
    for (const [at, key] of keys.entries()) {
      if (!isKey(key)) continue;
      for (const [next, back] of changesIn(key.tap, depth + 1))
        yield [
          { keys: keys.with(at, { ...key, tap: next }) },
          ({ keys: now }: { keys: { tap: never }[] }) => ({
            keys: now.with(at, { ...now[at], tap: back(now[at].tap) as never }),
          }),
        ];
    }
  }
}
function* changesIn(actions: Actions, depth = 0): Generator<[unknown, back: (now: never) => unknown]> {
  for (const [at, step] of (stepsOf(actions) ?? []).entries())
    for (const [next, back] of changesTo(step, depth)) {
      const after = changed(changeItem(step, at, next))(actions);
      yield [
        after,
        (now) => {
          const own = (stepsOf(now) as unknown[])[at];
          return changed(changeItem(own, at, back(own as never)))(now);
        },
      ];
    }
}

it("keeps each of them", () => {
  for (const [before, value] of all) {
    const actions = value as Actions;
    // With another one behind it, which is taken away again.
    const more = { page: "more" };
    const both = changed((steps) => [...steps, more])(actions);
    if (typeof actions === "string") {
      expect(both).toBe(GONE);
      continue;
    }
    const steps = stepsOf(actions) as unknown[];
    expect(text(both)).toBe(text([...steps, more]));
    expect(stepsOf(changed(removeItem(more, steps.length))(both as Actions) as Actions)).toEqual(steps);
    expect(text(changed((now) => [...now])(actions))).toBe(before);
    for (const [after, back] of changesIn(actions)) {
      expect(text(after)).not.toBe(before);
      expect(text(back(after as never))).toBe(before);
    }
  }
});

it("shows nothing that it would lose a part of", () => {
  for (const one of OTHERS) expect(kindOf(one)).toBeUndefined();
  expect(kindOf(deep)).toBe("keys");
  expect(kindOf(deep.keys[0].tap, 1)).toBeUndefined();
  expect(changed(removeItem(OTHERS[0], 0))(OTHERS[0] as unknown as Actions)).toBeUndefined();
});

it("takes over to another command what both need", () => {
  const command = {
    title: "Set",
    with: { channel: { type: "text", required: true }, value: { type: "number", required: true }, more: "bool" },
  } as const;
  const words = (before: Record<string, Word>) =>
    (begin("a.b", { command }, { do: "a.c", with: before }) as { with: Words }).with;
  expect(words({})).toEqual({ channel: "", value: 1 });
  expect(words({ channel: "{set.pc}", value: "5", other: 1 })).toEqual({ channel: "{set.pc}", value: 1 });
});

it("changes nothing of what a command is given that nobody knows", () => {
  const words = { node: "abc", n: 2 };
  expect(givenTo(undefined, words)).toEqual(["node", "n"].map((key) => ({ key, needs: undefined, isFixed: true })));
  const known = givenTo({ command: { title: "Boom", with: { n: "number" } } }, words);
  expect(known.map(({ key, isFixed }) => [key, isFixed])).toEqual([
    ["n", false],
    ["node", false],
  ]);
});

it("begins none of Sidegrid's own commands with a number that does nothing or makes it silent", () => {
  const sources = import.meta.glob<Source>("../../../../builtin/sources/*/source.json", {
    eager: true,
    import: "default",
  });
  const all = Object.values(sources).flatMap(({ commands = {} }) => Object.entries(commands));
  const seek = { do: "media.seek", with: { value: 0 } };
  const numbers = all.flatMap(([name, command]) =>
    // Also when one stood there before, with a number that nobody had said.
    [undefined, seek].flatMap((before) => {
      const { with: words = {} } = begin(name, { command }, name === seek.do ? undefined : before) as { with?: Words };
      for (const { key, needs } of givenTo({ command }, words))
        expect(Object.hasOwn(words, key), `${name} ${key}`).toBe(!needs?.isOptional);
      return Object.entries(words).flatMap(([key, word]) =>
        typeof word === "number" ? [[`${name} ${key}`, word]] : [],
      );
    }),
  );
  expect(Object.fromEntries(numbers)).toEqual({
    "audio.level value": 10,
    // The start of the track.
    "media.seek value": 0,
    "openrgb.brightness value": 50,
    "screen.brightness value": 10,
    "timer.focus break": 1,
    "timer.focus focus": 1,
    "timer.start minutes": 1,
    "twitch.ad seconds": 30,
    "wavelink.input.gain value": 50,
    "wavelink.level value": 10,
    "wavelink.send.level value": 10,
  });
});
