<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The widget file

`widgets/<name>/widget.json` says which values to show and how they belong together, with no colours and no sizes in pixels. A widget has exactly one of `view` (what it shows, written as elements) and `script` (a `view.js` that gives the whole view).

## An example

```json
{
  "format": 1,
  "title": "Fans",
  "about": "Fan speeds with rotating icons.",
  "icon": "fan",
  "size": { "min": { "width": 190, "height": 100 }, "usual": { "width": 380, "height": 220 } },
  "needs": "fans",
  "idle": "No fans found",
  "settings": [
    {
      "type": "choice",
      "id": "view",
      "title": "View",
      "default": "tiles",
      "options": [{ "value": "tiles", "title": "Tiles" }, { "value": "columns", "title": "Columns" }]
    },
    {
      "type": "number",
      "id": "most",
      "title": "Maximum fan speed",
      "hint": "Used when a fan doesn't report speed as a percentage.",
      "min": 100,
      "max": 20000,
      "step": 100,
      "default": 3000,
      "unit": "rpm",
      "if": { "value": "set.view", "is": "columns" }
    },
    {
      "type": "switch",
      "id": "spin",
      "title": "Animate icons",
      "default": true,
      "if": { "value": "set.view", "is": "tiles" }
    }
  ],
  "presets": [{ "id": "columns", "title": "Columns", "settings": { "view": "columns" } }],
  "pick": [
    { "below": { "width": 300, "height": 160 }, "use": "list" },
    { "if": { "value": "set.view", "is": "columns" }, "use": "columns" }
  ],
  "view": {
    "col": [
      {
        "heading": "Fans",
        "icon": "fan",
        "id": "heading",
        "optional": "Heading",
        "drop": 2
      },
      {
        "repeat": "fans",
        "across": "auto",
        "wide": 150,
        "fill": true,
        "gap": 8,
        "grow": 1,
        "as": {
          "row": [
            { "symbol": "fan", "size": "L", "spin": "item.speed", "if": "set.spin" },
            { "symbol": "fan", "size": "L", "if": "!set.spin" },
            {
              "col": [
                { "text": "{item.name}", "style": "label" },
                { "number": "item.speed", "size": "M" },
                {
                  "bar": "item.duty",
                  "size": "S",
                  "if": { "value": "item.duty", "above": -1 },
                  "drop": 1
                }
              ],
              "grow": 1,
              "justify": "center",
              "gap": 2
            }
          ],
          "gap": 10,
          "align": "center",
          "box": "tile"
        }
      }
    ]
  },
  "layouts": {
    "list": {
      "repeat": "fans",
      "grow": 1,
      "gap": 6,
      "as": {
        "row": [
          {
            "row": [
              { "symbol": "fan", "size": "S", "spin": "item.speed", "if": "set.spin" },
              { "symbol": "fan", "size": "S", "if": "!set.spin" }
            ],
            "drop": 1
          },
          { "text": "{item.name}", "grow": 1 },
          { "number": "item.speed", "size": "S" }
        ],
        "gap": 8
      }
    },
    "columns": {
      "col": [
        {
          "heading": "Fans",
          "icon": "fan",
          "id": "heading",
          "optional": "Heading",
          "drop": 2
        },
        {
          "repeat": "fans",
          "across": "auto",
          "wide": 64,
          "fill": true,
          "gap": 8,
          "grow": 1,
          "as": {
            "col": [
              {
                "row": [{ "bar": "item.duty", "upright": true, "size": "L" }],
                "justify": "center",
                "grow": 1,
                "if": { "value": "item.duty", "above": -1 }
              },
              {
                "row": [
                  {
                    "bar": "item.speed",
                    "min": 0,
                    "max": "set.most",
                    "upright": true,
                    "size": "L"
                  }
                ],
                "justify": "center",
                "grow": 1,
                "if": { "value": "item.duty", "missing": true }
              },
              { "number": "item.speed", "size": "S", "align": "center" },
              { "text": "{item.name}", "style": "label", "align": "center" }
            ],
            "gap": 4
          }
        }
      ]
    }
  }
}
```

From `builtin/widgets/fans/widget.json`.

Back to [the index](README.md).

## Widget

widget.json: which values to show and how they belong together. No colours, no sizes in pixels.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `savedBy` | [SavedBy](README.md#savedby) | The version of Sidegrid that saved it. Sidegrid writes it. | no |
| `title` | text | The name people see. | yes |
| `about` | text | What it shows, in a sentence. | no |
| `icon` | [IconName](README.md#iconname) | Its icon in the studio and in front of the title. | yes |
| `size` | [WidgetSize](#widgetsize) | How large a card with it is. | no |
| `needs` | [Condition](conditions-and-actions.md#condition) | Until this holds, the widget shows its idle text. | no |
| `idle` | [Template](README.md#template) | What to say when there's nothing to show. | no |
| `hint` | [Template](README.md#template) | What to do about it. | no |
| `source` | text | A source of Sidegrid's own that can have several places, such as weather. Its values are then read as this. A copy of a package's widget has its package here: pkg.f3nn3x.proxmox. | no |
| `several` | `true` or `false` | The card can show several connections at once. Lists are joined. | no |
| `backdrop` | [Backdrop](#backdrop) or list of [Backdrop](#backdrop) | A picture from the data, behind the whole widget. Of a list, the first whose if holds counts. | no |
| `sky` | [Sky](#sky) | A sky that follows the weather, behind it all. | no |
| `alarms` | `true` or `false` | With false, what its values mean never colours the whole card. true when left out. | no |
| `shape` | `capsule` or `flush` or text | How its card is shaped, or a choice setting that says so. capsule: with round ends, in every theme. flush: it reaches the edge of the screen beside it, with square corners there. Another word: as the theme has it. | no |
| `settings` | list of [Setting](#setting) | What the user can choose. | no |
| `presets` | list of [Preset](#preset) | Ready-made choices of settings. | no |
| `my` | object of text, number or `true` or `false`, by name | The widget's own memory, with what it starts as. Read it as my. and its name. | no |
| `decides` | object of [Decision](#decision), by name | What the widget works out by itself and remembers, by its name in my. | no |
| `counts` | object of [Count](#count), by name | Counts over lists, each a number by its name in my: with ok here, {my.ok} is how many. Don't declare them in my. A count is empty while its list isn't known. | no |
| `rest` | number (5 to 3600) | Seconds without a touch before my goes back to the start. | no |
| `view` | [Element](elements.md#element) | What the widget shows. | no |
| `layouts` | object of [Element](elements.md#element), by name | Other arrangements, by name. pick chooses them, or the card. | no |
| `pick` | list of [Pick](#pick) | Which arrangement to use. The first that fits counts, otherwise view. | no |
| `details` | [Details](#details) | More about one item of a list. The app decides whether it opens in the card or over the page. | no |
| `script` | `view.js` | The view comes from this script instead. | no |
| `reads` | list of [ValueName](README.md#valuename) | With a script: every value it reads. | no |
| `draws` | list of [Id](README.md#id) | With a script: the drawings it makes, for the element draw. | no |

## WidgetSize

How large a card with this widget is, in px, edges included.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `min` | object | The least width and height it is made for. A smaller card shows it as long as it can still be read, and then says that it is too small. | no |
| `usual` | object | The width and height it looks its best in. | no |

## Backdrop

A picture from the data, behind the content. The app keeps the text on it readable.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `image` | [ValueName](README.md#valuename) | The value with the picture. | yes |
| `if` | [Condition](conditions-and-actions.md#condition) | Only while this holds. | no |
| `drift` | [SwitchOrName](README.md#switchorname) or [Condition](conditions-and-actions.md#condition) | Moves slowly, or a switch or a condition for that. Stands still when the user wants less movement. | no |
| `dim` | number (0 to 100) or [ValueName](README.md#valuename) | How much of the picture the card covers, in per cent, or a value with that. With it Sidegrid looks at the picture, and covers more of it where the text couldn't be read. 80 when left out. | no |
| `blur` | number (0 to 60) or [ValueName](README.md#valuename) | How much it is blurred, in px, or a value with that. 0 when left out. | no |
| `color` | number (0 to 200) or [ValueName](README.md#valuename) | How strong its colours are, in per cent, or a value with that: 0 is grey. 100 when left out. | no |
| `middle` | number (0 to 100) or [ValueName](README.md#valuename) | Which part stays in view where it is cut off, in per cent, or a value with that: 0 is its top or its left, 100 its bottom or its right. 50 when left out. | no |
| `wash` | `true` or `false` | Only its colours, as a soft wash without any shape. Then blur and middle do nothing. | no |

## Sky

A sky that moves and follows the weather. The text on it stays readable, and it stands still with less movement. The user's own picture replaces it.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `kind` | [ValueName](README.md#valuename) | The kind of weather, in the words of weather.kind. Without it nothing is drawn. | yes |
| `if` | [Condition](conditions-and-actions.md#condition) | Only while this holds. | no |
| `show` | `clear`, `cloud`, `rain`, `snow`, `hail`, `storm` or `fog` or [ValueName](README.md#valuename) | This instead of the weather, to try it out. | no |
| `sun` | list of [ValueName](README.md#valuename) | Sunrise and sunset, for the night where kind doesn't say it. | no |
| `stays` | [ValueName](README.md#valuename) | Whether the sun stays up or down all day, for the days without sunrise and sunset: up or down. Another word: as sun has it. | no |
| `wind` | [ValueName](README.md#valuename) | The speed of the wind, in m/s. | no |
| `from` | [ValueName](README.md#valuename) | Where the wind comes from, in degrees. | no |
| `blows` | `none`, `left` or `right` or [ValueName](README.md#valuename) | Where it blows to, instead of the weather's wind. | no |
| `strength` | number (25 to 150) or [ValueName](README.md#valuename) | In per cent. Above 100 is more rain, snow and stars, but no thicker clouds. | no |
| `speed` | number (25 to 200) or [ValueName](README.md#valuename) | In per cent. | no |
| `lightning` | [SwitchOrName](README.md#switchorname) | A soft light in a storm now and then. true when left out. | no |
| `clouds` | [SwitchOrName](README.md#switchorname) | Clouds and fog. true when left out. | no |

## Setting

Something the user can choose for a widget. Read it as set. and its id.

| Starts with | Form | What it is |
| --- | --- | --- |
| `type: switch` | [SwitchSetting](#switchsetting) | On or off. |
| `type: number` | [NumberSetting](#numbersetting) | A number. |
| `type: choice` | [ChoiceSetting](#choicesetting) | One of several, or several with many. |
| `type: text` | [TextSetting](#textsetting) | Text. |
| `type: time` | [TimeSetting](#timesetting) | A date and a time. |
| `type: value` | [ValueSetting](#valuesetting) | A value the user picks. |
| `type: values` | [ValuesSetting](#valuessetting) | Several values the user picks. |
| `type: icon` | [IconSetting](#iconsetting) | An icon. |
| `type: picture` | [PictureSetting](#picturesetting) | A picture of the user's own. |
| `type: action` | [ActionSetting](#actionsetting) | What a touch does. |
| `type: list` | [ListSetting](#listsetting) | A list the user fills in, such as keys. |

Every one of them also has:

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What stands after set. where it is read. Never change it once it is shared. | yes |
| `title` | text | The name people see. | yes |
| `hint` | text | A sentence more. | no |
| `if` | [Condition](conditions-and-actions.md#condition) | Only shown while this holds. | no |
| `group` | text | The heading it stands under in Edit, with all others that have the same. | no |

## SwitchSetting

On or off.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `switch` | Which kind of setting. | yes |
| `default` | `true` or `false` | Whether it is on until somebody changes it. | yes |

It also has the fields every form of [Setting](#setting) has.

## NumberSetting

A number.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `number` | Which kind of setting. | yes |
| `default` | number | What it is until somebody changes it. | yes |
| `min` | number | The lowest it can be. | no |
| `max` | number | The highest it can be. | no |
| `step` | number | How far one press goes. | no |
| `unit` | [Unit](README.md#unit) | Shown after the number. | no |
| `of` | [Id](README.md#id) | Only for a field of a list: the field beside it that is a value. The number is then typed and written in the unit that value is read in, such as GB or °F, and is kept in the value's own unit, such as B or °C. A new item starts without it, whatever default says. | no |
| `more` | `true` or `false` | Folded away under More settings. Left out: false. | no |

It also has the fields every form of [Setting](#setting) has.

## ChoiceSetting

One of several, or several with many. Either written here, or taken from a list.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `choice` | Which kind of setting. | yes |
| `default` | text or number or list of text or number | What is chosen until somebody changes it. | yes |
| `options` | list of [SettingOption](#settingoption) | What there is to choose from. | no |
| `from` | [ValueName](README.md#valuename) | A list to choose from, such as the graphics cards. | no |
| `auto` | `true` or `false` or [ValueName](README.md#valuename) | Adds Auto, which lets Sidegrid choose. With true its value is "auto". With from it can name a value that holds the key of a row, such as gpu.id: Auto is then that row, and so is a chosen row that is gone. The setting then reads as that row's key, never as "auto". | no |
| `stays` | `true` or `false` | A chosen row that is gone stays chosen, for a choice whose auto names a value: nothing is read for it then, and set.\<id>.auto is false. Without this it is Auto. | no |
| `many` | `true` or `false` | Several may be chosen. | no |
| `most` | whole number (1 to 100) | With many: no more than so many can be chosen. | no |
| `says` | [ValueName](README.md#valuename) | A value with a text that is shown under what there is to choose from, such as what is missing there. Only who chooses reads it. | no |

It also has the fields every form of [Setting](#setting) has.

## SettingOption

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `value` | text or number | What the setting is when this is chosen. | yes |
| `title` | text | The name people see. | yes |

## TextSetting

Text.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `text` | Which kind of setting. | yes |
| `default` | text | What it says until somebody changes it. | yes |
| `max` | whole number (1 to 2000) | At most this many letters. | no |

It also has the fields every form of [Setting](#setting) has.

## TimeSetting

A date and a time.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `time` | Which kind of setting. | yes |
| `default` | text | Such as 2027-01-01T00:00, in this PC's time, or empty. | yes |

It also has the fields every form of [Setting](#setting) has.

## ValueSetting

A value the user picks.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `value` | Which kind of setting. | yes |
| `default` | text | A value's name, or empty. | yes |
| `only` | list of `number`, `text`, `word`, `bool`, `time`, `list`, `series`, `picture`, `video`, `color` or `meter` | Only values of these types. | no |

It also has the fields every form of [Setting](#setting) has.

## ValuesSetting

Several values the user picks.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `values` | Which kind of setting. | yes |
| `default` | list of [ValueName](README.md#valuename) | Which values are there until somebody changes them. | yes |
| `max` | whole number (1 to 60) | At most this many. | no |

It also has the fields every form of [Setting](#setting) has.

## IconSetting

An icon.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `icon` | Which kind of setting. | yes |
| `default` | [IconName](README.md#iconname) or `""` | The icon until somebody changes it. "" is none. | yes |

It also has the fields every form of [Setting](#setting) has.

## PictureSetting

A picture of the user's own.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `picture` | Which kind of setting. | yes |

It also has the fields every form of [Setting](#setting) has.

## ActionSetting

What a touch does.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `action` | Which kind of setting. | yes |
| `default` | [Actions](conditions-and-actions.md#actions) | What it does until somebody changes it. | no |

It also has the fields every form of [Setting](#setting) has.

## ListSetting

A list the user fills in, such as keys.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `list` | Which kind of setting. | yes |
| `fields` | list of [ListField](#listfield) | What each item has. | yes |
| `max` | whole number (1 to 100) | At most this many. | no |
| `key` | [Id](README.md#id) | The field that names an item. One of them is then read by it: set.icons.{item.id}.icon. | no |
| `default` | list of object | The items until somebody changes them. | yes |

It also has the fields every form of [Setting](#setting) has.

## ListField

What each item of a list setting has.

| Starts with | Form | What it is |
| --- | --- | --- |
| `type: switch` | [SwitchSetting](#switchsetting) | On or off. |
| `type: number` | [NumberSetting](#numbersetting) | A number. |
| `type: choice` | [ChoiceSetting](#choicesetting) | One of several, or several with many. |
| `type: text` | [TextSetting](#textsetting) | Text. |
| `type: time` | [TimeSetting](#timesetting) | A date and a time. |
| `type: value` | [ValueSetting](#valuesetting) | A value the user picks. |
| `type: values` | [ValuesSetting](#valuessetting) | Several values the user picks. |
| `type: icon` | [IconSetting](#iconsetting) | An icon. |
| `type: picture` | [PictureSetting](#picturesetting) | A picture of the user's own. |
| `type: action` | [ActionSetting](#actionsetting) | What a touch does. |

## Preset

A name for a set of settings.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What the studio calls it. Never change it once it is shared. | yes |
| `title` | text | The name people see. | yes |
| `settings` | object | Settings and their values. | yes |

## Decision

One word out of several.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `first` | list of [DecisionWord](#decisionword) | The word of the first one that holds counts. With none it is what my starts with. | yes |
| `lasts` | number (0 to 60) or [ValueName](README.md#valuename) | Another word counts only once it has been the one for so many seconds. 0 when left out. | no |

## DecisionWord

A word, and when it is the one.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `if` | [Condition](conditions-and-actions.md#condition) | Left out: always. | no |
| `say` | [Id](README.md#id) | The word. | yes |

## Count

How many items of a list something is true of.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `of` | [ValueName](README.md#valuename) | The list. | yes |
| `where` | [Condition](conditions-and-actions.md#condition) | Only the items this holds for. item is the one being looked at. | no |
| `value` | [ValueName](README.md#valuename) | A value of each item, such as item.load. Items whose value nobody knows, or whose value is old, aren't counted, and while that is all of them there is no count. | no |
| `means` | [StateWord](README.md#stateword) or list of [StateWord](README.md#stateword) | Only the items whose value means this, or one of these: by its own levels or states, as it is coloured. A number with levels that has reached neither warning nor danger is ok. What nothing judges, such as a number without levels, means none of these. | no |
| `well` | [Template](README.md#template) | For a word, or on and off: the word that is well. Then it means ok when it is that, and danger when it isn't, as with blocks. While it is empty this does nothing. | no |

## TileLook

How a tile differs from the theme's. What is left out, or a value that holds another word, is as the theme has it.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `frame` | `none`, `thin` or `thick` or [ValueName](README.md#valuename) | The line round it, and the room inside that. With none a picture reaches to its edge. | no |
| `corners` | number (0 to 60), `pill` or [ValueName](README.md#valuename) | In px, or pill for as round as they can be. A picture on it has them too. | no |
| `gloss` | `soft` or `strong` or [ValueName](README.md#valuename) | A shine over it and what is on it. | no |
| `press` | `dip`, `glow` or `none` or [ValueName](README.md#valuename) | What a touch looks like: it gets smaller (dip), lights up in the accent (glow), or nothing. | no |

## Swipe

What a finger does that swipes across. One that begins here never turns the display's page, also when nothing is said for its way. A tap on a key in it is still a tap.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `left` | [Actions](conditions-and-actions.md#actions) | What a swipe to the left does, as on to the next page. | no |
| `right` | [Actions](conditions-and-actions.md#actions) | What a swipe to the right does, as back to the page before. | no |
| `if` | [Condition](conditions-and-actions.md#condition) | Only while this holds. Otherwise the swipe is the display's. | no |

## ElementLevels

When a number is worth a colour. A name shared by the whole app (load, temp, drive-temp, full), or the numbers each level starts at, in the value's own unit: a number, or the setting that has it, such as set.hot. Without any of them it never has a colour.

It is one of:

- `load`, `temp`, `drive-temp` or `full`
- an object, with the fields below

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `lit` | number or [ValueName](README.md#valuename) | Worth a look. | no |
| `warning` | number or [ValueName](README.md#valuename) | Not good. | no |
| `danger` | number or [ValueName](README.md#valuename) | Wrong. | no |
| `low` | `true` | Low is what's bad: each level starts at its number and goes down. | no |

## SoundLevels

From how many dB on it is amber, and red.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `warning` | number (-120 to 0) or [ValueName](README.md#valuename) | Amber from here on. | no |
| `danger` | number (-120 to 0) or [ValueName](README.md#valuename) | Red from here on. | no |

## MeterLook

How a meter is drawn on this widget. What is left out is as the theme has its bars, and so is a word that isn't known, such as theme. What a style has no use for does nothing.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `bars`, `segments`, `needle`, `ring`, `mirror` or `scroll` or [ValueName](README.md#valuename) | How it is drawn. bars are two bars. segments are made of cells that are lit or not, the theme's own where its bars have some. needle has a dial for each side, and ring one ring in the other, the left one outside. mirror goes both ways from the middle, left and right. scroll is how loud it was in the last seconds, and runs to the left. | no |
| `cells` | whole number (0 to 64) or [ValueName](README.md#valuename) | How many cells segments has, and mirror on each side. 0 or left out: as many as there is room for. | no |
| `coloring` | `one`, `levels`, `ramp`, `thermal`, `viridis`, `magma`, `ice`, `synth` or `mono` or [ValueName](README.md#valuename) | Colours that lie still along the whole of it, so that louder sound reaches further into them. one is the colour of what stands out all the way, levels goes from the theme's ok to warning and danger, ramp has what stands out, series-2 and series-3, and the others have colours of their own. Left out, it changes colour at its levels. | no |
| `sides` | [SwitchOrName](README.md#switchorname) | Writes L and R beside the two sides. | no |
| `readings` | [SwitchOrName](README.md#switchorname) | Writes how loud each side is, in dB. With linger it is where it was loudest. | no |
| `clip` | [SwitchOrName](README.md#switchorname) | A light that is red for ten seconds after the sound was as loud as it gets. | no |

## SpectrumLook

How a spectrum is drawn on this widget. What is left out is as the theme has it, and so is a word that isn't known, such as theme. What a style has no use for does nothing.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | [SoundStyle](README.md#soundstyle) or [ValueName](README.md#valuename) | How it is drawn. | no |
| `ends` | `square`, `round` or `pill` or [ValueName](README.md#valuename) | The ends of bars and spokes. | no |
| `smooth` | [SwitchOrName](README.md#switchorname) | line goes in a curve instead of straight from pitch to pitch. Off or left out, it is as the theme has it. | no |
| `space` | `none`, `narrow`, `medium` or `wide` or [ValueName](README.md#valuename) | The room between two bars, as a share of a bar's place. It goes before the theme's gap. | no |
| `line` | `thin`, `medium` or `thick` or [ValueName](README.md#valuename) | How thick the line of line and wave is. | no |
| `from` | `foot`, `top` or `left` or [ValueName](README.md#valuename) | Where bars, segments, dots, line and mirror grow from. foot when left out. From the left they lie, with the low pitches on top. | no |
| `coloring` | [SoundColoring](README.md#soundcoloring) or [ValueName](README.md#valuename) | What it is coloured in. | no |
| `marks` | [ColorRole](README.md#colorrole) or [ValueName](README.md#valuename) | The colour of the marks where it was loudest. As the bars when left out. | no |
| `glow` | `none`, `soft` or `strong` or [ValueName](README.md#valuename) | Light round what is drawn. | no |
| `opacity` | number (10 to 100) or [ValueName](README.md#valuename) | How solid it is, in per cent. 100 when left out. | no |
| `rest` | number (0 to 50) or [ValueName](README.md#valuename) | How high a bar is at least, in per cent, so that silence is seen too. 0 when left out. | no |
| `fade` | number (0 to 200) or [ValueName](README.md#valuename) | How wide its two ends fade out, in px. 0 when left out. | no |
| `size` | `XS`, `S`, `M`, `L`, `XL` or `XXL` | As high as an icon of that size, and in a row as wide as that: for a few bars beside a text. Left out, it takes the room there is. | no |

## TrendLine

A level line across a graph.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `at` | number or [ValueName](README.md#valuename) | Where it lies: a number in the unit of the first value, or a value. The scale reaches up to it, also above max. One at the very bottom or below isn't drawn. | yes |
| `role` | `dim`, `lit`, `ok`, `info`, `warning` or `danger` | Its colour. dim when left out. | no |

## RepeatLine

A level line across items that lie side by side.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `at` | number or [ValueName](README.md#valuename) | Where it lies, on the scale of along: a number, or a value. One before the first item or that isn't known isn't drawn, and one after the last lies at the end. | yes |
| `per` | number | It lies at this divided by at. With 1000 a frame rate lies at the milliseconds of its frames. | no |
| `label` | [Template](README.md#template) | What is written beside it. | no |
| `role` | `dim`, `lit`, `ok`, `info`, `warning` or `danger` | Its colour. dim when left out. | no |
| `if` | [Condition](conditions-and-actions.md#condition) | Drawn only while this holds. | no |

## TimelineBehind

Another list with times, faint behind the blocks, such as a forecast.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `list` | [ValueName](README.md#valuename) | A list. | yes |
| `at` | [Id](README.md#id) | The field with the time. | yes |
| `line` | [Id](README.md#id) | The field for the line, written at some times too. | yes |
| `bars` | [Id](README.md#id) | The field for the bars, in per cent. | no |
| `if` | [Condition](conditions-and-actions.md#condition) | Only while this holds. | no |

## FaderLook

How a fader is drawn on this widget. What is left out is as the theme has it, and so is a word that isn't known, such as theme.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `round`, `cap`, `segments`, `fill` or `dial` or [ValueName](README.md#valuename) | round has a round knob and cap a flat one, as on a mixer. segments has no knob: it is a column of cells that are lit up to the value, the theme's own where its bars have some. fill is a field as wide as there is room, filled up to the value. dial is round: a finger turns it along its ring from where it is, and a tap on it does nothing. | no |
| `hollow` | [SwitchOrName](README.md#switchorname) | Of round and cap: the track isn't filled up to the knob. | no |
| `number` | [SwitchOrName](README.md#switchorname) | Of fill and dial: the value is written on it. | no |
| `track` | `warmth` or [ValueName](README.md#valuename) | warmth shows the colours of white light along the whole of it, from the lowest to the highest the value can be: for a value in kelvin, with min and max as the lamp has them. Where no style is said, it has a round knob. | no |

## Pick

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `below` | [CardSize](#cardsize) | For cards smaller than this. | no |
| `rail` | `across` or `down` | Only on a rail: one that lies, along the top or the bottom (across), or one that stands (down). | no |
| `if` | [Condition](conditions-and-actions.md#condition) | Only about settings: a value that changes would make the layout jump. | no |
| `use` | [Id](README.md#id) | A name from layouts, or view. | yes |

## CardSize

For cards smaller than this.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `width` | number (at least 1) | In px. | no |
| `height` | number (at least 1) | In px. | no |

## Details

More about one item of a list. The app decides whether it opens in the card or over the page.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `open` | text | What remembers which one is open, such as my.open. | yes |
| `from` | [ValueName](README.md#valuename) | The list it is one of. | yes |
| `title` | [Template](README.md#template) | The title. The app adds the button that closes it. | yes |
| `view` | [Element](elements.md#element) | What is shown about it. item is the one that's open. | yes |
| `opens` | list of [Opening](#opening) | Rules that open one by themselves. | no |

## Opening

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What a card calls it, to switch it off. | yes |
| `title` | text | The name people see, to switch it off. | yes |
| `when` | [Condition](conditions-and-actions.md#condition) | Opens each item this starts to hold for. | yes |
| `seconds` | number (5 to 120) | How many seconds it stays open. 20 when left out. | no |
