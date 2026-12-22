import { expect, test } from "@playwright/test";

for (const [page, text] of [
  ["studio", "Waiting for Sidegrid."],
  ["screen", "BCDFGH"],
]) {
  test(`${page} opens without errors`, async ({ page: tab }) => {
    const errors: string[] = [];
    tab.on("pageerror", (e) => errors.push(e.message));
    tab.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    // Nobody lets it in: it goes on showing its code.
    const pair = { code: "BCDFGH", secret: "none", seconds: 600, pc: "Desk" };
    await tab.route("**/api/pair", (route) =>
      route.request().method() === "POST"
        ? route.fulfill({ status: 201, json: pair })
        : route.fulfill({ status: 202, json: {} }),
    );
    await tab.goto(`/${page}/`);
    await expect(tab.getByText(text)).toBeVisible();
    expect(errors).toEqual([]);
  });
}
