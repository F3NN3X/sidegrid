import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { expect, test } from "@playwright/test";
import { programOf } from "../../tools/programs.mjs";

const about = { format: 1, about: "For a test." };
const widget = (view) => ({
  ...about,
  title: "One",
  icon: "cpu",
  size: { min: { width: 120, height: 80 }, usual: { width: 240, height: 150 } },
  view,
});

test("the preview draws a widget, draws it anew when it is saved, and says what is wrong", async ({ page }) => {
  test.setTimeout(120_000);
  const scratch = mkdtempSync(join(tmpdir(), "sidegrid-preview-"));
  const save = (name, file) => {
    mkdirSync(dirname(join(scratch, "acme.demo", name)), { recursive: true });
    writeFileSync(join(scratch, "acme.demo", name), JSON.stringify(file));
  };
  save("sidegrid.json", { ...about, title: "Demo", version: "0.1.0", author: "acme", license: "MIT" });
  save("widgets/one/widget.json", widget({ col: [{ text: "First" }] }));
  const command = spawn(programOf("sidegrid-cli"), ["preview", "acme.demo"], { cwd: scratch });
  try {
    let said = "";
    command.stdout.setEncoding("utf8").on("data", (more) => {
      said += more;
    });
    await expect.poll(() => said, { timeout: 30_000 }).toMatch(/http:\/\/127\.0\.0\.1:\d+\//);
    await page.goto(/http:\S+/.exec(said)[0]);
    const drawing = page.frameLocator('iframe[title="widgets/one"]');
    await expect(drawing.getByText("First").first()).toBeVisible({ timeout: 30_000 });

    save(
      "widgets/one/widget.json",
      widget({ col: [{ text: "This line of text is much too long for a card like this" }] }),
    );
    await expect(drawing.getByText("much too long").first()).toBeVisible({ timeout: 30_000 });
    // What only the drawing shows, in the words of the picture command.
    await expect(page.getByText(/is cut/).first()).toBeVisible({ timeout: 30_000 });
    await expect.poll(() => said).toContain("is cut");

    // With a mistake the last drawing stays, and what it is stands above it.
    save("widgets/one/widget.json", widget({ col: [{ txet: "Third" }] }));
    await expect(page.locator("#wrong")).toContainText("txet", { timeout: 30_000 });
    await expect(drawing.getByText("much too long").first()).toBeVisible();

    // What is drawn is shut in: it is of no address, so it can ask neither the command nor anybody else.
    const frame = page.frames().find((one) => one.url().includes("/draw/"));
    expect(await frame.evaluate(() => origin)).toBe("null");
    expect(
      await frame.evaluate(() =>
        fetch("/now?after=0").then(
          () => "asked",
          () => "shut",
        ),
      ),
    ).toBe("shut");
  } finally {
    const over = once(command, "exit");
    command.kill();
    await over;
    rmSync(scratch, { recursive: true, force: true });
  }
});
