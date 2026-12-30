// What the server says over a page: a text with the values it names, as they were then. The page writes the numbers.
import type { ValueFormat, WireText, WireUnits } from "../../formats/types";
import { joined, UNKNOWN } from "../values/format";
import type { Known } from "../values/known";
import { pieces } from "../values/names";
import { endsOf, type Info, manner, reading } from "../values/reading";

/** Nothing of a text is drawn on a scale. */
const SCALE = { ends: {}, around: { low: 0, high: 1 } };
/** The time is in no message: it would be another one each second. */
const TIME: Info = { type: "time" };

/** `at`: the time that the text itself tells, for one that was said at a moment. */
export function wordsOf({ template, values }: WireText, known: Known, units: WireUnits, now: number, at = now): string {
  const get = (name: string) => (name === "now" ? at : values.find((one) => one.name === name)?.value);
  const read = (name: string, way?: string) => {
    const info = known.info(name) ?? (name === "now" ? TIME : {});
    const unit = info.unit ?? values.find((one) => one.name === name)?.unit;
    return { value: get(name) as unknown, how: manner({ ...info, unit }, way ? { format: way as ValueFormat } : {}) };
  };
  const said = pieces(template).map((piece) => {
    if (typeof piece === "string") return piece;
    const [, body, way] = /^(.*?)(?::(\w+))?$/.exec(piece.name) as unknown as [string, string, string | undefined];
    if (way === "label") return known.info(body)?.label ?? body;
    if (way === "count") {
      const list: unknown = get(body);
      return Array.isArray(list) ? String(list.length) : UNKNOWN;
    }
    if (way === "left") {
      const { value, how } = read(body);
      const { high } = endsOf(how, get);
      if (typeof value !== "number" || high === undefined) return UNKNOWN;
      const left = Math.max(high - value * how.times, 0);
      const { text, unit } = reading(left / how.times, how, SCALE, units, now);
      return joined([text, unit]);
    }
    // As on a card: 46.2 / 63.7 GB, with the unit once when both have the same.
    const all = body.split(" of ").map((name) => {
      const { value, how } = read(name, way);
      return reading(value, how, SCALE, units, now);
    });
    if (all.length > 1 && all.some(({ state }) => state === "missing")) return UNKNOWN;
    const isSame = all.length > 1 && all.every(({ unit }) => unit === all[0].unit);
    return all.map(({ text, unit }, i) => joined([text, isSame && i < all.length - 1 ? "" : unit])).join(" / ");
  });
  return said.join("");
}
