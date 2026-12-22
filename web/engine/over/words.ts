// What the server says over a page: a text with the values it names, as they were then. The page writes the numbers.
import type { ValueFormat, WireText, WireUnits } from "../../formats/types";
import { joined, UNKNOWN } from "../values/format";
import type { Known } from "../values/known";
import { pieces } from "../values/names";
import { manner, reading } from "../values/reading";

/** Nothing of a text is drawn on a scale. */
const SCALE = { ends: {}, around: { low: 0, high: 1 } };

export function wordsOf({ template, values }: WireText, known: Known, units: WireUnits, now: number): string {
  const said = pieces(template).map((piece) => {
    if (typeof piece === "string") return piece;
    const [, name, way] = /^(.*?)(?::(\w+))?$/.exec(piece.name) as unknown as [string, string, string | undefined];
    const found = values.find((one) => one.name === name);
    const info = known.info(name) ?? {};
    if (way === "label") return info.label ?? name;
    if (way === "count") return Array.isArray(found?.value) ? String(found.value.length) : UNKNOWN;
    const how = manner({ ...info, unit: info.unit ?? found?.unit }, way ? { format: way as ValueFormat } : {});
    const { text, unit } = reading(found?.value, how, SCALE, units, now);
    return joined([text, unit]);
  });
  return said.join("");
}
