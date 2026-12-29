import { expect, test } from "vitest";
import schema from "../../../schemas/settings.schema.json";
import { AT_SOURCES } from "../files/at-sources.ts";
import { ROWS, search } from "./rows.ts";
import { valueAt, withValue } from "./values.ts";

/** What is in settings.json and isn't shown in Settings, and why. */
const LEFT_OUT: Record<string, string> = {
  format: "the version of the file",
  savedBy: "the server writes it at each save",
  names: "a value has its name changed where the value is, in Data sources",
  "notices.apps": "it is about one source, and belongs where that is",
  "notices.every": "it is about one source, and belongs where that is",
  "safety.sites": "keeping somebody signed in to a site is not offered yet",
  screen: "which screen a display shows is chosen in Screens",
};

interface Schema {
  properties?: Record<string, Schema>;
}

/** Each place in the file that holds something. What is named by the user, or in a list, is one place. */
const placesOf = ({ properties }: Schema, at = ""): string[] =>
  Object.entries(properties ?? {}).flatMap(([name, inside]) =>
    inside.properties ? placesOf(inside, `${at}${name}.`) : [`${at}${name}`],
  );

test("every setting is shown here or in Data sources, or left out for a reason that is written here", () => {
  const all = placesOf(schema as Schema);
  const known = [...ROWS.flatMap(({ path }) => path ?? []), ...AT_SOURCES, ...Object.keys(LEFT_OUT)];
  expect(known.toSorted()).toEqual(all.toSorted());
});

test("a setting that is taken out leaves nothing empty behind", () => {
  const before = { format: 1, units: { wind: "kn" } } as const;
  const after = withValue(before, "network.data.address", "http://10.0.0.2");
  expect(valueAt(after, "network.data.address")).toBe("http://10.0.0.2");
  expect(withValue(after, "network.data.address", undefined)).toEqual(before);
});

test("the search looks at names, help and other words, and names come first", () => {
  const found = (typed: string) => search(typed, ROWS).map(({ id }) => id);
  expect(found("fahrenheit")).toEqual(["temperature"]);
  expect(found("PORT")[0]).toBe("port");
  expect(found("stream obs")).toEqual(["stream"]);
  expect(found("no such thing")).toEqual([]);
});
