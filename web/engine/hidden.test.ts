import { expect, test } from "vitest";
import type { Widget } from "../formats/types";
import { hiding } from "./hidden";
import type { Placed } from "./values/names";

test("a part that a card hides is hidden in each arrangement, also where it has another id", () => {
  const low = { stat: "game.low", optional: "1 % low" };
  const widget = {
    view: {
      col: [
        { ...low, id: "low" },
        { text: "Game", id: "name", optional: "Game" },
      ],
    },
    layouts: { gauge: { row: [{ ...low, id: "gauge-low" }] } },
  } as unknown as Widget;
  const card = (hide?: string[]) => ({ id: "a", widget: "mine/fps", hide }) as unknown as Placed;
  expect(hiding(widget, card(["low"])).hide).toEqual(["low", "gauge-low"]);
  expect(hiding(widget, card(["gauge-low"])).hide).toEqual(["gauge-low", "low"]);
  expect(hiding(widget, card(["gone"])).hide).toEqual(["gone"]);
});
