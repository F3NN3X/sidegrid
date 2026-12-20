// What a coding agent's PreToolUse hook (.claude/hooks/guard.mjs) does with a shell command: let it run, or exit 2 with the
// reason so the agent picks another way. It enforces the AGENTS.md rules a sentence could not: the live data folder is never
// touched, and a subagent leaves the user's agent config, `verify:full` and the browser verify to the controller.
// The logic lives here, tested (tests/tools/agent-guard.test.mjs), so the hook script stays a wrapper. Node built-ins only.

const SHELLS = new Set(["Bash", "PowerShell"]);

// %LOCALAPPDATA%\InfoPanel\Dashboard however a shell spells it: the path itself, %LOCALAPPDATA%, $env:LOCALAPPDATA, $LOCALAPPDATA.
const LIVE_DATA = /(AppData[\\/]+Local|LOCALAPPDATA%?|LOCALAPPDATA\)?)[\\/]+InfoPanel[\\/]+Dashboard/i;
// ~/.claude and ~/.codex in the user's home, not this repo's own .claude/ folder.
const USER_AGENT_DIRS = /(~|\$HOME|\$\{HOME\}|\$env:USERPROFILE|%USERPROFILE%|\$USERPROFILE|\b[A-Z]:[\\/]+Users[\\/]+[^\\/\s"'`]+)[\\/]+\.(claude|codex)\b/i;
const FULL_VERIFY = /\bverify:full\b|tools[\\/]verify\.mjs\b[^\n|;&]*\s--full\b/;
const BROWSER_VERIFY = /\bVERIFY_BROWSER\s*=\s*["']?1\b/;

// The owner's go-ahead for one command on the live data folder, written into that command (`SIDEGRID_GUARD_OWNER=1 …` or
// `$env:SIDEGRID_GUARD_OWNER = 1; …`): the hook can't see an environment the command sets, only its text. The controller's alone.
const OWNER = /\bSIDEGRID_GUARD_OWNER\s*=\s*['"]?1\b/;
export const LIVE_DATA_MESSAGE =
  "Blocked: this touches the live data folder (%LOCALAPPDATA%\\InfoPanel\\Dashboard). Use a scratch copy (DASHBOARD_DATA_DIR, SIDEGRID_CONFIG_DIR).";
export const USER_AGENT_DIRS_MESSAGE = "Blocked: a subagent leaves ~/.claude and ~/.codex alone. Use a scratch copy, or report back to the controller.";
export const FULL_VERIFY_MESSAGE = "Blocked: verify:full is the user's call, never a subagent's. Run node tools/verify.mjs --fast.";
export const BROWSER_VERIFY_MESSAGE =
  "Blocked: a subagent never runs the browser verify (VERIFY_BROWSER=1); the controller runs it once per phase. Run --fast plus npx playwright test <spec> for the specs you touched.";

/**
 * The decision, pure. `input` is the hook's JSON: `tool_name`, `tool_input.command`, and `agent_id` when the call comes
 * from a subagent. Returns `{ code: 0 }` to allow, or `{ code: 2, message }` to block with the reason shown to the agent.
 */
export function decideGuard(input) {
  if (!SHELLS.has(input?.tool_name)) return { code: 0 };
  const command = String(input.tool_input?.command ?? "");
  if (LIVE_DATA.test(command) && !(OWNER.test(command) && !input.agent_id)) return { code: 2, message: LIVE_DATA_MESSAGE };
  if (!input.agent_id) return { code: 0 };
  if (USER_AGENT_DIRS.test(command)) return { code: 2, message: USER_AGENT_DIRS_MESSAGE };
  if (FULL_VERIFY.test(command)) return { code: 2, message: FULL_VERIFY_MESSAGE };
  if (BROWSER_VERIFY.test(command)) return { code: 2, message: BROWSER_VERIFY_MESSAGE };
  return { code: 0 };
}

/** The hook: `text` is the hook's stdin. Unreadable input allows the call: a broken guard never traps the agent. */
export function runGuardHook(text) {
  try {
    return decideGuard(JSON.parse(text || "{}"));
  } catch {
    return { code: 0 };
  }
}
