<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Making a screen

A screen is a set of pages made for one shape of display: which widgets lie where, which theme dresses them, and which page shows itself when. A package may carry ready-made screens that people start from.

## How to work

1. `sidegrid new screen acme.overview` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between.
2. Change `screens/<name>/screen.json`. The widgets it uses are named `publisher.name/widget`, or `sidegrid/widget` for the ones that come with Sidegrid.
3. Run `sidegrid check <folder>` after every change. It says what is wrong, where, and how to fix it. Run `sidegrid check <folder> --strict` before you share: it fails on warnings too.
4. Run `sidegrid picture <folder>` and look at `pictures/screen-<name>.<page>.png`: each page with made-up values, usual ones and long ones. It also lists what has no room on its card or is hard to read. It uses the Microsoft Edge on your PC, without a network, and `--only <name>` draws one of them.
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
- `title` (text, needed): The name people see.
- `about` (text): What it's for, in a sentence.
- `size` (ScreenSize, needed): The display it was made for.
- `grid` (Grid, needed): What the cards are laid out on: columns and rows of the same size.
- `fit` (`fill` or `keep`): On a display of another shape: fill stretches the cells, keep leaves empty edges. fill when left out.
- `theme` (ThemeChoice, needed): A theme, with the palette and options chosen for it.
- `background` (ScreenBackground): What lies behind the cards, over the theme's own background.
- `cards` (AllCards): What holds for every card of the screen, unless the card says otherwise.
- `font` (text): A font of your own for all text: a name from your library.
- `template` (`true` or `false`): Offered as a start for new screens.
- `pages` (list of Page, needed): The pages, in order.
- `rules` (list of Rule): Which page is shown by itself, and when. The first that holds wins.
- `pinned` (list of Pinned): What stays while the pages change.
- `island` (Island): The Dynamic Island of a screen: a small sign that opens when something happens.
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
- `pad` (number (0 to 200)): Round all of them, in px.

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
- `gradient` (BackgroundGradient): —
- `picture` (Picture): A picture or a video. A video plays over and over, without sound, while somebody can see it.
- `fit` (`cover` or `contain`): cover fills the display, contain shows all of it.
- `middle` (list of number (0 to 100)): The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out.
- `motion` (`still`, `drift` or `zoom`): How it moves. Stands still when the user wants less movement.
- `speed` (number (0.1 to 2)): Of a video. 1 is as it was made.
- `dim` (number (0 to 100)): How much darker, in per cent.
- `blur` (number (0 to 60)): In px.
- `tint` (Tint): —

## BackgroundGradient

- `from` (FreeColor, needed): A colour the user picks: a role of the theme, or #rrggbb.
- `to` (FreeColor, needed): A colour the user picks: a role of the theme, or #rrggbb.
- `angle` (number (0 to 360)): In degrees. 180 is downwards.

## Tint

- `color` (FreeColor, needed): A colour the user picks: a role of the theme, or #rrggbb.
- `by` (number (0 to 100), needed): How strong, in per cent.

## AllCards

What holds for every card of the screen, unless the card says otherwise.

- `opacity` (number (0 to 100)): How solid all cards are, in per cent, within what the theme allows.

## Page

One page of a screen.

- `id` (Id, needed): What rules, keys and the rail call it.
- `title` (text, needed): The name people see.
- `icon` (AnyIcon): An icon by name, a picture, or a few letters.
- `theme` (ThemeChoice): Another theme for this page. It also dresses the rail and the island.
- `background` (ScreenBackground): What lies behind the cards, over the theme's own background.
- `rail` (`true` or `false`): false: no item in the rail. A swipe, and next and back, still come to it.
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

- `letters` (text, needed): —

## Condition

Something that is true or not. A name alone: there is one, and it isn't empty, off or 0. With ! in front: the opposite.

- ValueName. The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open.
- Comparison. What a value is, held against something.
- AllOf. True when all of them are.
- AnyOf. True when at least one of them is.

## Comparison

What a value is, held against something. More than one of these: all of them.

- `value` (ValueName, needed): The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open.
- `is` (text, number or `true` or `false` or list of text, number or `true` or `false`): It is this, or one of these. A setting with several choices stands for all of them: "{set.devices}".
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
- `icon` (AnyIcon): An icon by name, a picture, or a few letters.
- `colors` (object of FreeColor, by name): Colours for this card, by role.
- `surface` (`theme`, `plain` or `none`): theme as the theme draws it, plain without its lines and ornaments, none without a surface.
- `opacity` (number (0 to 100)): How solid the card is, in per cent, within what the theme allows.
- `backdrop` (CardBackdrop): The picture behind the card. Without picture it is about the widget's own.
- `scale` (number (0.7 to 1.5)): A little larger or smaller than the app would make it.
- `values` (object of ValueChange, by name): Changes to single values, by name.
- `hide` (list of Id): Optional parts that aren't shown, by id.
- `overflow` (`more`, `turn`, `scroll` or `cut`): For lists with more than there's room for.
- `opens` (object of `true` or `false`, by name): The widget's own rules, by id: false switches one off.
- `tap` (Actions): What a touch does, instead of what the widget says.
- `hold` (Actions): What holding a finger on it does.
- `swipe` (Swipe): What a swipe across it does, instead of turning the display's page.
- `effects` (`true` or `false`): false: no effects on this card.
- `off` (`true` or `false`): Not shown, but kept.
- `locked` (`true` or `false`): Can't be moved in the studio by accident.

## CardBackdrop

The picture behind the card. Without picture it is about the widget's own.

- `picture` (Picture): A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png.
- `dim` (number (0 to 100)): How much of the picture the card covers, in per cent. 80 when left out.
- `blur` (number (0 to 60)): In px.
- `middle` (list of number (0 to 100)): The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out.

## ValueChange

How one value is shown on one card, when it differs from what the value says itself.

- `label` (text): Another name.
- `unit` (text): Another unit, as text.
- `times` (number): Multiplied by this first.
- `decimals` (whole number (0 to 4)): —
- `min` (number): —
- `max` (number): —
- `levels` (Levels): When a number is worth a colour.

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
- `set`: Remember. Changes what the widget remembers.
- `do`: Action Command. Sends a command.
- `keys`: MoreKeys. Shows more keys to choose from.

## OpenPage

Opens a page of the screen.

- `page` (Template, needed): Opens this page.

## ShowScreen

Shows another screen.

- `screen` (Template, needed): Shows another screen on this display.

## Remember

Changes what the widget remembers.

- `set` (object of text, number or `true` or `false`, by name, needed): Changes the widget's own memory (my).

## Action Command

Sends a command.

- `do` (ValueName, needed): A command, such as this.restart or media.next. The command itself says whether it has to be held.
- `with` (object of text, number or `true` or `false`, by name): What the command needs to know. Text may hold values in braces.

## MoreKeys

Shows more keys to choose from.

- `keys` (list of Key, needed): Opens more keys to choose from.

## Key

- `title` (Template): The text on the key.
- `icon` (IconName or text): An icon's name, or "{item.kind}" for one that follows a value.
- `tap` (Actions, needed): One action, several that follow each other, or the name of a setting or field that holds them.

## Swipe

What a finger does that swipes across. One that begins here never turns the display's page, also when nothing is said for its way. A tap on a key in it is still a tap.

- `left` (Actions): What a swipe to the left does, as on to the next page.
- `right` (Actions): What a swipe to the right does, as back to the page before.
- `if` (Condition): Only while this holds. Otherwise the swipe is the display's.

## Rule

When a page is shown by itself. The first rule in the list that holds wins.

- `id` (Id, needed): A name: small letters, digits and dashes, at most 48, not starting with a dash.
- `when` (Condition, needed): Something that is true or not.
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
- `icon` (AnyIcon): An icon by name, a picture, or a few letters.
- `colors` (object of FreeColor, by name): Colours for this card, by role.
- `surface` (`theme`, `plain` or `none`): theme as the theme draws it, plain without its lines and ornaments, none without a surface.
- `opacity` (number (0 to 100)): How solid the card is, in per cent, within what the theme allows.
- `backdrop` (CardBackdrop): The picture behind the card. Without picture it is about the widget's own.
- `scale` (number (0.7 to 1.5)): A little larger or smaller than the app would make it.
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
- `name` (text): What the studio calls it.
- `edge` (`left`, `right`, `top` or `bottom`): Which edge. Several on one edge lie beside each other, the first outermost.
- `mode` (`room` or `float`): room (when left out) takes its place off the page, float lies over it.
- `size` (number (16 to 800)): Across the edge, in px.
- `inset` (number (0 to 96)): The space to the edge, in px.
- `swipe` (`true` or `false`): With float: hidden until it's swiped in from its edge.
- `at` (list of whole number (0 to 96)): Instead of an edge: a place on the grid, which it keeps on its pages.
- `pages` (list of Id): Only on these pages. Left out: on all.

## RailItem

One thing in the rail.

- `pages`: RailPages. An object with `pages`.
- `space`: RailSpace. An object with `space`.
- `id`: RailKey. An object with `id`, `key`, `icon` and `tap`.
- `id`: RailWidget. An object with `id` and `widget`.

## RailPages

- `pages` (`true`, needed): All pages, in their own order. A new page gets its item by itself.
- `labels` (`true` or `false`): Shows their names.
- `shape` (`as-is`, `rounded` or `circle`): Of the icon.
- `plate` (`none`, `card` or `contrast`): What lies behind the icon.

## RailSpace

- `space` (`true`, needed): Pushes what follows to the other end.

## RailKey

- `id` (Id, needed): A name: small letters, digits and dashes, at most 48, not starting with a dash.
- `key` (text, needed): The name of the key.
- `icon` (AnyIcon, needed): An icon by name, a picture, or a few letters.
- `labels` (`true` or `false`): Shows its name.
- `tint` (`true` or `false`): Drawn in the theme's colour.
- `tap` (Actions, needed): One action, several that follow each other, or the name of a setting or field that holds them.
- `hold` (Actions): One action, several that follow each other, or the name of a setting or field that holds them.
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

## Island

The Dynamic Island of a screen: a small sign that opens when something happens. It lies over the page unless you reserve room.

- `off` (`true` or `false`): Whether it is off. Left out: false.
- `idle` (`line` or `hidden` or list of `time`, `date`, `values` or `next`): What it shows when nothing happens: line (a line), hidden (nothing at all until something happens), or a list of what to show. Left out: [time].
- `values` (list of IslandValue): With values: which. Left out: none.
- `turn` (number (0 to 60)): Seconds each of them is shown. 0 or left out: side by side.
- `edge` (`top`, `bottom`, `left` or `right`): Which edge it sits on. Left out: top.
- `shape` (`pill` or `notch`): notch sits on the edge, pill floats. Left out: pill.
- `offset` (number (0 to 64)): From the edge, in px, for a pill. Left out: 8.
- `size` (`S`, `M` or `L`): How big it is. Left out: M.
- `scale` (number (0.8 to 1.5)): Finer than size. Left out: 1.
- `reserve` (`true` or `false`): Makes room for it, so nothing lies under it. Left out: false.
- `colors` (`theme` or `black` or IslandColors): As the theme has it, black, or your own. Left out: theme.
- `opacity` (number (30 to 100)): In per cent. Below 100 what's behind it is blurred. Left out: 100.
- `line` (`none`, `thin` or `glow`): The line round it. Left out: none.
- `shadow` (`true` or `false`): Whether it casts a shadow. Left out: true.
- `font` (text): A font of your own. Left out: the theme's.
- `weight` (number (100 to 900)): How heavy the letters are. Left out: 600.
- `seconds` (`true` or `false`): Seconds in the clock. Left out: as everywhere else.
- `clock` (`12` or `24`): The hours of its clock. Left out: as everywhere else.
- `motion` (`lively`, `smooth` or `none`): How it moves. Left out: lively.
- `group` (`true` or `false`): Notices of one kind become one, with a number. Left out: false.
- `close` (number (0 to 600)): Seconds an alert that waits for somebody keeps it open. Then it's a mark. 0 or left out: until a touch.
- `rules` (list of IslandRule): When it shows something by itself, the first that holds first: music, a game, a timer, an agent that waits. Left out: none.

## IslandValue

- `value` (ValueName, needed): The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open.
- `label` (text): Left out: the value's own name.
- `icon` (AnyIcon): Left out: the value's own.
- `levels` (Levels): Left out: the value's own.

## IslandColors

- `back` (FreeColor, needed): A colour the user picks: a role of the theme, or #rrggbb.
- `text` (FreeColor, needed): A colour the user picks: a role of the theme, or #rrggbb.

## IslandRule

- `id` (Id, needed): A name: small letters, digits and dashes, at most 48, not starting with a dash.
- `title` (text, needed): —
- `when` (Condition, needed): Something that is true or not.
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

- `id` (Id, needed): A name: small letters, digits and dashes, at most 48, not starting with a dash.
- `title` (text, needed): Its name, and what it says when there's no text.
- `severity` (`info`, `warning` or `danger`, needed): How serious it is.
- `when` (Condition): What has to hold.
- `notice` (NoticeFilter): Instead of when: a Windows notification.
- `for` (number (0 to 86400)): Seconds it has to hold first. Left out: 0, it comes at once.
- `until` (Condition): Over when this holds. Left out: as soon as when no longer does. Keeps an alert from going on and off round a limit.
- `again` (number (0 to 86400)): Seconds after it's over before it may come back. Left out: 0, it may come back at once.
- `text` (Template): What it says. {alert.value}, {alert.title}, and for a notification {notice.app}, {notice.title} and {notice.text}. Left out: the title.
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

The words: `alert`, `back`, `battery`, `bell`, `bluetooth`, `bolt`, `box`, `calendar`, `camera`, `chart`, `chat`, `check`, `clear`, `clock`, `close`, `cloud`, `coin`, `cpu`, `database`, `disk`, `down`, `download`, `drizzle`, `drop`, `eye`, `fan`, `file`, `fog`, `folder`, `game`, `gear`, `globe`, `gpu`, `headphones`, `headset`, `heart`, `heat`, `home`, `key`, `keyboard`, `laptop`, `light`, `link`, `list`, `lock`, `memory`, `mic`, `monitor`, `moon`, `mouse`, `music`, `mute`, `network`, `news`, `next`, `pause`, `phone`, `picture`, `play`, `plus`, `power`, `prev`, `rain`, `record`, `refresh`, `robot`, `scene`, `search`, `server`, `shield`, `sliders`, `snow`, `speaker`, `star`, `storm`, `sun`, `terminal`, `timer`, `train`, `trophy`, `unlock`, `up`, `upload`, `usb`, `user`, `users`, `video`, `volume`, `weather`, `wifi`, `wind`.

### Id

A name: small letters, digits and dashes, at most 48, not starting with a dash.

### PartName

Something in a package: sidegrid/cpu for what comes with Sidegrid, f3nn3x.proxmox/node for a package's, mine/desk-gauge for your own.

### Picture

A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png. Sidegrid fetches what is at an address and keeps it, so a display never goes there: a PNG, JPEG or WebP, by a public name, and with no value in the address.

### Template

Text with values in braces: "{this.name}", "{item.at:ago}", "{this.used of this.total}".

### ValueName

The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open. A part can be filled in: this.games.{set.league}. When a choice fills in all of it, its option none stands for no value. In a screen, a plugin's value is pkg.publisher.name.connection.path, with your own connection's name; in a package's ready-made screen the connection is *, which stands for the one the app asks for when the screen is added.
