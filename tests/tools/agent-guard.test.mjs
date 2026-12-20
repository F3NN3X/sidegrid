import { describe, expect, it } from "vitest";
import {
  BROWSER_VERIFY_MESSAGE,
  decideGuard,
  FULL_VERIFY_MESSAGE,
  LIVE_DATA_MESSAGE,
  runGuardHook,
  USER_AGENT_DIRS_MESSAGE,
} from "../../tools/agent/guard-hook.mjs";

const bash = (command, extra = {}) => ({ tool_name: "Bash", tool_input: { command }, ...extra });
const sub = (command, tool_name = "Bash") => ({ tool_name, tool_input: { command }, agent_id: "a1" });

describe("decideGuard", () => {
  it("blocks the live data folder however a shell spells it, in the controller too", () => {
    for (const command of [
      "ls C:/Users/me/AppData/Local/InfoPanel/Dashboard",
      String.raw`type %LOCALAPPDATA%\InfoPanel\Dashboard\config.json`,
      String.raw`Get-ChildItem $env:LOCALAPPDATA\InfoPanel\Dashboard`,
      'cp x "$LOCALAPPDATA/InfoPanel/Dashboard/"',
    ]) {
      expect(decideGuard(bash(command)), command).toEqual({ code: 2, message: LIVE_DATA_MESSAGE });
    }
    expect(decideGuard({ tool_name: "PowerShell", tool_input: { command: String.raw`rm $env:LOCALAPPDATA\InfoPanel\Dashboard\x` } }).code).toBe(2);
  });

  it("lets the controller through on the owner's go-ahead in the command, never a subagent", () => {
    const live = "ls C:/Users/me/AppData/Local/InfoPanel/Dashboard";
    const backup = String.raw`$env:SIDEGRID_GUARD_OWNER = 1; robocopy $env:LOCALAPPDATA\InfoPanel\Dashboard E:\backup /E`;
    expect(decideGuard({ tool_name: "PowerShell", tool_input: { command: backup } })).toEqual({ code: 0 });
    expect(decideGuard(bash(`SIDEGRID_GUARD_OWNER=1 ${live}`))).toEqual({ code: 0 });
    expect(decideGuard(sub(`SIDEGRID_GUARD_OWNER=1 ${live}`))).toEqual({ code: 2, message: LIVE_DATA_MESSAGE });
    expect(decideGuard(bash(`SIDEGRID_GUARD_OWNER=0 ${live}`)).code).toBe(2);
    expect(decideGuard(bash(`SIDEGRID_GUARD_OWNER=12 ${live}`)).code).toBe(2);
  });

  it("lets a scratch data folder and other InfoPanel paths through", () => {
    expect(decideGuard(bash("DASHBOARD_DATA_DIR=.cache/scratch npm start")).code).toBe(0);
    expect(decideGuard(bash("ls E:/GitHub/MyRepos/sidegrid/tests/fixtures/perf/data")).code).toBe(0);
  });

  it("keeps a subagent out of ~/.claude and ~/.codex, but not this repo's .claude folder", () => {
    for (const command of ["cat ~/.claude/settings.json", "ls $HOME/.codex", String.raw`dir C:\Users\me\.claude\agents`, String.raw`gci $env:USERPROFILE\.claude`]) {
      expect(decideGuard(sub(command)), command).toEqual({ code: 2, message: USER_AGENT_DIRS_MESSAGE });
    }
    expect(decideGuard(sub("cat .claude/settings.json")).code).toBe(0);
    expect(decideGuard(sub("node .claude/hooks/guard.mjs")).code).toBe(0);
  });

  it("leaves ~/.claude to the controller", () => {
    expect(decideGuard(bash("cat ~/.claude/settings.json")).code).toBe(0);
  });

  it("blocks verify:full and the browser verify in a subagent only", () => {
    for (const command of ["npm run verify:full", "node tools/verify.mjs --full --keep-going", "node tools/verify.mjs --base main --full"]) {
      expect(decideGuard(sub(command)), command).toEqual({ code: 2, message: FULL_VERIFY_MESSAGE });
      expect(decideGuard(bash(command)).code).toBe(0);
    }
    for (const command of ["VERIFY_BROWSER=1 npm run verify", `$env:VERIFY_BROWSER = "1"; npm run verify`]) {
      expect(decideGuard(sub(command, "PowerShell")), command).toEqual({ code: 2, message: BROWSER_VERIFY_MESSAGE });
      expect(decideGuard(bash(command)).code).toBe(0);
    }
  });

  it("lets a subagent's per-task verify and its own specs through", () => {
    for (const command of ["node tools/verify.mjs --fast", "npx playwright test tests/e2e/theme-strip.spec.ts", "VERIFY_BROWSER=0 npm run verify"]) {
      expect(decideGuard(sub(command)), command).toEqual({ code: 0 });
    }
  });

  it("ignores tools other than the shells", () => {
    expect(decideGuard({ tool_name: "Read", tool_input: { file_path: "C:/Users/me/AppData/Local/InfoPanel/Dashboard/x" }, agent_id: "a1" }).code).toBe(0);
  });
});

describe("runGuardHook", () => {
  it("allows on unreadable input, never trapping the agent", () => {
    expect(runGuardHook("not json")).toEqual({ code: 0 });
    expect(runGuardHook("")).toEqual({ code: 0 });
  });

  it("parses the hook's stdin", () => {
    expect(runGuardHook(JSON.stringify(sub("npm run verify:full"))).code).toBe(2);
  });
});
