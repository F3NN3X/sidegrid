// What a widget from nothing begins as. Each is right at once: with values that are there, in the smallest size as in a large one. Pure.
import type { Element, IconName, Widget, WirePartCommand, WireValue } from "../../formats/types.ts";
import { fresh } from "../pick/part/fresh.ts";

export const STARTS = [
  {
    id: "value",
    title: "A value",
    about: "One number, large",
    icon: "eye",
    min: [120, 90],
    usual: [280, 200],
  },
  {
    id: "gauge",
    title: "A gauge with a graph",
    about: "How far a value is, and what it was before",
    icon: "chart",
    min: [140, 130],
    usual: [280, 260],
  },
  {
    id: "list",
    title: "A list",
    about: "A line for each one there is",
    icon: "list",
    min: [180, 120],
    usual: [320, 260],
  },
  {
    id: "keys",
    title: "Keys",
    about: "Keys for touch that do something",
    icon: "sliders",
    min: [180, 120],
    usual: [360, 200],
  },
  { id: "empty", title: "Empty", about: "Only its title line", icon: "box", min: [120, 60], usual: [240, 150] },
] as const satisfies readonly {
  id: string;
  title: string;
  about: string;
  icon: IconName;
  min: readonly [number, number];
  usual: readonly [number, number];
}[];
export type Start = (typeof STARTS)[number];

interface From {
  known: readonly WireValue[];
  can: readonly WirePartCommand[];
}

/** Those that most people have something to do with. Their icons, as a command has none. */
const KEYS: Readonly<Record<string, IconName>> = {
  "media.play": "play",
  "media.next": "next",
  "screen.next": "monitor",
  "screen.lock": "lock",
};

function partsOf(id: Start["id"], from: From, icon: IconName): readonly object[] | undefined {
  const one = (kind: string) => fresh(kind, { ...from, icon, fields: {} });
  switch (id) {
    case "value": {
      const value = one("number");
      return value && [{ ...value, size: "XXL", grow: 1 }];
    }
    case "gauge": {
      const [gauge, trend] = [one("gauge"), one("trend")];
      return (
        gauge &&
        trend && [
          { ...gauge, grow: 2 },
          { ...trend, drop: 1 },
        ]
      );
    }
    case "list": {
      const list = one("repeat");
      return list && [list];
    }
    case "keys": {
      const keys = from.can.flatMap(({ name, command }) =>
        Object.hasOwn(KEYS, name) ? [{ button: command.title, icon: KEYS[name], tap: { do: name }, grow: 1 }] : [],
      );
      if (keys.length === 0) return undefined;
      const rows = [keys.slice(0, 2), keys.slice(2)].filter((row) => row.length > 0);
      return rows.map((row) => ({ row, gap: 8, grow: 1 }));
    }
    case "empty":
      return [];
  }
}

/** Undefined: nothing that it would show is there now. */
export function begun({ id, icon, min, usual }: Start, title: string, from: From): Widget | undefined {
  const parts = partsOf(id, from, icon);
  if (!parts) return undefined;
  const sized = ([width, height]: readonly [number, number]) => ({ width, height });
  const heading = { heading: title, icon, ...(parts.length > 0 && { drop: 2 }) };
  const view = { col: [heading, ...parts], gap: 8 } as unknown as Element;
  return { format: 1, title, icon, size: { min: sized(min), usual: sized(usual) }, view };
}
