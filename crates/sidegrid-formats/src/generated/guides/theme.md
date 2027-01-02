<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Making a theme

The app decides what is shown, where it sits and what it means. A theme decides how everything looks: colours, boxes, text, motion and the small things around them. A widget never says how it looks, so a theme can dress every widget there is.

## How to work

1. `sidegrid new theme acme.dusk` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between. Run it where the folder is to lie, and not inside another package. In it is `AGENTS.md`: this guide with everything a theme may hold.
2. Change `themes/<name>/theme.json`. Files of your own lie beside it: `fonts/` (woff2), `images/`, `drawings/` and `effects/`.
3. Run `sidegrid check <folder>` after every change. It says what is wrong, where, and how to fix it. Run `sidegrid check <folder> --strict` before you share: it fails on warnings too.
4. Run `sidegrid picture <folder>` and look at `pictures/theme-<name>.png`: every element and state with made-up values, with the effects on and off, in trouble, with nothing known, and in each palette. It also lists what is hard to read, what takes long to draw and which effect was stopped. It uses the Microsoft Edge on your PC, without a network, and `--only <name>` draws one of them. To watch it while you write, run `sidegrid preview <folder>` and open the address it prints: it draws the same whenever you save a file, and says there what `check` finds and what goes wrong in a script. Nobody else can open it. While there is an error it keeps showing the last drawing without one.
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
      "colors": { "screen": "#ece6dc", "card": "#fbf8f2", "text": "#2a2622", "accent": "#1f6478", "my-glow": "#174b5a" }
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
  "motion": { "page": { "style": "slide" } }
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
- A theme can have smooth graphs with `"elements": { "trend": { "smooth": true } }`: curves that slide along, and gauges, bars and rings that move evenly. A card can choose otherwise. Where animation effects are off in Windows, a theme's choice alone moves nothing.
- The lines of graphs can glow with `"elements": { "trend": { "glow": "soft" } }`, or `"strong"`, each in its own colour. `"elements": { "rings": { "thick": 1.4 } }` makes rings thicker, and the gauges that you have no drawing for. A card can choose both otherwise.
- What came with a later version of Sidegrid, such as `smooth`, `glow` and `rings`, an older one refuses. `check` says which version to write under `needs` in `sidegrid.json`, so that it can say why.
- Give each ornament (`decor`) a `name`, so the user can hide it.
- `check` says that a theme has moving parts when something in it moves or flashes by itself: a loop in a drawing, unless it is Classic's own, unchanged, and `theme.json` doesn't name it, `glitch`, `flicker`, an effect of your own, or a lamp that pulses when all is well. A lamp that pulses only for `warning` or `danger` does not count. Scan lines, a dark edge and grain lie still. What is under `motion` happens once, when a card, a row, a value or a page changes, and does not count.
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
- `savedBy` (SavedBy): The version of Sidegrid that saved it. Sidegrid writes it.
- `title` (text, needed): The name people see.
- `about` (text): One sentence.
- `colors` (Colors, needed): The only place where colours are written.
- `palette` (Id): What the colours above are called, when there are palettes.
- `palettes` (list of Palette): Other sets of colours.
- `fonts` (list of Font): body is used for everything you don't give another font.
- `boxes` (object of Box, by name): Boxes used in several places, by name.
- `styles` (object of Style, by name): By part, or part:state, or part:state:state. A state only says what differs.
- `background` (Background): What lies behind the cards.
- `icons` (IconStyle): How icons are drawn.
- `cards` (ThemeCards): What the user may choose for the cards.
- `elements` (ElementStyles): Ready-made choices for the elements you don't draw yourself.
- `motion` (Motion): What moves when a page changes.
- `effects` (Effects): What lies over the page, or happens to a card now and then.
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

- `id` (Id, needed): What a screen calls it. Never change it once it is shared.
- `title` (text, needed): The name people see.
- `colors` (Colors): Only what changes.
- `values` (object of text or number, by name): Values for options, so a palette can change a drawing too.

## Font

- `name` (Id, needed): What font calls it.
- `file` (text, needed): A woff2 in fonts/.
- `weight` (text): 400, or 100 900 for one with every weight.
- `slant` (`true` or `false`): The leaning version.

## Box

How a surface looks.

- `use` (Id): Starts from one of your boxes. What's written beside it is added.
- `fill` (Fill): What it is filled with.
- `line` (Line): The line at its edge.
- `corners` (Corner or list of Corner): One for all, or four from the top left, clockwise.
- `shadow` (Shadows): Its shadow, or several.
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

One colour of a gradient, with its place.

- `color` (Color, needed): The colour there.
- `at` (number (0 to 100) or `{option}`, needed): Where, in per cent.

## Pattern

- `pattern` (`hatch`, `lines`, `columns`, `dots`, `grid` or `checks`, needed): Which pattern.
- `color` (Color, needed): The colour of its lines, dots or squares.
- `size` (number (1 to 400) or `{option}`): From one line, dot or square to the next, in px. 8 when left out.
- `width` (number (0 to 100) or `{option}`): How thick a line is, or how far a dot reaches from its middle, in px. 1 when left out. checks has none.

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

- `color` (LineColor, needed): One colour, or a gradient.
- `width` (number (0 to 40) or `{option}`): How thick it is, in px. 1 when left out.
- `style` (`solid`, `dashed`, `dotted` or `double`): What kind of line. solid when left out.
- `sides` (list of `top`, `right`, `bottom` or `left`): Only on these sides. Left out: on all.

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

- `x` (number (-200 to 200) or `{option}`): How far to the right, in px. Below 0: to the left.
- `y` (number (-200 to 200) or `{option}`): How far down, in px. Below 0: up.
- `blur` (number (0 to 200) or `{option}`): How soft its edge is, in px.
- `spread` (number (-100 to 100) or `{option}`): How much larger than the box, in px. Below 0: smaller.
- `color` (Color, needed): Its colour. A share makes it lighter, such as shadow/40.
- `inside` (`true` or `false`): Falls inward, for a sunken surface or a light upper edge.

## Glow

Light round it. null takes it away.

It is one of:

- `null`
- GlowStyle

## GlowStyle

- `size` (number (0 to 100) or `{option}`, needed): How far it reaches, in px.
- `color` (Color, needed): Its colour.

## Ornament

Something small on a box.

- `name` (Id): Then the user can hide it, and that survives your updates.
- `at` (`tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br`, needed): Which place of the box it starts from.
- `x` (number (-2000 to 2000) or `{option}`): Inwards from that place, in px.
- `y` (number (-2000 to 2000) or `{option}`): Inwards from that place, in px.
- `w` (number or text): In px, or 50%, or 100%-20.
- `h` (number or text): In px, or 50%, or 100%-20.
- `fill` (Fill): What it is filled with.
- `line` (Line): The line at its edge.
- `corners` (Corner or list of Corner): As for a box.
- `box` (Box): A whole box of its own. Needs w and h.
- `drawing` (text): One of your drawings.
- `text` (text): A few words. {widget} is the card's name.
- `font` (text): A name from fonts, or mono.
- `size` (number (4 to 200) or `{option}`): Of the text, in px.
- `color` (Color): Of the text. Left out: the text of the box.
- `spacing` (number (-0.2 to 2) or `{option}`): Between the letters, in em.
- `turn` (number (-360 to 360) or `{option}`): In degrees.
- `alpha` (number (0 to 1) or `{option}`): 0 to 1.
- `min` (list of number): Hidden on boxes smaller than this: width, height.
- `clip` (`true` or `false`): Cut off at the edge of the box it lies on, round corners and cut ones too.
- `keep` (`true` or `false`): Stays where the text of a card reaches it, on a small card too. It lies under the text.

## Style

How a part looks.

- `box` (Box): The surface.
- `text` (TextStyle): The letters.
- `vary` (list of Box): For card: variants dealt out card by card, each added to box.

## TextStyle

How text looks. The app decides how large it is.

- `font` (text): A name from fonts, or mono. What you change in a theme can also name a font of your library, as mine/ and its name there.
- `weight` (number (100 to 900) or `{option}`): 100 to 900.
- `case` (`upper`, `lower` or `normal`): All in capitals, all in small letters, or as it is written.
- `spacing` (number (-0.2 to 2) or `{option}`): Between the letters, in em.
- `slant` (`true` or `false`): Leaning.
- `scale` (number (0.4 to 1.3) or `{option}`): Its size against the other texts, 0.4 to 1.3. Under 0.8 only for decimals and units.
- `fill` (Fill): The colour of the letters, a gradient too.
- `outline` (Outline): A line round each letter.
- `shadow` (Shadows): Its shadow, or several.
- `glow` (Glow): Light round the letters.
- `underline` (Underline): A line under the text.

## Outline

A line round each letter.

- `width` (number (0 to 10) or `{option}`, needed): How thick it is, in px.
- `color` (Color, needed): Its colour.

## Underline

A line under the text. null takes it away.

It is one of:

- `null`
- UnderlineStyle

## UnderlineStyle

- `color` (Color): Its colour. Left out: the text's own.
- `width` (number (0 to 20) or `{option}`): How thick it is, in px.
- `style` (`solid`, `double`, `wavy` or `dotted`): What kind of line. solid when left out.

## Background

What lies behind the cards.

- `fill` (Fill): What the page is filled with. Left out: the colour screen.
- `drawing` (text or list of text): One of your drawings over the whole page, or several with the first at the back.

## IconStyle

How icons are drawn.

- `width` (number (0.5 to 4)): The width of their lines, for icons of 24 by 24. 2 when left out.

## ThemeCards

What the user may choose for the cards.

- `least` (number (0 to 100)): How solid a card is at the least, in per cent, however see-through the user wants it. Left out: 0.

## ElementStyles

Ready-made choices for the elements a theme doesn't draw itself.

- `heading` (HeadingStyle): The title line of a card.
- `gauge` (GaugeStyle): Every gauge.
- `rings` (RingsStyle): Rings inside each other, and every gauge that the theme has no drawing for.
- `bar` (BarStyle): Every bar.
- `trend` (TrendStyle): Every graph over time, and the charts of lists.
- `lamp` (LampStyle): Every lamp.
- `spectrum` (SpectrumStyle): Every spectrum of sound.

## HeadingStyle

The title line of a card.

- `number` (`true` or `false`): 01, 02 … in front of each title.
- `rule` (`true` or `false`): A line after the title.
- `icon` (`true` or `false`): false: no icon in front of the titles. Left out: true.

## GaugeStyle

Every gauge.

- `style` (`arc`, `ring` or `hex`): The form of a gauge that the theme has no drawing for: arc is open at the foot, ring is closed, hex has six sides.
- `vary` (list of text): Two to six of your drawings, dealt out gauge by gauge. One that all gauges have needs no word here: it is the file drawings/gauge.svg.

## RingsStyle

Rings inside each other, and every gauge that the theme has no drawing for.

- `thick` (number (0.3 to 2)): How thick a ring is against the usual: 0.5 is half as thick. Several inside each other get only as thick as leaves room in the middle.

## BarStyle

Every bar.

- `style` (`solid` or `cells`): solid is one piece, cells is many small blocks.
- `thick` (number (0.3 to 2)): How thick it is against the usual: 0.5 is half as thick.
- `reveal` (`true` or `false`): The fill lies still over the whole bar, and the value reveals it from its start: half full shows the first half of a gradient. Left out, the fill moves along with the value, so its end is always seen.

## TrendStyle

Every graph over time, and the charts of lists.

- `style` (`area`, `line`, `steps`, `bars`, `dots`, `hand` or `segments`): How the values are drawn: a line, with or without what is under it (area, line), in steps, as columns (bars), as dots, as if drawn by hand, or as columns of short pieces (segments).
- `width` (number (0.5 to 8)): How thick the line is, in px.
- `fill` (number (0 to 100)): How strong the colour under the line is, in per cent.
- `grid` (`none`, `lines` or `dashed`): Three thin lines behind it.
- `lead` (`none`, `dot` or `square`): A mark at the last value.
- `smooth` (`true` or `false`): With area or line the lines are curves. With those and steps a graph over time slides on between two readings. Gauges, bars and rings move evenly too. Where animation effects are off in Windows nothing moves, unless the display or the card chose it as well.
- `color` (LineColor): While nothing is wrong. Also for what is under the line, and for the first line of a chart.
- `pitch` (number (2 to 40)): With segments: from one piece to the next, in px.
- `glow` (`none`, `soft` or `strong`): Light round each line, in its own colour. none when left out. Columns, dots and segments have none.

## LampStyle

Every lamp.

- `pulse` (list of `ok`, `on`, `warning` or `danger`): In which states it pulses.
- `seconds` (number (1 to 10)): How many seconds one pulse takes. 1.8 when left out.

## SpectrumStyle

Every spectrum of sound.

- `style` (SoundStyle): How it is drawn.
- `width` (number (1 to 60)): How wide a bar is, in px. 14 when left out.
- `gap` (number (0 to 30)): Between two bars, in px. 3 when left out.
- `color` (LineColor): The colour of the bars.
- `off` (Color): The colour of what is not lit. Left out: it is not drawn.
- `peak` (`true` or `false`): A mark where a bar was highest, when the widget doesn't say.
- `ends` (`square`, `round` or `pill`): The ends of bars and spokes. square when left out, and round for spokes.
- `smooth` (`true` or `false`): line goes in a curve instead of straight from pitch to pitch.
- `line` (`thin`, `medium` or `thick`): How thick the line of line and wave is. Left out, width says it.
- `coloring` (SoundColoring): What it is coloured in, instead of color.
- `glow` (`none`, `soft` or `strong`): Light round what is drawn. none when left out.

## Motion

What moves when a page changes.

- `arrival` (Arrival): How the cards of a page come, for the effects of your own that are told of it.
- `page` (PageMotion): How another page comes in.

## Arrival

How the cards of a page come, for the effects of your own that are told of it.

- `stagger` (number (0 to 400)): Between one card and the next, in ms.

## PageMotion

How another page comes in.

- `style` (`fade`, `slide`, `wipe`, `turn`, `float` or `none`): fade and float come in softly, slide from the side, wipe from edge to edge, turn like a leaf, none at once. It takes a third of a second.

## Effects

What lies over the page, or happens to a card now and then.

- `scanlines` (ScanlinesEffect): Thin dark lines over the page.
- `vignette` (VignetteEffect): The page is darker at its edges.
- `grain` (GrainEffect): Fine noise over the page.
- `glitch` (GlitchEffect): One card breaks up for a moment.
- `flicker` (FlickerEffect): One card goes darker for a moment.
- `own` (list of OwnEffect): Your own, as scripts.

## ScanlinesEffect

Thin dark lines over the page.

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `pitch` (number (0 to 600) or `{option}`): From one line to the next, in px, 2 to 100. 3 when left out.
- `size` (number (0 to 100) or `{option}`): How thick a line is, in px, 0.5 to 50. 1 when left out.

## VignetteEffect

The page is darker at its edges.

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `size` (number (0 to 100) or `{option}`): How far it reaches in from the edge, in per cent of the way to the middle. 45 when left out.

## GrainEffect

Fine noise over the page.

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `size` (number (0 to 100) or `{option}`): How large a grain is, in px, 0.5 to 10. 1 when left out.

## GlitchEffect

One card breaks up for a moment.

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `every` (number (0 to 600) or `{option}`): Seconds between two of them. 20 when left out.

## FlickerEffect

One card goes darker for a moment.

- `strength` (number (0 to 1) or `{option}`): 0 to 1.
- `every` (number (0 to 600) or `{option}`): Seconds between two of them. 20 when left out.

## OwnEffect

- `name` (text, needed): Shown to the user, who can switch it off.
- `file` (text, needed): A script in effects/.
- `layer` (`behind`, `cards` or `over`, needed): behind the cards, on the cards under their text, or over everything.
- `calm` (`true` or `false`): false leaves it out when the user wants less motion.

## Option

- `id` (Id, needed): What stands in braces where it is used.
- `title` (text, needed): The name people see.
- `default` (text or number, needed): What it is until somebody chooses.
- `choices` (list of Choice): What there is to choose from. Left out: a number is typed in.
- `hidden` (`true` or `false`): The user doesn't see it: only palettes set it, with values.

## Choice

- `value` (text or number, needed): What stands where the option is used.
- `title` (text, needed): The name people see.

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

### SavedBy

The version of Sidegrid that saved the file. Sidegrid writes it: an older one that can't read the file leaves it as it is, and says so.

### SoundColoring

What it is coloured in. one is the colour of what stands out. across, up and round are gradients of three colours: what stands out, series-2 and series-3, from low to high pitches, from where bars grow, and from the middle. The others are by how loud it is: levels in the theme's ok, warning and danger, ramp in the three colours, and thermal, viridis, magma, ice, synth and mono in colours of their own.

The words: `one`, `across`, `up`, `round`, `levels`, `ramp`, `thermal`, `viridis`, `magma`, `ice`, `synth`, `mono`.

### SoundStyle

How sound by pitch is drawn. bars grow from the foot, and segments and dots are bars made of steps. line goes from pitch to pitch. mirror has the bars up and down from the middle, and wave three curves over each other. radial has spokes round a disc, and blob is a soft shape that swells. scroll is how loud it was in the last seconds, and runs to the left.

The words: `bars`, `segments`, `dots`, `line`, `mirror`, `wave`, `radial`, `blob`, `scroll`.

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
