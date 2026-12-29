<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The formats of Sidegrid

A package is a folder of small JSON files, and these pages say what each file may hold: what every field takes, what it does, and whether it is needed.

Start with [the guide to widgets](guide-widgets.md) or [the guide to themes](guide-themes.md). `sidegrid new` makes a folder that is ready to fill in, with the guide for it and all it may hold in one file, `AGENTS.md`, `sidegrid check` reads it and says what is wrong, and `sidegrid picture` draws it with made-up values. `sidegrid preview` shows the same in your browser while you write it.

## The pages

| Page | What it is |
| --- | --- |
| [The package file](package.md) | Who made a package and what it needs |
| [The plugin file](plugin.md) | What a plugin asks for and which values it brings |
| [Values](values.md) | What a value is, and the values Sidegrid brings |
| [Conditions and actions](conditions-and-actions.md) | When something holds, and what a touch does |
| [The widget file](widget.md) | Which values a widget shows and how they belong together |
| [Elements](elements.md) | The building blocks of a widget's view |
| [The theme file](theme.md) | How everything looks |
| [The screen file](screen.md) | Pages of widgets made for one shape of display |
| [Alerts](alerts.md) | What calls for attention when it happens |
| [Scenes](scenes.md) | Several actions with one name |

## The guides

| Guide | For |
| --- | --- |
| [Widgets](guide-widgets.md) | Making a widget, and what makes a good one |
| [Themes](guide-themes.md) | Making a theme, and what makes a good one |
| [Plugins](guide-plugins.md) | Bringing values from a server or an account |
| [Screens](guide-screens.md) | Making a ready-made screen |
| [Remotes](guide-remotes.md) | Changing what the displays show from a script, a phone or a key |

## What stays

The formats are frozen since December 2026. A field stays, means what it means and needs no more than it does, and a later version only adds to them: what you make now is read by every version that comes. The same holds for [what a remote sends and is told](guide-remotes.md), but not for the limits it names as today's.

What a later beta adds isn't part of this until a finished version has it.

## How the pages read

- A field in `code` is written as it is; a word in `code` in the second column is written as text in quotes, such as `"center"`.
- A field that is needed has to be there. One that is not needed can be left out, and what it does then is said in its row.
- Everything that has fields of its own is described once, and linked where it is used.
- A file with `"format": 2`, or a package that `needs` a later Sidegrid, is not broken: an older Sidegrid says so, as in "this needs Sidegrid 2027.105.1", and touches nothing. So a package that uses what came with a later version names that version under `needs`.
- `savedBy` is Sidegrid's own word, in every file it saves: the version that did. When an older one can't read such a file it leaves it as it is, and says which version to go back to. In a package it says nothing, so leave it out.
- The settings of the app itself (`state/settings.json`, `state/connections.json` and `state/displays.json`) are written by the app and are not described here.

## Small types

Names and words that many fields take.

### Color

A role, one of your own names (my-brass), or either at a share: accent/40. #rrggbb works, but belongs under colors, where palettes and people can change it.

### ColorRole

What a colour is for.

The words: `screen`, `card`, `line`, `title`, `label`, `text`, `accent`, `lit`, `ok`, `warning`, `danger`, `info`, `dim`, `off`, `on`, `track`, `ink`, `shadow`, `series-1`, `series-2`, `series-3`, `series-4`, `series-5`, `series-6`.

### Corner

squircle 12, round 12, cut 12, notch 12, scoop 12 or square. A number alone is round. A share of the box: cut 50% 25%.

It takes number (0 to 1000), `{option}` or text.

### FreeColor

A colour the user picks: a role of the theme, or #rrggbb.

### IconName

The icons that come with Sidegrid. A theme may redraw any of them.

The words: `alert`, `back`, `battery`, `bell`, `bluetooth`, `bolt`, `box`, `calendar`, `camera`, `chart`, `chat`, `check`, `clear`, `clock`, `close`, `cloud`, `coin`, `cpu`, `database`, `disk`, `down`, `download`, `drizzle`, `drop`, `eye`, `fan`, `file`, `fog`, `folder`, `full-screen`, `game`, `gear`, `globe`, `gpu`, `headphones`, `headset`, `heart`, `heat`, `home`, `key`, `keyboard`, `laptop`, `light`, `link`, `list`, `lock`, `memory`, `mic`, `monitor`, `moon`, `mouse`, `music`, `mute`, `network`, `news`, `next`, `pause`, `phone`, `picture`, `play`, `plus`, `power`, `prev`, `rain`, `record`, `refresh`, `robot`, `scene`, `search`, `server`, `shield`, `sliders`, `snow`, `speaker`, `star`, `storm`, `sun`, `terminal`, `timer`, `train`, `trophy`, `unlock`, `up`, `upload`, `usb`, `user`, `users`, `video`, `volume`, `weather`, `wifi`, `wind`.

### Id

A name: small letters, digits and dashes, at most 48, not starting with a dash.

### Minutes

How far back, in minutes: a number or a setting.

It takes number (1 to 43200) or [ValueName](#valuename).

### Part

Everything a theme can style.

The words: `screen`, `card`, `heading`, `index`, `title`, `rule`, `note`, `icon`, `number`, `decimals`, `unit`, `lamp`, `avatar`, `spectrum`, `label`, `text`, `chip`, `list`, `row`, `row-head`, `bar`, `bar-fill`, `button`, `toggle`, `fader`, `tab`, `divider`, `cover`, `art`, `tile`, `block`, `now`, `heat`, `trend`, `alert`, `island`.

### PartName

Something in a package: sidegrid/cpu for what comes with Sidegrid, f3nn3x.proxmox/node for a package's, mine/desk-gauge for your own.

### PartState

When a style counts. up and down are values that went up or down. pressed is a finger on it right now.

The words: `normal`, `big`, `dial`, `icon`, `ok`, `up`, `down`, `info`, `warning`, `danger`, `missing`, `on`, `off`, `current`, `odd`, `pressed`.

### Picture

A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png. Sidegrid fetches what is at an address and keeps it, so a display never goes there: a PNG, JPEG or WebP, by a public name, and with no value in the address.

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

It takes `true` or `false` or [ValueName](#valuename).

### Template

Text with values in braces: "{this.name}", "{item.at:ago}", "{this.used of this.total}".

### Tunable

A number, or "{depth}" for one the user sets under options.

It takes number or `{option}`.

### Unit

The base unit of a number. Always this one, never a multiple: B/s and not KB/s, m and not km, Wh and not kWh. What is large or small is written in a unit that fits: 1500 m as 1.5 km, 0.4 m as 40 cm. B counts in thousands, iB in 1024. mm stays mm, as for rain.

The words: `%`, `°C`, `W`, `V`, `A`, `Hz`, `rpm`, `bpm`, `fps`, `B`, `iB`, `B/s`, `bit/s`, `s`, `ms`, `m/s`, `m`, `mm`, `g`, `l`, `Wh`, `ppm`, `lx`, `hPa`, `usd`, `dB`.

### ValueFormat

How a value is written. Left out, the unit decides. Of a moment, y, mo and md are the whole years, months and days between it and now, and calendar the two largest of them.

The words: `int`, `1`, `2`, `3`, `compact`, `signed`, `time`, `hours`, `days`, `ago`, `until`, `clock`, `seconds`, `short`, `day`, `daynumber`, `weekday`, `letter`, `date`, `month`, `calendar`, `y`, `mo`, `md`, `d`, `h`, `m`, `s`.

### ValueName

The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open. A part can be filled in: this.games.{set.league}. When a choice fills in all of it, its option none stands for no value. In a screen, a plugin's value is pkg.publisher.name.connection.path, with your own connection's name; in a package's ready-made screen the connection is *, which stands for the one the app asks for when the screen is added.
