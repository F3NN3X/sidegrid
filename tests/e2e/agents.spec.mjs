import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

const SETTINGS = '{\n  "model": "opus",\n  "statusLine": { "type": "command", "command": "echo mine" }\n}\n';

let home;
let file;
let server;
let token;

/** A user's folder of its own: nothing here reaches the agents on this PC. */
test.beforeAll(async () => {
  test.setTimeout(600_000);
  home = mkdtempSync(join(tmpdir(), "sidegrid-e2e-home-"));
  mkdirSync(join(home, ".claude"));
  file = join(home, ".claude/settings.json");
  writeFileSync(file, SETTINGS);
  // Only its name counts here: no agent starts it.
  const program = join(home, "sidegrid-hook.exe");
  writeFileSync(program, "");
  server = ownServer("agents", { SIDEGRID_HOME: home, SIDEGRID_HOOK_PROGRAM: program });
  token = await server.start();
});

test.afterAll(async () => {
  await server?.remove();
  rmSync(home, { recursive: true, force: true });
});

const written = () => readFileSync(file, "utf8");

test("the lines are shown before they are written, and go out again", async ({ page }) => {
  await page.goto(server.studio("sources/agents"));
  await giveToken(page, token);
  const agents = page.getByRole("region", { name: "Coding agents" });
  const of = (name) => agents.getByRole("article").filter({ has: page.getByRole("heading", { name }) });
  const claude = of("Claude Code");
  await expect(agents.getByRole("article")).toHaveCount(0);
  await agents.getByRole("button", { name: "Show the lines" }).click();
  await expect(claude).toContainText("hooks.PermissionRequest");
  await expect(claude).toContainText("statusLine.command");
  await expect(of("Codex")).toContainText("It isn't on this PC.");
  const shown = await claude.locator("code").allTextContents();
  expect(written()).toBe(SETTINGS);

  await agents.getByRole("button", { name: "Write these lines and switch on" }).click();
  await expect(claude).toContainText("These lines are in it.");
  for (const line of shown) expect(written()).toContain(line);

  await agents.getByRole("button", { name: "Switch off and take the lines out" }).click();
  await expect(claude).toContainText("These lines would be added.");
  expect(written()).toBe(SETTINGS);
});
