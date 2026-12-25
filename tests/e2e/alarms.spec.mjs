import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

test("a card is as bad as the worst on it, unless its widget says that this is only about its rows", async ({
  page,
}) => {
  const widget = {
    format: 1,
    title: "Friends",
    icon: "users",
    view: {
      col: [
        { lamp: "made.busy", state: "danger" },
        { text: "Busy", state: "warning" },
      ],
    },
  };
  const screen = {
    format: 1,
    title: "Desk",
    size: { width: 600, height: 200 },
    grid: { columns: 2, rows: 1, gap: 8, pad: 8 },
    theme: "sidegrid/classic",
    pages: [
      {
        id: "one",
        title: "One",
        cards: ["loud", "calm"].map((id, i) => ({ id, widget: `mine/${id}`, at: [i, 0, 1, 1] })),
      },
    ],
  };
  const calm = { ...widget, alarms: false };
  const display = await madeUpDisplay({
    screen,
    widgets: { "mine/loud": widget, "mine/calm": calm },
    known: { "made.busy": { type: "bool" } },
    values: { "made.busy": true },
  });
  const cardOf = (id) => page.locator(`[data-card="${id}"]`);
  try {
    await page.goto(display.address);
    await expect(cardOf("loud")).toHaveAttribute("data-state", "danger");
    await expect(cardOf("calm").locator(".lamp")).toHaveAttribute("data-state", "danger");
    await expect(cardOf("calm")).not.toHaveAttribute("data-state");
    // The widget of each is the other one now.
    display.put({ widgets: { "mine/loud": calm, "mine/calm": widget } });
    await expect(cardOf("calm")).toHaveAttribute("data-state", "danger");
    await expect(cardOf("loud").locator(".lamp")).toHaveAttribute("data-state", "danger");
    await expect(cardOf("loud")).not.toHaveAttribute("data-state");
  } finally {
    await display.remove();
  }
});
