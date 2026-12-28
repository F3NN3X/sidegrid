# Coding agents

Claude Code and Codex can tell Sidegrid what they are doing, and you can answer them from a display.

## Switch it on

1. Open [Data sources › Coding agents](studio:sources/agents).
2. Select **Preview changes** to see what will be written into the agents' settings.
3. Select **Apply changes and enable**. Restart running agents. In Codex, run `/hooks` once.

Add the **Coding agents** widget to a page to see it, or switch on **Waiting coding agents** on [the island](island.md). Sidegrid keeps the names of the agent, the project and the tool, times and numbers. It never keeps what you or the agent write.

**Disable and remove entries** undoes it.

## Replace InfoPanel Studio entries

If you connected your agents in InfoPanel Studio (its last version, 1.4, was already called Sidegrid), its lines are still in their settings: short instructions that make an agent start a small program when something happens.

1. Open [Data sources › Coding agents](studio:sources/agents) and select **Preview changes**. Each file shows which entries are removed and which are added.
2. Select the button that replaces InfoPanel Studio's entries. InfoPanel Studio then stops receiving agent events.
3. If you go on using InfoPanel Studio, switch **Connect coding agents** off in its settings too. Otherwise it may write its lines again after an update.

Sidegrid keeps custom entries, including Claude Code's status line. It reports any modified InfoPanel Studio entries and leaves them unchanged. If a file changes during review, review it again before applying changes.

To keep both, open **Keep InfoPanel Studio entries**. Claude's limits and cost are then only known in InfoPanel Studio. If Sidegrid's entries are missing later, select **Reapply changes**.

### Go back to InfoPanel Studio

1. Select **Disable and remove entries**.
2. In the settings of InfoPanel Studio, switch **Connect coding agents** off and on again.

Each file is copied before InfoPanel Studio's lines are removed. **Going back to InfoPanel Studio**, under the agent, shows where that copy is. If InfoPanel Studio is no longer on this PC, it is called **Original file**. Only you can open it. To use it:

1. Close the agent.
2. Copy the file, and name the copy `settings.json` for Claude Code or `hooks.json` for Codex.
3. Put it in the place of the agent's own file. What was changed there since then is lost.

## Copies of the settings

Sidegrid saves a private copy before editing agent settings. Copies can contain keys, including entries under `env`. Disabling agents leaves copies on disk. Find the folder at the bottom of [Data sources › Coding agents](studio:sources/agents) to delete them.

## Claude's limits

Claude Code only reports your limits while you use it on this PC. To check them otherwise, select **Use Claude Code credentials to check limits**. Read the note there first: it uses the sign-in that Claude Code keeps.

## Codex' limits

Codex writes your limits down while you use it on this PC, and Sidegrid reads them there. When they are older than a quarter of an hour, the card says how old they are.

Select **Start Codex to check limits**. Sidegrid runs Codex in the background, checks the limits and closes it. This happens at most once every five minutes while a screen or alert uses the data. Sign in to Codex on this PC with a ChatGPT account. Sidegrid never sees your credentials. Select **Stop checking Codex limits** to stop.

## Answer from a display

1. In [Settings › Safety](settings:safety), switch on **Answer coding agents from a display**.
2. Press the display under [Screens](studio:screens), and switch on **Answer coding agents** there.
3. When an agent asks, select the question on the island or on the **Coding agents** widget. Read what it wants to do, then select **Deny**, or press and hold **Hold to allow**.

> [!WARNING]
> Whoever stands at that display can then let an agent change files or start programs on this PC.
