<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The theme file

`themes/<name>/theme.json` says how everything looks; only four colours are needed (`screen`, `card`, `text` and `accent`), and what is left out comes from Classic. Wherever a field takes a number, it may take `{option}` instead: the name of one of the theme's options, in braces, so the person who uses the theme chooses the number.

## An example

The colours of Classic and two of its styles.

```json
{
  "format": 1,
  "title": "Classic",
  "about": "The default theme. Supplies styles missing from other themes.",
  "colors": {
    "screen": "#0f1115",
    "card": "#181b21",
    "text": "#f2f4f7",
    "accent": "#5aa9ff",
    "my-sun": "#f5b84a",
    "my-sun-deep": "#d98a1c",
    "my-moon": "#dbe4f5",
    "my-moon-deep": "#9fb0cf",
    "my-cloud": "#a4b1c6",
    "my-cloud-deep": "#6f7e96",
    "my-rain": "#5aa9ff",
    "my-ice": "#cfe6ff"
  },
  "styles": {
    "card": { "box": { "fill": "card", "corners": 12, "line": "line/60", "pad": 14 } },
    "title": { "text": { "fill": "title", "weight": 600 } }
  }
}
```

From `builtin/themes/classic/theme.json`, cut down.

## Finer points, by example

What these fields are is said below. Each piece stands where its first names say.

A line round a box, the line of a graph and the bars of a spectrum take a gradient as well as a colour. In a graph it runs over the whole of it, and what is under the line has it too. It holds for the first line: a second one keeps its colour, so that the two can be told apart.

```json
{ "styles": { "card": { "box": { "line": { "color": { "gradient": ["accent", "my-pink"], "angle": 135 }, "width": 2 } } } },
  "elements": { "trend": { "color": { "gradient": ["accent", "my-pink"], "angle": 90 } },
                "spectrum": { "color": { "gradient": ["accent", "my-pink"], "angle": 90 } } } }
```

Bars at half the usual thickness. A gradient that fills a bar from its start to its end does so in an upright one too, from the foot up.

```json
{ "elements": { "bar": { "thick": 0.5 } }, "styles": { "bar-fill": { "box": { "fill": { "gradient": ["accent", "my-pink"], "angle": 90 } } } } }
```

A bar that goes from green to red over all of its length, so that half full is green and yellow. Without `reveal` the fill moves along with the value, and its end colour is seen however full the bar is. It holds for bars that stand, bars of blocks or cells, ranges, and meters of sound. Give a palette that wants one colour the same for all three:

```json
{ "elements": { "bar": { "reveal": true } },
  "styles": { "bar-fill": { "box": { "fill": { "gradient": ["ok", "warning", "danger"], "angle": 90 } } } } }
```

A block of a timeline, and the line at the time it is now:

```json
{ "styles": { "block": { "box": { "fill": "accent/20", "corners": "round 4" } }, "now": { "box": { "fill": "my-pink" } } } }
```

A drawing that covers a box and is cut off at the top, so that its hills stay on the ground:

```json
{ "styles": { "card": { "box": { "fill": [{ "drawing": "hills", "size": "cover", "at": "b" }, "card"] } } } }
```

Two ornaments: a sun that is cut off by the card's round corner, and lights that stay on a small card, where an ornament otherwise goes when the text reaches it.

```json
{ "styles": { "card": { "box": { "decor": [
  { "name": "sun", "at": "br", "x": -20, "y": -20, "w": 60, "h": 60, "fill": "accent", "corners": "round 50%", "clip": true },
  { "name": "lights", "at": "t", "w": "100%", "h": 18, "drawing": "lights", "keep": true }
] } } } }
```

An option that only palettes set. The user is not shown it:

```json
{ "options": [{ "id": "season", "title": "Season", "default": "summer", "hidden": true,
    "choices": [{ "value": "summer", "title": "Summer" }, { "value": "winter", "title": "Winter" }] }],
  "palettes": [{ "id": "winter", "title": "Winter", "values": { "season": "winter" } }] }
```

An icon of a theme's own (`icons/<name>.svg`) is drawn in the colour of the text beside it, whatever colour its file says, and has no gradients. `fill`, `opacity` and what `stroke` is, its ends and corners too, count on its `<svg>` as well. A `stroke-width` there does not: how thick the lines of all icons are is `width` under `icons`. What has a `fill` and no `stroke` of its own, there or on its `<svg>`, gets no line round it.

## What moves in a drawing

A `<g>` or a shape in `drawings/<name>.svg` moves by itself with `data-loop="<how> <seconds>"`, where the seconds are what one round takes, 1 to 600. A third number says how many seconds it is ahead of the others, so that they take turns. With calm effects, or none, all of them stand still. It moves where it is drawn by itself: as the `drawing` of an ornament, behind the page, or as an element such as a gauge. As a `fill` it is a picture, and stands still.

- `blink`: on, then low, in one step. It costs almost nothing, however many cards have it, so it is the one for lights on every card. The seconds ahead are taken in steps of 0.2 and a round in steps of 0.4, so that many change at once, and on a page at most 200 blink: any more stay on. A drawing with three groups that take turns:

```xml
<svg viewBox="0 0 96 18" preserveAspectRatio="xMinYMin slice">
  <g data-loop="blink 2.4"><circle cx="16" cy="9" r="5" fill="danger"/></g>
  <g data-loop="blink 2.4 0.8"><circle cx="48" cy="9" r="5" fill="ok"/></g>
  <g data-loop="blink 2.4 1.6"><circle cx="80" cy="9" r="5" fill="accent"/></g>
</svg>
```

- `fall`: down through the whole drawing, and in again from above. Draw what falls once, spread over the height of the `viewBox`. It is one layer that the browser moves, so use one or two, behind the cards:

```xml
<svg viewBox="0 0 1600 900" preserveAspectRatio="xMidYMax slice">
  <g data-loop="fall 40" fill="text/60"><circle cx="300" cy="120" r="4"/><circle cx="900" cy="480" r="5"/><circle cx="1400" cy="760" r="4"/></g>
  <path d="M0 850C400 800 1100 890 1600 838V900H0Z" fill="text/20"/>
</svg>
```

- `spin`, `sway`, `bob`, `drift`, `pulse`, `breathe` and `stream` move without a stop. Each is a layer of its own that costs a little all the time: keep them to the page and to a gauge, and off what every card has.

A drawing whose shape is not that of its box is cut or stretched as its own `preserveAspectRatio` says: with `xMidYMax slice` it covers the box and what is at the bottom stays.

## A drawing of your own

A file in `drawings/` with one of these names is drawn in the place of what Sidegrid draws, wherever a widget has one. Nothing in `theme.json` names it. What it needs is what makes it show anything at all.

| File | In the place of | It needs | Words of `data-show` |
| --- | --- | --- | --- |
| `gauge.svg` | every gauge | something that moves with the value, and a slot for the number | `normal`, `warning`, `danger`, `missing`, `lit` |
| `bar.svg` | every bar | a group with `data-repeat`, and something that shows how full it is | `lit`, `part`, `unlit`, `peak`, `normal`, `warning`, `danger`, `missing` |
| `fader.svg` | every fader | a handle with `data-move` | `normal`, `warning`, `danger`, `missing`, `pressed`, `idle` |
| `toggle.svg` | every switch | on and off that look different | `on`, `off`, `pressed`, `idle` |
| `lamp.svg` | every lamp | states that look different | `ok`, `on`, `off`, `warning`, `danger`, `missing` |
| `card.svg` | the frame of every card | `data-slice` on its `<svg>` | `normal`, `warning`, `danger` |

The weather is `art-<word>.svg`, with these words: `clear`, `clear-night`, `partly`, `partly-night`, `cloud`, `fog`, `drizzle`, `rain`, `sleet`, `snow`, `storm`, `wind`. Any other name is a drawing of yours, which a `fill`, an ornament or `vary` names. `vary` deals out two or more gauges among the cards; for one that is on all of them, call it `gauge.svg`.

Colours are the names of colours, such as `fill="accent"`. A drawing moves by marks on its shapes:

| Mark | What it does |
| --- | --- |
| `data-stroke` | always `"value"`: the line of this shape is drawn from its start as far as the value has come |
| `data-fill` | only the full part of this shape is seen, and it fills `"up"`, `"down"`, `"left"` or `"right"` |
| `data-rotate` | turns from the first angle to the second, in degrees, about `data-at`: `"-120 120"` |
| `data-at` | the point a turn or a size starts from, in the numbers of the `viewBox`: `"60 60"` |
| `data-move` | moves by so much at the full value, across and down: `"0 -140"` |
| `data-scale` | grows from the first size to the second, about `data-at`: `"0.2 1"` |
| `data-show` | is only seen in these states: the words of the drawing, with a space between |
| `data-slot` | a `<rect>` that isn't drawn: the app writes in its place |
| `data-on` | on a slot: the name of the colour that lies behind it, so that its text can be read there |
| `data-loop` | moves by itself: `"spin 8"`, see "What moves in a drawing" on the page of the theme file |
| `data-repeat` | `"cell"`, on the `<g>` that is one cell of a bar: it is drawn once for each |
| `data-slice` | on the `<svg>` of a card: how far in from each side its corners reach, such as `"24"`. `data-out` beside it says how far the frame reaches outside the card |
| `data-sides` | `"repeat"`, beside `data-slice`: the sides repeat and are not stretched |

The slots of a gauge are `number`, `label`, `icon`. A gauge with a needle, `drawings/gauge.svg`:

```xml
<svg viewBox="0 0 120 120">
  <path d="M24 96A50 50 0 1 1 96 96" fill="none" stroke="track" stroke-width="8"/>
  <path d="M24 96A50 50 0 1 1 96 96" fill="none" stroke="lit" stroke-width="8" data-stroke="value"/>
  <path d="M58 60L60 20L62 60Z" fill="accent" data-rotate="-134 134" data-at="60 60"/>
  <rect data-slot="number" x="30" y="66" width="60" height="26"/>
  <rect data-slot="label" x="30" y="94" width="60" height="14"/>
</svg>
```

Back to [the index](README.md).

## Theme

theme.json: how everything looks. Only four colours are needed: screen, card, text and accent. What's left out comes from Classic.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `savedBy` | [SavedBy](README.md#savedby) | The version of Sidegrid that saved it. Sidegrid writes it. | no |
| `title` | text | The name people see. | yes |
| `about` | text | One sentence. | no |
| `colors` | [Colors](#colors) | The only place where colours are written. | yes |
| `palette` | [Id](README.md#id) | What the colours above are called, when there are palettes. | no |
| `palettes` | list of [Palette](#palette) | Other sets of colours. | no |
| `fonts` | list of [Font](#font) | body is used for everything you don't give another font. | no |
| `boxes` | object of [Box](#box), by name | Boxes used in several places, by name. | no |
| `styles` | object of [Style](#style), by name | By part, or part:state, or part:state:state. A state only says what differs. | no |
| `background` | [Background](#background) | What lies behind the cards. | no |
| `icons` | [IconStyle](#iconstyle) | How icons are drawn. | no |
| `cards` | [ThemeCards](#themecards) | What the user may choose for the cards. | no |
| `elements` | [ElementStyles](#elementstyles) | Ready-made choices for the elements you don't draw yourself. | no |
| `motion` | [Motion](#motion) | What moves when a page changes. | no |
| `effects` | [Effects](#effects) | What lies over the page, or happens to a card now and then. | no |
| `options` | list of [Option](#option) | Settings the theme offers. Use one as "{depth}" anywhere. | no |

## Colors

Every colour of a theme, by role. Your own names start with my-.

The names: [ColorRole](README.md#colorrole) or text.

What each takes: [ColorSource](#colorsource).

## ColorSource

A colour as it's written under colors: #rrggbb, the name of another colour, or a mix of two.

It is one of:

- text
- [Mix](#mix)

## Mix

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `from` | text | A role, or #rrggbb. | yes |
| `toward` | text | A role, or #rrggbb. | yes |
| `by` | number (0 to 100) | How far, in per cent. | yes |

## Palette

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What a screen calls it. Never change it once it is shared. | yes |
| `title` | text | The name people see. | yes |
| `colors` | [Colors](#colors) | Only what changes. | no |
| `values` | object of text or number, by name | Values for options, so a palette can change a drawing too. | no |

## Font

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `name` | [Id](README.md#id) | What font calls it. | yes |
| `file` | text | A woff2 in fonts/. | yes |
| `weight` | text | 400, or 100 900 for one with every weight. | no |
| `slant` | `true` or `false` | The leaning version. | no |

## Box

How a surface looks.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `use` | [Id](README.md#id) | Starts from one of your boxes. What's written beside it is added. | no |
| `fill` | [Fill](#fill) | What it is filled with. | no |
| `line` | [Line](#line) | The line at its edge. | no |
| `corners` | [Corner](README.md#corner) or list of [Corner](README.md#corner) | One for all, or four from the top left, clockwise. | no |
| `shadow` | [Shadows](#shadows) | Its shadow, or several. | no |
| `glow` | [Glow](#glow) | Light round it. | no |
| `pad` | number (0 to 200), `{option}` or list of number (0 to 200) or `{option}` | The space inside: one number, or top, right, bottom and left. | no |
| `hand` | number (0 to 3) or `{option}` | How unsteadily it's drawn: 0 is steady, up to 3. | no |
| `turn` | number (-3 to 3), `{option}` or list of number (-3 to 3) | In degrees, at most 3. Two numbers give each card its own. | no |
| `glass` | number (0 to 24) or `{option}` | Blurs what's behind it: 0 is not at all, up to 24. | no |
| `decor` | list of [Ornament](#ornament) | Small things on the box, under the text. | no |

## Fill

What a surface is filled with. A list is layers, the top one first. null takes it away.

It is one of:

- [FillLayer](#filllayer): One layer of a fill.
- list of [FillLayer](#filllayer)
- `null`

## FillLayer

One layer of a fill.

| Form | What it is |
| --- | --- |
| [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. |
| [Gradient](#gradient) | An object with `gradient`. |
| [Pattern](#pattern) | An object with `pattern` and `color`. |
| [ImageFill](#imagefill) | An object with `image`. |
| [DrawingFill](#drawingfill) | An object with `drawing`. |

## Gradient

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `gradient` | list of [Color](README.md#color) or [GradientStop](#gradientstop) | Colours in order, each with a place in per cent if you like. | yes |
| `angle` | number (-360 to 360) or `{option}` | In degrees. 180 is downwards. | no |
| `radial` | text | A round one, and where: circle at 30% 20%. | no |

## GradientStop

One colour of a gradient, with its place.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [Color](README.md#color) | The colour there. | yes |
| `at` | number (0 to 100) or `{option}` | Where, in per cent. | yes |

## Pattern

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `pattern` | `hatch`, `lines`, `columns`, `dots`, `grid` or `checks` | Which pattern. | yes |
| `color` | [Color](README.md#color) | The colour of its lines, dots or squares. | yes |
| `size` | number (1 to 400) or `{option}` | From one line, dot or square to the next, in px. 8 when left out. | no |
| `width` | number (0 to 100) or `{option}` | How thick a line is, or how far a dot reaches from its middle, in px. 1 when left out. checks has none. | no |

## ImageFill

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `image` | text | A file in images/. | yes |
| `size` | `cover` or `contain` or number (4 to 4000) | cover fills the box, contain shows all of it, and a number repeats it as a tile that wide. | no |
| `alpha` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `at` | `tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br` | Where it sits: what cover cuts off is on the other side, and tiles begin there. Left out: c, and tl for tiles. | no |

## DrawingFill

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `drawing` | text | One of your drawings, as a tile. | yes |
| `size` | `cover`, number (4 to 4000) or `{option}` | How wide a tile is. cover fills the box with one. | no |
| `alpha` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `at` | `tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br` | As for an image: b keeps hills on the ground. | no |

## Line

The edge of a box. null takes it away.

It is one of:

- [Color](README.md#color): A role, one of your own names (my-brass), or either at a share: accent/40.
- `null`
- [LineStyle](#linestyle)

## LineStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [LineColor](#linecolor) | One colour, or a gradient. | yes |
| `width` | number (0 to 40) or `{option}` | How thick it is, in px. 1 when left out. | no |
| `style` | `solid`, `dashed`, `dotted` or `double` | What kind of line. solid when left out. | no |
| `sides` | list of `top`, `right`, `bottom` or `left` | Only on these sides. Left out: on all. | no |

## LineColor

What a line is drawn in: one colour, or a gradient.

| Form | What it is |
| --- | --- |
| [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. |
| [LineGradient](#linegradient) | An object with `gradient`. |

## LineGradient

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `gradient` | list of [Color](README.md#color) or [GradientStop](#gradientstop) | Colours in order, each with a place in per cent if you like. | yes |
| `angle` | number (-360 to 360) or `{option}` | In degrees. 180 is downwards. | no |

## Shadows

One, or several with the top one first. null takes it away.

It is one of:

- `null`
- [Shadow](#shadow): A shadow outside the box, or inside it.
- list of [Shadow](#shadow)

## Shadow

A shadow outside the box, or inside it.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `x` | number (-200 to 200) or `{option}` | How far to the right, in px. Below 0: to the left. | no |
| `y` | number (-200 to 200) or `{option}` | How far down, in px. Below 0: up. | no |
| `blur` | number (0 to 200) or `{option}` | How soft its edge is, in px. | no |
| `spread` | number (-100 to 100) or `{option}` | How much larger than the box, in px. Below 0: smaller. | no |
| `color` | [Color](README.md#color) | Its colour. A share makes it lighter, such as shadow/40. | yes |
| `inside` | `true` or `false` | Falls inward, for a sunken surface or a light upper edge. | no |

## Glow

Light round it. null takes it away.

It is one of:

- `null`
- [GlowStyle](#glowstyle)

## GlowStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `size` | number (0 to 100) or `{option}` | How far it reaches, in px. | yes |
| `color` | [Color](README.md#color) | Its colour. | yes |

## Ornament

Something small on a box.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `name` | [Id](README.md#id) | Then the user can hide it, and that survives your updates. | no |
| `at` | `tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br` | Which place of the box it starts from. | yes |
| `x` | number (-2000 to 2000) or `{option}` | Inwards from that place, in px. | no |
| `y` | number (-2000 to 2000) or `{option}` | Inwards from that place, in px. | no |
| `w` | number or text | In px, or 50%, or 100%-20. | no |
| `h` | number or text | In px, or 50%, or 100%-20. | no |
| `fill` | [Fill](#fill) | What it is filled with. | no |
| `line` | [Line](#line) | The line at its edge. | no |
| `corners` | [Corner](README.md#corner) or list of [Corner](README.md#corner) | As for a box. | no |
| `box` | [Box](#box) | A whole box of its own. Needs w and h. | no |
| `drawing` | text | One of your drawings. | no |
| `text` | text | A few words. {widget} is the card's name. | no |
| `font` | text | A name from fonts, or mono. | no |
| `size` | number (4 to 200) or `{option}` | Of the text, in px. | no |
| `color` | [Color](README.md#color) | Of the text. Left out: the text of the box. | no |
| `spacing` | number (-0.2 to 2) or `{option}` | Between the letters, in em. | no |
| `turn` | number (-360 to 360) or `{option}` | In degrees. | no |
| `alpha` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `min` | list of number | Hidden on boxes smaller than this: width, height. | no |
| `clip` | `true` or `false` | Cut off at the edge of the box it lies on, round corners and cut ones too. | no |
| `keep` | `true` or `false` | Stays where the text of a card reaches it, on a small card too. It lies under the text. | no |

## Style

How a part looks.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `box` | [Box](#box) | The surface. | no |
| `text` | [TextStyle](#textstyle) | The letters. | no |
| `vary` | list of [Box](#box) | For card: variants dealt out card by card, each added to box. | no |

## TextStyle

How text looks. The app decides how large it is.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `font` | text | A name from fonts, or mono. What you change in a theme can also name a font of your library, as mine/ and its name there. | no |
| `weight` | number (100 to 900) or `{option}` | 100 to 900. | no |
| `case` | `upper`, `lower` or `normal` | All in capitals, all in small letters, or as it is written. | no |
| `spacing` | number (-0.2 to 2) or `{option}` | Between the letters, in em. | no |
| `slant` | `true` or `false` | Leaning. | no |
| `scale` | number (0.4 to 1.3) or `{option}` | Its size against the other texts, 0.4 to 1.3. Under 0.8 only for decimals and units. | no |
| `fill` | [Fill](#fill) | The colour of the letters, a gradient too. | no |
| `outline` | [Outline](#outline) | A line round each letter. | no |
| `shadow` | [Shadows](#shadows) | Its shadow, or several. | no |
| `glow` | [Glow](#glow) | Light round the letters. | no |
| `underline` | [Underline](#underline) | A line under the text. | no |

## Outline

A line round each letter.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `width` | number (0 to 10) or `{option}` | How thick it is, in px. | yes |
| `color` | [Color](README.md#color) | Its colour. | yes |

## Underline

A line under the text. null takes it away.

It is one of:

- `null`
- [UnderlineStyle](#underlinestyle)

## UnderlineStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [Color](README.md#color) | Its colour. Left out: the text's own. | no |
| `width` | number (0 to 20) or `{option}` | How thick it is, in px. | no |
| `style` | `solid`, `double`, `wavy` or `dotted` | What kind of line. solid when left out. | no |

## Background

What lies behind the cards.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `fill` | [Fill](#fill) | What the page is filled with. Left out: the colour screen. | no |
| `drawing` | text or list of text | One of your drawings over the whole page, or several with the first at the back. | no |

## IconStyle

How icons are drawn.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `width` | number (0.5 to 4) | The width of their lines, for icons of 24 by 24. 2 when left out. | no |

## ThemeCards

What the user may choose for the cards.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `least` | number (0 to 100) | How solid a card is at the least, in per cent, however see-through the user wants it. Left out: 0. | no |

## ElementStyles

Ready-made choices for the elements a theme doesn't draw itself.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `heading` | [HeadingStyle](#headingstyle) | The title line of a card. | no |
| `gauge` | [GaugeStyle](#gaugestyle) | Every gauge. | no |
| `rings` | [RingsStyle](#ringsstyle) | Rings inside each other, and every gauge that the theme has no drawing for. | no |
| `bar` | [BarStyle](#barstyle) | Every bar. | no |
| `trend` | [TrendStyle](#trendstyle) | Every graph over time, and the charts of lists. | no |
| `lamp` | [LampStyle](#lampstyle) | Every lamp. | no |
| `spectrum` | [SpectrumStyle](#spectrumstyle) | Every spectrum of sound. | no |

## HeadingStyle

The title line of a card.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `number` | `true` or `false` | 01, 02 … in front of each title. | no |
| `rule` | `true` or `false` | A line after the title. | no |
| `icon` | `true` or `false` | false: no icon in front of the titles. Left out: true. | no |

## GaugeStyle

Every gauge.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `arc`, `ring` or `hex` | The form of a gauge that the theme has no drawing for: arc is open at the foot, ring is closed, hex has six sides. | no |
| `vary` | list of text | Two to six of your drawings, dealt out gauge by gauge. One that all gauges have needs no word here: it is the file drawings/gauge.svg. | no |

## RingsStyle

Rings inside each other, and every gauge that the theme has no drawing for.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `thick` | number (0.3 to 2) | How thick a ring is against the usual: 0.5 is half as thick. Several inside each other get only as thick as leaves room in the middle. | no |

## BarStyle

Every bar.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `solid` or `cells` | solid is one piece, cells is many small blocks. | no |
| `thick` | number (0.3 to 2) | How thick it is against the usual: 0.5 is half as thick. | no |
| `reveal` | `true` or `false` | The fill lies still over the whole bar, and the value reveals it from its start: half full shows the first half of a gradient. Left out, the fill moves along with the value, so its end is always seen. | no |

## TrendStyle

Every graph over time, and the charts of lists.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `area`, `line`, `steps`, `bars`, `dots`, `hand` or `segments` | How the values are drawn: a line, with or without what is under it (area, line), in steps, as columns (bars), as dots, as if drawn by hand, or as columns of short pieces (segments). | no |
| `width` | number (0.5 to 8) | How thick the line is, in px. | no |
| `fill` | number (0 to 100) | How strong the colour under the line is, in per cent. | no |
| `grid` | `none`, `lines` or `dashed` | Three thin lines behind it. | no |
| `lead` | `none`, `dot` or `square` | A mark at the last value. | no |
| `smooth` | `true` or `false` | With area or line the lines are curves. With those and steps a graph over time slides on between two readings. Gauges, bars and rings move evenly too. Where animation effects are off in Windows nothing moves, unless the display or the card chose it as well. | no |
| `color` | [LineColor](#linecolor) | While nothing is wrong. Also for what is under the line, and for the first line of a chart. | no |
| `pitch` | number (2 to 40) | With segments: from one piece to the next, in px. | no |
| `glow` | `none`, `soft` or `strong` | Light round each line, in its own colour. none when left out. Columns, dots and segments have none. | no |

## LampStyle

Every lamp.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `pulse` | list of `ok`, `on`, `warning` or `danger` | In which states it pulses. | no |
| `seconds` | number (1 to 10) | How many seconds one pulse takes. 1.8 when left out. | no |

## SpectrumStyle

Every spectrum of sound.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | [SoundStyle](README.md#soundstyle) | How it is drawn. | no |
| `width` | number (1 to 60) | How wide a bar is, in px. 14 when left out. | no |
| `gap` | number (0 to 30) | Between two bars, in px. 3 when left out. | no |
| `color` | [LineColor](#linecolor) | The colour of the bars. | no |
| `off` | [Color](README.md#color) | The colour of what is not lit. Left out: it is not drawn. | no |
| `peak` | `true` or `false` | A mark where a bar was highest, when the widget doesn't say. | no |
| `ends` | `square`, `round` or `pill` | The ends of bars and spokes. square when left out, and round for spokes. | no |
| `smooth` | `true` or `false` | line goes in a curve instead of straight from pitch to pitch. | no |
| `line` | `thin`, `medium` or `thick` | How thick the line of line and wave is. Left out, width says it. | no |
| `coloring` | [SoundColoring](README.md#soundcoloring) | What it is coloured in, instead of color. | no |
| `glow` | `none`, `soft` or `strong` | Light round what is drawn. none when left out. | no |

## Motion

What moves when a page changes.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `arrival` | [Arrival](#arrival) | How the cards of a page come, for the effects of your own that are told of it. | no |
| `page` | [PageMotion](#pagemotion) | How another page comes in. | no |

## Arrival

How the cards of a page come, for the effects of your own that are told of it.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `stagger` | number (0 to 400) | Between one card and the next, in ms. | no |

## PageMotion

How another page comes in.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `fade`, `slide`, `wipe`, `turn`, `float` or `none` | fade and float come in softly, slide from the side, wipe from edge to edge, turn like a leaf, none at once. It takes a third of a second. | no |

## Effects

What lies over the page, or happens to a card now and then.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `scanlines` | [ScanlinesEffect](#scanlineseffect) | Thin dark lines over the page. | no |
| `vignette` | [VignetteEffect](#vignetteeffect) | The page is darker at its edges. | no |
| `grain` | [GrainEffect](#graineffect) | Fine noise over the page. | no |
| `glitch` | [GlitchEffect](#glitcheffect) | One card breaks up for a moment. | no |
| `flicker` | [FlickerEffect](#flickereffect) | One card goes darker for a moment. | no |
| `own` | list of [OwnEffect](#owneffect) | Your own, as scripts. | no |

## ScanlinesEffect

Thin dark lines over the page.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `pitch` | number (0 to 600) or `{option}` | From one line to the next, in px, 2 to 100. 3 when left out. | no |
| `size` | number (0 to 100) or `{option}` | How thick a line is, in px, 0.5 to 50. 1 when left out. | no |

## VignetteEffect

The page is darker at its edges.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `size` | number (0 to 100) or `{option}` | How far it reaches in from the edge, in per cent of the way to the middle. 45 when left out. | no |

## GrainEffect

Fine noise over the page.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `size` | number (0 to 100) or `{option}` | How large a grain is, in px, 0.5 to 10. 1 when left out. | no |

## GlitchEffect

One card breaks up for a moment.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `every` | number (0 to 600) or `{option}` | Seconds between two of them. 20 when left out. | no |

## FlickerEffect

One card goes darker for a moment.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `every` | number (0 to 600) or `{option}` | Seconds between two of them. 20 when left out. | no |

## OwnEffect

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `name` | text | Shown to the user, who can switch it off. | yes |
| `file` | text | A script in effects/. | yes |
| `layer` | `behind`, `cards` or `over` | behind the cards, on the cards under their text, or over everything. | yes |
| `calm` | `true` or `false` | false leaves it out when the user wants less motion. | no |

## Option

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What stands in braces where it is used. | yes |
| `title` | text | The name people see. | yes |
| `default` | text or number | What it is until somebody chooses. | yes |
| `choices` | list of [Choice](#choice) | What there is to choose from. Left out: a number is typed in. | no |
| `hidden` | `true` or `false` | The user doesn't see it: only palettes set it, with values. | no |

## Choice

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `value` | text or number | What stands where the option is used. | yes |
| `title` | text | The name people see. | yes |
