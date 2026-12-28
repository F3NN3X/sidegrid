// A display that Rust Panel shows, or took over and doesn't show any more: Screens says it, and leads back to a window. The monitor is made up.
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

test.afterAll(() => server?.remove());

const PATH = String.raw`\\?\DISPLAY#ABC1234#made-up`;

test("a display that nothing shows since Rust Panel took it goes back to its monitor", async ({ page: studio }) => {
  const token = await server.start();
  const { origin } = new URL(server.display());
  const headers = { Authorization: `Bearer ${token}` };
  const { request } = studio;
  const file = `${origin}/api/files/displays`;
  const put = async (displays, from) => {
    const done = await request.put(file, { headers: { ...headers, ...from }, data: { format: 1, displays } });
    expect(done.ok(), await done.text()).toBe(true);
  };
  const read = async () => {
    const found = await request.get(file, { headers });
    return { from: { "If-Match": found.headers().etag }, own: (await found.json()).displays[0] };
  };
  await put([{ id: "desk", title: "Desk", kind: "page" }], { "If-None-Match": "*" });
  await request.post(`${origin}/api/displays/desk/address`, { headers });
  const { from, own } = await read();
  await put([{ ...own, taken: { monitor: "Example 27", path: PATH } }], from);
  const monitor = { title: "Example 27", path: PATH, main: false, shared: false, width: 1920, height: 1080 };
  await studio.route("**/api/monitors", (route) => route.fulfill({ json: { monitors: [monitor] } }));

  await studio.goto(server.studio("screens"));
  // Rust Panel can have its panel open also when the page in it isn't connected.
  const panel = { panel: "one", name: "Desk", display: "desk", monitor: "Example 27", path: PATH, fills: true };
  let panels = [panel];
  await studio.route("**/api/shown-by", (route) => route.fulfill({ json: { panels } }));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Desk, settings" }).click();
  const back = studio.getByRole("button", { name: "Show it with Sidegrid", exact: true });
  const instead = studio.getByRole("button", { name: "Show it with Sidegrid instead" });
  await expect(instead).toBeVisible();
  await expect(back).toHaveCount(0);
  // The server asks Rust Panel itself, and none is there.
  await instead.click();
  await expect(studio.getByRole("alert").filter({ hasText: "Rust Panel doesn't show this display" })).toBeVisible();
  expect((await read()).own.kind).toBe("page");
  panels = [];
  await expect(studio.getByText("Not open in Rust Panel").first()).toBeVisible();
  await expect(studio.getByText("Nothing shows this display now")).toContainText("“Example 27”");
  await back.click();
  await expect(studio.getByText("Nothing shows this display now")).toHaveCount(0);
  await expect.poll(async () => (await read()).own).toMatchObject({ kind: "window", path: PATH });
  expect((await read()).own.taken).toBeUndefined();

  // A page that is put on a monitor can be in Rust Panel, so the server does that too.
  const { path: _, monitor: __, ...page } = (await read()).own;
  await put([{ ...page, kind: "page" }], (await read()).from);
  const asked = studio.waitForRequest("**/api/shown-by/sidegrid");
  await studio.getByRole("button", { name: "On a monitor of this PC" }).click();
  await studio.getByRole("radio", { name: "1: Example 27" }).check();
  await studio.getByRole("button", { name: "Open it there" }).click();
  expect((await asked).postDataJSON()).toMatchObject({ display: "desk", on: { path: PATH } });
  await expect.poll(async () => (await read()).own).toMatchObject({ kind: "window", path: PATH });
});
