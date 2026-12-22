// Which widget takes which value, and what becomes of its settings then. Pure: a card is asked again when it is let go, because somebody
// else can have changed it since.
import { type Get, holds } from "../../../engine/logic/condition.ts";
import { filled } from "../../../engine/logic/filled.ts";
import type { ListSetting, Setting, Widget } from "../../../formats/types.ts";
import { type Chosen, type Item, newItem, nowOf, put, putField } from "../../form/settings.ts";
import type { Found, Only } from "../../pick/value/found.ts";

export type Dropped = Pick<Found, "id" | "type">;

/** `has`: what it has in the place of that value now, when it can have only one. `why`: it can't have it as well. */
export type Taken = { settings: Chosen | undefined; has?: string } | { why: string };

/** What a widget shows as a number, a word or a time. Pictures have settings of their own. */
const PLAIN: readonly Dropped["type"][] = ["number", "text", "word", "bool", "time"];
const PICTURES: readonly Dropped["type"][] = ["picture"];
/** As many as the format lets a list have. */
const [MOST, MOST_VALUES] = [100, 60];

const isPlain = ({ type }: Dropped, only: Only) =>
  only ? (only as readonly string[]).includes(type) : PLAIN.includes(type);
const NAME = "name";
const nameIn = (all: readonly Setting[]) => all.find(({ id, type }) => id === NAME && type === "text");

/** Those that show now, as far as the settings say: what a value has to say of it nobody knows here. */
function shownOf(settings: readonly Setting[], chosen: Chosen | undefined): Setting[] {
  const get: Get = (name) => {
    const own = settings.find(({ id }) => name === `set.${id}`);
    return own && nowOf(own, chosen);
  };
  return settings.filter(
    ({ if: when }) =>
      !when ||
      holds(
        filled(when, (text) => text, get),
        get,
      ),
  );
}

function inList(setting: ListSetting, chosen: Chosen | undefined, value: Dropped): Taken | undefined {
  const field = setting.fields.find((one) => one.type === "value" && isPlain(value, one.only));
  if (!field) return undefined;
  const items = (nowOf(setting, chosen) ?? []) as Item[];
  if (items.some((item) => item[field.id] === value.id)) return HAS;
  if (items.length >= (setting.max ?? MOST)) return FULL;
  return { settings: put(chosen, setting, [...items, putField(newItem(setting), field, value.id)]) };
}

const HAS = { why: "It shows this value already" };
const FULL = { why: "It has as many values as it can" };

function inOne(
  all: readonly Setting[],
  setting: Setting,
  chosen: Chosen | undefined,
  value: Dropped,
): Taken | undefined {
  if (setting.type === "list") return inList(setting, chosen, value);
  if (setting.type === "values") {
    if (!isPlain(value, undefined)) return undefined;
    const names = (nowOf(setting, chosen) ?? []) as string[];
    if (names.includes(value.id)) return HAS;
    if (names.length >= (setting.max ?? MOST_VALUES)) return FULL;
    return { settings: put(chosen, setting, [...names, value.id]) };
  }
  const isPicture = setting.type === "picture" && PICTURES.includes(value.type);
  if (!isPicture && !(setting.type === "value" && isPlain(value, setting.only))) return undefined;
  const now = String(nowOf(setting, chosen) ?? "");
  const next = isPicture ? `{${value.id}}` : value.id;
  if (now === next) return HAS;
  // That was for the one before it.
  const name = isPicture ? undefined : nameIn(all);
  const settings = put(chosen, setting, next);
  return { settings: name ? put(settings, name, undefined) : settings, ...(now && !isPicture && { has: now }) };
}

/**
 * What becomes of the settings when a value is let go on a widget. A place that is empty comes first, then a list, and then the place of
 * another value. Undefined: this widget takes no such value.
 */
export function takes(widget: Widget | undefined, chosen: Chosen | undefined, value: Dropped): Taken | undefined {
  const { settings = [] } = widget ?? {};
  const all = shownOf(settings, chosen).flatMap((setting) => inOne(settings, setting, chosen, value) ?? []);
  const isFree = (one: Taken) => !("why" in one) && one.has === undefined;
  return (
    all.find((one) => "why" in one && one === HAS) ?? all.find(isFree) ?? all.find((one) => !("why" in one)) ?? all[0]
  );
}

/** Whether it takes any value at all, so it is worth asking whether one goes there. */
export const takesAny = (widget: Widget | undefined): boolean =>
  (widget?.settings ?? []).some(
    (one) =>
      one.type === "value" ||
      one.type === "values" ||
      (one.type === "list" && one.fields.some((f) => f.type === "value")),
  );

/** The widget that a value becomes on the page. */
export const widgetFor = ({ type }: Dropped) => (PICTURES.includes(type) ? "sidegrid/picture" : "sidegrid/value");
