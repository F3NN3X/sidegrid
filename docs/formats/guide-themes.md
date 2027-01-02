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
