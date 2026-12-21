// Values as plain text, for a page without a design.
import type { WireText, WireValue } from "../../formats/types";

const number = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });

/** A value as plain text, with its unit. */
export function written(value: unknown, info: WireValue): string {
  if (value === null || value === undefined) return "–";
  if (info.type === "time") return new Date(Number(value)).toLocaleString();
  if (typeof value === "boolean") return value ? "On" : "Off";
  if (typeof value === "number") return `${number.format(value)} ${info.unit ?? info.suffix ?? ""}`.trim();
  if (Array.isArray(value)) return `${value.length} ${info.type === "series" ? "numbers" : "rows"}`;
  return info.map?.[String(value)] ?? String(value);
}

/** A text with its values in it. */
export function filled(text: WireText): string {
  return text.template.replace(/\{([^{}:]+)(:[^{}]*)?\}/g, (_, name: string) => {
    const found = text.values.find((v) => v.name === name);
    const value: unknown = found?.value ?? "–";
    return typeof value === "number" ? `${number.format(value)} ${found?.unit ?? ""}`.trim() : String(value);
  });
}
