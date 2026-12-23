// How many of each a widget can have and how long its words can be. Each number is the one that schemas/ has, and with it the checker.
import rings from "../../../../schemas/elements/rings.schema.json";
import trend from "../../../../schemas/elements/trend.schema.json";
import choice from "../../../../schemas/settings/choice.schema.json";
import list from "../../../../schemas/settings/list.schema.json";
import text from "../../../../schemas/settings/text.schema.json";
import values from "../../../../schemas/settings/values.schema.json";
import template from "../../../../schemas/template.schema.json";
import widget from "../../../../schemas/widget.schema.json";

const { about, settings, presets, layouts, pick } = widget.properties;
const { options } = choice.properties;
const { fields, max: items } = list.properties;
/** One value alone stands without a list. */
const lines = trend.properties.trend.anyOf.find((one) => one.maxItems !== undefined);

export const MOST = {
  settings: settings.maxItems,
  presets: presets.maxItems,
  arrangements: layouts.maxProperties,
  /** The rules that say when an arrangement is used. */
  picks: pick.maxItems,
  options: options.maxItems,
  fields: fields.maxItems,
  items: items.maximum,
  values: values.properties.max.maximum,
  letters: text.properties.max.maximum,
  rings: rings.properties.rings.maxItems,
  lines: lines?.maxItems ?? 1,
};
export const LEAST = { options: options.minItems, fields: fields.minItems };
/** In letters. */
export const LONGEST = {
  about: about.maxLength,
  setting: text.properties.title.maxLength,
  hint: text.properties.hint.maxLength,
  option: options.items.properties.title.maxLength,
  preset: presets.items.properties.title.maxLength,
  /** What a part says, with the values in it. */
  text: template.maxLength,
};
