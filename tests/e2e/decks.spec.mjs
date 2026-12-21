import { spawn } from "node:child_process";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let app;
let server;
let token;
let heard = "";

/** A stand-in for the Stream Deck app, on a port of its own: nothing here reaches the one on this PC. */
function standIn() {
  const run = ["run", "--quiet", "--locked", "-p", "sidegrid-sources", "--features", "stand-in-program"];
  app = spawn("cargo", [...run, "--example", "stream-deck"], { stdio: ["pipe", "pipe", "inherit"] });
  return new Promise((done, failed) => {
    app.once("exit", (code) => failed(new Error(`the stand-in ended with ${code}`)));
    app.stdout.on("data", (said) => {
      heard += said;
      if (heard.includes("\n")) done(heard.split("\n")[0].trim());
    });
  });
}

test.beforeAll(async () => {
  test.setTimeout(600_000);
  const port = await standIn();
  server = ownServer("deck", { SIDEGRID_STREAM_DECK_PORT: port });
  token = await server.start();
});

test.afterAll(async () => {
  // It ends when nobody speaks to it any more.
  app?.stdin.end();
  await server?.remove();
});

const pressed = () => heard.split(/\r?\n/).filter((line) => /: (down|up) /.test(line));

test("a deck is added, paired and pressed, and a page that closes lets go of its key", async ({ page }) => {
  await page.goto(server.studio());
  await giveToken(page, token);
  // The list of values below it has the name too.
  const row = page.getByRole("row", { name: "Stream Deck" }).first();
  await row.getByRole("button", { name: "Add" }).click();
  await page.getByRole("form", { name: "Stream Deck" }).getByRole("button", { name: "Save" }).click();
  const decks = page.getByRole("region", { name: "Decks" });
  await decks.getByRole("button", { name: "Add a deck" }).click();
  await expect(row).toContainText(/Confirm the code [0-9a-f]{6} in the Stream Deck app\./);
  app.stdin.write("no\n");
  await expect(row).toContainText("Press Pair");
  app.stdin.write("yes\n");
  await decks.getByRole("button", { name: "Pair" }).click();
  await expect(row).toContainText("Connected");
  app.stdin.write("put Sidegrid 1\n");
  const key = decks.getByRole("button", { name: "Scene" });
  await expect(key.locator("img")).toHaveJSProperty("naturalWidth", 144);

  await key.hover();
  await page.mouse.down();
  await expect.poll(pressed).toEqual(["Sidegrid 1: down 1"]);
  await page.mouse.up();
  await expect.poll(pressed).toEqual(["Sidegrid 1: down 1", "Sidegrid 1: up 1"]);

  const deck = decks.getByRole("form", { name: "Sidegrid 1" });
  await deck.getByLabel("Columns").fill("2");
  await deck.getByLabel("Name").fill("Left");
  await deck.getByRole("button", { name: "Save" }).click();
  await expect(deck).toContainText("the keys on this one are lost");
  await deck.getByRole("button", { name: "Rename" }).click();
  await expect(decks.getByRole("form", { name: "Left" })).toContainText("Ready");
  app.stdin.write("put Left\n");
  await expect(decks.getByRole("button", { name: /^(Mute|Scene|Key )/ })).toHaveCount(6);

  await decks.getByRole("button", { name: "Mute" }).hover();
  await page.mouse.down();
  await expect.poll(() => pressed().at(-1)).toBe("Left: down 0");
  await page.close();
  await expect.poll(() => pressed().at(-1), { timeout: 5000 }).toBe("Left: up 0");
});
