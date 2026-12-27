# What Sidegrid is

Sidegrid makes a dashboard of your own for a display beside your main one: a small monitor, a tablet, or part of a large screen.

It has a few words of its own:

- **Studio**: the window where you make all of it.
- **Sensor program**: Rust Panel or InfoPanel 2. It reads your PC's load and temperatures for Sidegrid.
- **Value**: one thing that is known now, such as how warm your processor is or which song is playing. See [Values and where they come from](values.md).
- **Widget**: shows values on a card, or does something when you touch it. See [Widgets](widgets.md).
- **Page**: widgets beside each other on a grid.
- **Screen**: one or more pages in one size, with one theme.
- **Display**: whatever shows a screen. See [Displays](displays.md).

To begin, make [your first screen](first-screen.md).

The studio has its icons on the left. When you close it your displays go on, and Sidegrid stays in the tray beside the clock of Windows. Only with **Stay in the tray** off, in [Settings › Start](settings:start), does it end with its last window.

> [!NOTE]
> What you change in Edit, Theme, Rules, Settings and a widget of your own is saved by itself, and `Ctrl+Z` takes it back. What a display is set to, under Screens, is saved at once too, but `Ctrl+Z` leaves it as it is.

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
| [Rules](studio:rules) | Which page is shown by itself and when, what [warns you](alerts.md), and what [the island](island.md) says |
| [Data sources](studio:sources) | Where the values come from |

`Ctrl+K` finds anything from anywhere: a page, a widget, a value, an article of this Help, or something to do.

## Make it look as you like

[Themes](themes.md) decide colours and cards, [backgrounds](backgrounds.md) what is behind them. What you bring is kept in the [library](library.md), and what others made comes through the [Marketplace](packages.md).

## Rules

A rule for a page shows it by itself for as long as something is so, such as a page for games while a game runs. You find them under [Rules › Pages](studio:rules/pages), where you choose on the left which screen they are for, and those of one page beside that page in Edit.

1. Press **New rule**.
2. Under **When**, choose a value and what it has to be.
3. Under **Show**, choose the page, and press **Add the rule**.

To show a page while you work in a program, such as your keys for a video editor:

1. Press **New rule**, and choose the value **Program in front**.
2. Leave it at **is**, and press **Running now** to choose the program. Bring it to the front once, and it is first in that list. When it doesn't run now, type its name as the list of programs has it, with the same capitals.
3. Choose the page, and press **Add the rule**.

The page comes when the program has been in front for 3 seconds, or as long as the rule says, and leaves at once when it no longer is. The desktop is no program, so the display goes back too when you minimise everything. A touch on a display, or on Sidegrid itself, leaves the program you were in as the one in front. Sidegrid reads only the program's name, and never what its window is called.

**And another one** adds something else that has to be so. **Try it**, beside a rule, shows its page for a moment on a display that has this screen.

The rules are read from the top, and the first one that is true wins. When none is true any more, the display goes back to the page it was on. After a touch the rules wait, so nothing is taken away under your finger: 5 minutes, or as long as you choose for the display under **After a touch, rules wait**. Until then **Rules** says at what time they go on.
