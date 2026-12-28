// A display that Rust Panel shows, or took over and doesn't show any more: Screens says it, and leads back to a window. The monitor is made up.
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeEach(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

test.afterEach(() => server?.remove());

const PATH = String.raw`\\?\DISPLAY#ABC1234#made-up`;

const PANEL = { panel: "one", name: "Desk", display: "desk", monitor: "Example 27", path: PATH, fills: true };

/** The studio with one display that Rust Panel took over. `rust` is what the studio hears of Rust Panel, and can change. */
async function open(studio, rust = { panels: [PANEL] }) {
  const token = await server.start();
  const { origin } = new URL(server.display());
  const headers = { Authorization: `Bearer ${token}` };
  const { request } = studio;
  const file = `${origin}/api/files/displays`;
  const read = async () => {
    const found = await request.get(file, { headers });
    if (!found.headers().etag) return { from: { "If-None-Match": "*" } };
    return { from: { "If-Match": found.headers().etag }, own: (await found.json()).displays[0] };
  };
  const put = async (own) => {
    const { from } = await read();
    const done = await request.put(file, { headers: { ...headers, ...from }, data: { format: 1, displays: [own] } });
    expect(done.ok(), await done.text()).toBe(true);
  };
  await put({ id: "desk", title: "Desk", kind: "page" });
  await request.post(`${origin}/api/displays/desk/address`, { headers });
  const page = { ...(await read()).own, taken: { monitor: "Example 27", path: PATH } };
  await put(page);
  const monitor = { title: "Example 27", path: PATH, main: false, shared: false, width: 1920, height: 1080 };
  await studio.route("**/api/monitors", (route) => route.fulfill({ json: { monitors: [monitor] } }));
  await studio.route("**/api/shown-by", (route) => route.fulfill({ json: rust }));
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  return { read, put, page, rust };
}

test("a display that nothing shows since Rust Panel took it goes back to its monitor", async ({ page: studio }) => {
  const { read, put, rust } = await open(studio);
  await studio.getByRole("button", { name: "Desk, settings" }).click();
  const back = studio.getByRole("button", { name: "Show it with Sidegrid", exact: true });
  const instead = studio.getByRole("button", { name: "Show it with Sidegrid instead" });
  await expect(instead).toBeVisible();
  await expect(back).toHaveCount(0);
  // The server asks Rust Panel itself, and none is there.
  await instead.click();
  await expect(studio.getByRole("alert").filter({ hasText: "Rust Panel doesn't show this display" })).toBeVisible();
  expect((await read()).own.kind).toBe("page");
  rust.panels = [];
  await expect(studio.getByText("Not open in Rust Panel").first()).toBeVisible();
  await expect(studio.getByText("Nothing shows this display now")).toContainText("“Example 27”");
  await back.click();
  await expect(studio.getByText("Nothing shows this display now")).toHaveCount(0);
  await expect.poll(async () => (await read()).own).toMatchObject({ kind: "window", path: PATH });
  expect((await read()).own.taken).toBeUndefined();

  // A page that is put on a monitor can be in Rust Panel, so the server does that too.
  const { path: _, monitor: __, ...page } = (await read()).own;
  await put({ ...page, kind: "page" });
  const asked = studio.waitForRequest("**/api/shown-by/sidegrid");
  await studio.getByRole("button", { name: "On a monitor of this PC" }).click();
  await studio.getByRole("radio", { name: "1: Example 27" }).check();
  await studio.getByRole("button", { name: "Open it there" }).click();
  expect((await asked).postDataJSON()).toMatchObject({ display: "desk", on: { path: PATH } });
  await expect.poll(async () => (await read()).own).toMatchObject({ kind: "window", path: PATH });
});

test("what is said of a display in Rust Panel stays right while it changes places, and after", async ({
  page: studio,
}) => {
  const { put, page, rust } = await open(studio);
  const card = studio.getByRole("article", { name: "Desk" }).getByText("Shown by Rust Panel");
  await expect(card).toBeVisible();
  await studio.getByRole("button", { name: "Desk, settings" }).click();
  const take = studio.getByRole("button", { name: "Show it with Sidegrid instead" });
  await expect(take).toBeVisible();
  rust.panels = [{ ...PANEL, fills: false }];
  await expect(studio.getByText("Its panel doesn't fill the monitor")).toBeVisible();
  await expect(take).toHaveCount(0);
  rust.panels = [PANEL];
  await expect(take).toBeVisible();

  // The server writes the window before it knows that one comes, and speaks with Rust Panel all the time.
  const { key: _, taken: __, ...rest } = page;
  const window = { ...rest, kind: "window", monitor: "Example 27", path: PATH };
  let isAsked;
  await studio.route("**/api/shown-by/sidegrid", async (route) => {
    await put(window);
    await new Promise((resolve) => isAsked((answer) => route.fulfill(answer).then(resolve)));
  });
  /** Presses this, and gives what answers it once the server is on its way. */
  const press = async (button) => {
    const asked = new Promise((resolve) => {
      isAsked = resolve;
    });
    await button.click();
    return asked;
  };
  const said = "The window didn't open, so Rust Panel shows this display again.";
  const failed = { status: 409, json: { error: { code: "not-opened", say: said } } };
  const silent = async () => {
    const heard = studio.waitForResponse("**/api/shown-by");
    Object.assign(rust, { panels: [], silent: true });
    await heard;
  };
  let answer = await press(take);
  await expect(card).toHaveCount(0);
  await expect(studio.getByRole("button", { name: "One moment…" })).toBeVisible();
  await put(page);
  await silent();
  await expect(studio.getByRole("button", { name: "One moment…" })).toBeVisible();
  await expect(studio.getByText("Nothing shows this display now")).toHaveCount(0);
  await answer(failed);
  await expect(studio.getByRole("alert").filter({ hasText: said })).toBeVisible();
  await expect(take).toBeFocused();
  await expect(studio.getByText("Nothing shows this display now")).toHaveCount(0);
  Object.assign(rust, { panels: [PANEL], silent: false });
  await expect(card).toBeVisible();

  // The list that was heard last still has the panel.
  answer = await press(take);
  await expect(card).toHaveCount(0);
  await answer({ status: 204 });
  await expect(studio.getByText("A window on Example 27")).toBeVisible();
  await expect(card).toHaveCount(0);

  // Another display on that monitor.
  await put(page);
  await expect(card).toBeVisible();
  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByRole("menuitem", { name: "On a monitor of this PC" }).click();
  await studio.getByRole("radio", { name: "1: Example 27" }).check();
  await expect(studio.getByRole("button", { name: "Open it there anyway" })).toBeEnabled();
  const instead = studio.getByRole("button", { name: "Show “Desk” with Sidegrid" });
  answer = await press(instead);
  await expect(studio.getByRole("dialog").getByRole("button", { name: "One moment…" })).toBeVisible();
  await expect(card).toHaveCount(0);
  // The studio hears of the failure before it hears that the display is a page again.
  await answer(failed);
  await expect(studio.getByRole("dialog").getByRole("alert")).toContainText(said);
  await expect(instead).toHaveCount(0);
  await put(page);
  await expect(instead).toBeFocused();
});

test("a Rust Panel that doesn't answer is not taken for one that shows nothing", async ({ page: studio }) => {
  const { rust } = await open(studio, { panels: [], silent: true });
  await studio.getByRole("button", { name: "Desk, settings" }).click();
  await expect(studio.getByText("it isn't known whether it is open there")).toBeVisible();
  const back = studio.getByRole("button", { name: "Show it with Sidegrid" });
  await expect(back).toHaveCount(0);

  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByRole("menuitem", { name: "On a monitor of this PC" }).click();
  await studio.getByRole("radio", { name: "1: Example 27" }).check();
  await expect(studio.getByText("it isn't known whether it shows something on this monitor")).toBeVisible();
  await expect(studio.getByRole("button", { name: "Open it there anyway" })).toBeEnabled();
  await studio.getByRole("button", { name: "Cancel" }).click();

  // Rust Panel was closed.
  rust.silent = false;
  await expect(back).toBeVisible();
  const said = "Another display is changing places right now.";
  await studio.route("**/api/shown-by/sidegrid", (route) =>
    route.fulfill({ status: 409, json: { error: { code: "busy", say: said } } }),
  );
  await back.click();
  await expect(studio.getByRole("alert").filter({ hasText: said })).toBeVisible();
  await expect(back).toBeFocused();
});
