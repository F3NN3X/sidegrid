<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The screen file

`screens/<name>/screen.json` is a set of pages made for one shape of display, with the widgets on each page and the rules for when a page shows itself.

## An example

```json
{
  "format": 1,
  "title": "Starter",
  "about": "Your PC and what is playing, and a page of its own while a game runs.",
  "size": { "width": 1920, "height": 480 },
  "grid": { "columns": 12, "rows": 6, "gap": 8, "pad": 8 },
  "theme": "sidegrid/classic",
  "template": true,
  "pages": [
    {
      "id": "pc",
      "title": "PC",
      "icon": "home",
      "cards": [
        { "id": "glance", "widget": "sidegrid/glance", "at": [0, 0, 12, 2] },
        { "id": "history", "widget": "sidegrid/history", "at": [0, 2, 6, 4] },
        { "id": "playing", "widget": "sidegrid/now-playing", "at": [6, 2, 6, 4] }
      ]
    },
    {
      "id": "game",
      "title": "Game",
      "icon": "game",
      "cards": [
        { "id": "fps", "widget": "sidegrid/fps", "at": [0, 0, 4, 6] },
        {
          "id": "frametime",
          "widget": "sidegrid/frametime",
          "at": [4, 0, 4, 6],
          "hide": ["rate"]
        },
        { "id": "game", "widget": "sidegrid/game", "at": [8, 0, 4, 6] }
      ]
    }
  ],
  "rules": [{ "id": "game-runs", "when": "game.running", "page": "game" }],
  "pinned": [
    {
      "id": "rail",
      "name": "Pages",
      "edge": "left",
      "mode": "room",
      "size": 80,
      "rail": [{ "pages": true }]
    }
  ],
  "island": {
    "shape": "notch",
    "reserve": true,
    "rules": [
      {
        "id": "ready-timer-done",
        "title": "Time is up",
        "when": { "value": "timer.state", "is": "done" },
        "show": "Time's up",
        "icon": "bell",
        "tap": { "do": "timer.stop" }
      },
      {
        "id": "ready-timer",
        "title": "Timer",
        "when": { "value": "timer.state", "is": ["running", "paused"] },
        "show": "{timer.left}",
        "icon": "timer",
        "open": {
          "row": [
            {
              "col": [
                { "number": "timer.left", "size": "XL" },
                { "bar": "timer.left", "size": "S" }
              ],
              "gap": 4,
              "grow": 1,
              "justify": "center"
            },
            {
              "button": "",
              "icon": "pause",
              "tap": { "do": "timer.pause" },
              "if": { "value": "timer.state", "is": "running" }
            },
            {
              "button": "",
              "icon": "play",
              "tap": { "do": "timer.pause" },
              "if": { "value": "timer.state", "is": "paused" }
            },
            { "button": "", "icon": "close", "tap": { "do": "timer.stop" } }
          ],
          "gap": 10,
          "align": "center"
        }
      },
      {
        "id": "ready-music",
        "title": "Music",
        "when": "media.playing",
        "show": "{media.title}",
        "icon": "music",
        "open": {
          "row": [
            {
              "image": "media.cover",
              "letters": "{media.title}",
              "style": "cover",
              "ratio": "1/1"
            },
            {
              "col": [
                { "text": "{media.title}", "style": "title", "lines": 2 },
                { "text": "{media.artist}", "style": "label", "if": "media.artist" },
                {
                  "bar": "media.position",
                  "size": "S",
                  "do": "media.seek",
                  "if": "media.length"
                }
              ],
              "gap": 4,
              "grow": 1,
              "justify": "center"
            },
            { "button": "", "icon": "pause", "tap": { "do": "media.play" } },
            { "button": "", "icon": "next", "tap": { "do": "media.next" } }
          ],
          "gap": 10,
          "align": "center"
        }
      }
    ]
  }
}
```

From `builtin/screens/starter/screen.json`.

Back to [the index](README.md).

## Screen

screen.json: a set of pages made for one shape of display.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `title` | text | The name people see. | yes |
| `about` | text | What it's for, in a sentence. | no |
| `size` | [ScreenSize](#screensize) | The display it was made for. | yes |
| `grid` | [Grid](#grid) | What the cards are laid out on: columns and rows of the same size. | yes |
| `fit` | `fill` or `keep` | On a display of another shape: fill stretches the cells, keep leaves empty edges. fill when left out. | no |
| `theme` | [ThemeChoice](#themechoice) | A theme, with the palette and options chosen for it. | yes |
| `background` | [ScreenBackground](#screenbackground) | What lies behind the cards, over the theme's own background. | no |
| `cards` | [AllCards](#allcards) | What holds for every card of the screen, unless the card says otherwise. | no |
| `font` | text | A font of your own for all text: a name from your library. | no |
| `template` | `true` or `false` | Offered as a start for new screens. | no |
| `pages` | list of [Page](#page) | The pages, in order. | yes |
| `rules` | list of [Rule](#rule) | Which page is shown by itself, and when. The first that holds wins. | no |
| `pinned` | list of [Pinned](#pinned) | What stays while the pages change. | no |
| `island` | [Island](#island) | The Dynamic Island of a screen: a small sign that opens when something happens. | no |
| `alerts` | list of [Alert](alerts.md#alert) | Only in a package: alerts that go with the screen. Whoever uses it is asked, and then they are among their own. One for this screen alone names it in screens. | no |

## ScreenSize

The display it was made for.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `width` | whole number (100 to 16384) | In px. | yes |
| `height` | whole number (100 to 16384) | In px. | yes |

## Grid

What the cards are laid out on: columns and rows of the same size.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `columns` | whole number (1 to 96) | How many side by side. | yes |
| `rows` | whole number (1 to 96) | How many under each other. | yes |
| `gap` | number (0 to 60) | Between the cards, in px. | no |
| `pad` | number (0 to 200) | Round all of them, in px. | no |

## ThemeChoice

A theme, with the palette and options chosen for it. Changes to a theme are kept apart, so they follow it to every screen.

| Form | What it is |
| --- | --- |
| [PartName](README.md#partname) | Something in a package: sidegrid/cpu for what comes with Sidegrid, f3nn3x.proxmox/node for a package's, mine/desk-gauge for your own. |
| [ThemeWithOptions](#themewithoptions) | An object with `use`. |

## ThemeWithOptions

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `use` | [PartName](README.md#partname) | The theme. | yes |
| `palette` | [Id](README.md#id) | One of its palettes. | no |
| `options` | object of text or number, by name | Its options and their values. | no |

## ScreenBackground

What lies behind the cards, over the theme's own background.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [FreeColor](README.md#freecolor) | One colour. | no |
| `gradient` | [BackgroundGradient](#backgroundgradient) | — | no |
| `picture` | [Picture](README.md#picture) | A picture or a video. A video plays over and over, without sound, while somebody can see it. | no |
| `fit` | `cover` or `contain` | cover fills the display, contain shows all of it. | no |
| `middle` | list of number (0 to 100) | The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out. | no |
| `motion` | `still`, `drift` or `zoom` | How it moves. Stands still when the user wants less movement. | no |
| `speed` | number (0.1 to 2) | Of a video. 1 is as it was made. | no |
| `dim` | number (0 to 100) | How much darker, in per cent. | no |
| `blur` | number (0 to 60) | In px. | no |
| `tint` | [Tint](#tint) | — | no |

## BackgroundGradient

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `from` | [FreeColor](README.md#freecolor) | A colour the user picks: a role of the theme, or #rrggbb. | yes |
| `to` | [FreeColor](README.md#freecolor) | A colour the user picks: a role of the theme, or #rrggbb. | yes |
| `angle` | number (0 to 360) | In degrees. 180 is downwards. | no |

## Tint

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [FreeColor](README.md#freecolor) | A colour the user picks: a role of the theme, or #rrggbb. | yes |
| `by` | number (0 to 100) | How strong, in per cent. | yes |

## AllCards

What holds for every card of the screen, unless the card says otherwise.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `opacity` | number (0 to 100) | How solid all cards are, in per cent, within what the theme allows. | no |

## Page

One page of a screen.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, keys and the rail call it. | yes |
| `title` | text | The name people see. | yes |
| `icon` | [AnyIcon](#anyicon) | An icon by name, a picture, or a few letters. | no |
| `theme` | [ThemeChoice](#themechoice) | Another theme for this page. It also dresses the rail and the island. | no |
| `background` | [ScreenBackground](#screenbackground) | What lies behind the cards, over the theme's own background. | no |
| `rail` | `true` or `false` | false: no item in the rail. A swipe, and next and back, still come to it. | no |
| `badge` | [Condition](conditions-and-actions.md#condition) | A mark on its item in the rail while this holds. | no |
| `pinned` | `true` or `false` | false: the pinned layer isn't shown on this page. | no |
| `cards` | list of [Card](#card) | The widgets on it. | yes |
| `island` | `true` or `false` | false: no island on this page. | no |

## AnyIcon

An icon by name, a picture, or a few letters.

| Form | What it is |
| --- | --- |
| [IconName](README.md#iconname) | The icons that come with Sidegrid. |
| [Picture](README.md#picture) | A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png. |
| [Letters](#letters) | An object with `letters`. |

## Letters

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `letters` | text | — | yes |

## Card

A widget on a page: where it lies, and what was chosen for it.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, alerts and the studio call it. Once on the whole screen. | yes |
| `widget` | [PartName](README.md#partname) | Which widget. | yes |
| `at` | list of whole number (0 to 96) | Column, row, columns, rows. The first column and row are 0. | yes |
| `connection` | text | Which of your connections it shows. Never in a package: the app asks. | no |
| `connections` | `all` or list of text | For a widget that can show several: which, or all. | no |
| `settings` | object | The widget's settings, where they differ from its defaults. | no |
| `layout` | [Id](README.md#id) | One of the widget's arrangements, instead of the one it would pick. | no |
| `title` | text | Another title. Empty for none. | no |
| `icon` | [AnyIcon](#anyicon) | An icon by name, a picture, or a few letters. | no |
| `colors` | object of [FreeColor](README.md#freecolor), by name | Colours for this card, by role. | no |
| `surface` | `theme`, `plain` or `none` | theme as the theme draws it, plain without its lines and ornaments, none without a surface. | no |
| `opacity` | number (0 to 100) | How solid the card is, in per cent, within what the theme allows. | no |
| `backdrop` | [CardBackdrop](#cardbackdrop) | The picture behind the card. Without picture it is about the widget's own. | no |
| `scale` | number (0.7 to 1.5) | A little larger or smaller than the app would make it. | no |
| `values` | object of [ValueChange](elements.md#valuechange), by name | Changes to single values, by name. | no |
| `hide` | list of [Id](README.md#id) | Optional parts that aren't shown, by id. | no |
| `overflow` | `more`, `turn`, `scroll` or `cut` | For lists with more than there's room for. | no |
| `opens` | object of `true` or `false`, by name | The widget's own rules, by id: false switches one off. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does, instead of what the widget says. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |
| `swipe` | [Swipe](widget.md#swipe) | What a swipe across it does, instead of turning the display's page. | no |
| `effects` | `true` or `false` | false: no effects on this card. | no |
| `off` | `true` or `false` | Not shown, but kept. | no |
| `locked` | `true` or `false` | Can't be moved in the studio by accident. | no |

## CardBackdrop

The picture behind the card. Without picture it is about the widget's own.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `picture` | [Picture](README.md#picture) | A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png. | no |
| `dim` | number (0 to 100) | How much of the picture the card covers, in per cent. 80 when left out. | no |
| `blur` | number (0 to 60) | In px. | no |
| `middle` | list of number (0 to 100) | The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out. | no |

## Rule

When a page is shown by itself. The first rule in the list that holds wins.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | A name: small letters, digits and dashes, at most 48, not starting with a dash. | yes |
| `when` | [Condition](conditions-and-actions.md#condition) | Something that is true or not. | yes |
| `page` | [Id](README.md#id) | The page to show. | yes |
| `for` | number (0 to 3600) | Seconds it has to hold first. 3 when left out. | no |
| `off` | `true` or `false` | Kept, but not used. | no |

## Pinned

Something that stays while the pages change: on an edge, or in place on the grid.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, alerts and the studio call it. Once on the whole screen. | yes |
| `widget` | [PartName](README.md#partname) | Which widget. | no |
| `connection` | text | Which of your connections it shows. Never in a package: the app asks. | no |
| `connections` | `all` or list of text | For a widget that can show several: which, or all. | no |
| `settings` | object | The widget's settings, where they differ from its defaults. | no |
| `layout` | [Id](README.md#id) | One of the widget's arrangements, instead of the one it would pick. | no |
| `title` | text | Another title. Empty for none. | no |
| `icon` | [AnyIcon](#anyicon) | An icon by name, a picture, or a few letters. | no |
| `colors` | object of [FreeColor](README.md#freecolor), by name | Colours for this card, by role. | no |
| `surface` | `theme`, `plain` or `none` | theme as the theme draws it, plain without its lines and ornaments, none without a surface. | no |
| `opacity` | number (0 to 100) | How solid the card is, in per cent, within what the theme allows. | no |
| `backdrop` | [CardBackdrop](#cardbackdrop) | The picture behind the card. Without picture it is about the widget's own. | no |
| `scale` | number (0.7 to 1.5) | A little larger or smaller than the app would make it. | no |
| `values` | object of [ValueChange](elements.md#valuechange), by name | Changes to single values, by name. | no |
| `hide` | list of [Id](README.md#id) | Optional parts that aren't shown, by id. | no |
| `overflow` | `more`, `turn`, `scroll` or `cut` | For lists with more than there's room for. | no |
| `opens` | object of `true` or `false`, by name | The widget's own rules, by id: false switches one off. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does, instead of what the widget says. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |
| `effects` | `true` or `false` | false: no effects on this card. | no |
| `off` | `true` or `false` | Not shown, but kept. | no |
| `locked` | `true` or `false` | Can't be moved in the studio by accident. | no |
| `rail` | list of [RailItem](#railitem) | Instead of a widget: the page rail. It runs along its edge, or in place along its longer side. | no |
| `name` | text | What the studio calls it. | no |
| `edge` | `left`, `right`, `top` or `bottom` | Which edge. Several on one edge lie beside each other, the first outermost. | no |
| `mode` | `room` or `float` | room (when left out) takes its place off the page, float lies over it. | no |
| `size` | number (16 to 800) | Across the edge, in px. | no |
| `inset` | number (0 to 96) | The space to the edge, in px. | no |
| `swipe` | `true` or `false` | With float: hidden until it's swiped in from its edge. | no |
| `at` | list of whole number (0 to 96) | Instead of an edge: a place on the grid, which it keeps on its pages. | no |
| `pages` | list of [Id](README.md#id) | Only on these pages. Left out: on all. | no |

## RailItem

One thing in the rail.

| Starts with | Form | What it is |
| --- | --- | --- |
| `pages` | [RailPages](#railpages) | An object with `pages`. |
| `space` | [RailSpace](#railspace) | An object with `space`. |
| `id` | [RailKey](#railkey) | An object with `id`, `key`, `icon` and `tap`. |
| `id` | [RailWidget](#railwidget) | An object with `id` and `widget`. |

## RailPages

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `pages` | `true` | All pages, in their own order. A new page gets its item by itself. | yes |
| `labels` | `true` or `false` | Shows their names. | no |
| `shape` | `as-is`, `rounded` or `circle` | Of the icon. | no |
| `plate` | `none`, `card` or `contrast` | What lies behind the icon. | no |

## RailSpace

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `space` | `true` | Pushes what follows to the other end. | yes |

## RailKey

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | A name: small letters, digits and dashes, at most 48, not starting with a dash. | yes |
| `key` | text | The name of the key. | yes |
| `icon` | [AnyIcon](#anyicon) | An icon by name, a picture, or a few letters. | yes |
| `labels` | `true` or `false` | Shows its name. | no |
| `tint` | `true` or `false` | Drawn in the theme's colour. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | One action, several that follow each other, or the name of a setting or field that holds them. | yes |
| `hold` | [Actions](conditions-and-actions.md#actions) | One action, several that follow each other, or the name of a setting or field that holds them. | no |
| `badge` | [Condition](conditions-and-actions.md#condition) | A mark on it while this holds. | no |
| `shape` | `as-is`, `rounded` or `circle` | Of the icon. | no |
| `plate` | `none`, `card` or `contrast` | What lies behind the icon. | no |

## RailWidget

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, alerts and the studio call this card. | yes |
| `widget` | [PartName](README.md#partname) | Which widget. | yes |
| `connection` | text | Which of your connections it shows. Never in a package: the app asks. | no |
| `connections` | `all` or list of text | For a widget that can show several: which, or all. | no |
| `settings` | object | The widget's settings, where they differ from its defaults. | no |
| `layout` | [Id](README.md#id) | One of the widget's arrangements, instead of the one it would pick. | no |
| `hide` | list of [Id](README.md#id) | Optional parts that aren't shown, by id. | no |
| `values` | object of [ValueChange](elements.md#valuechange), by name | Changes to single values, by name. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does, instead of what the widget says. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |
| `colors` | object of [FreeColor](README.md#freecolor), by name | Colours for this card, by role. | no |

## Island

The Dynamic Island of a screen: a small sign that opens when something happens. It lies over the page unless you reserve room.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `off` | `true` or `false` | Whether it is off. Left out: false. | no |
| `idle` | `line` or `hidden` or list of `time`, `date`, `values` or `next` | What it shows when nothing happens: line (a line), hidden (nothing at all until something happens), or a list of what to show. Left out: [time]. | no |
| `values` | list of [IslandValue](#islandvalue) | With values: which. Left out: none. | no |
| `turn` | number (0 to 60) | Seconds each of them is shown. 0 or left out: side by side. | no |
| `edge` | `top`, `bottom`, `left` or `right` | Which edge it sits on. Left out: top. | no |
| `shape` | `pill` or `notch` | notch sits on the edge, pill floats. Left out: pill. | no |
| `offset` | number (0 to 64) | From the edge, in px, for a pill. Left out: 8. | no |
| `size` | `S`, `M` or `L` | How big it is. Left out: M. | no |
| `scale` | number (0.8 to 1.5) | Finer than size. Left out: 1. | no |
| `reserve` | `true` or `false` | Makes room for it, so nothing lies under it. Left out: false. | no |
| `colors` | `theme` or `black` or [IslandColors](#islandcolors) | As the theme has it, black, or your own. Left out: theme. | no |
| `opacity` | number (30 to 100) | In per cent. Below 100 what's behind it is blurred. Left out: 100. | no |
| `line` | `none`, `thin` or `glow` | The line round it. Left out: none. | no |
| `shadow` | `true` or `false` | Whether it casts a shadow. Left out: true. | no |
| `font` | text | A font of your own. Left out: the theme's. | no |
| `weight` | number (100 to 900) | How heavy the letters are. Left out: 600. | no |
| `seconds` | `true` or `false` | Seconds in the clock. Left out: as everywhere else. | no |
| `clock` | `12` or `24` | The hours of its clock. Left out: as everywhere else. | no |
| `motion` | `lively`, `smooth` or `none` | How it moves. Left out: lively. | no |
| `group` | `true` or `false` | Notices of one kind become one, with a number. Left out: false. | no |
| `close` | number (0 to 600) | Seconds an alert that waits for somebody keeps it open. Then it's a mark. 0 or left out: until a touch. | no |
| `rules` | list of [IslandRule](#islandrule) | When it shows something by itself, the first that holds first: music, a game, a timer, an agent that waits. Left out: none. | no |

## IslandValue

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `value` | [ValueName](README.md#valuename) | The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open. | yes |
| `label` | text | Left out: the value's own name. | no |
| `icon` | [AnyIcon](#anyicon) | Left out: the value's own. | no |
| `levels` | [Levels](values.md#levels) | Left out: the value's own. | no |

## IslandColors

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `back` | [FreeColor](README.md#freecolor) | A colour the user picks: a role of the theme, or #rrggbb. | yes |
| `text` | [FreeColor](README.md#freecolor) | A colour the user picks: a role of the theme, or #rrggbb. | yes |

## IslandRule

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | A name: small letters, digits and dashes, at most 48, not starting with a dash. | yes |
| `title` | text | — | yes |
| `when` | [Condition](conditions-and-actions.md#condition) | Something that is true or not. | yes |
| `for` | number (0 to 3600) | Seconds it has to hold first. Left out: 0. | no |
| `seconds` | number (1 to 600) | How long it shows, then it's gone, also when it still holds. Needed with "changes", which is true for a moment only. | no |
| `show` | [Template](README.md#template) | What it says. | yes |
| `icon` | [AnyIcon](#anyicon) | Left out: none. | no |
| `open` | [Element](elements.md#element) | What it looks like when it's open. Left out: it does not open. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a tap does. Left out: nothing. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What a hold does. Left out: nothing. | no |
| `off` | `true` or `false` | Whether it is off. Left out: false. | no |

## NoticeFilter

Instead of when: a Windows notification.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `apps` | list of text | Only from these programs. Left out: all that are allowed. | no |
| `without` | list of text | Never from these. Left out: none are left out. | no |
| `has` | text | The title or the text contains this. Left out: any. | no |

## AlertPage

The page the displays go to when it comes. Left out: the displays stay where they are.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `page` | [Id](README.md#id) | The page to open. | yes |
| `screen` | [PartName](README.md#partname) | Another screen, shown on the display for this. Left out: the page of the screen a display shows, where that has one. | no |
| `back` | `true` or `false` | Goes back to where the display was once the alert is over or somebody has seen it. | no |
