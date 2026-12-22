// What the names in a widget's file are called, where they stand: its settings, the fields of the list it goes through, and values.
import { useCallback, useMemo } from "react";
import { own } from "../../engine/own.ts";
import type { Names } from "../../engine/values/names.ts";
import type { Info } from "../../engine/values/reading.ts";
import type { Setting, Widget } from "../../formats/types.ts";
import { useFormAround, useRead } from "../form/around.tsx";
import { inWords } from "../form/words.ts";
import { fieldsIn, kindOf, type Spec } from "./parts.ts";

export type Fields = Readonly<Record<string, Info>>;
const NO_FIELDS: Fields = {};

/** What each one of this list has. */
export function useFields(list: string | undefined): Fields {
  const { names } = useFormAround();
  return useRead(
    useCallback(
      (look) => fieldsIn((list && (names.frame(names.whole(list)(look)).fields as Fields)) || undefined),
      [names, list],
    ),
  );
}

const lastOf = (name: string) => inWords(name.slice(name.lastIndexOf(".") + 1));
const titleOf = (settings: readonly Setting[], id: string) =>
  settings.find((one) => one.id === id)?.title ?? inWords(id);

/** Undefined: it is a value by itself, and others know what that is called. */
export function calledHere(widget: Widget, names: Names, fields: Fields, said: string): string | undefined {
  const name = /^\{((?:[^{}]|\{[^{}]*\})*)\}$/.exec(said)?.[1] ?? said;
  const [first, ...rest] = name.split(".");
  const [next = ""] = rest;
  if (first === "set") return `“${titleOf(widget.settings ?? [], next)}”`;
  if (name.includes("{")) {
    const ids = [...name.matchAll(/\{set\.([a-z0-9-]+)/g)].map(
      ([, id]) => `“${titleOf(widget.settings ?? [], id ?? "")}”`,
    );
    const last = lastOf(name.replace(/\{[^{}]*\}/g, "").replace(/\.+$/, ""));
    return ids.length > 0 ? `${last} by ${ids.join(" and ")}` : `${last} of each one`;
  }
  if (first === "item") return own(fields, rest.join("."))?.label ?? lastOf(name);
  if (first === "my") return `${inWords(next)}, as it remembers`;
  if (first === "this") return names.about(name)?.label ?? lastOf(name);
  if (name === "n") return "Its number in the list";
  if (name === "connections") return "The servers it shows";
  return undefined;
}

export const useCalled = (widget: Widget, fields: Fields) => {
  const { names } = useFormAround();
  return useCallback((said: string) => calledHere(widget, names, fields, said), [widget, names, fields]);
};

/** What a part says, short enough for a line of the list. */
export function saysOf(spec: Spec, called: (name: string) => string): string {
  const kind = kindOf(spec) ?? "";
  const { label } = spec;
  const main = typeof label === "string" && label ? label : spec[kind];
  const first = Array.isArray(main) ? main.filter((one) => typeof one === "string").map((one) => `{${one}}`) : [];
  const text = Array.isArray(main) ? first.join(", ") : typeof main === "string" ? main : "";
  if (["text", "heading", "button", "web"].includes(kind) || main === label || Array.isArray(main))
    return text.replace(/\{((?:[^{}]|\{[^{}]*\})*)\}/g, (_, name: string) => called(name.replace(/:\w*$/, "")));
  if (kind === "symbol" && !text.includes("{")) return inWords(text);
  return text && called(text);
}

/** The same for many at once: a value nobody describes has the last word of its name. */
export function useSaid(widget: Widget): (spec: Spec) => string {
  const { names } = useFormAround();
  return useMemo(() => {
    const called = (name: string) =>
      calledHere(widget, names, NO_FIELDS, name) ?? names.about(name.split(" of ")[0] ?? name)?.label ?? lastOf(name);
    return (spec) => saysOf(spec, called);
  }, [widget, names]);
}
