# Making a screen

A screen is a set of pages made for one shape of display: which widgets lie where, which theme dresses them, and which page shows itself when. A package may carry ready-made screens that people start from.

## How to work

1. `sidegrid new screen acme.overview` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between. Run it where the folder is to lie, and not inside another package. In it is `AGENTS.md`: this guide with everything a screen may hold.
2. Change `screens/<name>/screen.json`. The widgets it uses are named `publisher.name/widget`, or `sidegrid/widget` for the ones that come with Sidegrid, which are listed in the reference.
3. Run `sidegrid check <folder>` after every change. It says what is wrong, where, and how to fix it. Run `sidegrid check <folder> --strict` before you share: it fails on warnings too. When the screen uses widgets or themes of other packages, give their folders, as in `sidegrid check acme.overview --with acme.demo acme.dusk`: without them nothing of those is checked, and that is a warning.
4. Run `sidegrid picture <folder>` and look at `pictures/screen-<name>.<page>.png`: each page with made-up values, usual ones and long ones. It also lists what has no room on its card or is hard to read. It uses the Microsoft Edge on your PC, without a network, and `--only <name>` draws one of them. It takes `--with` like `check` does, and only then draws what is in other packages. To watch it while you write, run `sidegrid preview <folder>` and open the address it prints: it draws the same whenever you save a file, and says there what `check` finds and what goes wrong in a script. Nobody else can open it. While there is an error it keeps showing the last drawing without one.
5. Look at it in Sidegrid, on a display of the shape you made it for and on another one.

## A small screen

Two pages on a display of 1920 by 480 pixels, on a grid of 12 columns and 6 rows: a page for the PC, and one that shows itself while a game runs. A rail on the left lists the pages.

```json
{
  "format": 1,
  "title": "Overview",
  "about": "The processor and the temperatures, and a page of its own while a game runs.",
  "size": { "width": 1920, "height": 480 },
  "grid": { "columns": 12, "rows": 6, "gap": 8, "pad": 8 },
  "theme": "sidegrid/classic",
  "pages": [
    {
      "id": "pc",
      "title": "PC",
      "icon": "home",
      "cards": [
        { "id": "cpu", "widget": "acme.demo/cpu", "at": [0, 0, 4, 6] },
        { "id": "temps", "widget": "acme.demo/temps", "at": [4, 0, 4, 6], "settings": { "count": 6 } },
        { "id": "playing", "widget": "sidegrid/now-playing", "at": [8, 0, 4, 6] }
      ]
    },
    {
      "id": "game",
      "title": "Game",
      "icon": "game",
      "cards": [
        { "id": "fps", "widget": "sidegrid/fps", "at": [0, 0, 6, 6] },
        { "id": "frametime", "widget": "sidegrid/frametime", "at": [6, 0, 6, 6] }
      ]
    }
  ],
  "rules": [{ "id": "game-runs", "when": "game.running", "page": "game" }],
  "pinned": [{ "id": "rail", "name": "Pages", "edge": "left", "mode": "room", "size": 80, "rail": [{ "pages": true }] }]
}
```

A card is a widget on a page. `at` is the column, the row, the number of columns and the number of rows, counting from 0. `settings` change what the widget offers. A rule shows its page while its `when` holds; the first rule that holds wins.

A rule can read a value of a plugin too. A ready-made screen knows no connection, so a `*` stands in its place: `"when": { "value": "pkg.acme.status.*.cpu", "above": 90 }` is the value `cpu` of the plugin in `acme.status`.

## What makes a good screen

- Make it for one shape of display, and say which in `size`. `fit` says what happens on another: `fill` stretches the cells, `keep` leaves empty edges.
- Few cards, each with room: a card that is too small for its widget shows less, and one that is much too large looks empty. Look at a card at the smallest and the largest size you give it.
- One page for one purpose. Let rules show a page by itself when something happens (a game starts, music plays) instead of making people touch for it.
- Give every card and every pinned item an `id` of its own, unique on the whole screen, since rules, alerts and the studio call them by it.
- A ready-made screen names no connection: the app asks for it when the screen is added, so a screen never holds a server, an address or a key.
- Use only widgets and a theme the person has: a package it needs besides its own is listed under `needs` in `sidegrid.json`.
- Choose a theme for the screen and let a page have another only when it should look different.

## Common mistakes

- A card that reaches outside the grid, or lies on another card.
- Two cards, or a card and a pinned item, with the same `id`.
- A rule or an action that names a page the screen does not have.
- A widget that does not exist in its package. `check` lists the ones that do.
- A `connection` in a card of a ready-made screen.
