import { describe, expect, it } from "vitest";
import cases from "../../../tests/cases/conditions.json";
import type { Condition } from "../../formats/types";
import { holds, namesIn } from "./condition";

interface Case {
  about: string;
  when: Condition;
  values: Record<string, unknown>;
  before?: Record<string, unknown>;
  is: boolean;
  names?: string[];
}

const lookup = (values: Record<string, unknown>) => (name: string) => values[name];

describe("conditions, against the cases both languages share", () => {
  for (const c of cases as unknown as Case[]) {
    it(c.about, () => {
      expect(holds(c.when, lookup(c.values), c.before && lookup(c.before))).toBe(c.is);
      if (c.names) expect(namesIn(c.when)).toEqual(c.names);
    });
  }
});
