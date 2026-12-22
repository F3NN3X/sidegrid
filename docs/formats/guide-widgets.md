# Making a widget

A widget says which values to show and how they belong together. The theme decides how it looks and the app fits it to the card, so a widget has no colours, no fonts and no sizes in pixels.

## How to work

1. `sidegrid new widget acme.demo` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between.
2. Change `widgets/<name>/widget.json`. A package may hold several widgets, one folder each. Make several small widgets rather than one that fills a page.
3. Run `sidegrid check <folder>` after every change. It reads every file and says what is wrong, where, and how to fix it. Run `sidegrid check <folder> --strict` before you share: it fails on warnings too.
4. Run `sidegrid picture <folder>` and look at `pictures/widget-<name>.png`: the widget in its least and its usual size, in Classic and in the package's own theme, with usual, bad, missing, long and very large values. It also lists what has no room, is cut, is hard to read or isn't drawn. It uses the Microsoft Edge on your PC, without a network, and `--only <name>` draws one of them.
5. Look at the widget in Sidegrid, with your own values. Don't call it done before you have looked.

## A small widget

`widgets/cpu/widget.json` shows one value as a number and a bar, and a second one that may go when there is no room.

```json
{
  "format": 1,
  "title": "Processor",
  "about": "How busy the processor is, and how warm.",
  "icon": "cpu",
  "view": {
    "col": [
      { "heading": "Processor", "icon": "cpu" },
      { "number": "cpu.load", "size": "XXL", "grow": 1 },
      { "bar": "cpu.load" },
      { "stat": "cpu.temp", "label": "Temperature", "drop": 1 }
    ]
  }
}
```

`format`, `title` and `icon` are always needed. `view` is one element, and `col` puts its elements below each other. `cpu.load` is a value of Sidegrid's own.

## A widget with a setting and a list

```json
{
  "format": 1,
  "title": "Temperatures",
  "about": "The warmest sensors of this PC.",
  "icon": "heat",
  "needs": "temps",
  "idle": "No sensors found",
  "settings": [{ "type": "number", "id": "count", "title": "How many", "min": 1, "max": 12, "default": 4 }],
  "view": {
    "col": [
      { "heading": "Temperatures", "note": "{temps:count} sensors", "drop": 2 },
      {
        "repeat": "temps",
        "sort": "-item.temp",
        "limit": "set.count",
        "grow": 1,
        "as": { "row": [{ "text": "{item.name}", "grow": 1 }, { "number": "item.temp" }] }
      }
    ]
  }
}
```

Until `needs` holds, the widget shows `idle` instead. `repeat` draws its `as` once for each item of a list, and inside it `item` is the one being drawn. `set.count` is the setting the user chose.

## Names

- An element that shows a value takes the bare name: `"number": "cpu.load"`.
- In a text a value stands in braces: `"{item.name}"`, `"{temps:count}"`. Write no unit and no rounding yourself: a value is written with its own unit.
- When the name itself comes from a setting or an item, it stands in braces: `"number": "{set.value}"`.
- `this.` is a value of the plugin in the same package, `set.` a setting, `my.` the widget's own memory, `item.` one item of a list. Sidegrid's own values are listed in the reference.

## What makes a good widget

- One thing in front, the rest quieter. Give the number that matters most `XL` or `XXL` and `grow`; if everything is large, nothing is. A `text` with `"style": "label"` is quiet.
- A name and its value stay together. Say a state in words as well, never by colour alone.
- Mark everything the widget can do without with `drop`. The highest number goes first, only what makes room goes, and a part is shown whole or not at all. Try this first: most widgets need no second layout.
- When `drop` is not enough, `pick` chooses another arrangement from `layouts`, for cards below a `width` or `height`. Let it follow settings only, never a value that changes: the layout would jump.
- Lists: `limit` them and say what happens to the rest with `overflow`; give a list or a graph `grow`.
- Say what is missing: `needs`, `idle` and `hint`.
- Give the parts a user may not want an `id` and an `optional` name, so a card can hide them. Never change an `id` after the widget is shared.
- Try it at 2 by 3 cells and at 12 by 12, with nothing to show, and with the longest name you can think of.

## Touch

`tap` and `hold` on an element, and a tint or a backdrop, need `"box": "tile"` on that element: only a tile has a place on the card for a finger or a colour to land. `check` says so when it is missing.

## Common mistakes

- A misspelled value name. `check` suggests the right one.
- Colours, pixels or fonts in a widget. Use `size`, `grow` and `style`; the theme does the rest.
- A `gauge` or `bar` on a value without a top (`max`) has nothing to show against.
- Using `item.` outside `repeat`, `table`, `timeline` and the `details` of a list.
- Using `set.` for a setting the widget does not declare under `settings`.
- A `needs` without an `idle` text: there is then nothing to show while it does not hold.
- Two elements with the same `id` in one arrangement.
- Making everything `XL`, or marking nothing with `drop`: at a small size parts shrink until they can't be read.
- Putting a number and its unit in a text, so it no longer follows the value's unit.
