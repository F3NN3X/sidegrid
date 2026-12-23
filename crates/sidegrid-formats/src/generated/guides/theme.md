<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Making a theme

The app decides what is shown, where it sits and what it means. A theme decides how everything looks: colours, boxes, text, motion and the small things around them. A widget never says how it looks, so a theme can dress every widget there is.

## How to work

1. `sidegrid new theme acme.dusk` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between.
2. Change `themes/<name>/theme.json`. Files of your own lie beside it: `fonts/` (woff2), `images/`, `drawings/` and `effects/`.
3. Run `sidegrid check <folder>` after every change. It says what is wrong, where, and how to fix it. Run `sidegrid check <folder> --strict` before you share: it fails on warnings too.
4. Run `sidegrid picture <folder>` and look at `pictures/theme-<name>.png`: every element and state with made-up values, with the effects on and off, in trouble, with nothing known, and in each palette. It also lists what is hard to read, what takes long to draw and which effect was stopped. It uses the Microsoft Edge on your PC, without a network, and `--only <name>` draws one of them.
5. Look at the theme in Sidegrid on a page with every kind of widget, in each palette, and with the effects off. Don't call it done before you have looked.

## A small theme

Only `format`, `title` and four colours are needed: `screen` (behind the cards), `card`, `text` and `accent`. What you leave out comes from Classic. This one adds a second palette, a card with a gradient, and a style for numbers.

```json
{
  "format": 1,
  "title": "Dusk",
  "about": "Warm dark cards on a deep blue screen.",
  "colors": {
    "screen": "#12141f",
    "card": "#1e2233",
    "text": "#f1ece4",
    "accent": "#f2a65a",
    "my-glow": { "from": "accent", "toward": "#ffffff", "by": 30 }
  },
  "palettes": [
    {
      "id": "paper",
      "title": "Paper",
      "colors": { "screen": "#ece6dc", "card": "#fbf8f2", "text": "#2a2622", "accent": "#b4571b" }
    }
  ],
  "styles": {
    "card": {
      "box": {
        "fill": { "gradient": ["card", "screen"], "angle": 180 },
        "line": "accent/30",
        "corners": "round 14",
        "pad": 14,
        "shadow": { "y": 4, "blur": 16, "color": "shadow/50" }
      }
    },
    "title": { "text": { "weight": 600, "case": "upper", "spacing": 0.06 } },
    "number": { "text": { "fill": "my-glow", "weight": 700 } },
    "number:danger": { "text": { "fill": "danger" } }
  },
  "motion": { "arrival": { "style": "rise", "ms": 300 } }
}
```

## Colours

- Write colours only under `colors`. Everywhere else use names: a role such as `accent`, one of your own that starts with `my-`, or either at a share, such as `accent/30`. A colour written out in a style is a warning (`roles`).
- A colour is `#rrggbb`, the name of another colour, or a mix: `{ "from": "accent", "toward": "#ffffff", "by": 30 }`.
- A palette changes only what differs. Give each palette an `id` and a `title`, and name the standard one with `palette`.
- `accent` is the colour people change first. Point at it (`accent/30`, or a mix from it) instead of writing it again, so the whole theme follows.
- Keep colours for states for their states: `ok`, `warning` and `danger` should look different from each other and from `accent`. `up` and `down` have the colours of `ok` and `danger` and are no alarm: keep a style for them quiet.

## Styles

A style is named for a part (`card`, `title`, `number`, `bar`, `tab` and so on) and may have a `box` and a `text`. A state adds to its part, so write only what differs: `number:danger`, or two states joined, such as `button:icon:on`. A box you use in several places can be named under `boxes` and used with `"use"`.

## Making it good

- Choose one idea and let it reach everything: the gauge, the bar, the switch, how a card arrives. Be bold between and around the cards and calm behind text.
- Make text easy to read. Light text on a dark card, dark on a light one; keep a picture, a pattern or an effect behind text quiet.
- Make danger change more than a colour, so it reads without colour too.
- Try a dark and a light palette: it shows at once whether the colours are well named.
- A theme must work at every size a widget can have, with missing data and with long text. A larger `scale` or a heavier font only changes the balance; the app still fits everything to the card.
- Keep names from one version to the next: `my-` colours, palettes, fonts and named ornaments. People choose their own colours, boxes and ornaments by those names, so renaming or removing one undoes their choice.
- Lights on every card go with `data-loop="blink …"`, which costs almost nothing; anything that moves without a stop belongs on the page or in a gauge. The theme file's page has an example of each.
- A card can be without a surface, and its text then stands on the page itself. `sidegrid picture` knows the colours of the page there, and not what a drawing puts behind the text, so look at that yourself. Over bright stripes or shapes, give the text of the card a shadow in the colour of the page, `"card": { "text": { "shadow": [{ "blur": 4, "color": "screen" }, { "blur": 10, "color": "screen" }] } }`, or keep the drawing quiet in the middle.
- Give each ornament (`decor`) a `name`, so the user can hide it.
- `check` says that a theme has moving parts when something in it moves or flashes by itself: a loop in a drawing, `glitch`, `flicker`, an effect of your own, or a lamp that pulses when all is well. A lamp that pulses only for `warning` or `danger` does not count. Scan lines, a dark edge and grain lie still. What is under `motion` happens once, when a card, a row, a value or a page changes, and does not count.
- Respect people who want less motion: an effect marked `"calm": false` is left out when they ask for less.
- Credit fonts and pictures made by others in `credits` in `sidegrid.json`, and only use what may be shared.

## Common mistakes

- Fewer than four colours: `check` says which of `screen`, `card`, `text` and `accent` is missing.
- A part, state or colour that doesn't exist. `check` suggests the closest name.
- A `my-` colour used before it is written under `colors`.
- Writing `#rrggbb` in a style instead of naming a colour.
- A file you name but did not add: a font, an image, a drawing or an effect.
- Making every box see-through or patterned, so text has no calm surface.

# Reference

Everything a file of this kind may hold. Each thing is described once and linked where it is used.

## Theme

theme.json: how everything looks. Only four colours are needed: screen, card, text and accent. What's left out comes from Classic.

- `format` (`1`, needed): The version of the format.
- `title` (text, needed): The name people see.
- `about` (text): One sentence.
- `colors` (Colors, needed): The only place where colours are written.
- `palette` (Id): What the colours above are called, when there are palettes.
- `palettes` (list of Palette): Other sets of colours.
- `fonts` (list of Font): body is used for everything you don't give another font.
- `boxes` (object of Box, by name): Boxes used in several places, by name.
- `styles` (object of Style, by name): By part, or part:state, or part:state:state. A state only says what differs.
- `background` (Background): —
- `icons` (IconStyle): —
- `cards` (ThemeCards): What the user may choose for the cards.
- `elements` (ElementStyles): Ready-made choices for the elements a theme doesn't draw itself.
- `layouts` (object of Id, by name): Picks an arrangement a widget offers.
- `motion` (Motion): —
- `effects` (Effects): —
- `options` (list of Option): Settings the theme offers. Use one as "{depth}" anywhere.

## Colors

Every colour of a theme, by role. Your own names start with my-.

The names: ColorRole or text.

What each takes: ColorSource.

## ColorSource

A colour as it's written under colors: #rrggbb, the name of another colour, or a mix of two.

It is one of:

- text
- Mix

## Mix

- `from` (text, needed): A role, or #rrggbb.
- `toward` (text, needed): A role, or #rrggbb.
- `by` (number (0 to 100), needed): How far, in per cent.

## Palette

- `id` (Id, needed): A name: small letters, digits and dashes, at most 48, not starting with a dash.
- `title` (text, needed): —
- `colors` (Colors): Only what changes.
- `values` (object of text or number, by name): Values for options, so a palette can change a drawing too.

## Font

- `name` (Id, needed): A name: small letters, digits and dashes, at most 48, not starting with a dash.
- `file` (text, needed): A woff2 in fonts/.
- `weight` (text): 400, or 100 900 for one with every weight.
- `slant` (`true` or `false`): The leaning version.

## Box

How a surface looks.

- `use` (Id): Starts from one of your boxes. What's written beside it is added.
- `fill` (Fill): What a surface is filled with.
- `line` (Line): The edge of a box.
- `corners` (Corner or list of Corner): One for all, or four from the top left, clockwise.
- `shadow` (Shadows): One, or several with the top one first.
- `glow` (Glow): Light round it.
- `pad` (number (0 to 200), `{option}` or list of number (0 to 200) or `{option}`): The space inside: one number, or top, right, bottom and left.
- `hand` (number (0 to 3) or `{option}`): How unsteadily it's drawn: 0 is steady, up to 3.
- `turn` (number (-3 to 3), `{option}` or list of number (-3 to 3)): In degrees, at most 3. Two numbers give each card its own.
- `glass` (number (0 to 24) or `{option}`): Blurs what's behind it: 0 is not at all, up to 24.
- `decor` (list of Ornament): Small things on the box, under the text.

## Fill

What a surface is filled with. A list is layers, the top one first. null takes it away.

It is one of:

- FillLayer: One layer of a fill.
- list of FillLayer
- `null`

## FillLayer

One layer of a fill.

- Color. A role, one of your own names (my-brass), or either at a share: accent/40.
- Gradient. An object with `gradient`.
- Pattern. An object with `pattern` and `color`.
- ImageFill. An object with `image`.
- DrawingFill. An object with `drawing`.

## Gradient

- `gradient` (list of Color or GradientStop, needed): Colours in order, each with a place in per cent if you like.
- `angle` (number (-360 to 360) or `{option}`): In degrees. 180 is downwards.
- `radial` (text): A round one, and where: circle at 30% 20%.

## GradientStop

- `color` (Color, needed): A role, one of your own names (my-brass), or either at a share: accent/40.
- `at` (number (0 to 100) or `{option}`, needed): Where, in per cent.

## Pattern

- `pattern` (`hatch`, `lines`, `columns`, `dots`, `grid` or `checks`, needed): —
- `color` (Color, needed): A role, one of your own names (my-brass), or either at a share: accent/40.
- `size` (number (1 to 400) or `{option}`): —
- `width` (number (0 to 100) or `{option}`): —

## ImageFill

- `image` (text, needed): A file in images/.
- `size` (`cover` or `contain` or number (4 to 4000)): cover fills the box, contain shows all of it, and a number repeats it as a tile that wide.
- `alpha` (number (0 to 1) or `{option}`): 0 to 1.
- `at` (`tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br`): Where it sits: what cover cuts off is on the other side, and tiles begin there. Left out: c, and tl for tiles.

## DrawingFill

- `drawing` (text, needed): One of your drawings, as a tile.
- `size` (`cover`, number (4 to 4000) or `{option}`): How wide a tile is. cover fills the box with one.
- `alpha` (number (0 to 1) or `{option}`): 0 to 1.
- `at` (`tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br`): As for an image: b keeps hills on the ground.

## Line

The edge of a box. null takes it away.

It is one of:

- Color: A role, one of your own names (my-brass), or either at a share: accent/40.
- `null`
- LineStyle

## LineStyle

- `color` (LineColor, needed): What a line is drawn in: one colour, or a gradient.
- `width` (number (0 to 40) or `{option}`): —
- `style` (`solid`, `dashed`, `dotted` or `double`): —
- `sides` (list of `top`, `right`, `bottom` or `left`): —

## LineColor

What a line is drawn in: one colour, or a gradient.

- Color. A role, one of your own names (my-brass), or either at a share: accent/40.
- LineGradient. An object with `gradient`.

## LineGradient

- `gradient` (list of Color or GradientStop, needed): Colours in order, each with a place in per cent if you like.
- `angle` (number (-360 to 360) or `{option}`): In degrees. 180 is downwards.

## Shadows

One, or several with the top one first. null takes it away.

It is one of:

- `null`
- Shadow: A shadow outside the box, or inside it.
- list of Shadow

## Shadow

A shadow outside the box, or inside it.

- `x` (number (-200 to 200) or `{option}`): —
- `y` (number (-200 to 200) or `{option}`): —
- `blur` (number (0 to 200) or `{option}`): —
- `spread` (number (-100 to 100) or `{option}`): —
- `color` (Color, needed): A role, one of your own names (my-brass), or either at a share: accent/40.
- `inside` (`true` or `false`): Falls inward, for a sunken surface or a light upper edge.

## Glow

Light round it. null takes it away.

It is one of:

- `null`
- GlowStyle

## GlowStyle

- `size` (number (0 to 100) or `{option}`, needed): —
- `color` (Color, needed): A role, one of your own names (my-brass), or either at a share: accent/40.

## Ornament

Something small on a box.

- `name` (Id): Then the user can hide it, and that survives your updates.
- `at` (`tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br`, needed): Which place of the box it starts from.
- `x` (number (-2000 to 2000) or `{option}`): Inwards from that place.
- `y` (number (-2000 to 2000) or `{option}`): Inwards from that place.
- `w` (number or text): In px, or 50%, or 100%-20.
- `h` (number or text): In px, or 50%, or 100%-20.
- `fill` (Fill): What a surface is filled with.
- `line` (Line): The edge of a box.
- `corners` (Corner or list of Corner): As for a box.
- `box` (Box): A whole box of its own. Needs w and h.
- `drawing` (text): One of your drawings.
- `text` (text): A few words. {widget} is the card's name.
- `font` (text): A name from fonts, or mono.
- `size` (number (4 to 200) or `{option}`): Of the text, in px.
- `color` (Color): A role, one of your own names (my-brass), or either at a share: accent/40.
- `spacing` (number (-0.2 to 2) or `{option}`): Between the letters, in em.
- `turn` (number (-360 to 360) or `{option}`): In degrees.
- `alpha` (number (0 to 1) or `{option}`): 0 to 1.
- `min` (list of number): Hidden on boxes smaller than this: width, height.
- `clip` (`true` or `false`): Cut off at the edge of the box it lies on, round corners and cut ones too.
- `keep` (`true` or `false`): Stays where the text of a card reaches it, on a small card too. It lies under the text.

## Style

How a part looks.

- `box` (Box): How a surface looks.
- `text` (TextStyle): How text looks.
- `vary` (list of Box): For card: variants dealt out card by card, each added to box.

## TextStyle

How text looks. The app decides how large it is.

- `font` (text): A name from fonts, or mono. What you change in a theme can also name a font of your library, as mine/ and its name there.
- `weight` (number (100 to 900) or `{option}`): 100 to 900.
- `case` (`upper`, `lower` or `normal`): —
- `spacing` (number (-0.2 to 2) or `{option}`): Between the letters, in em.
- `slant` (`true` or `false`): Leaning.
- `scale` (number (0.4 to 1.3) or `{option}`): Its size against the other texts, 0.4 to 1.3. Under 0.8 only for decimals and units.
- `fill` (Fill): What a surface is filled with.
- `outline` (Outline): —
- `shadow` (Shadows): One, or several with the top one first.
- `glow` (Glow): Light round it.
- `underline` (Underline): A line under the text.

## Outline

- `width` (number (0 to 10) or `{option}`, needed): —
- `color` (Color, needed): A role, one of your own names (my-brass), or either at a share: accent/40.

## Underline

A line under the text. null takes it away.

It is one of:

- `null`
- UnderlineStyle

## UnderlineStyle

- `color` (Color): A role, one of your own names (my-brass), or either at a share: accent/40.
- `width` (number (0 to 20) or `{option}`): —
- `style` (`solid`, `double`, `wavy` or `dotted`): —

## Background

- `fill` (Fill): What a surface is filled with.
- `drawing` (text or list of text): —

## IconStyle

- `width` (number (0.5 to 4)): The width of the lines.

## ThemeCards

What the user may choose for the cards.

- `least` (number (0 to 100)): How solid a card is at the least, in per cent, however see-through the user wants it. Left out: 0.

## ElementStyles

Ready-made choices for the elements a theme doesn't draw itself.

- `heading` (HeadingStyle): —
- `gauge` (GaugeStyle): —
- `bar` (BarStyle): —
- `trend` (TrendStyle): —
- `fader` (FaderStyle): —
- `toggle` (ToggleStyle): —
- `number` (NumberStyle): —
- `lamp` (LampStyle): —
- `avatar` (AvatarStyle): —
- `spectrum` (SpectrumStyle): —

## HeadingStyle

- `number` (`true` or `false`): 01, 02 … in front of each title.
- `rule` (`true` or `false`): A line after the title.
- `icon` (`true` or `false`): —

## GaugeStyle

- `style` (`arc`, `ring` or `hex`): —
- `vary` (list of text): Several of your drawings, dealt out.

## BarStyle

- `style` (`solid` or `cells`): —
- `thick` (number (0.3 to 2)): How thick it is against the usual: 0.5 is half as thick.
- `reveal` (`true` or `false`): The fill lies still over the whole bar, and the value reveals it from its start: half full shows the first half of a gradient. Left out, the fill moves along with the value, so its end is always seen.

## TrendStyle

- `style` (`area`, `line`, `steps`, `bars`, `dots`, `hand` or `segments`): —
- `width` (number (0.5 to 8)): —
- `fill` (number (0 to 100)): How strong, 0 to 100.
- `grid` (`none`, `lines` or `dashed`): —
- `lead` (`none`, `dot` or `square`): —
- `color` (LineColor): While nothing is wrong. Also for what is under the line, and for the first line of a chart.
- `pitch` (number (2 to 40)): For segments: px a step.

## FaderStyle

- `style` (`plain`): —

## ToggleStyle

- `style` (`switch`): —

## NumberStyle

- `cells` (`true` or `false`): Every digit in a box of its own, that turns over.
- `ghost` (`true` or `false`): Unlit digits behind it, as on an LCD.

## LampStyle

- `pulse` (list of `ok`, `on`, `warning` or `danger`): When it pulses.
- `seconds` (number (1 to 10)): —

## AvatarStyle

- `ratio` (number (0.5 to 2)): Width over height.

## SpectrumStyle

- `style` (`bars`, `segments`, `dots`, `line` or `mirror`): —
- `width` (number (1 to 60)): —
- `gap` (number (0 to 30)): —
- `color` (LineColor): What a line is drawn in: one colour, or a gradient.
- `off` (Color): A role, one of your own names (my-brass), or either at a share: accent/40.
- `peak` (`true` or `false`): —

## Motion

- `arrival` (Arrival): —
- `titles` (`decode` or `none`): —
- `rows` (RowMotion): —
- `value` (ValueMotion): —
- `page` (PageMotion): —

## Arrival

- `style` (`fade`, `rise`, `drop`, `scan`, `unfold`, `stamp`, `float` or `none`): —
- `ms` (number (0 to 2000)): —
- `stagger` (number (0 to 400)): Between one card and the next.

## RowMotion

- `style` (`slide`, `fade` or `none`): —

## ValueMotion

- `style` (`none`, `pop`, `roll`, `glitch` or `float`): —

## PageMotion

- `style` (`fade`, `slide`, `wipe`, `turn`, `float` or `none`): —

## Effects

- `scanlines` (ScanlinesEffect): —
- `vignette` (VignetteEffect): —
- `grain` (GrainEffect): —
- `glitch` (GlitchEffect): —
- `flicker` (FlickerEffect): —
- `own` (list of OwnEffect): Your own, as scripts.

## ScanlinesEffect

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `every` (number (0 to 600) or `{option}`): Seconds between.
- `size` (number (0 to 100) or `{option}`): —

## VignetteEffect

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `every` (number (0 to 600) or `{option}`): Seconds between.
- `size` (number (0 to 100) or `{option}`): —

## GrainEffect

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `every` (number (0 to 600) or `{option}`): Seconds between.
- `size` (number (0 to 100) or `{option}`): —

## GlitchEffect

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `every` (number (0 to 600) or `{option}`): Seconds between.
- `size` (number (0 to 100) or `{option}`): —

## FlickerEffect

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `every` (number (0 to 600) or `{option}`): Seconds between.
- `size` (number (0 to 100) or `{option}`): —

## OwnEffect

- `name` (text, needed): Shown to the user, who can switch it off.
- `file` (text, needed): A script in effects/.
- `layer` (`behind`, `cards` or `over`, needed): behind the cards, on the cards under their text, or over everything.
- `calm` (`true` or `false`): false leaves it out when the user wants less motion.

## Option

- `id` (Id, needed): A name: small letters, digits and dashes, at most 48, not starting with a dash.
- `title` (text, needed): —
- `default` (text or number, needed): —
- `choices` (list of Choice): —
- `hidden` (`true` or `false`): The user doesn't see it: only palettes set it, with values.

## Choice

- `value` (text or number, needed): —
- `title` (text, needed): —

## Names and words

### Color

A role, one of your own names (my-brass), or either at a share: accent/40. #rrggbb works, but belongs under colors, where palettes and people can change it.

### ColorRole

What a colour is for.

The words: `screen`, `card`, `line`, `title`, `label`, `text`, `accent`, `lit`, `ok`, `warning`, `danger`, `info`, `dim`, `off`, `on`, `track`, `ink`, `shadow`, `series-1`, `series-2`, `series-3`, `series-4`, `series-5`, `series-6`.

### Corner

squircle 12, round 12, cut 12, notch 12, scoop 12 or square. A number alone is round. A share of the box: cut 50% 25%.

It takes number (0 to 1000), `{option}` or text.

### Id

A name: small letters, digits and dashes, at most 48, not starting with a dash.
