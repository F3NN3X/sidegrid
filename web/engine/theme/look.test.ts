import { expect, it } from "vitest";
import classic from "../../../builtin/themes/classic/theme.json";
import type { Card, Screen, Theme } from "../../formats/types";
import { groundOf } from "./ground";
import { lookedAt } from "./look";
import { cardSheet } from "./sheet";
import { wholeOf } from "./whole";

it("dresses a card without a look of its own as before", () => {
  const whole = wholeOf({ classic: classic as unknown as Theme });
  const { look } = { id: "a", widget: "sidegrid/cpu", at: [0, 0, 4, 4] } as Card;
  expect(lookedAt(whole, look)).toBe(whole);
  const ground = groundOf({} as Screen["background"], whole);
  expect(cardSheet({ whole, families: new Map(), ground }, { look })).toBeUndefined();
});
