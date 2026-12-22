import { expect, test } from "vitest";
import schema from "../../../schemas/settings.schema.json";
import { ROWS, search } from "./rows.ts";
import { valueAt, withValue } from "./values.ts";

/** What is in settings.json and isn't shown in Settings, and why. A setting that nothing reads belongs here until something does. */
const LEFT_OUT: Record<string, string> = {
  format: "the version of the file",
  "start.server": "nothing reads it: the server always starts",
  "start.studio": "nothing reads it: the studio is always a window",
  "look.language": "nothing reads it: Sidegrid has English only",
  "look.quiet": "nothing reads it",
  "look.free": "nothing reads it",
  "look.refresh": "nothing reads it",
  "network.edit": "nothing reads it: no other PC can edit",
  "network.data.source": "nothing reads it: Sidegrid finds it out by asking",
  names: "a value has its name changed where the value is, in Data sources",
  "updates.channel": "nothing reads it: there are no updates yet",
  "updates.check": "the same",
  "updates.download": "the same",
  "updates.packages": "the same",
  "safety.commands": "it needs a list of approved programs, and nothing makes one yet",
  "safety.approved": "nothing makes the list yet",
  "safety.try": "it is about those programs",
  "safety.signers": "nothing reads it: no signature is checked yet",
  "notices.apps": "it is about one source, and belongs where that is",
  "pc.cpu": "the same",
  "pc.gpu": "the same",
  "pc.adapter": "the same",
  "calendar.near": "the same",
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

test("every setting is either shown, or left out for a reason that is written here", () => {
  const all = placesOf(schema as Schema);
  const known = [...ROWS.flatMap(({ path }) => path ?? []), ...Object.keys(LEFT_OUT)];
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
