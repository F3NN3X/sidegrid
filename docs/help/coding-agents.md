# Coding agents

Claude Code and Codex can tell Sidegrid what they are doing, and you can answer them from a display.

## Switch it on

1. Open [Data sources › Coding agents](studio:sources/agents).
2. Press **Show the lines** to see what would be written into the agents' settings.
3. Press **Write these lines and switch on**. An agent that runs already may only notice when it is started again. In Codex, type `/hooks` once.

Add the **Coding agents** widget to a page to see it, or switch on **Coding agents that wait** on [the island](island.md). Sidegrid keeps the names of the agent, the project and the tool, times and numbers. It never keeps what you or the agent write.

**Switch off and take the lines out** undoes it.

## Take over from InfoPanel Studio

If you connected your agents in InfoPanel Studio (its last version, 1.4, was already called Sidegrid), its lines are still in their settings: short instructions that make an agent start a small program when something happens.

1. Open [Data sources › Coding agents](studio:sources/agents) and press **Show the lines**. For each file you see which lines go and which come.
2. Press **Take over from InfoPanel Studio**. InfoPanel Studio then hears nothing of your agents any more.
3. If you go on using InfoPanel Studio, switch **Connect coding agents** off in its settings too. Otherwise it may write its lines again after an update.

Sidegrid keeps custom entries, including Claude Code's status line. It reports any modified InfoPanel Studio entries and leaves them unchanged. If a file changes during review, review it again before applying changes.

If you want both to hear your agents, open **Keep the lines of InfoPanel Studio instead**. Claude's limits and cost are then only known in InfoPanel Studio. If Sidegrid's lines are missing later, press **Write the lines again**.

### Go back to InfoPanel Studio

1. Press **Switch off and take the lines out**.
2. In the settings of InfoPanel Studio, switch **Connect coding agents** off and on again.

Each file is copied before InfoPanel Studio's lines go. **Going back to InfoPanel Studio**, under the agent, says where that copy is. If InfoPanel Studio isn't on this PC any more, it is called **The file from before**. Only you can open it. To use it:

1. Close the agent.
2. Copy the file, and name the copy `settings.json` for Claude Code or `hooks.json` for Codex.
3. Put it in the place of the agent's own file. What was changed there since then is lost.

## Copies of the settings

Sidegrid saves a private copy before editing agent settings. Copies can contain keys, including entries under `env`. Disabling agents leaves copies on disk. Find the folder at the bottom of [Data sources › Coding agents](studio:sources/agents) to delete them.

## Claude's limits

Claude Code only tells your limits while you use it on this PC. To have them otherwise, press **Read the login and ask for Claude's limits**. Read what it says there first: it uses the login that Claude Code keeps.

## Codex' limits

Codex writes your limits down while you use it on this PC, and Sidegrid reads them there. When they are older than a quarter of an hour, the card says how old they are.

Select **Start Codex to check limits**. Sidegrid runs Codex in the background, checks the limits and closes it. This happens at most once every five minutes while a screen or alert uses the data. Sign in to Codex on this PC with a ChatGPT account. Sidegrid never sees your credentials. Select **Stop checking Codex limits** to stop.

## Answer from a display

1. In [Settings › Safety](settings:safety), switch on **Answer coding agents from a display**.
2. Press the display under [Screens](studio:screens), and switch on **Answer coding agents** there.
3. When an agent asks, press the question on the island, or on the **Coding agents** widget. Read what it wants to do, then press **Deny**, or press and hold **Hold to allow**.

> [!WARNING]
> Whoever stands at that display can then let an agent change files or start programs on this PC.
