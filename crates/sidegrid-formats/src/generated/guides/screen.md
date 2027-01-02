<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Making a screen

A screen is a set of pages made for one shape of display: which widgets lie where, which theme dresses them, and which page shows itself when. A package may carry ready-made screens that people start from.

## How to work

1. `sidegrid new screen acme.overview` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between. Run it where the folder is to lie, and not inside another package. In it is `AGENTS.md`: this guide with everything a screen may hold.
2. Change `screens/<name>/screen.json`. The widgets it uses are named `publisher.name/widget`, or `sidegrid/widget` for the ones that come with Sidegrid, which are listed in the reference.
3. Run `sidegrid check <folder>` after every change. It says what is wrong, where, and how to fix it. Run `sidegrid check <folder> --strict` before you share: it fails on warnings too. When the screen uses widgets or themes of other packages, give their folders, as in `sidegrid check acme.overview --with acme.demo acme.dusk`: without them nothing of those is checked, and that is a warning.
4. Run `sidegrid picture <folder>` and look at `pictures/screen-<name>.<page>.png`: each page with made-up values, usual ones and long ones. It also lists what has no room on its card or is hard to read. It uses the Microsoft Edge on your PC, without a network, and `--only <name>` draws one of them. It takes `--with` like `check` does, and only then draws what is in other packages. To watch it while you write, run `sidegrid preview <folder>` and open the address it prints: it draws the same whenever you save a file, and says there what `check` finds and what goes wrong in a script. Nobody else can open it. While there is an error it keeps showing the last drawing without one.
5. Look at it in Sidegrid, on a display of the shape you made it for and on another one.

## A small screen

Two pages on a display of 1920 by 480 pixels, on a grid of 12 columns and 6 rows: a page for the PC, and one that shows itself while a game runs. A rail on the left lists the pages.

```json
{
  "format": 1,
  "title": "Overview",
  "about": "The processor and the temperatures, and a page of its own while a game runs.",
  "size": { "width": 1920, "height": 480 },
  "grid": { "columns": 12, "rows": 6, "gap": 8, "pad": 8 },
  "theme": "sidegrid/classic",
  "pages": [
    {
      "id": "pc",
      "title": "PC",
      "icon": "home",
      "cards": [
        { "id": "cpu", "widget": "acme.demo/cpu", "at": [0, 0, 4, 6] },
        { "id": "temps", "widget": "acme.demo/temps", "at": [4, 0, 4, 6], "settings": { "count": 6 } },
        { "id": "playing", "widget": "sidegrid/now-playing", "at": [8, 0, 4, 6] }
      ]
    },
    {
      "id": "game",
      "title": "Game",
      "icon": "game",
      "cards": [
        { "id": "fps", "widget": "sidegrid/fps", "at": [0, 0, 6, 6] },
        { "id": "frametime", "widget": "sidegrid/frametime", "at": [6, 0, 6, 6] }
      ]
    }
  ],
  "rules": [{ "id": "game-runs", "when": "game.running", "page": "game" }],
  "pinned": [{ "id": "rail", "name": "Pages", "edge": "left", "mode": "room", "size": 80, "rail": [{ "pages": true }] }]
}
```

A card is a widget on a page. `at` is the column, the row, the number of columns and the number of rows, counting from 0. `settings` change what the widget offers. A rule shows its page while its `when` holds; the first rule that holds wins.

A rule can read a value of a plugin too. A ready-made screen knows no connection, so a `*` stands in its place: `"when": { "value": "pkg.acme.status.*.cpu", "above": 90 }` is the value `cpu` of the plugin in `acme.status`.

## What makes a good screen

- Make it for one shape of display, and say which in `size`. `fit` says what happens on another: `fill` stretches the cells, `keep` leaves empty edges.
- Few cards, each with room: a card that is too small for its widget shows less, and one that is much too large looks empty. Look at a card at the smallest and the largest size you give it.
- One page for one purpose. Let rules show a page by itself when something happens (a game starts, music plays) instead of making people touch for it.
- Give every card and every pinned item an `id` of its own, unique on the whole screen, since rules, alerts and the studio call them by it.
- A ready-made screen names no connection: the app asks for it when the screen is added, so a screen never holds a server, an address or a key.
- Use only widgets and a theme the person has: a package it needs besides its own is listed under `needs` in `sidegrid.json`.
- Choose a theme for the screen and let a page have another only when it should look different.

## Common mistakes

- A card that reaches outside the grid, or lies on another card.
- Two cards, or a card and a pinned item, with the same `id`.
- A rule or an action that names a page the screen does not have.
- A widget that does not exist in its package. `check` lists the ones that do.
- A `connection` in a card of a ready-made screen.

# Reference

Everything a file of this kind may hold. Each thing is described once and linked where it is used.

## Screen

screen.json: a set of pages made for one shape of display.

- `format` (`1`, needed): The version of the format.
- `savedBy` (SavedBy): The version of Sidegrid that saved it. Sidegrid writes it.
- `title` (text, needed): The name people see.
- `about` (text): What it's for, in a sentence.
- `size` (ScreenSize, needed): The display it was made for.
- `grid` (Grid, needed): What the cards are laid out on: columns and rows of the same size.
- `fit` (`fill` or `keep`): On a display of another shape: fill stretches the cells, keep leaves empty edges. fill when left out.
- `theme` (ThemeChoice, needed): How the whole screen looks.
- `background` (ScreenBackground): What lies behind the cards of every page.
- `cards` (AllCards): What holds for every card of the screen, unless the card says otherwise.
- `font` (text): A font of your own for all text: a name from your library.
- `template` (`true` or `false`): Offered as a start for new screens.
- `pages` (list of Page, needed): The pages, in order.
- `rules` (list of Rule): Which page is shown by itself, and when. The first that holds wins.
- `pinned` (list of Pinned): What stays while the pages change.
- `island` (Island): The sign for alerts and the time. Left out: there is none.
- `alerts` (list of Alert): Only in a package: alerts that go with the screen. Whoever uses it is asked, and then they are among their own. One for this screen alone names it in screens.

## ScreenSize

The display it was made for.

- `width` (whole number (100 to 16384), needed): In px.
- `height` (whole number (100 to 16384), needed): In px.

## Grid

What the cards are laid out on: columns and rows of the same size.

- `columns` (whole number (1 to 96), needed): How many side by side.
- `rows` (whole number (1 to 96), needed): How many under each other.
- `gap` (number (0 to 60)): Between the cards, in px.
- `pad` (number (0 to 200)): Round all of them, in px. With 0 they go to the edges of the screen, and keep the gap to what is pinned beside them.

## ThemeChoice

A theme, with the palette and options chosen for it. Changes to a theme are kept apart, so they follow it to every screen.

- PartName. Something in a package: sidegrid/cpu for what comes with Sidegrid, f3nn3x.proxmox/node for a package's, mine/desk-gauge for your own.
- ThemeWithOptions. An object with `use`.

## ThemeWithOptions

- `use` (PartName, needed): The theme.
- `palette` (Id): One of its palettes.
- `options` (object of text or number, by name): Its options and their values.

## ScreenBackground

What lies behind the cards, over the theme's own background.

- `color` (FreeColor): One colour.
- `gradient` (BackgroundGradient): Two colours that go over into each other.
- `picture` (Picture): A picture or a video. A video plays over and over, without sound, while somebody can see it.
- `fit` (`cover` or `contain`): cover fills the display, contain shows all of it.
- `middle` (list of number (0 to 100)): The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out.
- `motion` (`still`, `drift` or `zoom`): How it moves. Stands still when the user wants less movement.
- `speed` (number (0.1 to 2)): Of a video. 1 is as it was made.
- `dim` (number (0 to 100)): How much darker, in per cent.
- `blur` (number (0 to 60)): In px.
- `tint` (Tint): A colour over the picture.

## BackgroundGradient

Two colours that go over into each other.

- `from` (FreeColor, needed): The first colour.
- `to` (FreeColor, needed): The last colour.
- `angle` (number (0 to 360)): In degrees. 180 is downwards.

## Tint

A colour over the picture.

- `color` (FreeColor, needed): Which colour.
- `by` (number (0 to 100), needed): How strong, in per cent.

## AllCards

What holds for every card of the screen, unless the card says otherwise.

- `opacity` (number (0 to 100)): How solid all cards are, in per cent, within what the theme allows.

## Page

One page of a screen.

- `id` (Id, needed): What rules, keys and the rail call it.
- `title` (text, needed): The name people see.
- `icon` (AnyIcon): Its icon in the rail.
- `theme` (ThemeChoice): Another theme for this page. It also dresses the rail and the island.
- `background` (ScreenBackground): What lies behind the cards of this page.
- `rail` (`true` or `false`): false: no item in the rail. A swipe, and next and back, still come to it.
- `under` (Id): The page it belongs to, by its id. It then has no key among all pages in the rail, and the key of that page stays marked while this one is shown. A rail item with which: together has a key for it. One level only: no page is under one that is under another itself.
- `badge` (Condition): A mark on its item in the rail while this holds.
- `pinned` (`true` or `false`): false: the pinned layer isn't shown on this page.
- `cards` (list of Card, needed): The widgets on it.
- `island` (`true` or `false`): false: no island on this page.

## AnyIcon

An icon by name, a picture, or a few letters.

- IconName. The icons that come with Sidegrid.
- Picture. A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png.
- Letters. An object with `letters`.

## Letters

- `letters` (text, needed): One to three letters.

## Condition

Something that is true or not. A name alone: there is one, and it isn't empty, off or 0. With ! in front: the opposite.

- ValueName. The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open.
- Comparison. What a value is, held against something.
- AllOf. True when all of them are.
- AnyOf. True when at least one of them is.

## Comparison

What a value is, held against something. More than one of these: all of them.

- `value` (ValueName, needed): The value that is looked at.
- `is` (text, number or `true` or `false` or list of text, number or `true` or `false`): It is this, or one of these. A name in braces stands for what that value is now, and for all of them when it is a list or a setting with several choices: "{set.devices}".
- `not` (text, number or `true` or `false` or list of text, number or `true` or `false`): It is none of these.
- `above` (number, `auto` or ValueName): More than this.
- `below` (number, `auto` or ValueName): Less than this.
- `has` (text or number): The text or the list contains this.
- `missing` (`true`): Nobody knows it: the source stopped, or never said.
- `changes` (`true`): It has just become something else. For alerts, and for the island's rules.

## AllOf

True when all of them are.

- `all` (list of Condition, needed): Every one of these.

## AnyOf

True when at least one of them is.

- `any` (list of Condition, needed): At least one of these.

## Card

A widget on a page: where it lies, and what was chosen for it.

- `id` (Id, needed): What rules, alerts and the studio call it. Once on the whole screen.
- `widget` (PartName, needed): Which widget.
- `at` (list of whole number (0 to 96), needed): Column, row, columns, rows. The first column and row are 0.
- `connection` (text): Which of your connections it shows. Never in a package: the app asks.
- `connections` (`all` or list of text): For a widget that can show several: which, or all.
- `settings` (object): The widget's settings, where they differ from its defaults.
- `layout` (Id): One of the widget's arrangements, instead of the one it would pick.
- `title` (text): Another title. Empty for none.
- `icon` (AnyIcon): Another icon.
- `colors` (object of FreeColor, by name): Colours for this card, by role.
- `surface` (`theme`, `plain` or `none`): theme as the theme draws it, plain without its lines and ornaments, none without a surface.
- `opacity` (number (0 to 100)): How solid the card is, in per cent, within what the theme allows.
- `look` (CardLook): How this card is shaped, and how its graphs and bars are drawn, where that differs from the theme.
- `backdrop` (CardBackdrop): The picture behind the card. Without picture it is about the widget's own.
- `scale` (number (0.7 to 2)): Larger or smaller than the app would make it. Larger only as far as it has room: nothing goes for it, and no text gets smaller or is cut. What is drawn beside the text, such as a gauge or a bar, can get smaller. A card that is full stays as it is.
- `values` (object of ValueChange, by name): Changes to single values, by name.
- `hide` (list of Id): Optional parts that aren't shown, by id.
- `overflow` (`more`, `turn`, `scroll` or `cut`): For lists with more than there's room for.
- `opens` (object of `true` or `false`, by name): The widget's own rules, by id: false switches one off.
- `tap` (Actions): What a touch does, instead of what the widget says.
- `hold` (Actions): What holding a finger on it does.
- `swipe` (Swipe): What a swipe across it does, instead of turning the display's page.
- `effects` (`true` or `false`): false: no effects on this card.
- `when` (Condition): Only shown on a display while this holds. It goes a few seconds after it holds no more. Left out: always. The studio always shows it.
- `closes` (`true` or `false`): With when: while it isn't shown, the cards beside it take its place, where they are together as long as it is. Left out: its place stays empty.
- `off` (`true` or `false`): Not shown, but kept.
- `locked` (`true` or `false`): Can't be moved in the studio by accident.

## CardLook

How this card is shaped, and how its graphs and bars are drawn. What is left out is as the theme has it. A widget that says itself how something is drawn goes before this. What a theme shows when something is wrong stays.

- `graph` (`area`, `line`, `steps`, `bars`, `dots`, `hand` or `segments`): How graphs over time are drawn: a line, with or without what is under it (area, line), in steps, as columns (bars), as dots, as if drawn by hand, or as columns of short pieces (segments). The chart of a list, such as that of a forecast, keeps its lines.
- `smooth` (`true` or `false`): Whether this card moves smoothly. Gauges, bars and rings whose value comes about every second, or every few seconds, then move evenly. The lines of graphs are curves. A graph over time shows the middle of the readings about each place, or the one that stands out, and slides on between two of them where the display lets things move. One in steps keeps those and slides. It does nothing to a graph over time that is drawn by hand or made of columns. What a card chooses counts for more than the display and the theme, and true also moves it when animation effects are off in Windows.
- `bar` (`solid` or `cells`): How bars are drawn: solid is one piece, cells is many small blocks, the theme's own where it has some.
- `thick` (number (0.3 to 2)): How thick bars are against the usual: 0.5 is half as thick.
- `ringThick` (number (0.3 to 2)): How thick rings are against the usual: 0.5 is half as thick. Several inside each other get only as thick as leaves room in the middle. It does nothing to a gauge that the theme draws itself.
- `corners` (number (0 to 60) or `pill`): How round its corners are, in px, or pill for as round as they can be. It does nothing in a theme that draws the corners itself: one with cut corners, corner pieces or a frame.
- `pad` (number (0 to 48)): The room between its edge and what is on it, in px. A side on which the theme has more keeps as much more. A small card takes less, and round corners take what they need.
- `edge` (number (0 to 12)): How wide the line round it is, in px. 0 for none. It does nothing in a theme that draws a frame.
- `blur` (number (0 to 24)): How much what is behind it is blurred, in px. 0 for not at all, also where the theme does it. It is seen on a card that isn't solid, by its `opacity` or in its theme. A solid card has none, nor does one without a surface, or any on a display where blur is off.
- `glow` (`none`, `soft` or `strong`): Light round the card, in its accent.
- `graphGlow` (`none`, `soft` or `strong`): Light round the lines of its graphs, each in its own colour. Columns, dots and segments have none.
- `numberGlow` (`none`, `soft` or `strong`): Light round its numbers and other large text, such as the time on a clock, in its accent, or in the colour of an alarm. It is weaker where the number could not be read on it.

## CardBackdrop

The picture behind the card. Without picture it is about the widget's own.

- `picture` (Picture): A picture of your own, in place of the widget's.
- `dim` (number (0 to 100)): How much of the picture the card covers, in per cent. 80 when left out.
- `blur` (number (0 to 60)): In px.
- `middle` (list of number (0 to 100)): The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out.

## ValueChange

How one value is shown on one card, when it differs from what the value says itself.

- `label` (text): Another name.
- `unit` (text): Another unit, as text.
- `times` (number): Multiplied by this first.
- `decimals` (whole number (0 to 4)): How many digits stand after the point.
- `min` (number): Where its scale begins.
- `max` (number): Where its scale ends.
- `levels` (Levels): When it is worth a colour.

## Levels

When a number is worth a colour. A name shared by the whole app (load, temp, drive-temp, full), or the numbers each level starts at, in the value's own unit. Without any of them it never has a colour.

It is one of:

- `load`, `temp`, `drive-temp` or `full`
- an object, with the fields below

- `lit` (number): Worth a look.
- `warning` (number): Not good.
- `danger` (number): Wrong.
- `low` (`true`): Low is what's bad: each level starts at its number and goes down.

## Actions

One action, several that follow each other, or the name of a setting or field that holds them.

It is one of:

- Action: What happens on a touch, or when a rule says so.
- list of Action
- ValueName: A setting of type action, or an item field that holds one, such as item.do.

## Action

What happens on a touch, or when a rule says so.

- `page`: OpenPage. Opens a page of the screen.
- `screen`: ShowScreen. Shows another screen.
- `remember`: Remember. Changes what the widget remembers.
- `do`: Action Command. Sends a command.
- `keys`: MoreKeys. Shows more keys to choose from.
- `full`: FillDisplay. Has this card fill the display, or go back when it does.

## OpenPage

Opens a page of the screen.

- `page` (Template, needed): Opens this page.

## ShowScreen

Shows another screen.

- `screen` (Template, needed): Shows another screen on this display.

## Remember

Changes what the widget remembers.

- `remember` (object of text, number or `true` or `false`, by name, needed): Changes the widget's own memory (my).

## Action Command

Sends a command.

- `do` (ValueName, needed): A command, such as this.restart or media.next. The command itself says whether it has to be held.
- `with` (object of text, number or `true` or `false`, by name): What the command needs to know. Text may hold values in braces.

## MoreKeys

Shows more keys to choose from.

- `keys` (list of Key, needed): Opens more keys to choose from.

## Key

- `title` (Template): The text on the key.
- `icon` (IconName or text): The icon on the key.
- `tap` (Actions, needed): What the key does.

## FillDisplay

Has this card fill the display, or go back when it does. A button on it and Escape close it, and so does another page or a display that dims.

- `full` (whole number (0 to 1440), needed): After so many minutes without a touch it goes back by itself. 0: it stays until somebody closes it.

## Swipe

What a finger does that swipes across. One that begins here never turns the display's page, also when nothing is said for its way. A tap on a key in it is still a tap.

- `left` (Actions): What a swipe to the left does, as on to the next page.
- `right` (Actions): What a swipe to the right does, as back to the page before.
- `if` (Condition): Only while this holds. Otherwise the swipe is the display's.

## Rule

When a page is shown by itself. The first rule in the list that holds wins.

- `id` (Id, needed): What the log and the studio call it.
- `when` (Condition, needed): What has to hold.
- `page` (Id, needed): The page to show.
- `for` (number (0 to 3600)): Seconds it has to hold first. 3 when left out.
- `off` (`true` or `false`): Kept, but not used.

## Pinned

Something that stays while the pages change: on an edge, or in place on the grid.

- `id` (Id, needed): What rules, alerts and the studio call it. Once on the whole screen.
- `widget` (PartName): Which widget.
- `connection` (text): Which of your connections it shows. Never in a package: the app asks.
- `connections` (`all` or list of text): For a widget that can show several: which, or all.
- `settings` (object): The widget's settings, where they differ from its defaults.
- `layout` (Id): One of the widget's arrangements, instead of the one it would pick.
- `title` (text): Another title. Empty for none.
- `icon` (AnyIcon): Another icon.
- `colors` (object of FreeColor, by name): Colours for this card, by role.
- `surface` (`theme`, `plain` or `none`): theme as the theme draws it, plain without its lines and ornaments, none without a surface.
- `opacity` (number (0 to 100)): How solid the card is, in per cent, within what the theme allows.
- `look` (CardLook): How this card is shaped, and how its graphs and bars are drawn, where that differs from the theme. Not for a rail.
- `backdrop` (CardBackdrop): The picture behind the card. Without picture it is about the widget's own.
- `scale` (number (0.7 to 2)): Larger or smaller than the app would make it. Larger only as far as it has room: nothing goes for it, and no text gets smaller or is cut. What is drawn beside the text, such as a gauge or a bar, can get smaller. A card that is full stays as it is.
- `values` (object of ValueChange, by name): Changes to single values, by name.
- `hide` (list of Id): Optional parts that aren't shown, by id.
- `overflow` (`more`, `turn`, `scroll` or `cut`): For lists with more than there's room for.
- `opens` (object of `true` or `false`, by name): The widget's own rules, by id: false switches one off.
- `tap` (Actions): What a touch does, instead of what the widget says.
- `hold` (Actions): What holding a finger on it does.
- `effects` (`true` or `false`): false: no effects on this card.
- `off` (`true` or `false`): Not shown, but kept.
- `locked` (`true` or `false`): Can't be moved in the studio by accident.
- `rail` (list of RailItem): Instead of a widget: the page rail. It runs along its edge, or in place along its longer side.
- `style` (RailStyle): Only for a rail: how it and its keys are drawn, where that differs from the theme.
- `name` (text): What the studio calls it.
- `edge` (`left`, `right`, `top` or `bottom`): Which edge. Several on one edge lie beside each other, the first outermost.
- `mode` (`room` or `float`): room (when left out) takes its place off the page, float lies over it.
- `size` (number (16 to 800)): Across the edge, in px.
- `inset` (number (0 to 96)): The space to the edge, in px.
- `drawer` (`true` or `false`): With float: hidden until it's swiped in from its edge.
- `at` (list of whole number (0 to 96)): Instead of an edge: a place on the grid, which it keeps on its pages.
- `pages` (list of Id): Only on these pages. Left out: on all.

## RailItem

One thing in the rail.

- `pages`: RailPages. An object with `pages`.
- `space`: RailSpace. An object with `space`.
- `id`: RailKey. An object with `id`, `title`, `icon` and `tap`.
- `id`: RailWidget. An object with `id` and `widget`.

## RailPages

- `pages` (`true`, needed): All pages, in their own order. A new page gets its item by itself.
- `which` (`all` or `together`): all (when left out) are the pages that are under no other. together are those that belong to the page that is shown: the page they are under, and all under it. Where none belongs to it there are no keys, and a rail with nothing else on it isn't there on that page and takes no room.
- `labels` (`true` or `false`): Shows their names.
- `shape` (`as-is`, `rounded` or `circle`): Of the icon.
- `plate` (`none`, `card` or `contrast`): What lies behind the icon.

## RailSpace

- `space` (`true`, needed): Pushes what follows to the other end.

## RailKey

- `id` (Id, needed): What the studio calls it.
- `title` (text, needed): The text on the key.
- `icon` (AnyIcon, needed): The icon on it.
- `labels` (`true` or `false`): Shows its name.
- `tint` (`true` or `false`): Drawn in the theme's colour.
- `half` (`true` or `false`): Half as wide. Two that follow each other stand side by side, and one alone is in the middle. Where half a rail is less than 40 px of the display, they stand under each other.
- `tap` (Actions, needed): What a touch does.
- `hold` (Actions): What holding a finger on it does.
- `badge` (Condition): A mark on it while this holds.
- `shape` (`as-is`, `rounded` or `circle`): Of the icon.
- `plate` (`none`, `card` or `contrast`): What lies behind the icon.

## RailWidget

- `id` (Id, needed): What rules, alerts and the studio call this card.
- `widget` (PartName, needed): Which widget.
- `connection` (text): Which of your connections it shows. Never in a package: the app asks.
- `connections` (`all` or list of text): For a widget that can show several: which, or all.
- `settings` (object): The widget's settings, where they differ from its defaults.
- `layout` (Id): One of the widget's arrangements, instead of the one it would pick.
- `hide` (list of Id): Optional parts that aren't shown, by id.
- `values` (object of ValueChange, by name): Changes to single values, by name.
- `tap` (Actions): What a touch does, instead of what the widget says.
- `hold` (Actions): What holding a finger on it does.
- `colors` (object of FreeColor, by name): Colours for this card, by role.

## RailStyle

How a rail and its keys are drawn. What is left out is as the theme has it, and the colours are always the theme's.

- `icons` (`S`, `M` or `L`): How large the icons are. With S the keys are shorter too.
- `names` (`S`, `M` or `L`): How large the names on the keys are, where they are shown.
- `current` (`filled`, `outlined`, `line` or `color`): How the key of the page that is shown is marked: filled in the accent, outlined with it, with a line at its side, or only by the colour of its icon and name.
- `gap` (`close`, `usual` or `wide`): The space between the keys.
- `stand` (`start`, `middle`, `end` or `spread`): Where the keys stand when there is more room than they need. It does nothing on a rail with a space in it, which takes that room.
- `corners` (number (0 to 60) or `pill`): How round the corners of the rail are, in px, or pill for as round as they can be. It does nothing in a theme that draws the corners itself, such as cut ones.
- `keyCorners` (number (0 to 60) or `pill`): The same for its keys.

## Island

The Dynamic Island of a screen: a small sign that opens when something happens. It lies over the page unless you reserve room.

- `off` (`true` or `false`): Whether it is off. Left out: false.
- `idle` (`line` or `hidden` or list of `time`, `date`, `values` or `next`): What it shows when nothing happens: line (a line), hidden (nothing at all until something happens), or a list of what to show. Left out: [time].
- `values` (list of IslandValue): With values: which. Left out: none.
- `every` (number (0 to 60)): With values: seconds until the next of them is shown. 0 or left out: all side by side.
- `edge` (`top`, `bottom`, `left` or `right`): Which edge it sits on. Left out: top.
- `shape` (`pill` or `notch`): notch sits on the edge, pill floats. Left out: pill.
- `inset` (number (0 to 64)): The space to the edge, in px, for a pill. Left out: 8.
- `size` (`S`, `M` or `L`): How big it is. Left out: M.
- `scale` (number (0.8 to 1.5)): Finer than size. Left out: 1.
- `reserve` (`true` or `false`): Makes room for it, so nothing lies under it. Left out: false.
- `colors` (`theme` or `black` or IslandColors): As the theme has it, black, or your own. Left out: theme.
- `opacity` (number (30 to 100)): In per cent. Below 100 what's behind it is blurred. Left out: 100.
- `line` (`none`, `thin` or `glow`): The line round it. Left out: none.
- `shadow` (`true` or `false`): Whether it casts a shadow. Left out: true.
- `font` (text): A font of your own. Left out: the theme's.
- `weight` (number (100 to 900)): How heavy the letters are. Left out: 600.
- `showSeconds` (`true` or `false`): Seconds in the clock. Left out: as everywhere else.
- `clock` (`12` or `24`): The hours of its clock. Left out: as everywhere else.
- `motion` (`lively`, `smooth` or `none`): How it moves. Left out: lively.
- `group` (`true` or `false`): Notices of one kind become one, with a number. Left out: false.
- `close` (number (0 to 600)): Seconds an alert that waits for somebody keeps it open. Then it's a mark. 0 or left out: until a touch.
- `rules` (list of IslandRule): When it shows something by itself, the first that holds first: music, a game, a timer, an agent that waits. Left out: none.

## IslandValue

- `value` (ValueName, needed): Which value.
- `label` (text): Left out: the value's own name.
- `icon` (AnyIcon): Left out: the value's own.
- `levels` (Levels): Left out: the value's own.

## IslandColors

- `back` (FreeColor, needed): What it is filled with.
- `text` (FreeColor, needed): What is written on it.

## IslandRule

- `id` (Id, needed): What the log and the studio call it.
- `title` (text, needed): The name people see.
- `when` (Condition, needed): What has to hold.
- `for` (number (0 to 3600)): Seconds it has to hold first. Left out: 0.
- `seconds` (number (1 to 600)): How long it shows, then it's gone, also when it still holds. Needed with "changes", which is true for a moment only.
- `show` (Template, needed): What it says.
- `icon` (AnyIcon): Left out: none.
- `open` (Element): What it looks like when it's open. Left out: it does not open.
- `tap` (Actions): What a tap does. Left out: nothing.
- `hold` (Actions): What a hold does. Left out: nothing.
- `off` (`true` or `false`): Whether it is off. Left out: false.

## Alert

Something that calls for attention when it happens.

- `id` (Id, needed): What the history and the studio call it. Never change it.
- `title` (text, needed): Its name, and what it says when there's no text.
- `severity` (`info`, `warning` or `danger`, needed): How serious it is. It gives the alert its colour, and quiet hours go by it.
- `when` (Condition): What has to hold.
- `notice` (NoticeFilter): Instead of when: a Windows notification.
- `for` (number (0 to 86400)): Seconds it has to hold first. Left out: 0, it comes at once.
- `until` (Condition): Over when this holds. Left out: as soon as when no longer does. Keeps an alert from going on and off round a limit.
- `again` (number (0 to 86400)): Seconds after it's over before it may come back. Left out: 0, it may come back at once.
- `text` (Template): What it says. {alert.value} is the value that is wrong, {alert.cause} that with its name, and {alert.title} the title. A notification has {notice.app}, {notice.title} and {notice.text}. Left out: what is wrong with its number, or the title when it has none, and of a notification the program and its title.
- `look` (AlertLook): Where it differs from the usual. Left out: the usual one of all alerts.
- `highlight` (`auto` or list of Id): Cards that light up: those that show the value (auto), or these. Left out: nothing lights up.
- `go` (AlertPage): The page the displays go to when it comes. Left out: the displays stay where they are.
- `screens` (list of PartName): Only on these screens. Left out: on all.
- `off` (`true` or `false`): Kept, but not used. Left out: false, it is used.

## NoticeFilter

Instead of when: a Windows notification.

- `apps` (list of text): Only from these programs. Left out: all that are allowed.
- `without` (list of text): Never from these. Left out: none are left out.
- `has` (text): The title or the text contains this. Left out: any.

## AlertLook

How an alert is shown.

- `style` (`auto`, `island`, `card`, `banner` or `full`): auto takes the island where there is one, and a card elsewhere. Left out: auto.
- `at` (`tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br`): Where a card or a banner stands. Left out: t, the top middle.
- `behind` (`nothing`, `dim` or `blur`): What happens to the page behind it. Left out: nothing.
- `size` (`S`, `M` or `L`): How big it is. Left out: M.
- `seconds` (number (0 to 3600)): How long it stays. 0: until somebody has seen it. Left out: 8.

## AlertPage

The page the displays go to when it comes. Left out: the displays stay where they are.

- `page` (Id, needed): The page to open.
- `screen` (PartName): Another screen, shown on the display for this. Left out: the page of the screen a display shows, where that has one.
- `back` (`true` or `false`): Goes back to where the display was once the alert is over or somebody has seen it.

## Names and words

### ColorRole

What a colour is for.

The words: `screen`, `card`, `line`, `title`, `label`, `text`, `accent`, `lit`, `ok`, `warning`, `danger`, `info`, `dim`, `off`, `on`, `track`, `ink`, `shadow`, `series-1`, `series-2`, `series-3`, `series-4`, `series-5`, `series-6`.

### FreeColor

A colour the user picks: a role of the theme, or #rrggbb.

### IconName

The icons that come with Sidegrid. A theme may redraw any of them.

The words: `alert`, `back`, `battery`, `bell`, `bluetooth`, `bolt`, `box`, `calendar`, `camera`, `chart`, `chat`, `check`, `clear`, `clock`, `close`, `cloud`, `coin`, `cpu`, `database`, `disk`, `down`, `download`, `drizzle`, `drop`, `eye`, `fan`, `file`, `fog`, `folder`, `full-screen`, `game`, `gear`, `globe`, `gpu`, `headphones`, `headset`, `heart`, `heat`, `home`, `key`, `keyboard`, `laptop`, `light`, `link`, `list`, `lock`, `memory`, `mic`, `monitor`, `moon`, `mouse`, `music`, `mute`, `network`, `news`, `next`, `pause`, `phone`, `picture`, `play`, `plus`, `power`, `prev`, `rain`, `record`, `refresh`, `robot`, `scene`, `search`, `server`, `shield`, `sliders`, `snow`, `speaker`, `star`, `storm`, `sun`, `terminal`, `timer`, `train`, `trophy`, `unlock`, `up`, `upload`, `usb`, `user`, `users`, `video`, `volume`, `weather`, `wifi`, `wind`.

### Id

A name: small letters, digits and dashes, at most 48, not starting with a dash.

### PartName

Something in a package: sidegrid/cpu for what comes with Sidegrid, f3nn3x.proxmox/node for a package's, mine/desk-gauge for your own.

### Picture

A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png. Sidegrid fetches what is at an address and keeps it, so a display never goes there: a PNG, JPEG or WebP, by a public name, and with no value in the address.

### SavedBy

The version of Sidegrid that saved the file. Sidegrid writes it: an older one that can't read the file leaves it as it is, and says so.

### Template

Text with values in braces: "{this.name}", "{item.at:ago}", "{this.used of this.total}".

### ValueName

The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open. A part can be filled in: this.games.{set.league}. When a choice fills in all of it, its option none stands for no value. In a screen, a plugin's value is pkg.publisher.name.connection.path, with your own connection's name; in a package's ready-made screen the connection is *, which stands for the one the app asks for when the screen is added.

## The values Sidegrid brings

A widget reads these by name.

- **Coding agents**: `agents.sessions`, `agents.limits`, `agents.claude.limits`, `agents.claude.today`, `agents.claude.today-in`, `agents.claude.today-out`, `agents.claude.today-cache`, `agents.claude.week`, `agents.claude.days`, `agents.claude.models`, `agents.claude.projects`, `agents.codex.limits`, `agents.codex.today`, `agents.codex.today-in`, `agents.codex.today-out`, `agents.codex.today-cache`, `agents.codex.week`, `agents.codex.days`, `agents.codex.models`, `agents.codex.projects`, `agents.waiting`, `agents.done`.
- **Alerts**: `alerts`, `alerts.history`.
- **This display**: `screen.page`, `screen.locked`, `screen.muted`, `screen.paused`, `screen.saved`, `countdown.next`, `countdown.next.at`, `countdown.over`, `source.back`, `source.returns`, `screen.brightness`. Commands: `screen.lock`, `screen.next`, `screen.back`, `screen.brightness`, `screen.island`, `screen.mute`.
- **Sound**: `audio.spectrum`, `audio.pitch.*`, `audio.microphone.*`, `audio.soloed`, `audio.silenced`, `audio.id`, `audio.device`, `audio.input.id`, `audio.input.name`, `audio.input.calls.id`, `audio.input.calls.name`, `audio.outputs`, `audio.inputs`, `audio.apps`, `audio.channels`, `audio.devices`. Commands: `audio.level`, `audio.mute`, `audio.solo`, `audio.solo-all`, `audio.use`, `audio.settings`.
- **Batteries**: `batteries`.
- **Appointments**: `calendar.events`, `calendar.next`, `calendar.next.at`, `calendar.next.near`, `calendar.month.*.days`, `calendar.month.*.at`, `calendar.month.*.before`, `calendar.month.*.after`.
- **Chat**: `chat`, `chat.channel`, `chat.viewers`.
- **Clock**: `now`, `clock.minute`, `clock.day`, `clock.week`, `clock.year`, `calendar.days`, `calendar.weekdays`, `calendar.date`, `calendar.month`, `calendar.week`.
- **Stream Deck**: `deck.connected`, `deck.decks`, `deck.*.name`, `deck.*.columns`, `deck.*.page`, `deck.*.pages`, `deck.*.keys`. Commands: `deck.press`, `deck.page`.
- **Discord**: `discord.in-call`, `discord.muted`, `discord.deafened`, `discord.channel`, `discord.server`, `discord.count`, `discord.hidden`, `discord.people`, `discord.channels`, `discord.unlisted`, `discord.room.*.name`, `discord.room.*.server`, `discord.room.*.count`, `discord.room.*.here`, `discord.room.*.people`. Commands: `discord.mute`, `discord.deafen`, `discord.leave`, `discord.join`, `discord.move`.
- **Energy used**: `energy.today`, `energy.today.cost`, `energy.today.time`, `energy.yesterday`, `energy.yesterday.cost`, `energy.yesterday.time`, `energy.month`, `energy.month.cost`, `energy.month.time`, `energy.of`, `energy.month.of`, `energy.currency`.
- **Game**: `game.running`, `game.name`, `game.since`, `game.fps`, `game.fps.mean`, `game.fps.min`, `game.fps.max`, `game.low`, `game.worst`, `game.frametime`, `game.latency`, `game.api`, `game.resolution`, `game.limit`, `game.why`, `game.every`, `game.frames`, `game.spread`, `game.spread.10s`, `game.spread.1m`, `game.spread.5m`.
- **Games**: `games`, `games.last`, `games.pick`, `games.shops`. Commands: `games.start`.
- **Heart rate**: `heart.rate`, `heart.lowest`, `heart.average`, `heart.highest`, `heart.connected`.
- **Connection health**: `internet.state`, `internet.ms`, `internet.lost`, `internet.parts`.
- **Music**: `media.title`, `media.artist`, `media.album`, `media.app`, `media.cover`, `media.tint`, `media.playing`, `media.length`, `media.position`. Commands: `media.play`, `media.next`, `media.back`, `media.seek`.
- **Meld Studio**: `meld.connected`, `meld.streaming`, `meld.recording`, `meld.state`, `meld.since`, `meld.recording-since`, `meld.muted`, `meld.level`, `meld.scenes`. Commands: `meld.scene`, `meld.mic`, `meld.replay`, `meld.screenshot`, `meld.record`, `meld.stream`.
- **News headlines**: `news.list`, `news.feeds`.
- **OBS**: `obs.connected`, `obs.streaming`, `obs.recording`, `obs.state`, `obs.since`, `obs.recording-since`, `obs.bitrate`, `obs.fps`, `obs.dropped`, `obs.muted`, `obs.paused`, `obs.buffer`, `obs.level`, `obs.scenes`. Commands: `obs.scene`, `obs.mic`, `obs.replay`, `obs.record`, `obs.pause`, `obs.stream`.
- **On air**: `onair.auto.program`, `onair.auto.connected`, `onair.auto.streaming`, `onair.auto.recording`, `onair.auto.state`, `onair.auto.since`, `onair.auto.recording-since`, `onair.auto.bitrate`, `onair.auto.fps`, `onair.auto.dropped`, `onair.auto.muted`, `onair.auto.paused`, `onair.auto.buffer`, `onair.auto.level`, `onair.auto.scenes`. Each is there as `onair.obs.…` and `onair.meld.…` too, for one of the two. Commands: `onair.scene`, `onair.mic`, `onair.replay`, `onair.record`, `onair.pause`, `onair.stream`.
- **PC lights**: `openrgb.connected`, `openrgb.main`, `openrgb.devices`, `openrgb.profiles`. Commands: `openrgb.profile`, `openrgb.color`, `openrgb.brightness`, `openrgb.off`, `openrgb.back`.
- **This PC**: `pc.name`, `pc.uptime`, `cpu.id`, `cpu.name`, `cpu.load`, `cpu.temp`, `cpu.power`, `cpu.clock`, `cpu.peak`, `cpu.cores`, `cpu.*.cores`, `cpus`, `gpu.id`, `gpu.name`, `gpu.load`, `gpu.temp`, `gpu.hotspot`, `gpu.memtemp`, `gpu.power`, `gpu.power.limit`, `gpu.power.share`, `gpu.clock`, `gpu.memclock`, `gpu.fan`, `gpu.fan.duty`, `gpu.vram`, `gpu.vram.total`, `gpu.vram.load`, `gpu.vram.free`, `gpu.bus.to`, `gpu.bus.from`, `gpu.engine.3d`, `gpu.engine.copy`, `gpu.engine.compute`, `gpu.engine.decode`, `gpu.engine.encode`, `gpus`, `mem.load`, `mem.used`, `mem.free`, `mem.total`, `page.load`, `page.used`, `page.total`, `net.id`, `net.name`, `net.down`, `net.up`, `net.down.total`, `net.up.total`, `net.use`, `net.adapters`, `net.kind`, `net.cards`, `drives`, `drives.read`, `drives.write`, `drives.hottest`, `pc.sensors`, `temps`, `power.total`, `power.parts`, `fans`, `programs`, `programs.count`, `programs.threads`, `programs.front`, `display.hz`, `display.size`.
- **Ping**: `ping.name`, `ping.ms`, `ping.mean`, `ping.jitter`, `ping.lost`, `ping.state`.
- **Programs**: . Commands: `programs.start`.
- **Scenes**: `scenes.list`. Commands: `scenes.run`, `scenes.stop`, `scenes.back`.
- **Sensors**: `sensors.*.*`.
- **InfoPanel 2**: `sensors-infopanel.*.*`.
- **Sensors of another PC**: `sensors-pc.*.*.*`.
- **Rust Panel**: `sensors-rust-panel.*.*`.
- **Services**: `services`, `services.ok`.
- **Spotify**: `spotify.on`, `spotify.song`, `spotify.title`, `spotify.artist`, `spotify.album`, `spotify.cover`, `spotify.playing`, `spotify.length`, `spotify.position`, `spotify.explicit`, `spotify.episode`, `spotify.shuffle`, `spotify.repeat`, `spotify.liked`, `spotify.device`, `spotify.can-next`, `spotify.can-back`, `spotify.can-seek`, `spotify.can-shuffle`, `spotify.can-repeat`, `spotify.says`, `spotify.told`, `spotify.devices`, `spotify.no-devices`, `spotify.queue`, `spotify.no-queue`, `spotify.lists.*.rows`, `spotify.lists.*.place`, `spotify.lists.*.before`, `spotify.lists.*.after`, `spotify.lists.*.says`, `spotify.songs.*.title`, `spotify.songs.*.rows`, `spotify.songs.*.place`, `spotify.songs.*.before`, `spotify.songs.*.after`, `spotify.songs.*.says`. Commands: `spotify.play`, `spotify.next`, `spotify.back`, `spotify.skip`, `spotify.shuffle`, `spotify.repeat`, `spotify.like`, `spotify.move`, `spotify.look`, `spotify.start`, `spotify.search`, `spotify.open`.
- **Steam**: `steam.name`, `steam.picture`, `steam.level`, `steam.state`, `steam.friends`, `steam.faces`, `steam.online`, `steam.total`, `steam.playing`, `steam.friend`, `steam.friend.game`, `steam.game`, `steam.status`, `steam.session`, `steam.played`, `steam.started`, `steam.average`, `steam.banner`, `steam.logo`, `steam.poster`, `steam.icon`, `steam.unlocked`, `steam.all`, `steam.achievements`, `steam.latest`, `steam.latest.picture`, `steam.today`, `steam.most`, `steam.news`, `steam.recent`, `steam.recent.time`, `steam.recent.sessions`, `steam.games`, `steam.lifetime`.
- **Streamer.bot**: `streamerbot.connected`, `streamerbot.actions`. Commands: `streamerbot.run`.
- **Timer**: `timer.length`, `timer.left`, `timer.state`, `timer.ends`, `timer.round`, `timer.round.kind`. Commands: `timer.start`, `timer.focus`, `timer.pause`, `timer.stop`.
- **Twitch**: `twitch.channel`, `twitch.live`, `twitch.own`, `twitch.viewers`. Commands: `twitch.clip`, `twitch.marker`, `twitch.info`, `twitch.ad`, `twitch.shoutout`.
- **Wave Link**: `wavelink.connected`, `wavelink.channels`, `wavelink.mixes`, `wavelink.inputs`, `wavelink.sends`, `wavelink.mix`, `wavelink.soloed`, `wavelink.silenced`, `wavelink.muted`. Commands: `wavelink.level`, `wavelink.mute`, `wavelink.input.mute`, `wavelink.input.gain`, `wavelink.send.level`, `wavelink.send.mute`, `wavelink.solo`.
- **Weather**: `weather.place`, `weather.text`, `weather.kind`, `weather.temp`, `weather.feels`, `weather.wind`, `weather.gust`, `weather.wind.from`, `weather.wind.point`, `weather.clouds`, `weather.tint`, `weather.humidity`, `weather.pressure`, `weather.rain`, `weather.low`, `weather.high`, `weather.uv`, `weather.uv-high`, `weather.sun`, `weather.sunrise`, `weather.sunset`, `weather.zone`, `weather.temps`, `weather.days`, `weather.hours`.
- **YouTube**: `youtube.channel`, `youtube.live`, `youtube.viewers`.
## The widgets Sidegrid brings

The least size is in px. The settings are those a card can give.

| Name | What it shows | Least size | Settings |
| --- | --- | --- | --- |
| `sidegrid/achievements` | Achievements: Unlocked achievements and your latest achievement for the current game. | 220 x 110 | `view` |
| `sidegrid/adapters` | Network adapters: Network speed and optional addresses for each adapter. | 260 x 80 | `away`, `hide`, `describe` |
| `sidegrid/agenda` | Agenda: Appointments for the next two weeks, earliest first. | 240 x 120 | none |
| `sidegrid/agents` | Coding agents: Claude Code and Codex sessions, limits and token usage. | 300 x 220 | `view`, `agents`, `plan`, `sessions`, `tokens`, `made`, `style`, `percent`, `pace`, `parts`, `days` |
| `sidegrid/alerts` | Alerts: Current and past alerts and Windows notifications, newest first. | 240 x 110 | `view`, `history`, `limit` |
| `sidegrid/batteries` | Batteries: Battery levels for devices such as mice and keyboards. | 150 x 130 | `view`, `device`, `icon`, `charge`, `percent`, `name`, `note`, `bolt`, `heading`, `devices`, `without`, `away`, `order` |
| `sidegrid/buttons` | Buttons: Touch buttons for pages, music, Stream Deck keys and streaming controls. | 180 x 120 | `buttons`, `columns` |
| `sidegrid/call` | Call: Who is in your Discord call and who talks, with mute, deafen and leave. | 150 x 90 | `people`, `keys` |
| `sidegrid/chat-feed` | Chat: Recent stream chat with author names and highlighted mentions. | 220 x 160 | `source`, `highlight`, `limit`, `colors`, `foot` |
| `sidegrid/clock` | Clock: Local time and date or another time zone, in digital and analogue styles. | 160 x 100 | `face`, `show-seconds`, `blink`, `zone` |
| `sidegrid/cores` | Cores: CPU load, speed, power or voltage per core, as a heatmap or numbers. | 180 x 90 | `device`, `metric`, `values`, `ramp`, `summary` |
| `sidegrid/countdown` | Countdown: Count down to a date or show time since it passed. | 220 x 120 | `name`, `at`, `view`, `calendar`, `after`, `show-seconds` |
| `sidegrid/cpu` | CPU: CPU load, temperature, power and speed with per-core readings. | 220 x 130 | `device`, `cores`, `metric`, `ramp`, `warm`, `hot` |
| `sidegrid/day` | Day planner: Appointments on a timeline with a current-time marker or a departure board. | 240 x 200 | `view`, `hours`, `way`, `weather` |
| `sidegrid/deck` | Stream Deck: Use your Stream Deck keys and switch deck pages from this screen. | 340 x 230 | `deck`, `titles`, `pages`, `swipe`, `frame`, `space`, `corners`, `gloss`, `press` |
| `sidegrid/drive-health` | Drive health: Remaining drive life, temperature, power-on hours and data written. | 220 x 130 | `view`, `drive`, `more` |
| `sidegrid/drive-speed` | Drive speed: Current read and write speeds for all drives combined, each drive or a single drive. | 180 x 100 | `drive` |
| `sidegrid/drives` | Drives: Used and free space by drive, as a list, bars, blocks or a single drive. | 200 x 120 | `view`, `drive`, `drives`, `order`, `format`, `used`, `icons` |
| `sidegrid/energy` | Energy used: Energy your PC used today, yesterday and this month, with its cost. | 180 x 100 | none |
| `sidegrid/fans` | Fans: Fan speeds with rotating icons. | 190 x 100 | `view`, `most`, `spin` |
| `sidegrid/forecast` | Weather: Current weather and hourly and daily forecasts with wind, rain and clear-sky UV index. | 220 x 120 | `view`, `days`, `hours`, `also`, `colors`, `sky`, `sky-shows`, `sky-strength`, `sky-speed`, `sky-wind`, `sky-clouds`, `sky-lightning` |
| `sidegrid/fps` | Frame rate: Game frame rate, lows, frame times and history. | 140 x 80 | `view`, `graph`, `shows`, `minutes`, `line`, `also` |
| `sidegrid/frame-spread` | Frame times, sorted: Frame time distribution. | 200 x 100 | `window`, `lines` |
| `sidegrid/frametime` | Frame time: Game frame times with reference lines for target frame rates. | 180 x 120 | `shows`, `line`, `other`, `own`, `minutes` |
| `sidegrid/friends` | Friends: Steam friends, current games and last online times. | 180 x 100 | `view`, `badges`, `playing`, `online`, `seen`, `counts`, `order` |
| `sidegrid/game` | Game: Your current or last Steam game, playtime and achievements. | 220 x 120 | `picture`, `art`, `also` |
| `sidegrid/game-news` | Game news: The latest headlines about the games you play. | 200 x 100 | none |
| `sidegrid/games` | Games: Games installed on this PC as a wall of covers. | 280 x 220 | `order`, `shops`, `wide`, `names`, `touch` |
| `sidegrid/glance` | At a glance: Separate tiles for load, temperature and network speed. | 280 x 72 | none |
| `sidegrid/gpu` | GPU: GPU load, memory, temperatures, power, speed and fan readings. | 220 x 130 | `view`, `device`, `outer`, `inner`, `warm`, `hot` |
| `sidegrid/heart-rate` | Heart rate: Your heart rate from a Bluetooth strap or watch, as a number, a gauge and a graph. | 160 x 100 | `gauge`, `graph`, `minutes`, `stats` |
| `sidegrid/held-back` | Game bottleneck: What limits game performance, including CPU, GPU, memory, temperature and power. | 180 x 80 | `temp`, `gpu`, `cpu`, `memory`, `lasts`, `strip` |
| `sidegrid/history` | History: A graph of one value. | 420 x 160 | `minutes` |
| `sidegrid/internet` | Connection health: Whether your network, the router, the provider or the internet is in trouble. | 200 x 90 | `view` |
| `sidegrid/levels` | Wave Link levels: Live Wave Link channel meters. | 340 x 100 | `hide` |
| `sidegrid/library` | Steam library: Your games, total playtime, recent activity and news. | 240 x 110 | `news`, `bars` |
| `sidegrid/memory` | Memory: Memory usage, history and page file activity. | 170 x 110 | `view` |
| `sidegrid/mix` | Wave Link mixer: Faders, mute controls and meters for Wave Link channels, mixes and microphones. | 240 x 180 | `view`, `show`, `channels`, `mixes`, `others`, `names`, `faders`, `value`, `says`, `mute`, `meter`, `surface`, `knob`, `solo`, `icons`, `sub`, `badge`, `loud`, `hollow`, `numbers`, `wide`, `blocks`, `style`, `coloring`, `amber`, `red`, `axis`, `clip`, `response`, `linger`, `floor`, `top`, `curve`, `step` |
| `sidegrid/month` | Calendar: This month's dates, week numbers and next appointment, with optional month navigation. | 220 x 140 | `view` |
| `sidegrid/music-spotify` | Music from Spotify: What plays in your Spotify on any device, with buttons, Liked Songs, devices and what comes next. | 200 x 150 | `cover`, `album`, `track`, `keys`, `more` |
| `sidegrid/news` | News headlines: The latest headlines from the news sites you choose. | 200 x 100 | `feeds` |
| `sidegrid/now-playing` | Now playing: Track details, cover art, playback progress and touch controls. | 240 x 100 | `look`, `art`, `artist`, `album`, `track`, `ground`, `behind`, `picture`, `blur`, `soft`, `covered`, `strength`, `part`, `drift`, `colors`, `progress`, `style`, `coloring`, `timeline`, `times`, `left`, `keys`, `player`, `beat`, `ends`, `smooth`, `glow`, `devices`, `microphone`, `bands`, `marks`, `gain`, `boost`, `floor`, `top`, `tilt`, `rise`, `fall` |
| `sidegrid/numbers` | Lowest and highest: Current readings with lows, averages and highs over the last 24 hours where available. | 220 x 100 | `values`, `view`, `over`, `thresholds` |
| `sidegrid/on-air` | On air: Large OBS or Meld Studio live and recording indicators with elapsed time. | 120 x 56 | `program`, `elapsed`, `show-seconds`, `light` |
| `sidegrid/one-game` | One game: One installed game with large artwork and a Play button. | 220 x 140 | `game`, `picture` |
| `sidegrid/one-mix` | Channels in a mix: How loud each Wave Link channel is in one mix. | 220 x 110 | `view`, `mix`, `channels`, `value`, `mute`, `step` |
| `sidegrid/one-sound` | Single volume control: Large fader and mute or solo control for one output, microphone, app or Wave Link source. | 170 x 120 | `view`, `of`, `does`, `link`, `count`, `pc`, `channels`, `mixes`, `outputs`, `inputs`, `name`, `icon`, `value`, `says`, `knob`, `hollow`, `numbers`, `blocks`, `step` |
| `sidegrid/page-keys` | Page buttons: One button per page with the current page highlighted. | 120 x 72 | `pages`, `names`, `columns` |
| `sidegrid/pc-lights` | PC lights: Color, brightness and profiles for the lights in OpenRGB, all of them or one. | 180 x 130 | `device`, `name`, `dim`, `palette`, `colors`, `keys`, `profiles` |
| `sidegrid/picture` | Picture: Show a local or online picture. | 80 x 60 | `picture`, `fit`, `position`, `caption` |
| `sidegrid/ping` | Ping: Response times and missed replies for a host such as a router or website. | 160 x 90 | none |
| `sidegrid/playing` | Current track: Track title over cover art. | — | none |
| `sidegrid/playlists-spotify` | Playlists from Spotify: Your Spotify playlists and Liked Songs. | 260 x 320 | `count` |
| `sidegrid/playtime` | Last two weeks: Playtime by game over the last two weeks. | 220 x 120 | `average`, `all` |
| `sidegrid/power` | Power: Combined and individual CPU and GPU power use. | 180 x 110 | `limit`, `stats` |
| `sidegrid/processes` | Processes: Programs using the most CPU or memory, with usage per program. | 200 x 80 | `view`, `order`, `show`, `most`, `count`, `warm` |
| `sidegrid/scenes` | Scenes: A button for each of your scenes, with how it is going. | 140 x 96 | `scenes`, `names`, `columns` |
| `sidegrid/sensors` | Sensors: Every temperature, fan and power reading of this PC, found automatically. | 200 x 110 | `view`, `kinds`, `most` |
| `sidegrid/sound` | Sound: Full-card frequency visualiser for the active or selected audio source. | 120 x 60 | `view`, `style`, `ends`, `coloring`, `devices`, `microphone`, `bands`, `heading`, `marks`, `mark`, `space`, `smooth`, `line`, `from`, `glow`, `opacity`, `rest`, `fade`, `axis`, `gain`, `boost`, `floor`, `top`, `tilt`, `rise`, `fall`, `names`, `track` |
| `sidegrid/sound-bridge` | Meter bridge: Live meters for one or more PC outputs and microphones. | 200 x 120 | `view`, `style`, `coloring`, `device`, `flow`, `devices`, `current`, `name`, `axis`, `details`, `volume`, `mute`, `floor`, `amber`, `red`, `response`, `linger`, `cells`, `sides`, `readings`, `clip`, `live` |
| `sidegrid/sources` | Data sources: Data sources and connection status. | 200 x 100 | `view` |
| `sidegrid/spotlight` | Game spotlight: Current game over its artwork, with six presets. | 240 x 120 | `look`, `picture`, `drift`, `logo`, `progress`, `style`, `coloring`, `figures`, `news`, `also` |
| `sidegrid/steam-profile` | Steam profile: Steam avatar, status, level and friend count. | 220 x 110 | none |
| `sidegrid/stream` | Stream control: Control scenes, streaming, recording and microphone settings in OBS or Meld Studio. | 220 x 120 | `program`, `scenes`, `mic`, `level`, `replay` |
| `sidegrid/stream-stats` | Stream stats: Twitch and YouTube viewers, stream bitrate, frame rate and dropped frames. | 300 x 130 | `program`, `viewers`, `sum`, `trend`, `minutes` |
| `sidegrid/streamer-bot` | Streamer.bot: A button for each action of Streamer.bot that you choose. | 140 x 96 | `actions`, `columns` |
| `sidegrid/strip` | Status bar: A horizontal or vertical bar with custom content at the start, centre and end. | 300 x 48 | `left`, `middle`, `right`, `display`, `above`, `dividers`, `shape`, `shown`, `show-seconds` |
| `sidegrid/system` | System: Choose CPU, GPU, memory, drive and network readings for one card and set their order. | 220 x 130 | `view`, `sections`, `cpu`, `gpu`, `more`, `rings`, `cores`, `ramp`, `graph`, `minutes`, `stats`, `small`, `drives`, `drive`, `shows`, `adapter`, `direction`, `warm`, `hot`, `cpu-name`, `gpu-name`, `memory-name`, `vram-name`, `drives-name`, `network-name` |
| `sidegrid/temps` | Temperatures: All available PC temperatures as bars or gauges, hottest first. | 200 x 110 | `view`, `order`, `limits`, `fans`, `warm`, `hot` |
| `sidegrid/time-rings` | Time rings: Rings show daily and weekly or yearly progress around the clock, plus your next appointment. | 160 x 160 | `span`, `third`, `value` |
| `sidegrid/timer` | Timer: Tap to start a countdown or alternating focus and break sessions. | 300 x 76 | `times`, `focus`, `work`, `rest`, `ends` |
| `sidegrid/tracker` | Status tracker: Recent status by time interval. | 200 x 100 | `tracks`, `minutes` |
| `sidegrid/traffic` | Network: Current download and upload speeds, history and totals since startup. | 210 x 110 | `adapter`, `graph`, `chart` |
| `sidegrid/twitch-buttons` | Twitch buttons: Clip, marker, title and category, ad and shout-out for your own Twitch channel. | 190 x 100 | `clip`, `marker`, `ads`, `length`, `plans`, `friends` |
| `sidegrid/uptime` | Uptime: How long the PC has been on. | 240 x 80 | `show-seconds` |
| `sidegrid/value` | Value: One reading as a number, gauge, bar, graph or line. | 120 x 90 | `value`, `name`, `style`, `picture`, `inside`, `place`, `minutes` |
| `sidegrid/values` | Values: Multiple readings in rows, tiles or tiles with a graph. | 180 x 120 | `values`, `view`, `columns`, `bars`, `limit`, `minutes`, `change` |
| `sidegrid/voice-channels` | Voice channels: The Discord channels you choose, with who is in them, and buttons to join. | 200 x 90 | `channels`, `people`, `join` |
| `sidegrid/volumes` | Volumes: Adjust or mute PC outputs, microphones and apps by touch. | 220 x 160 | `view`, `show`, `channels`, `others`, `names`, `faders`, `value`, `says`, `mute`, `meter`, `surface`, `knob`, `icons`, `guess`, `sub`, `badge`, `loud`, `hollow`, `numbers`, `wide`, `blocks`, `style`, `coloring`, `amber`, `red`, `axis`, `clip`, `response`, `linger`, `floor`, `top`, `curve`, `step` |
| `sidegrid/web-page` | Web page: Embed a website or an allowed local page. | 160 x 120 | `url`, `minutes`, `zoom`, `full`, `reload`, `stays`, `keep`, `runs`, `sees`, `agent` |
