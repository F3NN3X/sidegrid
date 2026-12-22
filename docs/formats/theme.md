<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The theme file

`themes/<name>/theme.json` says how everything looks; only four colours are needed (`screen`, `card`, `text` and `accent`), and what is left out comes from Classic. Wherever a field takes a number, it may take `{option}` instead: the name of one of the theme's options, in braces, so the person who uses the theme chooses the number.

## An example

The colours of Classic and two of its styles.

```json
{
  "format": 1,
  "title": "Classic",
  "about": "Calm and clear. What other themes leave out comes from here.",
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

Back to [the index](README.md).

## Theme

theme.json: how everything looks. Only four colours are needed: screen, card, text and accent. What's left out comes from Classic.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `title` | text | The name people see. | yes |
| `about` | text | One sentence. | no |
| `colors` | [Colors](#colors) | The only place where colours are written. | yes |
| `palette` | [Id](README.md#id) | What the colours above are called, when there are palettes. | no |
| `palettes` | list of [Palette](#palette) | Other sets of colours. | no |
| `fonts` | list of [Font](#font) | body is used for everything you don't give another font. | no |
| `boxes` | object of [Box](#box), by name | Boxes used in several places, by name. | no |
| `styles` | object of [Style](#style), by name | By part, or part:state, or part:state:state. A state only says what differs. | no |
| `background` | [Background](#background) | — | no |
| `icons` | [IconStyle](#iconstyle) | — | no |
| `cards` | [ThemeCards](#themecards) | What the user may choose for the cards. | no |
| `elements` | [ElementStyles](#elementstyles) | Ready-made choices for the elements a theme doesn't draw itself. | no |
| `layouts` | object of [Id](README.md#id), by name | Picks an arrangement a widget offers. | no |
| `motion` | [Motion](#motion) | — | no |
| `effects` | [Effects](#effects) | — | no |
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
| `id` | [Id](README.md#id) | A name: small letters, digits and dashes, at most 48, not starting with a dash. | yes |
| `title` | text | — | yes |
| `colors` | [Colors](#colors) | Only what changes. | no |
| `values` | object of text or number, by name | Values for options, so a palette can change a drawing too. | no |

## Font

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `name` | [Id](README.md#id) | A name: small letters, digits and dashes, at most 48, not starting with a dash. | yes |
| `file` | text | A woff2 in fonts/. | yes |
| `weight` | text | 400, or 100 900 for one with every weight. | no |
| `slant` | `true` or `false` | The leaning version. | no |

## Box

How a surface looks.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `use` | [Id](README.md#id) | Starts from one of your boxes. What's written beside it is added. | no |
| `fill` | [Fill](#fill) | What a surface is filled with. | no |
| `line` | [Line](#line) | The edge of a box. | no |
| `corners` | [Corner](README.md#corner) or list of [Corner](README.md#corner) | One for all, or four from the top left, clockwise. | no |
| `shadow` | [Shadows](#shadows) | One, or several with the top one first. | no |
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

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | yes |
| `at` | number (0 to 100) or `{option}` | Where, in per cent. | yes |

## Pattern

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `pattern` | `hatch`, `lines`, `columns`, `dots`, `grid` or `checks` | — | yes |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | yes |
| `size` | number (1 to 400) or `{option}` | — | no |
| `width` | number (0 to 100) or `{option}` | — | no |

## ImageFill

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `image` | text | A file in images/. | yes |
| `size` | `cover` or `contain` or number (4 to 4000) | cover fills the box, contain shows all of it, and a number repeats it as a tile that wide. | no |
| `alpha` | number (0 to 1) or `{option}` | 0 to 1. | no |

## DrawingFill

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `drawing` | text | One of your drawings, as a tile. | yes |
| `size` | number (4 to 4000) or `{option}` | How wide a tile is. | no |
| `alpha` | number (0 to 1) or `{option}` | 0 to 1. | no |

## Line

The edge of a box. null takes it away.

It is one of:

- [Color](README.md#color): A role, one of your own names (my-brass), or either at a share: accent/40.
- `null`
- [LineStyle](#linestyle)

## LineStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | yes |
| `width` | number (0 to 40) or `{option}` | — | no |
| `style` | `solid`, `dashed`, `dotted` or `double` | — | no |
| `sides` | list of `top`, `right`, `bottom` or `left` | — | no |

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
| `x` | number (-200 to 200) or `{option}` | — | no |
| `y` | number (-200 to 200) or `{option}` | — | no |
| `blur` | number (0 to 200) or `{option}` | — | no |
| `spread` | number (-100 to 100) or `{option}` | — | no |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | yes |
| `inside` | `true` or `false` | Falls inward, for a sunken surface or a light upper edge. | no |

## Glow

Light round it. null takes it away.

It is one of:

- `null`
- [GlowStyle](#glowstyle)

## GlowStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `size` | number (0 to 100) or `{option}` | — | yes |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | yes |

## Ornament

Something small on a box.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `name` | [Id](README.md#id) | Then the user can hide it, and that survives your updates. | no |
| `at` | `tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br` | Which place of the box it starts from. | yes |
| `x` | number (-2000 to 2000) or `{option}` | Inwards from that place. | no |
| `y` | number (-2000 to 2000) or `{option}` | Inwards from that place. | no |
| `w` | number or text | In px, or 50%, or 100%-20. | no |
| `h` | number or text | In px, or 50%, or 100%-20. | no |
| `fill` | [Fill](#fill) | What a surface is filled with. | no |
| `line` | [Line](#line) | The edge of a box. | no |
| `corners` | [Corner](README.md#corner) or list of [Corner](README.md#corner) | As for a box. | no |
| `box` | [Box](#box) | A whole box of its own. Needs w and h. | no |
| `drawing` | text | One of your drawings. | no |
| `text` | text | A few words. {widget} is the card's name. | no |
| `font` | text | A name from fonts, or mono. | no |
| `size` | number (4 to 200) or `{option}` | Of the text, in px. | no |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | no |
| `spacing` | number (-0.2 to 2) or `{option}` | Between the letters, in em. | no |
| `turn` | number (-360 to 360) or `{option}` | In degrees. | no |
| `alpha` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `min` | list of number | Hidden on boxes smaller than this: width, height. | no |

## Style

How a part looks.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `box` | [Box](#box) | How a surface looks. | no |
| `text` | [TextStyle](#textstyle) | How text looks. | no |
| `vary` | list of [Box](#box) | For card: variants dealt out card by card, each added to box. | no |

## TextStyle

How text looks. The app decides how large it is.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `font` | text | A name from fonts, or mono. What you change in a theme can also name a font of your library, as mine/ and its name there. | no |
| `weight` | number (100 to 900) or `{option}` | 100 to 900. | no |
| `case` | `upper`, `lower` or `normal` | — | no |
| `spacing` | number (-0.2 to 2) or `{option}` | Between the letters, in em. | no |
| `slant` | `true` or `false` | Leaning. | no |
| `scale` | number (0.4 to 1.3) or `{option}` | Its size against the other texts, 0.4 to 1.3. Under 0.8 only for decimals and units. | no |
| `fill` | [Fill](#fill) | What a surface is filled with. | no |
| `outline` | [Outline](#outline) | — | no |
| `shadow` | [Shadows](#shadows) | One, or several with the top one first. | no |
| `glow` | [Glow](#glow) | Light round it. | no |
| `underline` | [Underline](#underline) | A line under the text. | no |

## Outline

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `width` | number (0 to 10) or `{option}` | — | yes |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | yes |

## Underline

A line under the text. null takes it away.

It is one of:

- `null`
- [UnderlineStyle](#underlinestyle)

## UnderlineStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | no |
| `width` | number (0 to 20) or `{option}` | — | no |
| `style` | `solid`, `double`, `wavy` or `dotted` | — | no |

## Background

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `fill` | [Fill](#fill) | What a surface is filled with. | no |
| `drawing` | text or list of text | — | no |

## IconStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `width` | number (0.5 to 4) | The width of the lines. | no |

## ThemeCards

What the user may choose for the cards.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `least` | number (0 to 100) | How solid a card is at the least, in per cent, however see-through the user wants it. Left out: 0. | no |

## ElementStyles

Ready-made choices for the elements a theme doesn't draw itself.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `heading` | [HeadingStyle](#headingstyle) | — | no |
| `gauge` | [GaugeStyle](#gaugestyle) | — | no |
| `bar` | [BarStyle](#barstyle) | — | no |
| `trend` | [TrendStyle](#trendstyle) | — | no |
| `fader` | [FaderStyle](#faderstyle) | — | no |
| `toggle` | [ToggleStyle](#togglestyle) | — | no |
| `number` | [NumberStyle](#numberstyle) | — | no |
| `lamp` | [LampStyle](#lampstyle) | — | no |
| `avatar` | [AvatarStyle](#avatarstyle) | — | no |
| `spectrum` | [SpectrumStyle](#spectrumstyle) | — | no |

## HeadingStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `number` | `true` or `false` | 01, 02 … in front of each title. | no |
| `rule` | `true` or `false` | A line after the title. | no |
| `icon` | `true` or `false` | — | no |

## GaugeStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `arc`, `ring` or `hex` | — | no |
| `vary` | list of text | Several of your drawings, dealt out. | no |

## BarStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `solid` or `cells` | — | no |

## TrendStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `area`, `line`, `steps`, `bars`, `dots`, `hand` or `segments` | — | no |
| `width` | number (0.5 to 8) | — | no |
| `fill` | number (0 to 100) | How strong, 0 to 100. | no |
| `grid` | `none`, `lines` or `dashed` | — | no |
| `lead` | `none`, `dot` or `square` | — | no |
| `color` | [Color](README.md#color) | While nothing is wrong. | no |
| `pitch` | number (2 to 40) | For segments: px a step. | no |

## FaderStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `plain` | — | no |

## ToggleStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `switch` | — | no |

## NumberStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `cells` | `true` or `false` | Every digit in a box of its own, that turns over. | no |
| `ghost` | `true` or `false` | Unlit digits behind it, as on an LCD. | no |

## LampStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `pulse` | list of `ok`, `on`, `warning` or `danger` | When it pulses. | no |
| `seconds` | number (1 to 10) | — | no |

## AvatarStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `ratio` | number (0.5 to 2) | Width over height. | no |

## SpectrumStyle

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `bars`, `segments`, `dots`, `line` or `mirror` | — | no |
| `width` | number (1 to 60) | — | no |
| `gap` | number (0 to 30) | — | no |
| `color` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | no |
| `off` | [Color](README.md#color) | A role, one of your own names (my-brass), or either at a share: accent/40. | no |
| `peak` | `true` or `false` | — | no |

## Motion

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `arrival` | [Arrival](#arrival) | — | no |
| `titles` | `decode` or `none` | — | no |
| `rows` | [RowMotion](#rowmotion) | — | no |
| `value` | [ValueMotion](#valuemotion) | — | no |
| `page` | [PageMotion](#pagemotion) | — | no |

## Arrival

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `fade`, `rise`, `drop`, `scan`, `unfold`, `stamp`, `float` or `none` | — | no |
| `ms` | number (0 to 2000) | — | no |
| `stagger` | number (0 to 400) | Between one card and the next. | no |

## RowMotion

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `slide`, `fade` or `none` | — | no |

## ValueMotion

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `none`, `pop`, `roll`, `glitch` or `float` | — | no |

## PageMotion

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `fade`, `slide`, `wipe`, `turn`, `float` or `none` | — | no |

## Effects

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `scanlines` | [ScanlinesEffect](#scanlineseffect) | — | no |
| `vignette` | [VignetteEffect](#vignetteeffect) | — | no |
| `grain` | [GrainEffect](#graineffect) | — | no |
| `glitch` | [GlitchEffect](#glitcheffect) | — | no |
| `flicker` | [FlickerEffect](#flickereffect) | — | no |
| `own` | list of [OwnEffect](#owneffect) | Your own, as scripts. | no |

## ScanlinesEffect

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `every` | number (0 to 600) or `{option}` | Seconds between. | no |
| `size` | number (0 to 100) or `{option}` | — | no |

## VignetteEffect

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `every` | number (0 to 600) or `{option}` | Seconds between. | no |
| `size` | number (0 to 100) or `{option}` | — | no |

## GrainEffect

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `every` | number (0 to 600) or `{option}` | Seconds between. | no |
| `size` | number (0 to 100) or `{option}` | — | no |

## GlitchEffect

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `every` | number (0 to 600) or `{option}` | Seconds between. | no |
| `size` | number (0 to 100) or `{option}` | — | no |

## FlickerEffect

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `strength` | number (0 to 1) or `{option}` | 0 to 1. | no |
| `every` | number (0 to 600) or `{option}` | Seconds between. | no |
| `size` | number (0 to 100) or `{option}` | — | no |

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
| `id` | [Id](README.md#id) | A name: small letters, digits and dashes, at most 48, not starting with a dash. | yes |
| `title` | text | — | yes |
| `default` | text or number | — | yes |
| `choices` | list of [Choice](#choice) | — | no |

## Choice

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `value` | text or number | — | yes |
| `title` | text | — | yes |
