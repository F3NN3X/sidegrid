# Edit

Here you put widgets on a page, move them, and change what each one shows.

![Edit with a page of three widgets. The clock is chosen, and its settings are on the right.](pictures/edit.png)

The canvas previews the page with live readings. Select the screen name at the top to switch screens. Pages appear above the canvas. The right side shows settings for the selected widget or, when none is selected, the page.

For more room, fold a side away with the arrow at its top, and press it again to bring the side back. Drag the edge of a side to change its width, and double-click the edge for the usual width.

## Add a widget

1. Press **Add**, or `/`.
2. Search for a widget, or go to **Values** and choose one thing you want to see.
3. Select it, and it goes where there is room. Or drag it to where you want it.

The list stays open when you go to another page or make a new one with **+**. It closes when you select something to add it, press the canvas or press `Esc`. Dragging something onto the page leaves it open. To add several, choose **Dock beside screen** at its top: then it stays until you close it. A small window has no room for it beside the screen, so there it closes as before.

A widget marked **Unavailable** has nothing to show yet. You can still add it: see [When a widget shows nothing](shows-nothing.md).

## Move it and make it larger

Drag a widget to move it, and drag its edges or corners to resize it. It snaps to cells. Set the number of cells under **Screen grid** in the page settings. **Spacing** there sets the space between widgets and around the page: compact, standard, spacious, or up to the edge of the screen.

With the keyboard, `Tab` selects widgets in turn. `Arrows` move the selected widget and `Shift+Arrows` resize it. Where another widget is in the way, it is held over it: `Enter` drops it and `Esc` cancels the move.

## Change a widget

Choose it, and look on the right.

- **Presets** are ready-made ways to show it. Choose one first, and change the rest after.
- **Settings** are what this widget asks. They are listed for each in [Widgets](widgets.md).
- **Title** and **Icon** appear at the top of the card. Grey text shows the default title. Select **None** or clear the title to hide it. A note indicates when the card is too small for a title.
- **Opens automatically** is there for a widget that shows more when something happens, such as a drive that gets too hot. Each has a switch for this card only.
- **Tap, hold and swipe** sets what touching the whole card does. With a swipe action of its own, swiping on the card won't change pages.
- **Card appearance** has its colours, transparency and content size, for this card only. **Background picture** is in [Backgrounds and pictures](backgrounds.md#behind-one-card).
- **Shape and style** overrides the theme's graphs, smooth movement, graph glow, rings, bars, corners, padding, border, blur and glow for this card. Select **Theme default** to reset an option. Themes with custom frames or corners control those details.
- **Content** turns off parts of the widget, such as its icon, and sets how long lists are shown. Some widgets also have an **Arrangement** to choose.
- **Value units, limits and names** says when a value counts as too high, and what it is called here.

> [!NOTE]
> An arrow beside a name means that you changed it. Select it to reset it.

To copy your choices to other widgets of the same kind, open the card's menu and choose **Copy settings and style to…**.

## Show only when

A widget can be on the display only while something is true, such as a frame rate while a game runs. Select it, open **Show only when** and choose a value.

- **While hidden** decides about its place. **Keep space** leaves it empty. **Fill space** makes the widgets beside it larger, if together they are exactly as long as one of its sides. Otherwise the place stays empty.
- It appears at once, and goes five seconds after the condition is no longer true. So a value that goes up and down around a limit doesn't move the page.
- While the value is unknown, the widget is hidden, unless the condition is about a missing value.
- Edit always shows it. [Preview](#see-how-it-will-be) shows the page as the display does.

It is for widgets on a page. A [pinned](pinned.md) one is always shown, so pinning a widget removes its condition.

## Several at once

Hold `Ctrl` and select more widgets, or select all on the page with `Ctrl+A`. You can then move, copy, lock, hide and remove them together. **Move to page…** and **Copy to page…** take them to another one.

When at least two can use the same kind of connection, such as a NAS, **Shared connection** sets it for all of them. With no widget selected, it applies to the whole page.

A **locked** widget can't be moved by accident. A **hidden** one is on no display, and stays in the page contents.

## Pages

The screen's pages are at the top. The plus button adds one, and the next button shows them all. Select a page to open it: then `F2` renames it, and `Ctrl+←` and `Ctrl+→` move it. Right-click it for more options.

Drag a page between two others to move it, or onto one to make a group: a page with others under it, and buttons to switch between them. See [Groups of pages](pinned.md#groups-of-pages).

What is there on every page, such as the page rail, is under **Pinned** beside them: see [What stays on every page](pinned.md).

[Rules](sidegrid.md#rules) say which page is shown by itself, and when.

## See how it will be

- **Preview** shows the screen alone, as on a display, and it can be touched.
- **Preview with other data** draws it with no data, very long names or maximum values.
- **Preview another size** shows it in the shape of another display. **Create copy at this size…** then copies the screen to that size and keeps yours unchanged. **Resize screen…** in the same menu changes the screen itself.

In a small window, one button has both: **Preview other data or another size**.

To have it on a monitor or a tablet, see [Displays](displays.md). For other colours and cards, see [Themes](themes.md).
