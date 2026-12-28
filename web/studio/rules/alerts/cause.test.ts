import { expect, it } from "vitest";
import shared from "../../../../tests/cases/causes.json";
import type { Condition } from "../../../formats/types.ts";
import { type Called, type Said, sayOf } from "./cause.ts";

interface Case {
  about: string;
  title: string;
  text?: string;
  when: Condition;
  values: Record<string, unknown>;
  before?: Record<string, unknown>;
  says: Said;
}
const { called, cases } = shared as unknown as { called: Record<string, Called>; cases: Case[] };

it.each(cases)("what an alert says, as the server has it: $about", ({ values, before = {}, says, ...alert }) => {
  const said = sayOf(
    alert,
    (name) => values[name],
    (name) => called[name] ?? {},
    (name) => before[name],
  );
  expect(JSON.parse(JSON.stringify(said))).toEqual(says);
});
