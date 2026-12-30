# What Sidegrid is

Sidegrid shows a dashboard on a spare monitor, a tablet or part of your main monitor.

It has a few words of its own:

- **Studio** is the window where you build screens, connect data sources and manage displays.
- **Sensor program**: Rust Panel or InfoPanel 2. It reads your PC's load and temperatures for Sidegrid.
- A **value** is one piece of data, such as CPU temperature or the current track. See [Values and where they come from](values.md).
- A **widget** shows information or provides controls. Each copy you add to a page appears on a card. See [Widgets](widgets.md).
- A **page** is one view of a screen. Arrange its cards on a grid.
- A **screen** is a saved design with one or more pages of the same size. Each page uses the screen's theme or one of its own.
- A **display** shows a screen in a Sidegrid window, Rust Panel or a browser. See [Displays](displays.md).

To begin, make [your first screen](first-screen.md).

Studio sections appear on the left. By default, closing Studio keeps your displays running. To quit when the last window closes, turn off **Stay in the tray when the last window closes** in [Settings › Start](settings:start).

> [!NOTE]
> Edit, Theme, Rules, Settings and custom widgets save changes automatically. Use `Ctrl+Z` to undo supported changes. Display assignments in Screens save immediately and cannot be undone with `Ctrl+Z`.

## Where things are

The icons on the left are the sections of the studio.

| Section | What it is for |
| --- | --- |
| [Screens](studio:screens) | Your screens, and which display shows which |
| [Edit](studio:edit) | What is on a page, and where |
| [Theme](studio:theme) | What a screen looks like |
| [Widgets](studio:widgets) | All widgets, drawn with your values |
| [Library](studio:library) | Your own pictures, videos, icons and fonts |
| [Marketplace](studio:marketplace) | What others made |
| [Rules](studio:rules) | Which page is shown by itself and when, what [warns you](alerts.md), your [scenes](scenes.md), and what [the island](island.md) says |
| [Data sources](studio:sources) | Where the values come from |

Press `Ctrl+K` to search Studio for pages, widgets, values, Help articles and commands.

## Make it look as you like

[Themes](themes.md) decide colours and cards, [backgrounds](backgrounds.md) what is behind them. What you bring is kept in the [library](library.md), and what others made comes through the [Marketplace](packages.md).

## Rules

Page rules switch pages automatically. For example, show the games page while a game runs. Choose a screen in [Rules › Pages](studio:rules/pages) or edit one page's rules in Edit.

1. Select **New rule**.
2. Under **When**, choose a value and what it has to be.
3. Under **Show**, choose the page, and select **Add the rule**.

To show a page while you work in an app, such as buttons for a video editor:

1. Select **New rule**, and choose the value **Foreground app**.
2. Leave it at **is**, and select **Running now** to choose the app. Bring it to the front once and it is first in the list. If it isn't running, type its name as the list shows it, with the same capitals.
3. Choose the page, and select **Add the rule**.

The page opens after the app stays in the foreground for three seconds or the delay set in the rule. Switch apps or minimise everything to return. Touching a display or Sidegrid keeps the previous app active for this rule. Sidegrid reads only the app name, never the window title.

**Add another condition** adds something else that has to be so. **Test**, beside a rule, shows its page for a moment on a display that has this screen.

The first matching rule wins. When none matches, the previous page returns. Touch pauses rules for five minutes by default. Change **Pause rules after touch (minutes)** for the display. **Rules** shows when they resume.
