import { expect, test } from "@playwright/test";
import { madeUpWaveLink } from "./made-up-wave-link.mjs";
import { giveToken, ownServer } from "./server.mjs";

let server;
let link;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  link = await madeUpWaveLink();
  // Nothing on this PC is heard or changed: the sound is made up too (audio/stand_in.rs), and nothing here asks the internet.
  const more = { SIDEGRID_TEST_SOUND: "1", LOCALAPPDATA: link.local };
  server = ownServer("audio,wavelink,timer", more, "127.0.0.1:1");
});

test.afterAll(async () => {
  await server?.remove();
  link?.remove();
});

test("a scene that runs by itself has outputs with Windows' names chosen, and goes back", async ({ page, context }) => {
  let token = await server.start();
  const api = async (method, path, data, more = {}) => {
    const headers = { Authorization: `Bearer ${token}`, ...more };
    const done = await context.request.fetch(new URL(path, server.display()).href, { method, data, headers });
    const said = await done.text();
    expect(done.ok(), said).toBe(true);
    return said && JSON.parse(said);
  };
  const when = { value: "timer.state", is: "running" };
  const other = { id: "other", title: "Other", steps: [{ do: { do: "timer.stop" } }] };
  const scenes = { format: 1, scenes: [{ id: "quiet", title: "Quiet", when, for: 0, back: true, steps: [] }, other] };
  await api("PUT", "/api/files/scenes", scenes, { "If-None-Match": "*" });

  await page.goto(server.studio("rules/scenes/quiet"));
  await giveToken(page, token);
  const add = async (title) => {
    await page.getByRole("button", { name: /^(Choose|Next) action$/ }).click();
    await page.getByRole("option", { name: new RegExp(`^${title}, `) }).click();
  };
  // A number is told when Enter is pressed or the field is left.
  const level = async (value) => {
    const field = page.getByLabel("Value", { exact: true });
    await field.fill(value);
    await field.press("Enter");
  };
  const channel = page.getByLabel("Channel", { exact: true });
  const options = () => channel.getByRole("option");
  await add("Set a volume");
  await expect(options()).toHaveText(["No selection", "Speakers", "Music (Virtual)", "Game"]);

  // Nothing is chosen, so it can't be saved. It says what is in the way.
  await page.getByRole("button", { name: "Try it" }).click();
  await page.getByRole("button", { name: "Run", exact: true }).click();
  const why =
    "The scene isn't saved, so it wasn't run. Quiet, step 1: A scene that runs by itself leaves microphones alone";
  await expect(page.getByRole("alert").filter({ hasText: why })).toBeVisible();

  // It is in the way of another scene too, and once it is put right there, nothing is said any more.
  const open = (id) => page.evaluate((to) => location.assign(to), `#rules/scenes/${id}`);
  await open("other");
  await page.getByRole("button", { name: "Try it" }).click();
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(page.getByRole("alert").filter({ hasText: why })).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await open("quiet");
  await add("Set a volume");
  await expect(options()).toHaveCount(4);

  await channel.selectOption({ label: "Music (Virtual)" });
  await level("20");
  await add("Mute or unmute");
  // A microphone can be muted.
  await expect(options().filter({ hasText: "Desk microphone" })).toHaveCount(1);
  await channel.selectOption({ label: "Music (Virtual)" });
  await add("Use this output or microphone");
  await expect(options()).toHaveText(["No selection", "Speakers", "Music (Virtual)"]);
  await channel.selectOption({ label: "Music (Virtual)" });
  await add("Set a Wave Link volume");
  await expect(options()).toHaveText(["No selection", "Music channel"]);
  await channel.selectOption({ label: "Music channel" });
  await level("30");
  const saved = async () => (await api("GET", "/api/files/scenes")).scenes[0].steps.map(({ do: { with: own } }) => own);
  const row = (list) => `{audio.${list}.output-0-0-0-00000000-6f1a7d52-3c08-4e9b-a1c4-90b2d85e7f02.id}`;
  await expect
    .poll(saved)
    .toEqual([
      { channel: row("channels"), value: 20 },
      { channel: row("channels"), on: true },
      { channel: row("outputs") },
      { channel: link.channel.id, value: 30 },
    ]);
  await expect(page.getByRole("alert")).toHaveCount(0);

  const now = async () => {
    const names = "audio.channels,audio.device,wavelink.channels";
    const { set } = await api("GET", `/api/values/now?names=${names}`);
    const channels = [...(set["audio.channels"] ?? []), ...(set["wavelink.channels"] ?? [])];
    const all = channels.map(({ name, level, muted }) => `${name} ${level}${muted ? " muted" : ""}`);
    return [`On ${set["audio.device"]}`, ...all];
  };
  const before = [
    "On Speakers",
    "Speakers 70",
    "Music (Virtual) 70",
    "Desk microphone 70",
    "Game 70",
    "Music channel 70",
  ];
  // Choosing and saving changed nothing. The made-up sound begins anew with the server, so this is looked at before that.
  expect(await now()).toEqual(before);
  // One that was just saved waits until its condition was seen to be over, and nothing says when that was. One that is there at the start
  // doesn't.
  await server.kill();
  token = await server.start();
  await expect.poll(now).toEqual(before);
  await api("POST", "/api/do", { do: "timer.start", with: { minutes: 5 } });
  await expect
    .poll(now)
    .toEqual([
      "On Music (Virtual)",
      "Speakers 70",
      "Music (Virtual) 20 muted",
      "Desk microphone 70",
      "Game 70",
      "Music channel 30",
    ]);
  await api("POST", "/api/do", { do: "timer.stop" });
  await expect.poll(now).toEqual(before);
  expect(link.channel.level).toBe(0.7);
});
