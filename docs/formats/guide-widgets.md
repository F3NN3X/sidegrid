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
