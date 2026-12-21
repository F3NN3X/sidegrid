import { expect, test } from "@playwright/test";

for (const [page, text] of [
  ["studio", "Sidegrid Preview"],
  ["screen", "No screen yet"],
]) {
  test(`${page} opens without errors`, async ({ page: tab }) => {
    const errors: string[] = [];
    tab.on("pageerror", (e) => errors.push(e.message));
    tab.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    await tab.goto(`/${page}/`);
    await expect(tab.getByText(text)).toBeVisible();
    expect(errors).toEqual([]);
  });
}
