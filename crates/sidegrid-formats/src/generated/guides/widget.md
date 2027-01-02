<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Making a widget

A widget says which values to show and how they belong together. The theme decides how it looks and the app fits it to the card, so a widget has no colours, no fonts and no sizes in pixels: use `size`, `grow` and `style`.

## How to work

1. `sidegrid new widget acme.demo` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between. Run it where the folder is to lie, and not inside another package. In it is `AGENTS.md`: this guide with everything a widget may hold.
2. Change `widgets/<name>/widget.json`. A package may hold several widgets, one folder each. To add one, also to a package with a plugin, make `widgets/<name>/widget.json` by hand. Make several small widgets rather than one that fills a page.
3. Run `sidegrid check <folder>` after every change. It reads every file and says what is wrong, where, and how to fix it. Run `sidegrid check <folder> --strict` before you share: it fails on warnings too.
4. Run `sidegrid picture <folder>` and look at `pictures/widget-<name>.png`: the widget in its least and its usual size, in Classic and in the package's own theme, with usual, bad, missing, long and very large values. It also lists what has no room, is cut, is hard to read or isn't drawn. It uses Microsoft Edge without a network. `--only <name>` draws one of them. Each `--in <theme folder>` adds a theme and draws every preset in it and in Classic: one picture for each widget and theme, and all that was found in `pictures/list.txt`. To watch it while you write, run `sidegrid preview <folder>` and open the address it prints: it draws the same whenever you save a file, and says there what `check` finds and what goes wrong in a script. Nobody else can open it. While there is an error it keeps showing the last drawing without one.
5. Look at the widget in Sidegrid, with your own values. It isn't done before that.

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
- In a text a value stands in braces: `"{item.name}"`, `"{temps:count}"`, and `"{media.position:left}"` for what is left to its top. Write no unit and no rounding yourself: a value is written with its own unit.
- The icon of a `symbol` can come from a value too: `"symbol": "{item.icon}"`. The value then has to be the name of one of the icons in the reference. For two or three states, use a symbol with `if` for each.
- When the name itself comes from a setting or an item, it stands in braces: `"number": "{set.value}"`.
- `this.` is a value of the plugin in the same package, `set.` a setting, `my.` the widget's own memory, `item.` one item of a list. Sidegrid's own values are listed in the reference.
- In a row of a setting of type list, a text that the user left blank is `""`, and a field that was never saved has its `default`. Only a number that follows a value (`of`) can be missing.
- Sidegrid removes `games.start`, `scenes.run` and what begins with `twitch.` from a package: a scene can do anything its user can, and the Twitch buttons act before the audience of the user's channel. Not even `sidegrid/twitch-buttons` does anything on the screen of a package: the user makes a copy of the screen, and enters titles and channels there. To let people start games, put `sidegrid/games` or `sidegrid/one-game` on the screen. `programs.start` starts only what the user allowed and chose.
- Values and commands that begin with `discord.` are of the user's calls, and those with `streamerbot.` say what a streamer has planned. `check` refuses them in a package. Put `sidegrid/call` or `sidegrid/streamer-bot` on the screen instead.
- Values and commands that begin with `spotify.` can't be read by name anywhere, also not in the user's own widgets, buttons, rules and scenes: Spotify allows them only in a widget that is made for it. `check` refuses them in a package. Put `sidegrid/music-spotify` on the screen instead.

## What makes a good widget

- One thing in front, the rest quieter. Give the number that matters most `XL` or `XXL` and `grow`; if everything is large, nothing is. A `text` with `"style": "label"` is quiet.
- A name and its value stay together. Say a state in words as well, never by colour alone. What only went up or down is `up` or `down`: `warning` and `danger` alarm the whole card. When they are only about its rows, such as a friend who is busy, `"alarms": false` on the widget leaves the card as it is.
- Mark everything the widget can do without with `drop`. The highest number goes first, only what makes room goes, and a part is shown whole or not at all. Without it parts shrink until they can't be read. Most widgets need no second layout.
- When `drop` is not enough, `pick` chooses another arrangement from `layouts`, for cards below a `width` or `height`. With `"rail": "across"` or `"down"` it is only for a rail that lies or stands. Let it follow settings only, never a value that changes: the layout would jump.
- Lists: `limit` them and say what happens to the rest with `overflow`; give a list or a graph `grow`.
- In a long list that scrolls, give a picture `"waits": true` and a `size`, or a `ratio` with `across`. It is then loaded shortly before it is scrolled into view, and nothing jumps when it comes. The package then needs the version of Sidegrid that `check` names; for a script nobody can check that, so write it yourself.
- Say what is missing: `needs`, `idle` and `hint`.
- Say nothing about smooth graphs and gauges: the card, the display and the theme choose that.
- With a cover or a banner behind it all, give its `backdrop` a `dim`: Sidegrid then covers as much of the picture as the text needs. Let `dim` and `blur` name settings, such as `set.blur`, and give those settings the same `group`.
- Give the parts a user may not want an `id` and an `optional` name, so a card can hide them. Never change an `id` after the widget is shared.
- Try it at 2 by 3 cells and at 12 by 12, with nothing to show, and with the longest name you can think of.

## A widget with a script

Most widgets need none. A script is for what the elements can't say, such as sharing out an area or putting two lists together. The file then has `script`, `reads` and, when the script draws, `draws` instead of a `view`:

```json
{
  "format": 1,
  "title": "Memory map",
  "about": "The programs that take the most memory, each as large as what it takes.",
  "icon": "memory",
  "size": { "min": { "width": 200, "height": 140 }, "usual": { "width": 420, "height": 260 } },
  "needs": "programs",
  "idle": "No programs are known",
  "settings": [{ "type": "number", "id": "count", "title": "How many", "min": 1, "max": 30, "default": 12 }],
  "my": { "picked": "" },
  "script": "view.js",
  "reads": ["programs"],
  "draws": ["map"]
}
```

`view.js` beside it gives the view, made of the same elements, and the drawings:

```js
const largest = (w) =>
  (w.get("programs") ?? [])
    .filter((one) => one.memory > 0 && keyOf(one))
    .sort((a, b) => b.memory - a.memory)
    .slice(0, w.set.count);

// One row of a list, as a text names it: {programs.web-browser.memory}. A name is a value too, and could have braces in it.
const keyOf = ({ name }) =>
  name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
const said = (one, field) => `{programs.${keyOf(one)}.${field}}`;

export function view(w) {
  const picked = largest(w).find((one) => keyOf(one) === w.my.picked);
  const note = picked ? `${said(picked, "name")} ${said(picked, "memory")}` : "{programs:count} programs";
  return {
    col: [
      { heading: "Memory map", icon: "memory", note, drop: 1 },
      { draw: "map", grow: 1 },
    ],
  };
}

// Cuts a box in two again and again, always across its longer side.
function share(list, x, y, w, h) {
  if (list.length < 2) return list.map((one) => ({ one, x, y, w, h }));
  const all = list.reduce((sum, one) => sum + one.memory, 0);
  let [count, first] = [1, list[0].memory];
  while (count < list.length - 1 && first + list[count].memory / 2 < all / 2) first += list[count++].memory;
  const [part, a, b] = [first / all, list.slice(0, count), list.slice(count)];
  return w > h
    ? [...share(a, x, y, w * part, h), ...share(b, x + w * part, y, w * (1 - part), h)]
    : [...share(a, x, y, w, h * part), ...share(b, x, y + h * part, w, h * (1 - part))];
}

export const draw = {
  map(g, box, w) {
    return share(largest(w), 0, 0, box.w, box.h).map(({ one, x, y, w: wide, h: high }) => {
      const at = { x: x + 2, y: y + 2, w: Math.max(wide - 4, 0), h: Math.max(high - 4, 0) };
      const busy = (at.h * Math.min(one.cpu ?? 0, 100)) / 100;
      g.rect(at.x, at.y, at.w, at.h, { fill: "track", round: 4 });
      g.rect(at.x, at.y + at.h - busy, at.w, busy, { fill: "lit", alpha: 0.2, round: 4 });
      if (keyOf(one) === w.my.picked) g.rect(at.x, at.y, at.w, at.h, { stroke: "accent", width: 2, round: 4 });
      const texts = [{ text: said(one, "name") }, { text: said(one, "memory"), style: "label" }].slice(0, at.h < 44 ? 1 : 2);
      const view = at.w < 64 || at.h < 24 ? null : { col: texts, gap: 0, justify: "center", align: "center" };
      return { ...at, on: "track", view, tap: { remember: { picked: keyOf(one) } } };
    });
  },
};
```

- `w.get("programs")` gives a value that is listed in `reads`, or `null` when nobody knows it. `w.set` has the settings, `w.my` the memory, `w.width` and `w.height` the size of the card in px. There is nothing else: no page, no internet, no clock, no storage. It keeps nothing: what should last goes in `my`.
- It runs when something it reads changes, at most once a frame. It has 20 ms, and one that takes long runs less often.
- Its answer is held to the same rules as a `view` in a file. It may name what is in `reads`, its own `set.` and `my.`, and the commands and screens that an action in `widget.json` has, such as the `default` of a setting of type action. It can't show a web page.
- A `web` element shows only `https` pages, or those the user listed for their own network. Write the host out, as in `https://example.com/?city={set.city}`: with a setting in or before the host, the package is said to show any web page; when one empty setting of type text is the whole address, pages that the user chooses. Only settings that the user types or chooses can be in it, no values. What a setting puts in an address is sent to that site, so never ask for something private there.
- Name what comes from a value, `{programs.web-browser.name}`, and don't paste it into a text: a window or a song can have braces in its title, which would be read as a value's name.
- Another text, another word in `state` or another size of a place is only written. Any other change builds the card again, so keep the shape the same: give `"state": "ok"` instead of leaving it out.
- A drawing gets `g` with `rect(x, y, w, h, o)`, `circle(x, y, r, o)`, `ellipse(x, y, rx, ry, o)`, `path([x, y, x, y], o)` and `curve([x, y, x, y], o)`, and the size of its box. `o` has `fill`, `stroke`, `width`, `alpha`, `round`, `glow`, `dash`, `turn` and `close`. Colours are roles only: `track`, `lit`, `warning`, `accent/40`. It is drawn again when its values, its size or the theme change.
- A drawing has no text. It gives back places, at most 80: `x`, `y`, `w`, `h`, a `view`, a `tap`, a `hold`, and `on`, the colour it has drawn there, so that a text can be read on it.
- What goes wrong is said on the card.

## Touch

`tap` and `hold` on an element, and a backdrop, need `"box": "tile"` on that element: only a tile has a place on the card for a finger or a picture to land. `check` says so when it is missing. A `tint` on a tile colours its surface too; without a box only what is in it takes the colour.

A button is a tile already.

## Details

A list can open one of its items in the place of the whole card. The tile of an item remembers which one was touched, and `details` shows it as long as that is an item of the list:

```json
{
  "format": 1,
  "title": "Drives",
  "icon": "disk",
  "needs": "drives",
  "idle": "No drives",
  "my": { "open": "" },
  "view": {
    "repeat": "drives",
    "as": {
      "row": [{ "text": "{item.name}", "grow": 1 }, { "number": "item.load" }],
      "box": "tile",
      "tap": { "remember": { "open": "{item.name}" } }
    }
  },
  "details": {
    "open": "my.open",
    "from": "drives",
    "title": "{item.name}",
    "view": { "col": [{ "bar": "item.load" }, { "stat": "item.temp", "label": "Temperature" }], "gap": 8 }
  }
}
```

- `my.open` holds the field that the list has as its `key`, which is `name` here. Of a list in your own `plugin.json` you say it yourself, and the lists of Sidegrid say it in the reference.
- Sidegrid draws the title with a key that closes it, and `item.` in the view is the open item.
- On a rail there is no room to touch one item. A touch anywhere on the widget opens its details over the page there, at the first item, unless the rail says what a touch does. So let the details of such a widget show all of them: `repeat` works in there as well.
- `sidegrid picture` draws the details of the first item, too.

## Common mistakes

- A misspelled value name. `check` suggests the right one.
- A `gauge` or `bar` on a value without a top (`max`) has nothing to show against.
- Using `item.` outside `repeat`, `table`, `timeline` and the `details` of a list.
- Using `set.` for a setting the widget does not declare under `settings`.
- A `needs` without an `idle` text: there is then nothing to show while it does not hold.
- Two elements with the same `id` in one arrangement.

# Reference

Everything a file of this kind may hold. Each thing is described once and linked where it is used.

## Widget

widget.json: which values to show and how they belong together. No colours, no sizes in pixels.

- `format` (`1`, needed): The version of the format.
- `savedBy` (SavedBy): The version of Sidegrid that saved it. Sidegrid writes it.
- `title` (text, needed): The name people see.
- `about` (text): What it shows, in a sentence.
- `icon` (IconName, needed): Its icon in the studio and in front of the title.
- `size` (WidgetSize): How large a card with it is.
- `needs` (Condition): Until this holds, the widget shows its idle text.
- `idle` (Template): What to say when there's nothing to show.
- `hint` (Template): What to do about it.
- `source` (text): A source of Sidegrid's own that can have several places, such as weather. Its values are then read as this. A copy of a package's widget has its package here: pkg.f3nn3x.proxmox.
- `several` (`true` or `false`): The card can show several connections at once. Lists are joined.
- `backdrop` (Backdrop or list of Backdrop): A picture from the data, behind the whole widget. Of a list, the first whose if holds counts.
- `sky` (Sky): A sky that follows the weather, behind it all.
- `alarms` (`true` or `false`): With false, what its values mean never colours the whole card. true when left out.
- `shape` (`capsule` or `flush` or text): How its card is shaped, or a choice setting that says so. capsule: with round ends, in every theme. flush: it reaches the edge of the screen beside it, with square corners there. Another word: as the theme has it.
- `settings` (list of Setting): What the user can choose.
- `presets` (list of Preset): Ready-made choices of settings.
- `my` (object of text, number or `true` or `false`, by name): The widget's own memory, with what it starts as. Read it as my. and its name.
- `decides` (object of Decision, by name): What the widget works out by itself and remembers, by its name in my.
- `counts` (object of Count, by name): Counts over lists, each a number by its name in my: with ok here, {my.ok} is how many. Don't declare them in my. A count is empty while its list isn't known.
- `rest` (number (5 to 3600)): Seconds without a touch before my goes back to the start.
- `view` (Element): What the widget shows.
- `layouts` (object of Element, by name): Other arrangements, by name. pick chooses them, or the card.
- `pick` (list of Pick): Which arrangement to use. The first that fits counts, otherwise view.
- `details` (Details): More about one item of a list. The app decides whether it opens in the card or over the page.
- `script` (`view.js`): The view comes from this script instead.
- `reads` (list of ValueName): With a script: every value it reads.
- `draws` (list of Id): With a script: the drawings it makes, for the element draw.

## WidgetSize

How large a card with this widget is, in px, edges included.

- `min` (object): The least width and height it is made for. A smaller card shows it as long as it can still be read, and then says that it is too small.
- `usual` (object): The width and height it looks its best in.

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

## Backdrop

A picture from the data, behind the content. The app keeps the text on it readable.

- `image` (ValueName, needed): The value with the picture.
- `if` (Condition): Only while this holds.
- `drift` (SwitchOrName or Condition): Moves slowly, or a switch or a condition for that. Stands still when the user wants less movement.
- `dim` (number (0 to 100) or ValueName): How much of the picture the card covers, in per cent, or a value with that. With it Sidegrid looks at the picture, and covers more of it where the text couldn't be read. 80 when left out.
- `blur` (number (0 to 60) or ValueName): How much it is blurred, in px, or a value with that. 0 when left out.
- `color` (number (0 to 200) or ValueName): How strong its colours are, in per cent, or a value with that: 0 is grey. 100 when left out.
- `middle` (number (0 to 100) or ValueName): Which part stays in view where it is cut off, in per cent, or a value with that: 0 is its top or its left, 100 its bottom or its right. 50 when left out.
- `wash` (`true` or `false`): Only its colours, as a soft wash without any shape. Then blur and middle do nothing.

## Sky

A sky that moves and follows the weather. The text on it stays readable, and it stands still with less movement. The user's own picture replaces it.

- `kind` (ValueName, needed): The kind of weather, in the words of weather.kind. Without it nothing is drawn.
- `if` (Condition): Only while this holds.
- `show` (`clear`, `cloud`, `rain`, `snow`, `hail`, `storm` or `fog` or ValueName): This instead of the weather, to try it out.
- `sun` (list of ValueName): Sunrise and sunset, for the night where kind doesn't say it.
- `stays` (ValueName): Whether the sun stays up or down all day, for the days without sunrise and sunset: up or down. Another word: as sun has it.
- `wind` (ValueName): The speed of the wind, in m/s.
- `from` (ValueName): Where the wind comes from, in degrees.
- `blows` (`none`, `left` or `right` or ValueName): Where it blows to, instead of the weather's wind.
- `strength` (number (25 to 150) or ValueName): In per cent. Above 100 is more rain, snow and stars, but no thicker clouds.
- `speed` (number (25 to 200) or ValueName): In per cent.
- `lightning` (SwitchOrName): A soft light in a storm now and then. true when left out.
- `clouds` (SwitchOrName): Clouds and fog. true when left out.

## Setting

Something the user can choose for a widget. Read it as set. and its id.

- `type: switch`: SwitchSetting. On or off.
- `type: number`: NumberSetting. A number.
- `type: choice`: ChoiceSetting. One of several, or several with many.
- `type: text`: TextSetting. Text.
- `type: time`: TimeSetting. A date and a time.
- `type: value`: ValueSetting. A value the user picks.
- `type: values`: ValuesSetting. Several values the user picks.
- `type: icon`: IconSetting. An icon.
- `type: picture`: PictureSetting. A picture of the user's own.
- `type: action`: ActionSetting. What a touch does.
- `type: list`: ListSetting. A list the user fills in, such as keys.

Every one of them also has:

- `id` (Id, needed): What stands after set. where it is read. Never change it once it is shared.
- `title` (text, needed): The name people see.
- `hint` (text): A sentence more.
- `if` (Condition): Only shown while this holds.
- `group` (text): The heading it stands under in Edit, with all others that have the same.

## SwitchSetting

On or off.

- `type` (`switch`, needed): Which kind of setting.
- `default` (`true` or `false`, needed): Whether it is on until somebody changes it.

It also has the fields every form of Setting has.

## NumberSetting

A number.

- `type` (`number`, needed): Which kind of setting.
- `default` (number, needed): What it is until somebody changes it.
- `min` (number): The lowest it can be.
- `max` (number): The highest it can be.
- `step` (number): How far one press goes.
- `unit` (Unit): Shown after the number.
- `of` (Id): Only for a field of a list: the field beside it that is a value. The number is then typed and written in the unit that value is read in, such as GB or °F, and is kept in the value's own unit, such as B or °C. A new item starts without it, whatever default says.
- `more` (`true` or `false`): Folded away under More settings. Left out: false.

It also has the fields every form of Setting has.

## ChoiceSetting

One of several, or several with many. Either written here, or taken from a list.

- `type` (`choice`, needed): Which kind of setting.
- `default` (text or number or list of text or number, needed): What is chosen until somebody changes it.
- `options` (list of SettingOption): What there is to choose from.
- `from` (ValueName): A list to choose from, such as the graphics cards.
- `auto` (`true` or `false` or ValueName): Adds Auto, which lets Sidegrid choose. With true its value is "auto". With from it can name a value that holds the key of a row, such as gpu.id: Auto is then that row, and so is a chosen row that is gone. The setting then reads as that row's key, never as "auto".
- `stays` (`true` or `false`): A chosen row that is gone stays chosen, for a choice whose auto names a value: nothing is read for it then, and set.\<id>.auto is false. Without this it is Auto.
- `many` (`true` or `false`): Several may be chosen.
- `most` (whole number (1 to 100)): With many: no more than so many can be chosen.
- `says` (ValueName): A value with a text that is shown under what there is to choose from, such as what is missing there. Only who chooses reads it.

It also has the fields every form of Setting has.

## SettingOption

- `value` (text or number, needed): What the setting is when this is chosen.
- `title` (text, needed): The name people see.

## TextSetting

Text.

- `type` (`text`, needed): Which kind of setting.
- `default` (text, needed): What it says until somebody changes it.
- `max` (whole number (1 to 2000)): At most this many letters.

It also has the fields every form of Setting has.

## TimeSetting

A date and a time.

- `type` (`time`, needed): Which kind of setting.
- `default` (text, needed): Such as 2027-01-01T00:00, in this PC's time, or empty.

It also has the fields every form of Setting has.

## ValueSetting

A value the user picks.

- `type` (`value`, needed): Which kind of setting.
- `default` (text, needed): A value's name, or empty.
- `only` (list of `number`, `text`, `word`, `bool`, `time`, `list`, `series`, `picture`, `video`, `color` or `meter`): Only values of these types.

It also has the fields every form of Setting has.

## ValuesSetting

Several values the user picks.

- `type` (`values`, needed): Which kind of setting.
- `default` (list of ValueName, needed): Which values are there until somebody changes them.
- `max` (whole number (1 to 60)): At most this many.

It also has the fields every form of Setting has.

## IconSetting

An icon.

- `type` (`icon`, needed): Which kind of setting.
- `default` (IconName or `""`, needed): The icon until somebody changes it. "" is none.

It also has the fields every form of Setting has.

## PictureSetting

A picture of the user's own.

- `type` (`picture`, needed): Which kind of setting.

It also has the fields every form of Setting has.

## ActionSetting

What a touch does.

- `type` (`action`, needed): Which kind of setting.
- `default` (Actions): What it does until somebody changes it.

It also has the fields every form of Setting has.

## ListSetting

A list the user fills in, such as keys.

- `type` (`list`, needed): Which kind of setting.
- `fields` (list of ListField, needed): What each item has.
- `max` (whole number (1 to 100)): At most this many.
- `key` (Id): The field that names an item. One of them is then read by it: set.icons.{item.id}.icon.
- `default` (list of object, needed): The items until somebody changes them.

It also has the fields every form of Setting has.

## ListField

What each item of a list setting has.

- `type: switch`: SwitchSetting. On or off.
- `type: number`: NumberSetting. A number.
- `type: choice`: ChoiceSetting. One of several, or several with many.
- `type: text`: TextSetting. Text.
- `type: time`: TimeSetting. A date and a time.
- `type: value`: ValueSetting. A value the user picks.
- `type: values`: ValuesSetting. Several values the user picks.
- `type: icon`: IconSetting. An icon.
- `type: picture`: PictureSetting. A picture of the user's own.
- `type: action`: ActionSetting. What a touch does.

## Preset

A name for a set of settings.

- `id` (Id, needed): What the studio calls it. Never change it once it is shared.
- `title` (text, needed): The name people see.
- `settings` (object, needed): Settings and their values.

## Decision

One word out of several.

- `first` (list of DecisionWord, needed): The word of the first one that holds counts. With none it is what my starts with.
- `lasts` (number (0 to 60) or ValueName): Another word counts only once it has been the one for so many seconds. 0 when left out.

## DecisionWord

A word, and when it is the one.

- `if` (Condition): Left out: always.
- `say` (Id, needed): The word.

## Count

How many items of a list something is true of.

- `of` (ValueName, needed): The list.
- `where` (Condition): Only the items this holds for. item is the one being looked at.
- `value` (ValueName): A value of each item, such as item.load. Items whose value nobody knows, or whose value is old, aren't counted, and while that is all of them there is no count.
- `means` (StateWord or list of StateWord): Only the items whose value means this, or one of these: by its own levels or states, as it is coloured. A number with levels that has reached neither warning nor danger is ok. What nothing judges, such as a number without levels, means none of these.
- `well` (Template): For a word, or on and off: the word that is well. Then it means ok when it is that, and danger when it isn't, as with blocks. While it is empty this does nothing.

## Element

One building block of a widget. Its first word says which.

- `col`: Col. Elements below each other.
- `row`: Row. Elements side by side.
- `heading`: Heading. The title line of a widget.
- `text`: Text. A line of text.
- `number`: Number. A value with its unit.
- `stat`: Stat. A value with its name on the same line.
- `symbol`: Symbol. An icon by itself.
- `lamp`: Lamp. A light for a state.
- `gauge`: Gauge. The theme's gauge.
- `rings`: Rings. Up to four values as rings inside each other, the first outermost.
- `bar`: Bar. How full something is.
- `range`: Range. A stretch on a common scale, such as a day's lowest and highest temperature.
- `meter`: Meter. How loud something is, left and right, live.
- `spectrum`: Spectrum. Sound by pitch, live, in the theme's own style.
- `trend`: Trend. A graph of values that keep their history.
- `chart`: Chart. A graph of a list with times, such as a forecast or a price.
- `heat`: Heat. A field of colour, one for each item of a list, such as days or cores.
- `blocks`: Blocks. A value's past as blocks, each in the colour of its level.
- `share`: Share. How a whole is shared out over a list.
- `swatch`: Swatch. A dot in the colour share uses for an item, or in a colour from the data.
- `repeat`: Repeat. The same element for each item of a list.
- `table`: Table. Rows that line up.
- `timeline`: Timeline. Things that last, on a time scale with a line for now.
- `clock`: Clock. A clock face with hands.
- `compass`: Compass. A compass.
- `sunpath`: Sunpath. The path of the sun, and where it is now.
- `image`: Image. A picture.
- `video`: Video. A camera or a clip that a value of a plugin names: MP4, WebM, or a stream of pictures (MJPEG).
- `art`: Art. The theme's picture of the weather.
- `web`: Web. A web page in a closed frame.
- `button`: Button. A key for touch.
- `fader`: Fader. A slider that sends a command.
- `toggle`: Toggle. A switch that sends a command.
- `divider`: Divider. A thin line between two elements.
- `draw`: Draw. Something the widget's script draws.
- `piece`: PieceElement. A shared part of your own, by its name.

## Col

Elements below each other.

It starts with the word `col`.

- `col` (list of Element, needed): The elements, from the top.
- `swipe` (Swipe): What a swipe across it does, instead of turning the display's page.

It also takes everything in ElementCommon, ElementState, ElementBox and ElementTouch.

## ElementCommon

What every element may have.

- `id` (Id): A name of its own, so a card can remember something about it. Never change it once it's shared.
- `optional` (text): What this part is called. Then it can be hidden on a card. Needs an id.
- `grow` (number (0 to 20)): Its share of the room that is left.
- `if` (Condition): Shown only while this holds.
- `drop` (whole number (1 to 20)): May go when there's no room. The highest number goes first, and only what makes room goes.

## ElementState

What an element means, for its colour.

- `state` (StateWord, ValueName or object of Condition, by name): What it means right now: a word, a value that holds one, or a condition per word.

## ElementBox

What an element that holds others may have.

- `gap` (number (0 to 40)): The space between them.
- `align` (`start`, `center` or `end`): Across the direction they lie in.
- `justify` (`start`, `center`, `end` or `between`): Along the direction they lie in.
- `box` (`tile` or `plain` or ValueName): A surface of its own. plain shows it only while it has a state, such as today in a month. A value that holds another word than these is no surface.
- `tile` (TileLook): How its tile differs from those of the theme. It needs a box.
- `tint` (ValueName): A colour from the data for the tile, such as a team's, or, from a setting, a number from 1 to 6 for one of the theme's six. Without a box what is in it takes the colour, and nothing is behind it.
- `backdrop` (Backdrop): A picture from the data, behind what is in it.

## TileLook

How a tile differs from the theme's. What is left out, or a value that holds another word, is as the theme has it.

- `frame` (`none`, `thin` or `thick` or ValueName): The line round it, and the room inside that. With none a picture reaches to its edge.
- `corners` (number (0 to 60), `pill` or ValueName): In px, or pill for as round as they can be. A picture on it has them too.
- `gloss` (`soft` or `strong` or ValueName): A shine over it and what is on it.
- `press` (`dip`, `glow` or `none` or ValueName): What a touch looks like: it gets smaller (dip), lights up in the accent (glow), or nothing.

## ElementTouch

What a finger does. What can be touched needs "box": "tile".

- `tap` (Actions): What a touch does.
- `hold` (Actions): What holding a finger on it does.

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

## Row

Elements side by side.

It starts with the word `row`.

- `row` (list of Element, needed): The elements, from the left.
- `swipe` (Swipe): What a swipe across it does, instead of turning the display's page.

It also takes everything in ElementCommon, ElementState, ElementBox and ElementTouch.

## Heading

The title line of a widget.

It starts with the word `heading`.

- `heading` (Template, needed): The title.
- `icon` (IconName or text): The icon in front of it.
- `note` (Template): Small, at the end of the line.

It also takes everything in ElementCommon and ElementState.

## Text

A line of text.

It starts with the word `text`.

- `text` (Template, needed): The text.
- `style` (`text`, `title`, `label` or `chip`): What kind of text it is. A label is quieter, a chip has a surface.
- `tint` (ValueName): A value with a colour from the data for the text, such as that of a name in a chat. It is made lighter or darker until it can be read there. Without a colour the text is as the theme has it.
- `lines` (whole number (1 to 12)): How many lines it may take.
- `zone` (Template): The times in it are those of another time zone, such as Europe/Oslo. Empty: this PC's.
- `blink` (SwitchOrName): The colons in it are there one second and gone the next, as on a clock without seconds. They stand still with less movement.
- `align` (`start`, `center` or `end`): Where it stands.

It also takes everything in ElementCommon, ElementSize and ElementState.

## ElementSize

How large an element is.

- `size` (`XS`, `S`, `M`, `L`, `XL` or `XXL`): A step, not pixels. The app makes everything as large as the card allows.

## Number

A value with its unit.

It starts with the word `number`.

- `number` (ValueName, needed): The value.
- `bare` (`true` or `false`): Without the unit.
- `change` (Minutes): Instead of the value: by how many per cent it rose or fell in so many minutes, with an arrow. Nothing is there while that is less than 1 per cent or not known. The value has to keep its history.
- `above` (number or ValueName): Instead of the value: for how long it was above this in the last 24 hours, in the unit of the value. Times without a reading don't count. The value has to keep its history, and without any reading this is empty.
- `live` (`true` or `false`): For how loud something is now, in dB, such as the peak of a channel: it is written three times a second, as the loudest since the last time and in whole dB, and says Quiet when nothing was heard for a second. With the state off it says Muted.
- `dragged` (ValueName): With `live`, the value of a fader or a bar on the same card. While that is dragged, the number is what it is set to.
- `align` (`start`, `center` or `end`): Where it stands.

It also takes everything in ElementCommon, ElementSize, ElementState, ElementReading and ElementFormat.

## ElementReading

How a value is read, when it differs from what the value itself says.

- `min` (number, `auto` or ValueName): Where its scale begins, in the unit of the value.
- `max` (number, `auto` or ValueName): Where its scale ends, in the unit of the value.
- `levels` (ElementLevels): When it is worth a colour.
- `unit` (Unit): Another unit than the value has.

## ElementLevels

When a number is worth a colour. A name shared by the whole app (load, temp, drive-temp, full), or the numbers each level starts at, in the value's own unit: a number, or the setting that has it, such as set.hot. Without any of them it never has a colour.

It is one of:

- `load`, `temp`, `drive-temp` or `full`
- an object, with the fields below

- `lit` (number or ValueName): Worth a look.
- `warning` (number or ValueName): Not good.
- `danger` (number or ValueName): Wrong.
- `low` (`true`): Low is what's bad: each level starts at its number and goes down.

## ElementFormat

How the value of an element is written.

- `format` (ValueFormat): How it is written.

## Stat

A value with its name on the same line.

It starts with the word `stat`.

- `stat` (ValueName, needed): The value.
- `label` (Template): Left out, the value's own name.
- `icon` (IconName or text): An icon in front of the name.
- `zone` (Template): A time in it is that of another time zone, such as Europe/Oslo. Empty: this PC's.
- `over` (`true` or `false`): The name above the value.

It also takes everything in ElementCommon, ElementSize, ElementState, ElementReading and ElementFormat.

## Symbol

An icon by itself.

It starts with the word `symbol`.

- `symbol` (IconName or text, needed): The icon, or a value with the name of one: "{item.kind}". A name that no icon has draws nothing.
- `fill` (ValueName): Fills it from below as far as this value has come, in the value's colour. The value needs a top.
- `spin` (number (0 to 6000) or ValueName): Turns it: a speed in rpm, or a value that is on.
- `logo` (`spotify`): The mark of a service in the place of the icon, as the service wants it: black or white, with room round it. No theme redraws it.

It also takes everything in ElementCommon, ElementSize and ElementState.

## Lamp

A light for a state.

It starts with the word `lamp`.

- `lamp` (ValueName, needed): The value with the state.
- `letters` (Template): A name. Its first letters stand on a badge then, as for somebody without a picture, and the light at its edge.
- `picture` (ValueName): With letters: a picture instead, once it is there.

It also takes everything in ElementCommon, ElementSize and ElementState.

## Gauge

The theme's gauge. The value needs a top.

It starts with the word `gauge`.

- `gauge` (ValueName, needed): The value it shows.
- `label` (Template): Left out, the value's own name.
- `icon` (IconName or text): Stands in the middle, in the place of the number and the label. A number beside it can say the value.

It also takes everything in ElementCommon, ElementState, ElementReading and ElementFormat.

## Rings

Up to four values as rings inside each other, the first outermost. Each needs a top.

It starts with the word `rings`.

- `rings` (list of ValueName, needed): The values. A setting that is left empty is no ring.
- `middle` (Element): What stands in the open space.
- `roles` (list of SeriesRole): The colour of each ring, in the same order.
- `when` (list of `true` or Condition): When each ring is there, in the same order: true, or a condition. The others have the room of one that isn't.

It also takes everything in ElementCommon, ElementState and ElementReading.

## Bar

How full something is. The value needs a top.

It starts with the word `bar`.

- `bar` (ValueName, needed): The value that fills it.
- `step` (number (at least 0.001) or ValueName): With do. How far one press of an arrow key moves it, in the unit that is shown. With it the mouse wheel over it moves it by as much too, except in a list that scrolls. Left out: the steps the value itself says, or else the finest it is written in, and then the wheel does nothing.
- `upright` (`true` or `false`): Stands instead of lies.
- `blocks` (whole number (2 to 20) or ValueName): Made of so many blocks, up to 20. The last one that is filled can be so in part. A value below 2 stands for none.
- `wave` (`true` or `false`): Drawn as a wave of sound, for the place in a track.

It also takes everything in ElementCommon, ElementSize, ElementState, ElementReading, ElementFormat and ElementCommand.

## ElementCommand

The command an element sends when it's moved. The app adds the new value.

- `do` (ValueName): The command.
- `with` (object of text, number or `true` or `false`, by name): What else the command needs to know.

## Range

A stretch on a common scale, such as a day's lowest and highest temperature.

It starts with the word `range`.

- `range` (list of ValueName, needed): From and to.
- `within` (list of ValueName): The lowest and highest of the whole scale. Left out: the scale of the values themselves, and where that has no top a little more than the highest of them.
- `mark` (ValueName): A value on the same scale that gets a mark, such as what it is now.

It also takes everything in ElementCommon, ElementSize and ElementState.

## Meter

How loud something is, left and right, live.

It starts with the word `meter`.

- `meter` (ValueName, needed): The value with the sound, of the type meter.
- `upright` (`true` or `false`): Stands instead of lies.
- `min` (number (-120 to -10) or ValueName): Where it begins, in dB. -60 when left out. Below that, down to -120, is for a meter whose source hears so little, as the sound devices of this PC do: the meters of Wave Link end at -60.
- `max` (number (-30 to 6) or ValueName): Where it ends, in dB. 0 when left out, which is as loud as sound gets.
- `levels` (SoundLevels): From how many dB on it is amber, and red.
- `response` (`instant`, `quick` or `smooth` or ValueName): How it follows the sound. instant shows each reading as it comes, and is what it does when this is left out. quick is up at once and down slowly, as on a mixer. smooth is slow both ways, as an old meter with a needle.
- `curve` (`even` or `console` or ValueName): How its dB are spread. even has the same room for each, and is what it does when this is left out. console has more room near 0 dB, where it matters, as on a mixer.
- `linger` (number (0 to 10) or ValueName): How many seconds a line stays where it was loudest, before it falls. 0 or left out: no line.
- `axis` (SwitchOrName): Shows the numbers of its scale beside it, in dB.
- `wide` (number (8 to 1000) or ValueName): For an upright one: 58 is its usual width, 116 is twice that. At most as wide as its place.
- `look` (MeterLook): How it is drawn, where the widget says so instead of the theme.

It also takes everything in ElementCommon.

## SoundLevels

From how many dB on it is amber, and red.

- `warning` (number (-120 to 0) or ValueName): Amber from here on.
- `danger` (number (-120 to 0) or ValueName): Red from here on.

## MeterLook

How a meter is drawn on this widget. What is left out is as the theme has its bars, and so is a word that isn't known, such as theme. What a style has no use for does nothing.

- `style` (`bars`, `segments`, `needle`, `ring`, `mirror` or `scroll` or ValueName): How it is drawn. bars are two bars. segments are made of cells that are lit or not, the theme's own where its bars have some. needle has a dial for each side, and ring one ring in the other, the left one outside. mirror goes both ways from the middle, left and right. scroll is how loud it was in the last seconds, and runs to the left.
- `cells` (whole number (0 to 64) or ValueName): How many cells segments has, and mirror on each side. 0 or left out: as many as there is room for.
- `coloring` (`one`, `levels`, `ramp`, `thermal`, `viridis`, `magma`, `ice`, `synth` or `mono` or ValueName): Colours that lie still along the whole of it, so that louder sound reaches further into them. one is the colour of what stands out all the way, levels goes from the theme's ok to warning and danger, ramp has what stands out, series-2 and series-3, and the others have colours of their own. Left out, it changes colour at its levels.
- `sides` (SwitchOrName): Writes L and R beside the two sides.
- `readings` (SwitchOrName): Writes how loud each side is, in dB. With linger it is where it was loudest.
- `clip` (SwitchOrName): A light that is red for ten seconds after the sound was as loud as it gets.

## Spectrum

Sound by pitch, live, in the theme's own style.

It starts with the word `spectrum`.

- `spectrum` (ValueName, needed): The value with the sound, of the type meter.
- `bands` (whole number (0 to 64) or ValueName): How many bars it has. 0 or left out: as many as there is room for. The sound has 32 pitches, and more bars than that are filled in between them.
- `min` (number (-70 to -10) or ValueName): Where a bar begins, in dB. -70 when left out, and nothing says less.
- `max` (number (-40 to 0) or ValueName): Where a bar is full, in dB. 0 when left out, which is as loud as sound gets.
- `tilt` (number (0 to 6) or ValueName): Lifts high pitches and lowers deep ones, by so many dB for each octave from 1 kHz. Music looks even with 3. 0 when left out.
- `rise` (number (0 to 2) or ValueName): How many seconds a bar takes for most of its way up. 0 when left out: at once.
- `fall` (number (0 to 5) or ValueName): How many seconds a bar takes for most of its way down. 0 when left out: at once.
- `linger` (number (0 to 10) or ValueName): How many seconds a mark stays where a bar was highest, before it falls. 0: no marks. A switch stands for 1 and 0. Left out, the theme decides.
- `boost` (SwitchOrName): Makes quiet sound larger, up to four times, so that the highest bar comes near the top.
- `gain` (number (0.1 to 4) or ValueName): Makes every bar so many times as high, after boost. 1 when left out.
- `look` (SpectrumLook): How it is drawn, where the widget says so instead of the theme.
- `axis` (SwitchOrName): Shows the pitches under it, in Hz. For the sound of this PC, which goes from 40 Hz to 16 kHz.

It also takes everything in ElementCommon.

## SpectrumLook

How a spectrum is drawn on this widget. What is left out is as the theme has it, and so is a word that isn't known, such as theme. What a style has no use for does nothing.

- `style` (SoundStyle or ValueName): How it is drawn.
- `ends` (`square`, `round` or `pill` or ValueName): The ends of bars and spokes.
- `smooth` (SwitchOrName): line goes in a curve instead of straight from pitch to pitch. Off or left out, it is as the theme has it.
- `space` (`none`, `narrow`, `medium` or `wide` or ValueName): The room between two bars, as a share of a bar's place. It goes before the theme's gap.
- `line` (`thin`, `medium` or `thick` or ValueName): How thick the line of line and wave is.
- `from` (`foot`, `top` or `left` or ValueName): Where bars, segments, dots, line and mirror grow from. foot when left out. From the left they lie, with the low pitches on top.
- `coloring` (SoundColoring or ValueName): What it is coloured in.
- `marks` (ColorRole or ValueName): The colour of the marks where it was loudest. As the bars when left out.
- `glow` (`none`, `soft` or `strong` or ValueName): Light round what is drawn.
- `opacity` (number (10 to 100) or ValueName): How solid it is, in per cent. 100 when left out.
- `rest` (number (0 to 50) or ValueName): How high a bar is at least, in per cent, so that silence is seen too. 0 when left out.
- `fade` (number (0 to 200) or ValueName): How wide its two ends fade out, in px. 0 when left out.
- `size` (`XS`, `S`, `M`, `L`, `XL` or `XXL`): As high as an icon of that size, and in a row as wide as that: for a few bars beside a text. Left out, it takes the room there is.

## Trend

A graph of values that keep their history.

It starts with the word `trend`.

- `trend` (ValueName or list of ValueName, needed): One value, or up to six.
- `minutes` (Minutes): How far back. 5 when left out.
- `names` (list of Template): Names for a legend, in the same order.
- `axis` (`true` or `false`): Shows the scale.
- `roles` (list of SeriesRole): The colour of each line, in order; state is ignored.
- `scale` (`even` or `log`): log when small and large values have to show together.
- `lines` (list of TrendLine): Level lines, such as 60 and 144 Hz.
- `mirror` (SwitchOrName): The first value goes up from the middle and the others down from it, on one scale, such as download and upload. With one value it does nothing.

It also takes everything in ElementCommon, ElementState, ElementReading and ElementFormat.

## TrendLine

A level line across a graph.

- `at` (number or ValueName, needed): Where it lies: a number in the unit of the first value, or a value. The scale reaches up to it, also above max. One at the very bottom or below isn't drawn.
- `role` (`dim`, `lit`, `ok`, `info`, `warning` or `danger`): Its colour. dim when left out.

## Chart

A graph of a list with times, such as a forecast or a price.

It starts with the word `chart`.

- `chart` (ValueName, needed): A list.
- `at` (Id, needed): The field with the time.
- `of` (list of Id, needed): The fields drawn as lines.
- `bars` (Id): A field drawn as columns.
- `icons` (Id): A field with an icon for each place.
- `shade` (Id): A field that is on or off: where it's on, the graph is shaded.
- `names` (list of Template): Names for a legend.
- `roles` (list of SeriesRole): The colour of each line, in the same order.
- `axis` (`true` or `false`): Shows the scale.
- `scale` (`even` or `log`): log when small and large values have to show together.

It also takes everything in ElementCommon, ElementReading and ElementFormat.

## Heat

A field of colour, one for each item of a list, such as days or cores.

It starts with the word `heat`.

- `heat` (ValueName, needed): A list.
- `of` (Id, needed): The field that decides how strong it is.
- `rows` (whole number (1 to 31)): How many rows.
- `square` (`true` or `false`): Every place is a square.
- `ramp` (`thermal`, `viridis`, `magma`, `ice`, `synth` or `mono` or ValueName): A scale of several colours from weak to strong, the same ones a spectrum can have, instead of one colour and that of its level. Left out, and with a word that isn't known, such as theme, it is as the theme has it.

It also takes everything in ElementCommon and ElementReading.

## Blocks

A value's past as blocks, each in the colour of its level.

It starts with the word `blocks`.

- `blocks` (ValueName, needed): The value whose past is shown.
- `minutes` (Minutes): How far back. 30 when left out.
- `count` (whole number (5 to 120)): How many blocks. 40 when left out.
- `well` (Template): For a value that is a word or on and off: what it says when all is well. Each block then is ok or danger. Words are only known from when the card is shown.
- `held` (object of Condition, by name): Instead of the level: each block is in the colour of what held then, a condition per word. Only known from when the card is shown.

It also takes everything in ElementCommon and ElementReading.

## Share

How a whole is shared out over a list.

It starts with the word `share`.

- `share` (ValueName, needed): A list.
- `of` (Id, needed): The field that is each one's part.

It also takes everything in ElementCommon and ElementSize.

## Swatch

A dot in the colour share uses for an item, or in a colour from the data.

It starts with the word `swatch`.

- `swatch` (ValueName, needed): n for the item's number, or a value with a colour.

It also takes everything in ElementCommon and ElementSize.

## Repeat

The same element for each item of a list.

It starts with the word `repeat`.

- `repeat` (ValueName, needed): A list. connections stands for the servers this card shows.
- `as` (Element, needed): What each item looks like. Inside it, item is the one being drawn.
- `across` (whole number (1 to 24), `auto` or `all` or ValueName): How many side by side. auto fits as many as wide allows, all puts them on one line. Left out, they lie below each other.
- `even` (`true` or `false`): With across auto: each stays as wide as in a full row, also when there are too few to fill one.
- `fill` (`true` or `false`): Shares all the height there is.
- `aligned` (`true` or `false`): With fill: the first part of each item, such as a ring, is as high as that of those beside it, and what follows begins on the same line. as is a column of two parts then, or of such a column for each kind of item. A column with one part has the room of both.
- `gap` (number (0 to 40) or ValueName): The space between them.
- `foot` (SwitchOrName): The first item lies at the foot and the others above it, as in a chat whose newest message is sorted first. Only for items below each other.
- `wide` (number (8 to 1000) or ValueName): With auto or all: how wide each is at least, in px.
- `along` (Id): With lines: the field with a number that goes up from item to item, such as where each bar begins.
- `lines` (list of RepeatLine): Level lines through items on one line (across is all), such as what 60 frames a second takes. It needs along.

It also takes everything in ElementCommon, ElementState and ElementList.

## ElementList

How a list is chosen from, and what happens when it's too long.

- `where` (Condition): Only the items this holds for.
- `sort` (text): The field to sort by, such as item.name. A minus in front turns it round: -item.temp. Or a choice setting whose values are such fields: set.order. An empty one keeps the order they come in.
- `limit` (whole number (1 to 500) or ValueName): At most this many. Left out, or from a setting: no more than 100 are drawn.
- `overflow` (`more`, `turn`, `scroll` or `cut`): What happens to the ones there's no room for: say how many (more), show them in turn, scroll, or leave them out. With cut and across all, whole items go before parts of one. A card can choose another. more when left out.
- `every` (number (3 to 120)): With turn: seconds until the next ones.
- `empty` (Template): What to say when the list is empty.

## RepeatLine

A level line across items that lie side by side.

- `at` (number or ValueName, needed): Where it lies, on the scale of along: a number, or a value. One before the first item or that isn't known isn't drawn, and one after the last lies at the end.
- `per` (number): It lies at this divided by at. With 1000 a frame rate lies at the milliseconds of its frames.
- `label` (Template): What is written beside it.
- `role` (`dim`, `lit`, `ok`, `info`, `warning` or `danger`): Its colour. dim when left out.
- `if` (Condition): Drawn only while this holds.

## Table

Rows that line up.

It starts with the word `table`.

- `table` (ValueName, needed): A list.
- `columns` (list of Column, needed): From the left.

It also takes everything in ElementCommon, ElementState, ElementList and ElementTouch.

## Column

One column of a table.

- `id` (Id): A name of its own. Never change it once it's shared.
- `optional` (text): What this column is called. Then it can be hidden on a card. Needs an id.
- `cell` (Element, needed): What stands in it. item is the row.
- `head` (Template): The words above it.
- `align` (`start`, `center` or `end`): Where the content stands.
- `drop` (whole number (1 to 20)): May go when there's no room. The highest number goes first, and only what makes room goes.
- `grow` (number (0 to 20)): Its share of the room that is left. Left out, it's as wide as what stands in it.

## Timeline

Things that last, on a time scale with a line for now. Those that overlap get a lane each.

It starts with the word `timeline`.

- `timeline` (ValueName, needed): A list.
- `at` (Id, needed): The field with the start.
- `to` (Id, needed): The field with the end.
- `lane` (Id): A field that names the lane.
- `span` (`day` or list of number (-168 to 168) or ValueName): The whole day, or hours before and after now, such as [-1, 8] or [-1, "set.hours"].
- `upright` (`true` or `false`): The time goes down instead of to the right.
- `where` (Condition): Only the items this holds for.
- `as` (Element): What stands in each block.
- `behind` (TimelineBehind): Another list with times, faint behind the blocks, such as a forecast.
- `empty` (Template): What to say when there's nothing in it.

It also takes everything in ElementCommon and ElementState.

## TimelineBehind

Another list with times, faint behind the blocks, such as a forecast.

- `list` (ValueName, needed): A list.
- `at` (Id, needed): The field with the time.
- `line` (Id, needed): The field for the line, written at some times too.
- `bars` (Id): The field for the bars, in per cent.
- `if` (Condition): Only while this holds.

## Clock

A clock face with hands.

It starts with the word `clock`.

- `clock` (ValueName, needed): A time, such as now.
- `showSeconds` (SwitchOrName): Shows a hand for the seconds.
- `zone` (Template): Another time zone, such as Europe/Oslo. Empty: this PC's.

It also takes everything in ElementCommon.

## Compass

A compass. Its arrow points where the wind blows.

It starts with the word `compass`.

- `compass` (ValueName, needed): Where it comes from, in degrees.

It also takes everything in ElementCommon.

## Sunpath

The path of the sun, and where it is now.

It starts with the word `sunpath`.

- `sunpath` (list of ValueName, needed): Sunrise and sunset.
- `stays` (ValueName): up or down, on days when it stays so.

It also takes everything in ElementCommon.

## Image

A picture.

It starts with the word `image`.

- `image` (ValueName, needed): The value with the picture.
- `letters` (Template): A name. Its first letters are shown when there's no picture.
- `whole` (`true` or `false`): With letters: all of the name instead of its first letters.
- `tint` (ValueName): With letters: a colour from the data that they stand on, such as one made from the name.
- `across` (`true` or `false`): As wide as its place, and as high as its ratio makes it, instead of as high as there is room. For covers in a list that scrolls.
- `waits` (`true` or `false`): It is loaded only shortly before it can be seen, and not while its card is covered or the display is dark. For long lists that scroll. Its place is as large before as after.
- `style` (`plain`, `cover`, `avatar`, `disc`, `record` or `artwork`): plain, in the theme's frame for covers or portraits, or round as a disc. record is a black record with the picture on its label, and an arm that lies on it while it turns. artwork shows all of a cover just as it is: without the theme's frame, with small corners, and without the theme's effects on its card.
- `fit` (`contain` or `cover`): contain shows all of it, cover fills the space.
- `ratio` (text): Width to height, such as 16/9.
- `align` (`start`, `center` or `end`): Where it stands.
- `spin` (number (0 to 6000) or ValueName): Turns it: a speed in rpm, or a value that is on.

It also takes everything in ElementCommon, ElementSize and ElementState.

## Video

A camera or a clip that a value of a plugin names: MP4, WebM, or a stream of pictures (MJPEG). It starts without sound, and stops while nobody sees it. A page plays four at a time.

It starts with the word `video`.

- `video` (ValueName, needed): The value with the video.
- `still` (ValueName): A picture until it plays.
- `sound` (`true` or `false`): A touch turns the sound on.
- `fit` (`contain` or `cover`): contain shows all of it, cover fills the space.

It also takes everything in ElementCommon.

## Art

The theme's picture of the weather.

It starts with the word `art`.

- `art` (ValueName, needed): A word: clear, clear-night, partly, partly-night, cloud, fog, drizzle, rain, sleet, snow, storm or wind.

It also takes everything in ElementCommon and ElementSize.

## Web

A web page in a closed frame. Its scripts and forms work, but it has no sign-in of yours, no camera, microphone or sound of its own, opens no window and can't reach the page around it. Only https, or an address on your own network that is listed in settings.json under network.pages. Of what this PC knows nothing can be in the address, only what the user types or chooses in a setting. A link to a video on YouTube shows the video alone, which can fill the display. Some sites refuse to be shown in a frame.

It starts with the word `web`.

- `web` (Template, needed): The address, such as https://example.com or {set.address}.
- `minutes` (number (0 to 1440) or ValueName): Loads the page again after so many minutes: a number or a setting. 0 or left out: never.
- `full` (`true` or `false` or ValueName): A button on it that has the card fill the display, or a setting that says so. The page isn't loaded again for it, and gets no more rights. Left out: false.
- `reload` (`true` or `false` or ValueName): A button on it that loads the page again, or a setting that says so. With keep it is the page that is open there, otherwise the address of the card. Left out: false.
- `fullMinutes` (number (0 to 1440) or ValueName): After so many minutes the card goes back by itself: a number or a setting. A touch on the page itself can't be seen, so it doesn't count. 0 or left out: never.
- `keep` (`true` or `false` or ValueName): Keeps the user signed in to the site: true, or a setting that says so. Only Sidegrid's own Web page widget may have it, and only for sites in settings.json under safety.sites. It is shown in a display window of the app on this PC and nowhere else. Left out: false.
- `sees` (ValueName): With keep: the setting that says which device the site is told that it is on: pc, iphone, android, ipad, android-tablet, tv, or own for agent. Only Sidegrid's own Web page widget may have it. Left out: this PC.
- `agent` (ValueName): With sees at own: the setting with the text that the site gets as the name of the browser. Only Sidegrid's own Web page widget may have it.
- `runs` (`true` or `false` or ValueName): With keep: the site goes on while nobody sees it, such as one with music: true, or a setting that says so. Only Sidegrid's own Web page widget may have it. Left out: false, and it is closed after 5 minutes.
- `zoom` (number (50 to 150) or ValueName): How large the page is drawn, in percent: a number or a setting. A video has its own size. Left out: 100.

It also takes everything in ElementCommon.

## Button

A key for touch.

It starts with the word `button`.

- `button` (Template, needed): The text on it. Empty when it only has an icon.
- `icon` (IconName or text): The icon on it.

It also takes everything in ElementCommon, ElementSize, ElementState and ElementTouch.

## Fader

A slider that sends a command.

It starts with the word `fader`.

- `fader` (ValueName, needed): The value it shows and changes.
- `label` (Template): Left out, the value's own name.
- `look` (FaderLook): How it is drawn, where the widget says so instead of the theme.
- `step` (number (at least 0.001) or ValueName): How far one press of an arrow key moves it, in the unit that is shown. With it the mouse wheel over it moves it by as much too, except in a list that scrolls. Left out: the steps the value itself says, or else the finest it is written in, and then the wheel does nothing.
- `axis` (SwitchOrName): Shows the numbers of its scale beside it, from its lowest to its highest.

It also takes everything in ElementCommon, ElementState, ElementReading, ElementFormat and ElementCommand.

## FaderLook

How a fader is drawn on this widget. What is left out is as the theme has it, and so is a word that isn't known, such as theme.

- `style` (`round`, `cap`, `segments`, `fill` or `dial` or ValueName): round has a round knob and cap a flat one, as on a mixer. segments has no knob: it is a column of cells that are lit up to the value, the theme's own where its bars have some. fill is a field as wide as there is room, filled up to the value. dial is round: a finger turns it along its ring from where it is, and a tap on it does nothing.
- `hollow` (SwitchOrName): Of round and cap: the track isn't filled up to the knob.
- `number` (SwitchOrName): Of fill and dial: the value is written on it.
- `track` (`warmth` or ValueName): warmth shows the colours of white light along the whole of it, from the lowest to the highest the value can be: for a value in kelvin, with min and max as the lamp has them. Where no style is said, it has a round knob.

## Toggle

A switch that sends a command.

It starts with the word `toggle`.

- `toggle` (ValueName, needed): The value it shows and changes.
- `label` (Template): Left out, the value's own name.

It also takes everything in ElementCommon, ElementSize, ElementState and ElementCommand.

## Divider

A thin line between two elements.

It starts with the word `divider`.

- `divider` (`true`, needed): Always true.

It also takes everything in ElementCommon.

## Draw

Something the widget's script draws. Only in a widget with a script.

It starts with the word `draw`.

- `draw` (Id, needed): A name from draws.

It also takes everything in ElementCommon.

## PieceElement

A shared part of your own, by its name. Only in widgets of your own: a file that is shared holds what is in it instead.

It starts with the word `piece`.

- `piece` (Id, needed): Which one.
- `with` (object of text, by name): What differs here, by the ids of its takes. A value can also be one of this widget: item.load, set.which.

It also takes everything in ElementCommon.

## Pick

- `below` (CardSize): For cards smaller than this.
- `rail` (`across` or `down`): Only on a rail: one that lies, along the top or the bottom (across), or one that stands (down).
- `if` (Condition): Only about settings: a value that changes would make the layout jump.
- `use` (Id, needed): A name from layouts, or view.

## CardSize

For cards smaller than this.

- `width` (number (at least 1)): In px.
- `height` (number (at least 1)): In px.

## Details

More about one item of a list. The app decides whether it opens in the card or over the page.

- `open` (text, needed): What remembers which one is open, such as my.open.
- `from` (ValueName, needed): The list it is one of.
- `title` (Template, needed): The title. The app adds the button that closes it.
- `view` (Element, needed): What is shown about it. item is the one that's open.
- `opens` (list of Opening): Rules that open one by themselves.

## Opening

- `id` (Id, needed): What a card calls it, to switch it off.
- `title` (text, needed): The name people see, to switch it off.
- `when` (Condition, needed): Opens each item this starts to hold for.
- `seconds` (number (5 to 120)): How many seconds it stays open. 20 when left out.

## Names and words

### ColorRole

What a colour is for.

The words: `screen`, `card`, `line`, `title`, `label`, `text`, `accent`, `lit`, `ok`, `warning`, `danger`, `info`, `dim`, `off`, `on`, `track`, `ink`, `shadow`, `series-1`, `series-2`, `series-3`, `series-4`, `series-5`, `series-6`.

### IconName

The icons that come with Sidegrid. A theme may redraw any of them.

The words: `alert`, `back`, `battery`, `bell`, `bluetooth`, `bolt`, `box`, `calendar`, `camera`, `chart`, `chat`, `check`, `clear`, `clock`, `close`, `cloud`, `coin`, `cpu`, `database`, `disk`, `down`, `download`, `drizzle`, `drop`, `eye`, `fan`, `file`, `fog`, `folder`, `full-screen`, `game`, `gear`, `globe`, `gpu`, `headphones`, `headset`, `heart`, `heat`, `home`, `key`, `keyboard`, `laptop`, `light`, `link`, `list`, `lock`, `memory`, `mic`, `monitor`, `moon`, `mouse`, `music`, `mute`, `network`, `news`, `next`, `pause`, `phone`, `picture`, `play`, `plus`, `power`, `prev`, `rain`, `record`, `refresh`, `robot`, `scene`, `search`, `server`, `shield`, `sliders`, `snow`, `speaker`, `star`, `storm`, `sun`, `terminal`, `timer`, `train`, `trophy`, `unlock`, `up`, `upload`, `usb`, `user`, `users`, `video`, `volume`, `weather`, `wifi`, `wind`.

### Id

A name: small letters, digits and dashes, at most 48, not starting with a dash.

### Minutes

How far back, in minutes: a number or a setting.

It takes number (1 to 43200) or ValueName.

### SavedBy

The version of Sidegrid that saved the file. Sidegrid writes it: an older one that can't read the file leaves it as it is, and says so.

### SeriesRole

The colour of a line in a graph.

The words: `lit`, `series-1`, `series-2`, `series-3`, `series-4`, `series-5`, `series-6`.

### SoundColoring

What it is coloured in. one is the colour of what stands out. across, up and round are gradients of three colours: what stands out, series-2 and series-3, from low to high pitches, from where bars grow, and from the middle. The others are by how loud it is: levels in the theme's ok, warning and danger, ramp in the three colours, and thermal, viridis, magma, ice, synth and mono in colours of their own.

The words: `one`, `across`, `up`, `round`, `levels`, `ramp`, `thermal`, `viridis`, `magma`, `ice`, `synth`, `mono`.

### SoundStyle

How sound by pitch is drawn. bars grow from the foot, and segments and dots are bars made of steps. line goes from pitch to pitch. mirror has the bars up and down from the middle, and wave three curves over each other. radial has spokes round a disc, and blob is a soft shape that swells. scroll is how loud it was in the last seconds, and runs to the left.

The words: `bars`, `segments`, `dots`, `line`, `mirror`, `wave`, `radial`, `blob`, `scroll`.

### StateWord

What a state means. current is the one that's chosen, or going on now. up and down only say which way something went: they have the colours of ok and danger, and are never an alarm. The theme decides how it looks.

The words: `ok`, `info`, `warning`, `danger`, `on`, `off`, `current`, `up`, `down`.

### SwitchOrName

true, false, or a value that is on or off.

It takes `true` or `false` or ValueName.

### Template

Text with values in braces: "{this.name}", "{item.at:ago}", "{this.used of this.total}".

### Unit

The base unit of a number. Always this one, never a multiple: B/s and not KB/s, m and not km, Wh and not kWh. What is large or small is written in a unit that fits: 1500 m as 1.5 km, 0.4 m as 40 cm. B counts in thousands, iB in 1024. mm stays mm, as for rain.

The words: `%`, `°C`, `W`, `V`, `A`, `Hz`, `rpm`, `bpm`, `fps`, `B`, `iB`, `B/s`, `bit/s`, `s`, `ms`, `m/s`, `m`, `mm`, `g`, `l`, `Wh`, `ppm`, `lx`, `hPa`, `usd`, `dB`.

### ValueFormat

How a value is written. Left out, the unit decides. Of a moment, y, mo and md are the whole years, months and days between it and now, and calendar the two largest of them.

The words: `int`, `1`, `2`, `3`, `compact`, `signed`, `time`, `hours`, `days`, `ago`, `until`, `clock`, `seconds`, `short`, `day`, `daynumber`, `weekday`, `letter`, `date`, `month`, `calendar`, `y`, `mo`, `md`, `d`, `h`, `m`, `s`.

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
