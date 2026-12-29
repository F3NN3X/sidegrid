// What was chosen for a list of settings, and what a change makes of it. Pure, and the same for whoever has settings: a card, a theme, a
// part of a widget. Only what differs from a default is in the file, and what isn't known here is left as it is.
import { own } from "../../engine/own.ts";
import type { ChoiceSetting, ListSetting, Preset, Setting } from "../../formats/types.ts";
import { same } from "../files/parts.ts";

/** What the file has, by the ids of the settings. */
export type Chosen = Readonly<Record<string, unknown>>;
/** One thing of a list setting. */
export type Item = Readonly<Record<string, unknown>>;

export const defaultOf = (setting: Setting): unknown => ("default" in setting ? setting.default : undefined);

export const nowOf = (setting: Setting, chosen: Chosen | undefined): unknown =>
  own(chosen, setting.id) ?? defaultOf(setting);

/** With its empty fields: two that differ only in saying so are the same. */
const whole = ({ fields }: ListSetting, item: Item): Item => ({
  ...Object.fromEntries(fields.flatMap((field) => ((defaultOf(field) ?? "") === "" ? [[field.id, ""]] : []))),
  ...item,
});

export function isDefault(setting: Setting, value: unknown): boolean {
  const usual = defaultOf(setting);
  if (value === undefined || same(value, usual)) return true;
  if (usual === undefined) return value === "";
  if (setting.type !== "list" || !Array.isArray(value)) return false;
  const all = (list: Item[]) => list.map((item) => whole(setting, item));
  return same(all(value), all(setting.default as Item[]));
}

/** The settings with this one changed. One that is its default leaves the file, and so do the settings when none is left. */
export function put(chosen: Chosen | undefined, setting: Setting, value: unknown): Chosen | undefined {
  if (!isDefault(setting, value)) return { ...chosen, [setting.id]: value };
  const { [setting.id]: _, ...rest } = chosen ?? {};
  return Object.keys(rest).length > 0 ? rest : undefined;
}

/** What is in the file and no setting has this name: of a newer version, or of an older one. */
export const unknownIn = (settings: readonly Setting[], chosen: Chosen | undefined): string[] =>
  Object.keys(chosen ?? {}).filter((id) => !settings.some((setting) => setting.id === id));

const isText = (value: unknown) => typeof value === "string";
export const isItem = (value: unknown): value is Item =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const isAction = (value: unknown) =>
  isItem(value) && (!("keys" in value) || Array.isArray(value.keys)) && (!("do" in value) || isText(value.do));

/** Whether it is of the kind the setting has now: in another version of the widget it can have been of another. None at all always is. */
export function fits(setting: Setting, value: unknown): boolean {
  if (value === undefined) return true;
  const isScalar = (one: unknown) => isText(one) || typeof one === "number";
  switch (setting.type) {
    case "switch":
      return typeof value === "boolean";
    case "number":
      return typeof value === "number";
    case "choice":
      return setting.many ? Array.isArray(value) && value.every(isScalar) : isScalar(value);
    case "text":
    case "time":
    case "value":
    case "picture":
      return isText(value);
    case "icon":
      return isText(value) || (isItem(value) && isText(value.letters));
    case "values":
      return Array.isArray(value) && value.every(isText);
    case "list":
      return Array.isArray(value);
    case "action":
      return isText(value) || (Array.isArray(value) ? value.length > 0 && value.every(isAction) : isAction(value));
    default:
      return true;
  }
}

// Lists. Their items have no id, so a change says which one it is for by what that was.

/** Where this item is now: where it was, or where somebody else moved it to. Below 0: it is another one, or gone. */
const placeOf = (list: readonly unknown[], item: unknown, at: number) =>
  same(list[at], item) ? at : list.findIndex((one) => same(one, item));

/** What a change gives when there is nothing left to do it on. Then all of it is left out, and whoever made it is told. */
export const GONE = Symbol("item no longer available");
export type ListChange = (list: readonly unknown[]) => unknown[] | typeof GONE;

export const changeItem =
  (item: unknown, at: number, next: unknown): ListChange =>
  (list) => {
    const place = placeOf(list, item, at);
    return place < 0 ? GONE : list.with(place, next);
  };

export const removeItem =
  (item: unknown, at: number): ListChange =>
  (list) => {
    const place = placeOf(list, item, at);
    return place < 0 ? GONE : list.toSpliced(place, 1);
  };

export const moveItem =
  (item: unknown, at: number, by: 1 | -1): ListChange =>
  (list) => {
    const place = placeOf(list, item, at);
    const to = place + by;
    if (place < 0) return GONE;
    return list[to] === undefined ? [...list] : list.toSpliced(place, 1).toSpliced(to, 0, item);
  };

/** Whether one can be the other after a change to one of its fields. */
const isEdited = (a: unknown, b: unknown) =>
  isItem(a) && isItem(b) && Object.keys({ ...a, ...b }).filter((name) => !same(a[name], b[name])).length === 1;

/** The same for a list whose numbers are in the unit of a value: with another value such a number goes as well. */
export const isEditedIn =
  ({ fields }: ListSetting) =>
  (a: unknown, b: unknown): boolean => {
    if (!isItem(a) || !isItem(b)) return false;
    const isOther = (id: string) => !same(a[id], b[id]);
    const others = Object.keys({ ...a, ...b }).filter(isOther);
    const along = fields.flatMap((one) => (one.type === "number" && one.of && isOther(one.of) ? [one.id] : []));
    return others.filter((id) => !along.includes(id)).length === 1;
  };

/** What the other items are found by: a second one with the same would never be read. Undefined: this field doesn't name them. */
export function usedBy({ key }: ListSetting, list: readonly unknown[], at: number, field: Setting) {
  if (field.id !== key) return undefined;
  const others = list.flatMap((one, i) => (i !== at && isItem(one) ? [one[key]] : []));
  return new Set(others.filter((one) => one !== undefined && one !== ""));
}

/**
 * Which item each one was before the list was changed, by whoever: by its number then. Undefined: it is new, or nobody can tell. One
 * that was changed in its place is the same one, as long as only one of its fields is another and nothing else was changed. `isChanged`
 * can say otherwise what one can become.
 */
export function follow(
  before: readonly unknown[],
  now: readonly unknown[],
  isChanged = isEdited,
): (number | undefined)[] {
  const shorter = Math.min(before.length, now.length);
  let first = 0;
  while (first < shorter && same(before[first], now[first])) first++;
  let last = 0;
  while (last < shorter - first && same(before.at(-1 - last), now.at(-1 - last))) last++;
  /** Between those that are as they were at the start and at the end. */
  const left = new Set([...before.keys()].filter((at) => at >= first && at < before.length - last));
  const found = now.map((item, at) => {
    if (at < first) return at;
    if (at >= now.length - last) return at + before.length - now.length;
    const was = [...left].find((one) => same(before[one], item));
    if (was !== undefined) left.delete(was);
    return was;
  });
  const [at] = left;
  const isOne = left.size === 1 && before.length === now.length;
  return isOne && found[at] === undefined && isChanged(before[at], now[at]) ? found.with(at, at) : found;
}

/** An item with one field changed. The engine fills in no defaults there, so all but an empty one is written. */
export function putField(item: Item, field: Setting, value: unknown): Item {
  if (value !== undefined && value !== "") return { ...item, [field.id]: value };
  const { [field.id]: _, ...rest } = item;
  return rest;
}

export const newItem = ({ fields }: ListSetting): Item =>
  fields.reduce<Item>(
    // Nobody can say how much is right for a value that isn't chosen yet.
    (item, field) => (field.type === "number" && field.of ? item : putField(item, field, defaultOf(field))),
    {},
  );

/** The same item without the numbers that were in the unit of this field: it is another value now. */
export const unmeasured = ({ fields }: ListSetting, item: Item, of: Setting): Item =>
  fields.reduce<Item>(
    (now, field) => (field.type === "number" && field.of === of.id ? putField(now, field, undefined) : now),
    item,
  );

// Presets: ready-made choices of some of the settings.

/** Whether it says how something looks. Anything else, such as a list or a text, is the user's own once they changed it. */
const isLook = (setting: Setting) =>
  setting.type === "switch" || setting.type === "number" || (setting.type === "choice" && setting.from === undefined);

/**
 * The settings with a preset put on, or with none. What any of the presets says goes back to its default first, and what the user filled
 * in stays when this one says nothing of it.
 */
export function wear(
  settings: readonly Setting[],
  presets: readonly Preset[],
  preset: Preset | undefined,
  chosen: Chosen | undefined,
): Chosen | undefined {
  let next = chosen;
  for (const setting of settings) {
    if (!presets.some(({ settings: says }) => Object.hasOwn(says, setting.id))) continue;
    const wanted = own(preset?.settings as Chosen | undefined, setting.id);
    const now = own(chosen, setting.id);
    const isTheirs =
      !isLook(setting) && !presets.some(({ settings: says }) => same(own(says as Chosen, setting.id), now));
    if (wanted !== undefined) next = put(next, setting, wanted);
    else if (!isTheirs) next = put(next, setting, undefined);
  }
  return next;
}

/** The preset that is on: of those that all is as they say, the one that says most. Undefined: none, so it is as it comes. */
export function wornOf(
  settings: readonly Setting[],
  presets: readonly Preset[],
  chosen: Chosen | undefined,
): Preset | undefined {
  const holds = ({ settings: says }: Preset) =>
    Object.entries(says).every(([id, wanted]) => {
      const setting = settings.find((one) => one.id === id);
      return setting && same(nowOf(setting, chosen), wanted);
    });
  const size = ({ settings: says }: Preset) => Object.keys(says).length;
  return presets.filter(holds).reduce<Preset | undefined>((a, b) => (a && size(a) >= size(b) ? a : b), undefined);
}

/** Whether the presets are this choice and nothing more: then their pictures stand for it. */
export function isDrawn(setting: Setting, presets: readonly Preset[], chosen: Chosen | undefined): boolean {
  if (setting.type !== "choice" || !setting.options || setting.many) return false;
  const { id, options } = setting as ChoiceSetting & { options: { value: string | number }[] };
  const has = (value: unknown) => presets.some(({ settings }) => same(settings, { [id]: value }));
  const isThere = options.some(({ value }) => value === nowOf(setting, chosen));
  return isThere && options.every(({ value }) => value === setting.default || has(value));
}
