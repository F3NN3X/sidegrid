<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Elements

A widget's `view` is one element, and elements that hold others (`col`, `row`, `repeat`, `table`) build it up; the first word of an element says which it is.

## An example

Two of the tiles in a row of the widget `glance`.

```json
{
  "row": [
    {
      "col": [{ "text": "Processor", "style": "label" }, { "number": "cpu.load", "size": "M" }],
      "box": "tile",
      "justify": "center",
      "grow": 1,
      "gap": 2,
      "id": "cpu",
      "optional": "Processor"
    },
    {
      "col": [{ "text": "Graphics", "style": "label" }, { "number": "gpu.load", "size": "M" }],
      "box": "tile",
      "justify": "center",
      "grow": 1,
      "gap": 2,
      "id": "gpu",
      "optional": "Graphics"
    }
  ],
  "gap": 8
}
```

From `builtin/widgets/glance/widget.json`, cut down.

Back to [the index](README.md).

## Element

One building block of a widget. Its first word says which.

| Starts with | Form | What it is |
| --- | --- | --- |
| `col` | [Col](#col) | Elements below each other. |
| `row` | [Row](#row) | Elements side by side. |
| `heading` | [Heading](#heading) | The title line of a widget. |
| `text` | [Text](#text) | A line of text. |
| `number` | [Number](#number) | A value with its unit. |
| `stat` | [Stat](#stat) | A value with its name on the same line. |
| `symbol` | [Symbol](#symbol) | An icon by itself. |
| `lamp` | [Lamp](#lamp) | A light for a state. |
| `gauge` | [Gauge](#gauge) | The theme's gauge. |
| `rings` | [Rings](#rings) | Up to four values as rings inside each other, the first outermost. |
| `bar` | [Bar](#bar) | How full something is. |
| `range` | [Range](#range) | A stretch on a common scale, such as a day's lowest and highest temperature. |
| `meter` | [Meter](#meter) | How loud something is, left and right, live. |
| `spectrum` | [Spectrum](#spectrum) | Sound by pitch, live, in the theme's own style. |
| `trend` | [Trend](#trend) | A graph of values that keep their history. |
| `chart` | [Chart](#chart) | A graph of a list with times, such as a forecast or a price. |
| `heat` | [Heat](#heat) | A field of colour, one for each item of a list, such as days or cores. |
| `blocks` | [Blocks](#blocks) | A value's past as blocks, each in the colour of its level. |
| `share` | [Share](#share) | How a whole is shared out over a list. |
| `swatch` | [Swatch](#swatch) | A dot in the colour share uses for an item, or in a colour from the data. |
| `repeat` | [Repeat](#repeat) | The same element for each item of a list. |
| `table` | [Table](#table) | Rows that line up. |
| `timeline` | [Timeline](#timeline) | Things that last, on a time scale with a line for now. |
| `clock` | [Clock](#clock) | A clock face with hands. |
| `compass` | [Compass](#compass) | A compass. |
| `sunpath` | [Sunpath](#sunpath) | The path of the sun, and where it is now. |
| `image` | [Image](#image) | A picture. |
| `video` | [Video](#video) | A camera or a clip that a value of a plugin names: MP4, WebM, or a stream of pictures (MJPEG). |
| `art` | [Art](#art) | The theme's picture of the weather. |
| `web` | [Web](#web) | A web page in a closed frame. |
| `button` | [Button](#button) | A key for touch. |
| `fader` | [Fader](#fader) | A slider that sends a command. |
| `toggle` | [Toggle](#toggle) | A switch that sends a command. |
| `divider` | [Divider](#divider) | A thin line between two elements. |
| `draw` | [Draw](#draw) | Something the widget's script draws. |
| `piece` | [PieceElement](#pieceelement) | A shared part of your own, by its name. |

## Col

Elements below each other.

It starts with the word `col`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `col` | list of [Element](#element) | The elements, from the top. | yes |
| `swipe` | [Swipe](widget.md#swipe) | What a swipe across it does, instead of turning the display's page. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate), [ElementBox](#elementbox) and [ElementTouch](#elementtouch).

## ElementCommon

What every element may have.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | A name of its own, so a card can remember something about it. Never change it once it's shared. | no |
| `optional` | text | What this part is called. Then it can be hidden on a card. Needs an id. | no |
| `grow` | number (0 to 20) | Its share of the room that is left. | no |
| `if` | [Condition](conditions-and-actions.md#condition) | Shown only while this holds. | no |
| `drop` | whole number (1 to 20) | May go when there's no room. The highest number goes first, and only what makes room goes. | no |

## ElementState

What an element means, for its colour.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `state` | [StateWord](README.md#stateword), [ValueName](README.md#valuename) or object of [Condition](conditions-and-actions.md#condition), by name | What it means right now: a word, a value that holds one, or a condition per word. | no |

## ElementBox

What an element that holds others may have.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `gap` | number (0 to 40) | The space between them. | no |
| `align` | `start`, `center` or `end` | Across the direction they lie in. | no |
| `justify` | `start`, `center`, `end` or `between` | Along the direction they lie in. | no |
| `box` | `tile` or `plain` or [ValueName](README.md#valuename) | A surface of its own. plain shows it only while it has a state, such as today in a month. A value that holds another word than these is no surface. | no |
| `tile` | [TileLook](widget.md#tilelook) | How its tile differs from those of the theme. It needs a box. | no |
| `tint` | [ValueName](README.md#valuename) | A colour from the data for the tile, such as a team's, or, from a setting, a number from 1 to 6 for one of the theme's six. Without a box what is in it takes the colour, and nothing is behind it. | no |
| `backdrop` | [Backdrop](widget.md#backdrop) | A picture from the data, behind what is in it. | no |

## ElementTouch

What a finger does. What can be touched needs "box": "tile".

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |

## Row

Elements side by side.

It starts with the word `row`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `row` | list of [Element](#element) | The elements, from the left. | yes |
| `swipe` | [Swipe](widget.md#swipe) | What a swipe across it does, instead of turning the display's page. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate), [ElementBox](#elementbox) and [ElementTouch](#elementtouch).

## Heading

The title line of a widget.

It starts with the word `heading`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `heading` | [Template](README.md#template) | The title. | yes |
| `icon` | [IconName](README.md#iconname) or text | The icon in front of it. | no |
| `note` | [Template](README.md#template) | Small, at the end of the line. | no |

It also takes everything in [ElementCommon](#elementcommon) and [ElementState](#elementstate).

## Text

A line of text.

It starts with the word `text`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `text` | [Template](README.md#template) | The text. | yes |
| `style` | `text`, `title`, `label` or `chip` | What kind of text it is. A label is quieter, a chip has a surface. | no |
| `tint` | [ValueName](README.md#valuename) | A value with a colour from the data for the text, such as that of a name in a chat. It is made lighter or darker until it can be read there. Without a colour the text is as the theme has it. | no |
| `lines` | whole number (1 to 12) | How many lines it may take. | no |
| `zone` | [Template](README.md#template) | The times in it are those of another time zone, such as Europe/Oslo. Empty: this PC's. | no |
| `blink` | [SwitchOrName](README.md#switchorname) | The colons in it are there one second and gone the next, as on a clock without seconds. They stand still with less movement. | no |
| `align` | `start`, `center` or `end` | Where it stands. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize) and [ElementState](#elementstate).

## ElementSize

How large an element is.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `size` | `XS`, `S`, `M`, `L`, `XL` or `XXL` | A step, not pixels. The app makes everything as large as the card allows. | no |

## Number

A value with its unit.

It starts with the word `number`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `number` | [ValueName](README.md#valuename) | The value. | yes |
| `bare` | `true` or `false` | Without the unit. | no |
| `change` | [Minutes](README.md#minutes) | Instead of the value: by how many per cent it rose or fell in so many minutes, with an arrow. Nothing is there while that is less than 1 per cent or not known. The value has to keep its history. | no |
| `above` | number or [ValueName](README.md#valuename) | Instead of the value: for how long it was above this in the last 24 hours, in the unit of the value. Times without a reading don't count. The value has to keep its history, and without any reading this is empty. | no |
| `live` | `true` or `false` | For how loud something is now, in dB, such as the peak of a channel: it is written three times a second, as the loudest since the last time and in whole dB, and says Quiet when nothing was heard for a second. With the state off it says Muted. | no |
| `dragged` | [ValueName](README.md#valuename) | With `live`, the value of a fader or a bar on the same card. While that is dragged, the number is what it is set to. | no |
| `align` | `start`, `center` or `end` | Where it stands. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize), [ElementState](#elementstate), [ElementReading](#elementreading) and [ElementFormat](#elementformat).

## ElementReading

How a value is read, when it differs from what the value itself says.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `min` | number, `auto` or [ValueName](README.md#valuename) | Where its scale begins, in the unit of the value. | no |
| `max` | number, `auto` or [ValueName](README.md#valuename) | Where its scale ends, in the unit of the value. | no |
| `levels` | [ElementLevels](widget.md#elementlevels) | When it is worth a colour. | no |
| `unit` | [Unit](README.md#unit) | Another unit than the value has. | no |

## ElementFormat

How the value of an element is written.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | [ValueFormat](README.md#valueformat) | How it is written. | no |

## Stat

A value with its name on the same line.

It starts with the word `stat`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `stat` | [ValueName](README.md#valuename) | The value. | yes |
| `label` | [Template](README.md#template) | Left out, the value's own name. | no |
| `icon` | [IconName](README.md#iconname) or text | An icon in front of the name. | no |
| `zone` | [Template](README.md#template) | A time in it is that of another time zone, such as Europe/Oslo. Empty: this PC's. | no |
| `over` | `true` or `false` | The name above the value. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize), [ElementState](#elementstate), [ElementReading](#elementreading) and [ElementFormat](#elementformat).

## Symbol

An icon by itself.

It starts with the word `symbol`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `symbol` | [IconName](README.md#iconname) or text | The icon, or a value with the name of one: "{item.kind}". A name that no icon has draws nothing. | yes |
| `fill` | [ValueName](README.md#valuename) | Fills it from below as far as this value has come, in the value's colour. The value needs a top. | no |
| `spin` | number (0 to 6000) or [ValueName](README.md#valuename) | Turns it: a speed in rpm, or a value that is on. | no |
| `logo` | `spotify` | The mark of a service in the place of the icon, as the service wants it: black or white, with room round it. No theme redraws it. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize) and [ElementState](#elementstate).

## Lamp

A light for a state.

It starts with the word `lamp`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `lamp` | [ValueName](README.md#valuename) | The value with the state. | yes |
| `letters` | [Template](README.md#template) | A name. Its first letters stand on a badge then, as for somebody without a picture, and the light at its edge. | no |
| `picture` | [ValueName](README.md#valuename) | With letters: a picture instead, once it is there. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize) and [ElementState](#elementstate).

## Gauge

The theme's gauge. The value needs a top.

It starts with the word `gauge`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `gauge` | [ValueName](README.md#valuename) | The value it shows. | yes |
| `label` | [Template](README.md#template) | Left out, the value's own name. | no |
| `icon` | [IconName](README.md#iconname) or text | Stands in the middle, in the place of the number and the label. A number beside it can say the value. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate), [ElementReading](#elementreading) and [ElementFormat](#elementformat).

## Rings

Up to four values as rings inside each other, the first outermost. Each needs a top.

It starts with the word `rings`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `rings` | list of [ValueName](README.md#valuename) | The values. A setting that is left empty is no ring. | yes |
| `middle` | [Element](#element) | What stands in the open space. | no |
| `roles` | list of [SeriesRole](README.md#seriesrole) | The colour of each ring, in the same order. | no |
| `when` | list of `true` or [Condition](conditions-and-actions.md#condition) | When each ring is there, in the same order: true, or a condition. The others have the room of one that isn't. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate) and [ElementReading](#elementreading).

## Bar

How full something is. The value needs a top.

It starts with the word `bar`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `bar` | [ValueName](README.md#valuename) | The value that fills it. | yes |
| `step` | number (at least 0.001) or [ValueName](README.md#valuename) | With do. How far one press of an arrow key moves it, in the unit that is shown. With it the mouse wheel over it moves it by as much too, except in a list that scrolls. Left out: the steps the value itself says, or else the finest it is written in, and then the wheel does nothing. | no |
| `upright` | `true` or `false` | Stands instead of lies. | no |
| `blocks` | whole number (2 to 20) or [ValueName](README.md#valuename) | Made of so many blocks, up to 20. The last one that is filled can be so in part. A value below 2 stands for none. | no |
| `wave` | `true` or `false` | Drawn as a wave of sound, for the place in a track. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize), [ElementState](#elementstate), [ElementReading](#elementreading), [ElementFormat](#elementformat) and [ElementCommand](#elementcommand).

## ElementCommand

The command an element sends when it's moved. The app adds the new value.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `do` | [ValueName](README.md#valuename) | The command. | no |
| `with` | object of text, number or `true` or `false`, by name | What else the command needs to know. | no |

## Range

A stretch on a common scale, such as a day's lowest and highest temperature.

It starts with the word `range`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `range` | list of [ValueName](README.md#valuename) | From and to. | yes |
| `within` | list of [ValueName](README.md#valuename) | The lowest and highest of the whole scale. Left out: the scale of the values themselves, and where that has no top a little more than the highest of them. | no |
| `mark` | [ValueName](README.md#valuename) | A value on the same scale that gets a mark, such as what it is now. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize) and [ElementState](#elementstate).

## Meter

How loud something is, left and right, live.

It starts with the word `meter`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `meter` | [ValueName](README.md#valuename) | The value with the sound, of the type meter. | yes |
| `upright` | `true` or `false` | Stands instead of lies. | no |
| `min` | number (-120 to -10) or [ValueName](README.md#valuename) | Where it begins, in dB. -60 when left out. Below that, down to -120, is for a meter whose source hears so little, as the sound devices of this PC do: the meters of Wave Link end at -60. | no |
| `max` | number (-30 to 6) or [ValueName](README.md#valuename) | Where it ends, in dB. 0 when left out, which is as loud as sound gets. | no |
| `levels` | [SoundLevels](widget.md#soundlevels) | From how many dB on it is amber, and red. | no |
| `response` | `instant`, `quick` or `smooth` or [ValueName](README.md#valuename) | How it follows the sound. instant shows each reading as it comes, and is what it does when this is left out. quick is up at once and down slowly, as on a mixer. smooth is slow both ways, as an old meter with a needle. | no |
| `curve` | `even` or `console` or [ValueName](README.md#valuename) | How its dB are spread. even has the same room for each, and is what it does when this is left out. console has more room near 0 dB, where it matters, as on a mixer. | no |
| `linger` | number (0 to 10) or [ValueName](README.md#valuename) | How many seconds a line stays where it was loudest, before it falls. 0 or left out: no line. | no |
| `axis` | [SwitchOrName](README.md#switchorname) | Shows the numbers of its scale beside it, in dB. | no |
| `wide` | number (8 to 1000) or [ValueName](README.md#valuename) | For an upright one: 58 is its usual width, 116 is twice that. At most as wide as its place. | no |
| `look` | [MeterLook](widget.md#meterlook) | How it is drawn, where the widget says so instead of the theme. | no |

It also takes everything in [ElementCommon](#elementcommon).

## Spectrum

Sound by pitch, live, in the theme's own style.

It starts with the word `spectrum`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `spectrum` | [ValueName](README.md#valuename) | The value with the sound, of the type meter. | yes |
| `bands` | whole number (0 to 64) or [ValueName](README.md#valuename) | How many bars it has. 0 or left out: as many as there is room for. The sound has 32 pitches, and more bars than that are filled in between them. | no |
| `min` | number (-70 to -10) or [ValueName](README.md#valuename) | Where a bar begins, in dB. -70 when left out, and nothing says less. | no |
| `max` | number (-40 to 0) or [ValueName](README.md#valuename) | Where a bar is full, in dB. 0 when left out, which is as loud as sound gets. | no |
| `tilt` | number (0 to 6) or [ValueName](README.md#valuename) | Lifts high pitches and lowers deep ones, by so many dB for each octave from 1 kHz. Music looks even with 3. 0 when left out. | no |
| `rise` | number (0 to 2) or [ValueName](README.md#valuename) | How many seconds a bar takes for most of its way up. 0 when left out: at once. | no |
| `fall` | number (0 to 5) or [ValueName](README.md#valuename) | How many seconds a bar takes for most of its way down. 0 when left out: at once. | no |
| `linger` | number (0 to 10) or [ValueName](README.md#valuename) | How many seconds a mark stays where a bar was highest, before it falls. 0: no marks. A switch stands for 1 and 0. Left out, the theme decides. | no |
| `boost` | [SwitchOrName](README.md#switchorname) | Makes quiet sound larger, up to four times, so that the highest bar comes near the top. | no |
| `gain` | number (0.1 to 4) or [ValueName](README.md#valuename) | Makes every bar so many times as high, after boost. 1 when left out. | no |
| `look` | [SpectrumLook](widget.md#spectrumlook) | How it is drawn, where the widget says so instead of the theme. | no |
| `axis` | [SwitchOrName](README.md#switchorname) | Shows the pitches under it, in Hz. For the sound of this PC, which goes from 40 Hz to 16 kHz. | no |

It also takes everything in [ElementCommon](#elementcommon).

## Trend

A graph of values that keep their history.

It starts with the word `trend`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `trend` | [ValueName](README.md#valuename) or list of [ValueName](README.md#valuename) | One value, or up to six. | yes |
| `minutes` | [Minutes](README.md#minutes) | How far back. 5 when left out. | no |
| `names` | list of [Template](README.md#template) | Names for a legend, in the same order. | no |
| `axis` | `true` or `false` | Shows the scale. | no |
| `roles` | list of [SeriesRole](README.md#seriesrole) | The colour of each line, in order; state is ignored. | no |
| `scale` | `even` or `log` | log when small and large values have to show together. | no |
| `lines` | list of [TrendLine](widget.md#trendline) | Level lines, such as 60 and 144 Hz. | no |
| `mirror` | [SwitchOrName](README.md#switchorname) | The first value goes up from the middle and the others down from it, on one scale, such as download and upload. With one value it does nothing. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate), [ElementReading](#elementreading) and [ElementFormat](#elementformat).

## Chart

A graph of a list with times, such as a forecast or a price.

It starts with the word `chart`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `chart` | [ValueName](README.md#valuename) | A list. | yes |
| `at` | [Id](README.md#id) | The field with the time. | yes |
| `of` | list of [Id](README.md#id) | The fields drawn as lines. | yes |
| `bars` | [Id](README.md#id) | A field drawn as columns. | no |
| `icons` | [Id](README.md#id) | A field with an icon for each place. | no |
| `shade` | [Id](README.md#id) | A field that is on or off: where it's on, the graph is shaded. | no |
| `names` | list of [Template](README.md#template) | Names for a legend. | no |
| `roles` | list of [SeriesRole](README.md#seriesrole) | The colour of each line, in the same order. | no |
| `axis` | `true` or `false` | Shows the scale. | no |
| `scale` | `even` or `log` | log when small and large values have to show together. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementReading](#elementreading) and [ElementFormat](#elementformat).

## Heat

A field of colour, one for each item of a list, such as days or cores.

It starts with the word `heat`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `heat` | [ValueName](README.md#valuename) | A list. | yes |
| `of` | [Id](README.md#id) | The field that decides how strong it is. | yes |
| `rows` | whole number (1 to 31) | How many rows. | no |
| `square` | `true` or `false` | Every place is a square. | no |
| `ramp` | `thermal`, `viridis`, `magma`, `ice`, `synth` or `mono` or [ValueName](README.md#valuename) | A scale of several colours from weak to strong, the same ones a spectrum can have, instead of one colour and that of its level. Left out, and with a word that isn't known, such as theme, it is as the theme has it. | no |

It also takes everything in [ElementCommon](#elementcommon) and [ElementReading](#elementreading).

## Blocks

A value's past as blocks, each in the colour of its level.

It starts with the word `blocks`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `blocks` | [ValueName](README.md#valuename) | The value whose past is shown. | yes |
| `minutes` | [Minutes](README.md#minutes) | How far back. 30 when left out. | no |
| `count` | whole number (5 to 120) | How many blocks. 40 when left out. | no |
| `well` | [Template](README.md#template) | For a value that is a word or on and off: what it says when all is well. Each block then is ok or danger. Words are only known from when the card is shown. | no |
| `held` | object of [Condition](conditions-and-actions.md#condition), by name | Instead of the level: each block is in the colour of what held then, a condition per word. Only known from when the card is shown. | no |

It also takes everything in [ElementCommon](#elementcommon) and [ElementReading](#elementreading).

## Share

How a whole is shared out over a list.

It starts with the word `share`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `share` | [ValueName](README.md#valuename) | A list. | yes |
| `of` | [Id](README.md#id) | The field that is each one's part. | yes |

It also takes everything in [ElementCommon](#elementcommon) and [ElementSize](#elementsize).

## Swatch

A dot in the colour share uses for an item, or in a colour from the data.

It starts with the word `swatch`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `swatch` | [ValueName](README.md#valuename) | n for the item's number, or a value with a colour. | yes |

It also takes everything in [ElementCommon](#elementcommon) and [ElementSize](#elementsize).

## Repeat

The same element for each item of a list.

It starts with the word `repeat`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `repeat` | [ValueName](README.md#valuename) | A list. connections stands for the servers this card shows. | yes |
| `as` | [Element](#element) | What each item looks like. Inside it, item is the one being drawn. | yes |
| `across` | whole number (1 to 24), `auto` or `all` or [ValueName](README.md#valuename) | How many side by side. auto fits as many as wide allows, all puts them on one line. Left out, they lie below each other. | no |
| `even` | `true` or `false` | With across auto: each stays as wide as in a full row, also when there are too few to fill one. | no |
| `fill` | `true` or `false` | Shares all the height there is. | no |
| `aligned` | `true` or `false` | With fill: the first part of each item, such as a ring, is as high as that of those beside it, and what follows begins on the same line. as is a column of two parts then, or of such a column for each kind of item. A column with one part has the room of both. | no |
| `gap` | number (0 to 40) or [ValueName](README.md#valuename) | The space between them. | no |
| `foot` | [SwitchOrName](README.md#switchorname) | The first item lies at the foot and the others above it, as in a chat whose newest message is sorted first. Only for items below each other. | no |
| `wide` | number (8 to 1000) or [ValueName](README.md#valuename) | With auto or all: how wide each is at least, in px. | no |
| `along` | [Id](README.md#id) | With lines: the field with a number that goes up from item to item, such as where each bar begins. | no |
| `lines` | list of [RepeatLine](widget.md#repeatline) | Level lines through items on one line (across is all), such as what 60 frames a second takes. It needs along. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate) and [ElementList](#elementlist).

## ElementList

How a list is chosen from, and what happens when it's too long.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `where` | [Condition](conditions-and-actions.md#condition) | Only the items this holds for. | no |
| `sort` | text | The field to sort by, such as item.name. A minus in front turns it round: -item.temp. Or a choice setting whose values are such fields: set.order. An empty one keeps the order they come in. | no |
| `limit` | whole number (1 to 500) or [ValueName](README.md#valuename) | At most this many. Left out, or from a setting: no more than 100 are drawn. | no |
| `overflow` | `more`, `turn`, `scroll` or `cut` | What happens to the ones there's no room for: say how many (more), show them in turn, scroll, or leave them out. With cut and across all, whole items go before parts of one. A card can choose another. more when left out. | no |
| `every` | number (3 to 120) | With turn: seconds until the next ones. | no |
| `empty` | [Template](README.md#template) | What to say when the list is empty. | no |

## Table

Rows that line up.

It starts with the word `table`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `table` | [ValueName](README.md#valuename) | A list. | yes |
| `columns` | list of [Column](#column) | From the left. | yes |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate), [ElementList](#elementlist) and [ElementTouch](#elementtouch).

## Column

One column of a table.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | A name of its own. Never change it once it's shared. | no |
| `optional` | text | What this column is called. Then it can be hidden on a card. Needs an id. | no |
| `cell` | [Element](#element) | What stands in it. item is the row. | yes |
| `head` | [Template](README.md#template) | The words above it. | no |
| `align` | `start`, `center` or `end` | Where the content stands. | no |
| `drop` | whole number (1 to 20) | May go when there's no room. The highest number goes first, and only what makes room goes. | no |
| `grow` | number (0 to 20) | Its share of the room that is left. Left out, it's as wide as what stands in it. | no |

## Timeline

Things that last, on a time scale with a line for now. Those that overlap get a lane each.

It starts with the word `timeline`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `timeline` | [ValueName](README.md#valuename) | A list. | yes |
| `at` | [Id](README.md#id) | The field with the start. | yes |
| `to` | [Id](README.md#id) | The field with the end. | yes |
| `lane` | [Id](README.md#id) | A field that names the lane. | no |
| `span` | `day` or list of number (-168 to 168) or [ValueName](README.md#valuename) | The whole day, or hours before and after now, such as [-1, 8] or [-1, "set.hours"]. | no |
| `upright` | `true` or `false` | The time goes down instead of to the right. | no |
| `where` | [Condition](conditions-and-actions.md#condition) | Only the items this holds for. | no |
| `as` | [Element](#element) | What stands in each block. | no |
| `behind` | [TimelineBehind](widget.md#timelinebehind) | Another list with times, faint behind the blocks, such as a forecast. | no |
| `empty` | [Template](README.md#template) | What to say when there's nothing in it. | no |

It also takes everything in [ElementCommon](#elementcommon) and [ElementState](#elementstate).

## Clock

A clock face with hands.

It starts with the word `clock`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `clock` | [ValueName](README.md#valuename) | A time, such as now. | yes |
| `showSeconds` | [SwitchOrName](README.md#switchorname) | Shows a hand for the seconds. | no |
| `zone` | [Template](README.md#template) | Another time zone, such as Europe/Oslo. Empty: this PC's. | no |

It also takes everything in [ElementCommon](#elementcommon).

## Compass

A compass. Its arrow points where the wind blows.

It starts with the word `compass`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `compass` | [ValueName](README.md#valuename) | Where it comes from, in degrees. | yes |

It also takes everything in [ElementCommon](#elementcommon).

## Sunpath

The path of the sun, and where it is now.

It starts with the word `sunpath`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `sunpath` | list of [ValueName](README.md#valuename) | Sunrise and sunset. | yes |
| `stays` | [ValueName](README.md#valuename) | up or down, on days when it stays so. | no |

It also takes everything in [ElementCommon](#elementcommon).

## Image

A picture.

It starts with the word `image`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `image` | [ValueName](README.md#valuename) | The value with the picture. | yes |
| `letters` | [Template](README.md#template) | A name. Its first letters are shown when there's no picture. | no |
| `whole` | `true` or `false` | With letters: all of the name instead of its first letters. | no |
| `tint` | [ValueName](README.md#valuename) | With letters: a colour from the data that they stand on, such as one made from the name. | no |
| `across` | `true` or `false` | As wide as its place, and as high as its ratio makes it, instead of as high as there is room. For covers in a list that scrolls. | no |
| `waits` | `true` or `false` | It is loaded only shortly before it can be seen, and not while its card is covered or the display is dark. For long lists that scroll. Its place is as large before as after. | no |
| `style` | `plain`, `cover`, `avatar`, `disc`, `record` or `artwork` | plain, in the theme's frame for covers or portraits, or round as a disc. record is a black record with the picture on its label, and an arm that lies on it while it turns. artwork shows all of a cover just as it is: without the theme's frame, with small corners, and without the theme's effects on its card. | no |
| `fit` | `contain` or `cover` | contain shows all of it, cover fills the space. | no |
| `ratio` | text | Width to height, such as 16/9. | no |
| `align` | `start`, `center` or `end` | Where it stands. | no |
| `spin` | number (0 to 6000) or [ValueName](README.md#valuename) | Turns it: a speed in rpm, or a value that is on. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize) and [ElementState](#elementstate).

## Video

A camera or a clip that a value of a plugin names: MP4, WebM, or a stream of pictures (MJPEG). It starts without sound, and stops while nobody sees it. A page plays four at a time.

It starts with the word `video`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `video` | [ValueName](README.md#valuename) | The value with the video. | yes |
| `still` | [ValueName](README.md#valuename) | A picture until it plays. | no |
| `sound` | `true` or `false` | A touch turns the sound on. | no |
| `fit` | `contain` or `cover` | contain shows all of it, cover fills the space. | no |

It also takes everything in [ElementCommon](#elementcommon).

## Art

The theme's picture of the weather.

It starts with the word `art`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `art` | [ValueName](README.md#valuename) | A word: clear, clear-night, partly, partly-night, cloud, fog, drizzle, rain, sleet, snow, storm or wind. | yes |

It also takes everything in [ElementCommon](#elementcommon) and [ElementSize](#elementsize).

## Web

A web page in a closed frame. Its scripts and forms work, but it has no sign-in of yours, no camera, microphone or sound of its own, opens no window and can't reach the page around it. Only https, or an address on your own network that is listed in settings.json under network.pages. Of what this PC knows nothing can be in the address, only what the user types or chooses in a setting. A link to a video on YouTube shows the video alone, which can fill the display. Some sites refuse to be shown in a frame.

It starts with the word `web`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `web` | [Template](README.md#template) | The address, such as https://example.com or {set.address}. | yes |
| `minutes` | number (0 to 1440) or [ValueName](README.md#valuename) | Loads the page again after so many minutes: a number or a setting. 0 or left out: never. | no |
| `full` | `true` or `false` or [ValueName](README.md#valuename) | A button on it that has the card fill the display, or a setting that says so. The page isn't loaded again for it, and gets no more rights. Left out: false. | no |
| `reload` | `true` or `false` or [ValueName](README.md#valuename) | A button on it that loads the page again, or a setting that says so. With keep it is the page that is open there, otherwise the address of the card. Left out: false. | no |
| `fullMinutes` | number (0 to 1440) or [ValueName](README.md#valuename) | After so many minutes the card goes back by itself: a number or a setting. A touch on the page itself can't be seen, so it doesn't count. 0 or left out: never. | no |
| `keep` | `true` or `false` or [ValueName](README.md#valuename) | Keeps the user signed in to the site: true, or a setting that says so. Only Sidegrid's own Web page widget may have it, and only for sites in settings.json under safety.sites. It is shown in a display window of the app on this PC and nowhere else. Left out: false. | no |
| `sees` | [ValueName](README.md#valuename) | With keep: the setting that says which device the site is told that it is on: pc, iphone, android, ipad, android-tablet, tv, or own for agent. Only Sidegrid's own Web page widget may have it. Left out: this PC. | no |
| `agent` | [ValueName](README.md#valuename) | With sees at own: the setting with the text that the site gets as the name of the browser. Only Sidegrid's own Web page widget may have it. | no |
| `runs` | `true` or `false` or [ValueName](README.md#valuename) | With keep: the site goes on while nobody sees it, such as one with music: true, or a setting that says so. Only Sidegrid's own Web page widget may have it. Left out: false, and it is closed after 5 minutes. | no |
| `zoom` | number (50 to 150) or [ValueName](README.md#valuename) | How large the page is drawn, in percent: a number or a setting. A video has its own size. Left out: 100. | no |

It also takes everything in [ElementCommon](#elementcommon).

## Button

A key for touch.

It starts with the word `button`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `button` | [Template](README.md#template) | The text on it. Empty when it only has an icon. | yes |
| `icon` | [IconName](README.md#iconname) or text | The icon on it. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize), [ElementState](#elementstate) and [ElementTouch](#elementtouch).

## Fader

A slider that sends a command.

It starts with the word `fader`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `fader` | [ValueName](README.md#valuename) | The value it shows and changes. | yes |
| `label` | [Template](README.md#template) | Left out, the value's own name. | no |
| `look` | [FaderLook](widget.md#faderlook) | How it is drawn, where the widget says so instead of the theme. | no |
| `step` | number (at least 0.001) or [ValueName](README.md#valuename) | How far one press of an arrow key moves it, in the unit that is shown. With it the mouse wheel over it moves it by as much too, except in a list that scrolls. Left out: the steps the value itself says, or else the finest it is written in, and then the wheel does nothing. | no |
| `axis` | [SwitchOrName](README.md#switchorname) | Shows the numbers of its scale beside it, from its lowest to its highest. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementState](#elementstate), [ElementReading](#elementreading), [ElementFormat](#elementformat) and [ElementCommand](#elementcommand).

## Toggle

A switch that sends a command.

It starts with the word `toggle`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `toggle` | [ValueName](README.md#valuename) | The value it shows and changes. | yes |
| `label` | [Template](README.md#template) | Left out, the value's own name. | no |

It also takes everything in [ElementCommon](#elementcommon), [ElementSize](#elementsize), [ElementState](#elementstate) and [ElementCommand](#elementcommand).

## Divider

A thin line between two elements.

It starts with the word `divider`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `divider` | `true` | Always true. | yes |

It also takes everything in [ElementCommon](#elementcommon).

## Draw

Something the widget's script draws. Only in a widget with a script.

It starts with the word `draw`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `draw` | [Id](README.md#id) | A name from draws. | yes |

It also takes everything in [ElementCommon](#elementcommon).

## PieceElement

A shared part of your own, by its name. Only in widgets of your own: a file that is shared holds what is in it instead.

It starts with the word `piece`.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `piece` | [Id](README.md#id) | Which one. | yes |
| `with` | object of text, by name | What differs here, by the ids of its takes. A value can also be one of this widget: item.load, set.which. | no |

It also takes everything in [ElementCommon](#elementcommon).

## ValueChange

How one value is shown on one card, when it differs from what the value says itself.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `label` | text | Another name. | no |
| `unit` | text | Another unit, as text. | no |
| `times` | number | Multiplied by this first. | no |
| `decimals` | whole number (0 to 4) | How many digits stand after the point. | no |
| `min` | number | Where its scale begins. | no |
| `max` | number | Where its scale ends. | no |
| `levels` | [Levels](values.md#levels) | When it is worth a colour. | no |
