import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

/** The one who gives a screen away, and the one who gets it. */
let from;
let to;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  from = ownServer("clock");
  to = ownServer("clock");
});

test.afterAll(async () => {
  await from?.remove();
  await to?.remove();
});

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "main",
      title: "Main",
      cards: [
        { id: "a", widget: "sidegrid/forecast", at: [0, 0, 6, 6], connection: "attic" },
        { id: "b", widget: "sidegrid/clock", at: [6, 0, 6, 6], title: "https://nas.example/private" },
      ],
    },
  ],
};

function has(server, file, doc) {
  mkdirSync(join(server.folder, file, ".."), { recursive: true });
  writeFileSync(join(server.folder, file), JSON.stringify(doc));
}

/** Drops this file on the window, wherever that is. */
const drop = (page, name, data) =>
  page.evaluate(
    ([name, data]) => {
      const files = new DataTransfer();
      const bytes = Uint8Array.from(atob(data), (letter) => letter.charCodeAt(0));
      files.items.add(new File([bytes], name));
      document.body.dispatchEvent(
        new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: files, relatedTarget: null }),
      );
    },
    [name, data],
  );

/** A picture of noise with so many pixels a side, which takes three bytes each. */
function noise(side) {
  const part = (kind, data) => {
    const [size, end] = [Buffer.alloc(4), Buffer.alloc(4)];
    const body = Buffer.concat([Buffer.from(kind), data]);
    size.writeUInt32BE(data.length);
    end.writeUInt32BE(crc32(body));
    return Buffer.concat([size, body, end]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(side, 0);
  head.writeUInt32BE(side, 4);
  head.set([8, 2], 8);
  const rows = Buffer.alloc(side * (side * 3 + 1));
  let seed = 1;
  for (let i = 0; i < rows.length; i++) {
    seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
    if (i % (side * 3 + 1) !== 0) rows[i] = seed >>> 16;
  }
  const mark = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const all = [part("IHDR", head), part("IDAT", deflateSync(rows, { level: 1 })), part("IEND", Buffer.alloc(0))];
  return Buffer.concat([mark, ...all]);
}

const connections = {
  format: 1,
  connections: [{ id: "attic", title: "Backyard", for: "weather", fields: { place: "Oslo", service: "met" } }],
};

async function exportOf(page) {
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Export this screen…" }).click();
  return page.getByRole("dialog", { name: "Export this screen" });
}

/** Saves what the dialog has, and gives its bytes. */
async function save(page, give) {
  const saved = page.waitForEvent("download");
  await give.getByRole("button", { name: "Save file" }).click();
  const bytes = readFileSync(await (await saved).path());
  await expect(give).toBeHidden();
  return bytes.toString("base64");
}

test("what can't go stays here and is said, and what somebody got can be passed on", async ({ page }) => {
  test.setTimeout(180_000);
  const key = (id, tap) => ({ id, title: "Go", icon: "play", tap });
  const card = (id, widget, x, more) => ({ id, widget, at: [x, 0, 3, 6], ...more });
  const rack = {
    ...screen,
    title: "Rack",
    pages: [
      {
        id: "main",
        title: "Main",
        cards: [
          card("a", "mine/gauge", 0),
          card("b", "sidegrid/picture", 3, { settings: { picture: "mine/large.png" } }),
        ],
      },
    ],
    pinned: [
      { id: "p", edge: "left", size: 60, rail: [key("k", { do: "obs.scene", with: { scene: "Office" } })] },
      { id: "q", edge: "right", size: 60, rail: [key("l", { page: "main" })] },
    ],
  };
  const gauge = { format: 1, title: "Gauge", icon: "cpu", view: { number: "{cpu.load}" } };
  has(from, "mine/screens/rack/screen.json", rack);
  has(from, "mine/widgets/gauge/widget.json", gauge);
  has(from, "state/connections.json", connections);
  mkdirSync(join(from.folder, "mine/files"), { recursive: true });
  writeFileSync(join(from.folder, "mine/files/large.png"), noise(2700));
  await from.kill();
  const fromToken = await from.start();
  await page.goto(from.studio("edit/rack"));
  await giveToken(page, fromToken);
  let give = await exportOf(page);
  const left = give.getByRole("region", { name: "Left out" });
  await expect(left).toContainText("Rail buttons with excluded actions", { timeout: 60_000 });
  await expect(left).toContainText("The picture large.pngExceeds the 20 MB limit per package file.");
  // Another name is no other content.
  await give.getByLabel("Name").fill("Tower");
  const bytes = await save(page, give);

  await to.kill();
  const toToken = await to.start();
  await page.goto(to.studio("screens"));
  await giveToken(page, toToken);
  await expect(page.getByRole("heading", { name: "Screens" }).first()).toBeVisible();
  await drop(page, "tower.sidegrid", bytes);
  const open = page.getByRole("dialog", { name: "Open a file" });
  await open.getByRole("button", { name: "Install", exact: true }).click();
  const done = page.getByRole("dialog", { name: "Tower is installed" });
  const add = done.getByRole("button", { name: "Add Tower to my screens" });
  await expect(add).toBeFocused();
  await add.press("Enter");
  await expect(page).toHaveURL(/#edit\/tower/);
  give = await exportOf(page);
  await expect(give.getByRole("region", { name: "In the file" })).toContainText("Gauge");
  await expect(give.getByRole("region", { name: "Left out" })).toBeHidden();
  await save(page, give);

  // Two cards on each other: that is said of an export, with what is wrong.
  const file = "mine/screens/tower/screen.json";
  const tower = JSON.parse(readFileSync(join(to.folder, file), "utf8"));
  tower.pages[0].cards[1].at = tower.pages[0].cards[0].at;
  await to.kill();
  has(to, file, tower);
  const again = await to.start();
  await page.goto(to.studio("screens"));
  await page.goto(to.studio("edit/tower"));
  await page.reload();
  await giveToken(page, again);
  give = await exportOf(page);
  await expect(give.getByRole("alert")).toContainText("The package can't be made");
  await give.getByText("Problem details").click();
  await expect(give.getByRole("alert")).toContainText("overlap");
});

test("a screen goes to somebody else, and asks for a connection of theirs", async ({ page }) => {
  has(from, "mine/screens/desk/screen.json", screen);
  has(from, "state/connections.json", connections);
  await from.kill();
  const fromToken = await from.start();
  await page.goto(from.studio("edit/desk"));
  await giveToken(page, fromToken);
  const give = await exportOf(page);
  await expect(give.getByRole("region", { name: "In the file" })).toContainText("Desk");
  await expect(give.getByRole("region", { name: "Left out" })).toContainText("AddressesOn Main › Clock");
  const saved = page.waitForEvent("download");
  await give.getByRole("button", { name: "Save file" }).click();
  const download = await saved;
  expect(download.suggestedFilename()).toBe("desk.sidegrid");
  const bytes = readFileSync(await download.path()).toString("base64");
  await expect(give).toBeHidden();

  // One of that name is there already, and stays as it is.
  const other = { ...screen, title: "Another desk", pages: [{ id: "main", title: "Main", cards: [] }] };
  has(to, "mine/screens/desk/screen.json", other);
  await to.kill();
  const toToken = await to.start();
  await page.goto(to.studio("screens"));
  await giveToken(page, toToken);
  await expect(page.getByText("Another desk").first()).toBeVisible();
  await drop(page, "desk.sidegrid", bytes);
  const open = page.getByRole("dialog", { name: "Open a file" });
  await expect(open.getByRole("region", { name: "Install Desk" })).toContainText("1 screen");
  await open.getByRole("button", { name: "Install", exact: true }).click();
  const done = page.getByRole("dialog", { name: "Desk is installed" });
  await expect(done).toContainText("For Weather you have no connection yet: Weather location.");
  await done.getByRole("button", { name: "Connect: Weather location" }).click();
  await expect(done).toBeHidden();
  // The address only leads there, and is another one as soon as the form is open.
  await expect(page.getByRole("form", { name: "Weather location" })).toBeVisible();

  await page.evaluate(() => {
    location.hash = "marketplace/installed";
  });
  await page.locator('[data-package^="shared.desk"]').click();
  await page.getByRole("button", { name: "Use the screens of Desk" }).click();
  await page.getByRole("button", { name: "Add Desk to my screens" }).click();
  await expect(page).toHaveURL(/#edit\/desk-2/);
  const read = (id) => JSON.parse(readFileSync(join(to.folder, `mine/screens/${id}/screen.json`), "utf8"));
  expect(read("desk")).toEqual(other);
  const [card] = read("desk-2").pages[0].cards;
  expect(card.widget).toBe("sidegrid/forecast");
  expect(card).not.toHaveProperty("connection");
  // It was used in another file's place: what it is says the server, not its name.
  await drop(page, "desk.sidegrid", Buffer.from("not a package").toString("base64"));
  await expect(page.getByRole("dialog", { name: "Open a file" }).getByRole("alert")).toBeVisible();
});
