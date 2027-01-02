<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The screen file

`screens/<name>/screen.json` is a set of pages made for one shape of display, with the widgets on each page and the rules for when a page shows itself.

## An example

```json
{
  "format": 1,
  "title": "Starter",
  "about": "PC status and current track, with a separate page that opens during games.",
  "size": { "width": 1920, "height": 480 },
  "grid": { "columns": 12, "rows": 6, "gap": 8, "pad": 8 },
  "theme": "sidegrid/classic",
  "template": true,
  "pages": [
    {
      "id": "pc",
      "title": "PC",
      "icon": "home",
      "cards": [
        { "id": "glance", "widget": "sidegrid/glance", "at": [0, 4, 12, 2] },
        { "id": "history", "widget": "sidegrid/history", "at": [0, 0, 6, 4] },
        { "id": "playing", "widget": "sidegrid/now-playing", "at": [6, 0, 6, 4] }
      ]
    },
    {
      "id": "game",
      "title": "Game",
      "icon": "game",
      "cards": [
        { "id": "fps", "widget": "sidegrid/fps", "at": [0, 0, 4, 6] },
        {
          "id": "frametime",
          "widget": "sidegrid/frametime",
          "at": [4, 0, 4, 6],
          "hide": ["rate"]
        },
        { "id": "game", "widget": "sidegrid/game", "at": [8, 0, 4, 6] }
      ]
    }
  ],
  "rules": [{ "id": "game-runs", "when": "game.running", "page": "game" }],
  "pinned": [
    {
      "id": "rail",
      "name": "Pages",
      "edge": "left",
      "mode": "room",
      "size": 80,
      "rail": [{ "pages": true }]
    }
  ],
  "island": {
    "shape": "notch",
    "rules": [
      {
        "id": "ready-timer-done",
        "title": "Time's up",
        "when": { "value": "timer.state", "is": "done" },
        "show": "Time's up",
        "icon": "bell",
        "tap": { "do": "timer.stop" }
      },
      {
        "id": "ready-timer",
        "title": "Timer",
        "when": { "value": "timer.state", "is": ["running", "paused"] },
        "show": "{timer.left}",
        "icon": "timer",
        "open": {
          "row": [
            {
              "col": [
                { "number": "timer.left", "size": "XL" },
                { "bar": "timer.left", "size": "S" }
              ],
              "gap": 4,
              "grow": 1,
              "justify": "center"
            },
            {
              "button": "",
              "icon": "pause",
              "tap": { "do": "timer.pause" },
              "if": { "value": "timer.state", "is": "running" }
            },
            {
              "button": "",
              "icon": "play",
              "tap": { "do": "timer.pause" },
              "if": { "value": "timer.state", "is": "paused" }
            },
            { "button": "", "icon": "close", "tap": { "do": "timer.stop" } }
          ],
          "gap": 10,
          "align": "center"
        }
      },
      {
        "id": "ready-music",
        "title": "Music",
        "when": "media.playing",
        "show": "{media.title}",
        "icon": "music",
        "open": {
          "row": [
            {
              "image": "media.cover",
              "letters": "{media.title}",
              "style": "cover",
              "ratio": "1/1"
            },
            {
              "col": [
                { "text": "{media.title}", "style": "title", "lines": 2 },
                { "text": "{media.artist}", "style": "label", "if": "media.artist" },
                {
                  "bar": "media.position",
                  "size": "S",
                  "do": "media.seek",
                  "if": "media.length"
                }
              ],
              "gap": 4,
              "grow": 1,
              "justify": "center"
            },
            { "button": "", "icon": "pause", "tap": { "do": "media.play" } },
            { "button": "", "icon": "next", "tap": { "do": "media.next" } }
          ],
          "gap": 10,
          "align": "center"
        }
      }
    ]
  }
}
```

From `builtin/screens/starter/screen.json`.

## The widgets Sidegrid brings

The least size is in px. The settings are those a card can give.

| Name | What it shows | Least size | Settings |
| --- | --- | --- | --- |
| `sidegrid/achievements` | Achievements: Unlocked achievements and your latest achievement for the current game. | 220 x 110 | `view` |
| `sidegrid/adapters` | Network adapters: Network speed and optional addresses for each adapter. | 260 x 80 | `away`, `hide`, `describe` |
| `sidegrid/agenda` | Agenda: Appointments for the next two weeks, earliest first. | 240 x 120 | none |
| `sidegrid/agents` | Coding agents: Claude Code and Codex sessions, limits and token usage. | 300 x 220 | `view`, `agents`, `plan`, `sessions`, `tokens`, `made`, `style`, `percent`, `pace`, `parts`, `days` |
| `sidegrid/alerts` | Alerts: Current and past alerts and Windows notifications, newest first. | 240 x 110 | `view`, `history`, `limit` |
| `sidegrid/batteries` | Batteries: Battery levels for devices such as mice and keyboards. | 150 x 130 | `view`, `device`, `icon`, `charge`, `percent`, `name`, `note`, `bolt`, `heading`, `devices`, `without`, `away`, `order` |
| `sidegrid/buttons` | Buttons: Touch buttons for pages, music, Stream Deck keys and streaming controls. | 180 x 120 | `buttons`, `columns` |
| `sidegrid/call` | Call: Who is in your Discord call and who talks, with mute, deafen and leave. | 150 x 90 | `people`, `keys` |
| `sidegrid/chat-feed` | Chat: Recent stream chat with author names and highlighted mentions. | 220 x 160 | `source`, `highlight`, `limit`, `colors`, `foot` |
| `sidegrid/clock` | Clock: Local time and date or another time zone, in digital and analogue styles. | 160 x 100 | `face`, `show-seconds`, `blink`, `zone` |
| `sidegrid/cores` | Cores: CPU load, speed, power or voltage per core, as a heatmap or numbers. | 180 x 90 | `device`, `metric`, `values`, `ramp`, `summary` |
| `sidegrid/countdown` | Countdown: Count down to a date or show time since it passed. | 220 x 120 | `name`, `at`, `view`, `calendar`, `after`, `show-seconds` |
| `sidegrid/cpu` | CPU: CPU load, temperature, power and speed with per-core readings. | 220 x 130 | `device`, `cores`, `metric`, `ramp`, `warm`, `hot` |
| `sidegrid/day` | Day planner: Appointments on a timeline with a current-time marker or a departure board. | 240 x 200 | `view`, `hours`, `way`, `weather` |
| `sidegrid/deck` | Stream Deck: Use your Stream Deck keys and switch deck pages from this screen. | 340 x 230 | `deck`, `titles`, `pages`, `swipe`, `frame`, `space`, `corners`, `gloss`, `press` |
| `sidegrid/drive-health` | Drive health: Remaining drive life, temperature, power-on hours and data written. | 220 x 130 | `view`, `drive`, `more` |
| `sidegrid/drive-speed` | Drive speed: Current read and write speeds for all drives combined, each drive or a single drive. | 180 x 100 | `drive` |
| `sidegrid/drives` | Drives: Used and free space by drive, as a list, bars, blocks or a single drive. | 200 x 120 | `view`, `drive`, `drives`, `order`, `format`, `used`, `icons` |
| `sidegrid/energy` | Energy used: Energy your PC used today, yesterday and this month, with its cost. | 180 x 100 | none |
| `sidegrid/fans` | Fans: Fan speeds with rotating icons. | 190 x 100 | `view`, `most`, `spin` |
| `sidegrid/forecast` | Weather: Current weather and hourly and daily forecasts with wind, rain and clear-sky UV index. | 220 x 120 | `view`, `days`, `hours`, `also`, `colors`, `sky`, `sky-shows`, `sky-strength`, `sky-speed`, `sky-wind`, `sky-clouds`, `sky-lightning` |
| `sidegrid/fps` | Frame rate: Game frame rate, lows, frame times and history. | 140 x 80 | `view`, `graph`, `shows`, `minutes`, `line`, `also` |
| `sidegrid/frame-spread` | Frame times, sorted: Frame time distribution. | 200 x 100 | `window`, `lines` |
| `sidegrid/frametime` | Frame time: Game frame times with reference lines for target frame rates. | 180 x 120 | `shows`, `line`, `other`, `own`, `minutes` |
| `sidegrid/friends` | Friends: Steam friends, current games and last online times. | 180 x 100 | `view`, `badges`, `playing`, `online`, `seen`, `counts`, `order` |
| `sidegrid/game` | Game: Your current or last Steam game, playtime and achievements. | 220 x 120 | `picture`, `art`, `also` |
| `sidegrid/game-news` | Game news: The latest headlines about the games you play. | 200 x 100 | none |
| `sidegrid/games` | Games: Games installed on this PC as a wall of covers. | 280 x 220 | `order`, `shops`, `wide`, `names`, `touch` |
| `sidegrid/glance` | At a glance: Separate tiles for load, temperature and network speed. | 280 x 72 | none |
| `sidegrid/gpu` | GPU: GPU load, memory, temperatures, power, speed and fan readings. | 220 x 130 | `view`, `device`, `outer`, `inner`, `warm`, `hot` |
| `sidegrid/heart-rate` | Heart rate: Your heart rate from a Bluetooth strap or watch, as a number, a gauge and a graph. | 160 x 100 | `gauge`, `graph`, `minutes`, `stats` |
| `sidegrid/held-back` | Game bottleneck: What limits game performance, including CPU, GPU, memory, temperature and power. | 180 x 80 | `temp`, `gpu`, `cpu`, `memory`, `lasts`, `strip` |
| `sidegrid/history` | History: A graph of one value. | 420 x 160 | `minutes` |
| `sidegrid/internet` | Connection health: Whether your network, the router, the provider or the internet is in trouble. | 200 x 90 | `view` |
| `sidegrid/levels` | Wave Link levels: Live Wave Link channel meters. | 340 x 100 | `hide` |
| `sidegrid/library` | Steam library: Your games, total playtime, recent activity and news. | 240 x 110 | `news`, `bars` |
| `sidegrid/memory` | Memory: Memory usage, history and page file activity. | 170 x 110 | `view` |
| `sidegrid/mix` | Wave Link mixer: Faders, mute controls and meters for Wave Link channels, mixes and microphones. | 240 x 180 | `view`, `show`, `channels`, `mixes`, `others`, `names`, `faders`, `value`, `says`, `mute`, `meter`, `surface`, `knob`, `solo`, `icons`, `sub`, `badge`, `loud`, `hollow`, `numbers`, `wide`, `blocks`, `style`, `coloring`, `amber`, `red`, `axis`, `clip`, `response`, `linger`, `floor`, `top`, `curve`, `step` |
| `sidegrid/month` | Calendar: This month's dates, week numbers and next appointment, with optional month navigation. | 220 x 140 | `view` |
| `sidegrid/music-spotify` | Music from Spotify: What plays in your Spotify on any device, with buttons, Liked Songs, devices and what comes next. | 200 x 150 | `cover`, `album`, `track`, `keys`, `more` |
| `sidegrid/news` | News headlines: The latest headlines from the news sites you choose. | 200 x 100 | `feeds` |
| `sidegrid/now-playing` | Now playing: Track details, cover art, playback progress and touch controls. | 240 x 100 | `look`, `art`, `artist`, `album`, `track`, `ground`, `behind`, `picture`, `blur`, `soft`, `covered`, `strength`, `part`, `drift`, `colors`, `progress`, `style`, `coloring`, `timeline`, `times`, `left`, `keys`, `player`, `beat`, `ends`, `smooth`, `glow`, `devices`, `microphone`, `bands`, `marks`, `gain`, `boost`, `floor`, `top`, `tilt`, `rise`, `fall` |
| `sidegrid/numbers` | Lowest and highest: Current readings with lows, averages and highs over the last 24 hours where available. | 220 x 100 | `values`, `view`, `over`, `thresholds` |
| `sidegrid/on-air` | On air: Large OBS or Meld Studio live and recording indicators with elapsed time. | 120 x 56 | `program`, `elapsed`, `show-seconds`, `light` |
| `sidegrid/one-game` | One game: One installed game with large artwork and a Play button. | 220 x 140 | `game`, `picture` |
| `sidegrid/one-mix` | Channels in a mix: How loud each Wave Link channel is in one mix. | 220 x 110 | `view`, `mix`, `channels`, `value`, `mute`, `step` |
| `sidegrid/one-sound` | Single volume control: Large fader and mute or solo control for one output, microphone, app or Wave Link source. | 170 x 120 | `view`, `of`, `does`, `link`, `count`, `pc`, `channels`, `mixes`, `outputs`, `inputs`, `name`, `icon`, `value`, `says`, `knob`, `hollow`, `numbers`, `blocks`, `step` |
| `sidegrid/page-keys` | Page buttons: One button per page with the current page highlighted. | 120 x 72 | `pages`, `names`, `columns` |
| `sidegrid/pc-lights` | PC lights: Color, brightness and profiles for the lights in OpenRGB, all of them or one. | 180 x 130 | `device`, `name`, `dim`, `palette`, `colors`, `keys`, `profiles` |
| `sidegrid/picture` | Picture: Show a local or online picture. | 80 x 60 | `picture`, `fit`, `position`, `caption` |
| `sidegrid/ping` | Ping: Response times and missed replies for a host such as a router or website. | 160 x 90 | none |
| `sidegrid/playing` | Current track: Track title over cover art. | — | none |
| `sidegrid/playlists-spotify` | Playlists from Spotify: Your Spotify playlists and Liked Songs. | 260 x 320 | `count` |
| `sidegrid/playtime` | Last two weeks: Playtime by game over the last two weeks. | 220 x 120 | `average`, `all` |
| `sidegrid/power` | Power: Combined and individual CPU and GPU power use. | 180 x 110 | `limit`, `stats` |
| `sidegrid/processes` | Processes: Programs using the most CPU or memory, with usage per program. | 200 x 80 | `view`, `order`, `show`, `most`, `count`, `warm` |
| `sidegrid/scenes` | Scenes: A button for each of your scenes, with how it is going. | 140 x 96 | `scenes`, `names`, `columns` |
| `sidegrid/sensors` | Sensors: Every temperature, fan and power reading of this PC, found automatically. | 200 x 110 | `view`, `kinds`, `most` |
| `sidegrid/sound` | Sound: Full-card frequency visualiser for the active or selected audio source. | 120 x 60 | `view`, `style`, `ends`, `coloring`, `devices`, `microphone`, `bands`, `heading`, `marks`, `mark`, `space`, `smooth`, `line`, `from`, `glow`, `opacity`, `rest`, `fade`, `axis`, `gain`, `boost`, `floor`, `top`, `tilt`, `rise`, `fall`, `names`, `track` |
| `sidegrid/sound-bridge` | Meter bridge: Live meters for one or more PC outputs and microphones. | 200 x 120 | `view`, `style`, `coloring`, `device`, `flow`, `devices`, `current`, `name`, `axis`, `details`, `volume`, `mute`, `floor`, `amber`, `red`, `response`, `linger`, `cells`, `sides`, `readings`, `clip`, `live` |
| `sidegrid/sources` | Data sources: Data sources and connection status. | 200 x 100 | `view` |
| `sidegrid/spotlight` | Game spotlight: Current game over its artwork, with six presets. | 240 x 120 | `look`, `picture`, `drift`, `logo`, `progress`, `style`, `coloring`, `figures`, `news`, `also` |
| `sidegrid/steam-profile` | Steam profile: Steam avatar, status, level and friend count. | 220 x 110 | none |
| `sidegrid/stream` | Stream control: Control scenes, streaming, recording and microphone settings in OBS or Meld Studio. | 220 x 120 | `program`, `scenes`, `mic`, `level`, `replay` |
| `sidegrid/stream-stats` | Stream stats: Twitch and YouTube viewers, stream bitrate, frame rate and dropped frames. | 300 x 130 | `program`, `viewers`, `sum`, `trend`, `minutes` |
| `sidegrid/streamer-bot` | Streamer.bot: A button for each action of Streamer.bot that you choose. | 140 x 96 | `actions`, `columns` |
| `sidegrid/strip` | Status bar: A horizontal or vertical bar with custom content at the start, centre and end. | 300 x 48 | `left`, `middle`, `right`, `display`, `above`, `dividers`, `shape`, `shown`, `show-seconds` |
| `sidegrid/system` | System: Choose CPU, GPU, memory, drive and network readings for one card and set their order. | 220 x 130 | `view`, `sections`, `cpu`, `gpu`, `more`, `rings`, `cores`, `ramp`, `graph`, `minutes`, `stats`, `small`, `drives`, `drive`, `shows`, `adapter`, `direction`, `warm`, `hot`, `cpu-name`, `gpu-name`, `memory-name`, `vram-name`, `drives-name`, `network-name` |
| `sidegrid/temps` | Temperatures: All available PC temperatures as bars or gauges, hottest first. | 200 x 110 | `view`, `order`, `limits`, `fans`, `warm`, `hot` |
| `sidegrid/time-rings` | Time rings: Rings show daily and weekly or yearly progress around the clock, plus your next appointment. | 160 x 160 | `span`, `third`, `value` |
| `sidegrid/timer` | Timer: Tap to start a countdown or alternating focus and break sessions. | 300 x 76 | `times`, `focus`, `work`, `rest`, `ends` |
| `sidegrid/tracker` | Status tracker: Recent status by time interval. | 200 x 100 | `tracks`, `minutes` |
| `sidegrid/traffic` | Network: Current download and upload speeds, history and totals since startup. | 210 x 110 | `adapter`, `graph`, `chart` |
| `sidegrid/twitch-buttons` | Twitch buttons: Clip, marker, title and category, ad and shout-out for your own Twitch channel. | 190 x 100 | `clip`, `marker`, `ads`, `length`, `plans`, `friends` |
| `sidegrid/uptime` | Uptime: How long the PC has been on. | 240 x 80 | `show-seconds` |
| `sidegrid/value` | Value: One reading as a number, gauge, bar, graph or line. | 120 x 90 | `value`, `name`, `style`, `picture`, `inside`, `place`, `minutes` |
| `sidegrid/values` | Values: Multiple readings in rows, tiles or tiles with a graph. | 180 x 120 | `values`, `view`, `columns`, `bars`, `limit`, `minutes`, `change` |
| `sidegrid/voice-channels` | Voice channels: The Discord channels you choose, with who is in them, and buttons to join. | 200 x 90 | `channels`, `people`, `join` |
| `sidegrid/volumes` | Volumes: Adjust or mute PC outputs, microphones and apps by touch. | 220 x 160 | `view`, `show`, `channels`, `others`, `names`, `faders`, `value`, `says`, `mute`, `meter`, `surface`, `knob`, `icons`, `guess`, `sub`, `badge`, `loud`, `hollow`, `numbers`, `wide`, `blocks`, `style`, `coloring`, `amber`, `red`, `axis`, `clip`, `response`, `linger`, `floor`, `top`, `curve`, `step` |
| `sidegrid/web-page` | Web page: Embed a website or an allowed local page. | 160 x 120 | `url`, `minutes`, `zoom`, `full`, `reload`, `stays`, `keep`, `runs`, `sees`, `agent` |

Back to [the index](README.md).

## Screen

screen.json: a set of pages made for one shape of display.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `savedBy` | [SavedBy](README.md#savedby) | The version of Sidegrid that saved it. Sidegrid writes it. | no |
| `title` | text | The name people see. | yes |
| `about` | text | What it's for, in a sentence. | no |
| `size` | [ScreenSize](#screensize) | The display it was made for. | yes |
| `grid` | [Grid](#grid) | What the cards are laid out on: columns and rows of the same size. | yes |
| `fit` | `fill` or `keep` | On a display of another shape: fill stretches the cells, keep leaves empty edges. fill when left out. | no |
| `theme` | [ThemeChoice](#themechoice) | How the whole screen looks. | yes |
| `background` | [ScreenBackground](#screenbackground) | What lies behind the cards of every page. | no |
| `cards` | [AllCards](#allcards) | What holds for every card of the screen, unless the card says otherwise. | no |
| `font` | text | A font of your own for all text: a name from your library. | no |
| `template` | `true` or `false` | Offered as a start for new screens. | no |
| `pages` | list of [Page](#page) | The pages, in order. | yes |
| `rules` | list of [Rule](#rule) | Which page is shown by itself, and when. The first that holds wins. | no |
| `pinned` | list of [Pinned](#pinned) | What stays while the pages change. | no |
| `island` | [Island](#island) | The sign for alerts and the time. Left out: there is none. | no |
| `alerts` | list of [Alert](alerts.md#alert) | Only in a package: alerts that go with the screen. Whoever uses it is asked, and then they are among their own. One for this screen alone names it in screens. | no |

## ScreenSize

The display it was made for.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `width` | whole number (100 to 16384) | In px. | yes |
| `height` | whole number (100 to 16384) | In px. | yes |

## Grid

What the cards are laid out on: columns and rows of the same size.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `columns` | whole number (1 to 96) | How many side by side. | yes |
| `rows` | whole number (1 to 96) | How many under each other. | yes |
| `gap` | number (0 to 60) | Between the cards, in px. | no |
| `pad` | number (0 to 200) | Round all of them, in px. With 0 they go to the edges of the screen, and keep the gap to what is pinned beside them. | no |

## ThemeChoice

A theme, with the palette and options chosen for it. Changes to a theme are kept apart, so they follow it to every screen.

| Form | What it is |
| --- | --- |
| [PartName](README.md#partname) | Something in a package: sidegrid/cpu for what comes with Sidegrid, f3nn3x.proxmox/node for a package's, mine/desk-gauge for your own. |
| [ThemeWithOptions](#themewithoptions) | An object with `use`. |

## ThemeWithOptions

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `use` | [PartName](README.md#partname) | The theme. | yes |
| `palette` | [Id](README.md#id) | One of its palettes. | no |
| `options` | object of text or number, by name | Its options and their values. | no |

## ScreenBackground

What lies behind the cards, over the theme's own background.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [FreeColor](README.md#freecolor) | One colour. | no |
| `gradient` | [BackgroundGradient](#backgroundgradient) | Two colours that go over into each other. | no |
| `picture` | [Picture](README.md#picture) | A picture or a video. A video plays over and over, without sound, while somebody can see it. | no |
| `fit` | `cover` or `contain` | cover fills the display, contain shows all of it. | no |
| `middle` | list of number (0 to 100) | The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out. | no |
| `motion` | `still`, `drift` or `zoom` | How it moves. Stands still when the user wants less movement. | no |
| `speed` | number (0.1 to 2) | Of a video. 1 is as it was made. | no |
| `dim` | number (0 to 100) | How much darker, in per cent. | no |
| `blur` | number (0 to 60) | In px. | no |
| `tint` | [Tint](#tint) | A colour over the picture. | no |

## BackgroundGradient

Two colours that go over into each other.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `from` | [FreeColor](README.md#freecolor) | The first colour. | yes |
| `to` | [FreeColor](README.md#freecolor) | The last colour. | yes |
| `angle` | number (0 to 360) | In degrees. 180 is downwards. | no |

## Tint

A colour over the picture.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `color` | [FreeColor](README.md#freecolor) | Which colour. | yes |
| `by` | number (0 to 100) | How strong, in per cent. | yes |

## AllCards

What holds for every card of the screen, unless the card says otherwise.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `opacity` | number (0 to 100) | How solid all cards are, in per cent, within what the theme allows. | no |

## Page

One page of a screen.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, keys and the rail call it. | yes |
| `title` | text | The name people see. | yes |
| `icon` | [AnyIcon](#anyicon) | Its icon in the rail. | no |
| `theme` | [ThemeChoice](#themechoice) | Another theme for this page. It also dresses the rail and the island. | no |
| `background` | [ScreenBackground](#screenbackground) | What lies behind the cards of this page. | no |
| `rail` | `true` or `false` | false: no item in the rail. A swipe, and next and back, still come to it. | no |
| `under` | [Id](README.md#id) | The page it belongs to, by its id. It then has no key among all pages in the rail, and the key of that page stays marked while this one is shown. A rail item with which: together has a key for it. One level only: no page is under one that is under another itself. | no |
| `badge` | [Condition](conditions-and-actions.md#condition) | A mark on its item in the rail while this holds. | no |
| `pinned` | `true` or `false` | false: the pinned layer isn't shown on this page. | no |
| `cards` | list of [Card](#card) | The widgets on it. | yes |
| `island` | `true` or `false` | false: no island on this page. | no |

## AnyIcon

An icon by name, a picture, or a few letters.

| Form | What it is |
| --- | --- |
| [IconName](README.md#iconname) | The icons that come with Sidegrid. |
| [Picture](README.md#picture) | A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png. |
| [Letters](#letters) | An object with `letters`. |

## Letters

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `letters` | text | One to three letters. | yes |

## Card

A widget on a page: where it lies, and what was chosen for it.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, alerts and the studio call it. Once on the whole screen. | yes |
| `widget` | [PartName](README.md#partname) | Which widget. | yes |
| `at` | list of whole number (0 to 96) | Column, row, columns, rows. The first column and row are 0. | yes |
| `connection` | text | Which of your connections it shows. Never in a package: the app asks. | no |
| `connections` | `all` or list of text | For a widget that can show several: which, or all. | no |
| `settings` | object | The widget's settings, where they differ from its defaults. | no |
| `layout` | [Id](README.md#id) | One of the widget's arrangements, instead of the one it would pick. | no |
| `title` | text | Another title. Empty for none. | no |
| `icon` | [AnyIcon](#anyicon) | Another icon. | no |
| `colors` | object of [FreeColor](README.md#freecolor), by name | Colours for this card, by role. | no |
| `surface` | `theme`, `plain` or `none` | theme as the theme draws it, plain without its lines and ornaments, none without a surface. | no |
| `opacity` | number (0 to 100) | How solid the card is, in per cent, within what the theme allows. | no |
| `look` | [CardLook](#cardlook) | How this card is shaped, and how its graphs and bars are drawn, where that differs from the theme. | no |
| `backdrop` | [CardBackdrop](#cardbackdrop) | The picture behind the card. Without picture it is about the widget's own. | no |
| `scale` | number (0.7 to 2) | Larger or smaller than the app would make it. Larger only as far as it has room: nothing goes for it, and no text gets smaller or is cut. What is drawn beside the text, such as a gauge or a bar, can get smaller. A card that is full stays as it is. | no |
| `values` | object of [ValueChange](elements.md#valuechange), by name | Changes to single values, by name. | no |
| `hide` | list of [Id](README.md#id) | Optional parts that aren't shown, by id. | no |
| `overflow` | `more`, `turn`, `scroll` or `cut` | For lists with more than there's room for. | no |
| `opens` | object of `true` or `false`, by name | The widget's own rules, by id: false switches one off. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does, instead of what the widget says. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |
| `swipe` | [Swipe](widget.md#swipe) | What a swipe across it does, instead of turning the display's page. | no |
| `effects` | `true` or `false` | false: no effects on this card. | no |
| `when` | [Condition](conditions-and-actions.md#condition) | Only shown on a display while this holds. It goes a few seconds after it holds no more. Left out: always. The studio always shows it. | no |
| `closes` | `true` or `false` | With when: while it isn't shown, the cards beside it take its place, where they are together as long as it is. Left out: its place stays empty. | no |
| `off` | `true` or `false` | Not shown, but kept. | no |
| `locked` | `true` or `false` | Can't be moved in the studio by accident. | no |

## CardLook

How this card is shaped, and how its graphs and bars are drawn. What is left out is as the theme has it. A widget that says itself how something is drawn goes before this. What a theme shows when something is wrong stays.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `graph` | `area`, `line`, `steps`, `bars`, `dots`, `hand` or `segments` | How graphs over time are drawn: a line, with or without what is under it (area, line), in steps, as columns (bars), as dots, as if drawn by hand, or as columns of short pieces (segments). The chart of a list, such as that of a forecast, keeps its lines. | no |
| `smooth` | `true` or `false` | Whether this card moves smoothly. Gauges, bars and rings whose value comes about every second, or every few seconds, then move evenly. The lines of graphs are curves. A graph over time shows the middle of the readings about each place, or the one that stands out, and slides on between two of them where the display lets things move. One in steps keeps those and slides. It does nothing to a graph over time that is drawn by hand or made of columns. What a card chooses counts for more than the display and the theme, and true also moves it when animation effects are off in Windows. | no |
| `bar` | `solid` or `cells` | How bars are drawn: solid is one piece, cells is many small blocks, the theme's own where it has some. | no |
| `thick` | number (0.3 to 2) | How thick bars are against the usual: 0.5 is half as thick. | no |
| `ringThick` | number (0.3 to 2) | How thick rings are against the usual: 0.5 is half as thick. Several inside each other get only as thick as leaves room in the middle. It does nothing to a gauge that the theme draws itself. | no |
| `corners` | number (0 to 60) or `pill` | How round its corners are, in px, or pill for as round as they can be. It does nothing in a theme that draws the corners itself: one with cut corners, corner pieces or a frame. | no |
| `pad` | number (0 to 48) | The room between its edge and what is on it, in px. A side on which the theme has more keeps as much more. A small card takes less, and round corners take what they need. | no |
| `edge` | number (0 to 12) | How wide the line round it is, in px. 0 for none. It does nothing in a theme that draws a frame. | no |
| `blur` | number (0 to 24) | How much what is behind it is blurred, in px. 0 for not at all, also where the theme does it. It is seen on a card that isn't solid, by its `opacity` or in its theme. A solid card has none, nor does one without a surface, or any on a display where blur is off. | no |
| `glow` | `none`, `soft` or `strong` | Light round the card, in its accent. | no |
| `graphGlow` | `none`, `soft` or `strong` | Light round the lines of its graphs, each in its own colour. Columns, dots and segments have none. | no |
| `numberGlow` | `none`, `soft` or `strong` | Light round its numbers and other large text, such as the time on a clock, in its accent, or in the colour of an alarm. It is weaker where the number could not be read on it. | no |

## CardBackdrop

The picture behind the card. Without picture it is about the widget's own.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `picture` | [Picture](README.md#picture) | A picture of your own, in place of the widget's. | no |
| `dim` | number (0 to 100) | How much of the picture the card covers, in per cent. 80 when left out. | no |
| `blur` | number (0 to 60) | In px. | no |
| `middle` | list of number (0 to 100) | The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out. | no |

## Rule

When a page is shown by itself. The first rule in the list that holds wins.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What the log and the studio call it. | yes |
| `when` | [Condition](conditions-and-actions.md#condition) | What has to hold. | yes |
| `page` | [Id](README.md#id) | The page to show. | yes |
| `for` | number (0 to 3600) | Seconds it has to hold first. 3 when left out. | no |
| `off` | `true` or `false` | Kept, but not used. | no |

## Pinned

Something that stays while the pages change: on an edge, or in place on the grid.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, alerts and the studio call it. Once on the whole screen. | yes |
| `widget` | [PartName](README.md#partname) | Which widget. | no |
| `connection` | text | Which of your connections it shows. Never in a package: the app asks. | no |
| `connections` | `all` or list of text | For a widget that can show several: which, or all. | no |
| `settings` | object | The widget's settings, where they differ from its defaults. | no |
| `layout` | [Id](README.md#id) | One of the widget's arrangements, instead of the one it would pick. | no |
| `title` | text | Another title. Empty for none. | no |
| `icon` | [AnyIcon](#anyicon) | Another icon. | no |
| `colors` | object of [FreeColor](README.md#freecolor), by name | Colours for this card, by role. | no |
| `surface` | `theme`, `plain` or `none` | theme as the theme draws it, plain without its lines and ornaments, none without a surface. | no |
| `opacity` | number (0 to 100) | How solid the card is, in per cent, within what the theme allows. | no |
| `look` | [CardLook](#cardlook) | How this card is shaped, and how its graphs and bars are drawn, where that differs from the theme. Not for a rail. | no |
| `backdrop` | [CardBackdrop](#cardbackdrop) | The picture behind the card. Without picture it is about the widget's own. | no |
| `scale` | number (0.7 to 2) | Larger or smaller than the app would make it. Larger only as far as it has room: nothing goes for it, and no text gets smaller or is cut. What is drawn beside the text, such as a gauge or a bar, can get smaller. A card that is full stays as it is. | no |
| `values` | object of [ValueChange](elements.md#valuechange), by name | Changes to single values, by name. | no |
| `hide` | list of [Id](README.md#id) | Optional parts that aren't shown, by id. | no |
| `overflow` | `more`, `turn`, `scroll` or `cut` | For lists with more than there's room for. | no |
| `opens` | object of `true` or `false`, by name | The widget's own rules, by id: false switches one off. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does, instead of what the widget says. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |
| `effects` | `true` or `false` | false: no effects on this card. | no |
| `off` | `true` or `false` | Not shown, but kept. | no |
| `locked` | `true` or `false` | Can't be moved in the studio by accident. | no |
| `rail` | list of [RailItem](#railitem) | Instead of a widget: the page rail. It runs along its edge, or in place along its longer side. | no |
| `style` | [RailStyle](#railstyle) | Only for a rail: how it and its keys are drawn, where that differs from the theme. | no |
| `name` | text | What the studio calls it. | no |
| `edge` | `left`, `right`, `top` or `bottom` | Which edge. Several on one edge lie beside each other, the first outermost. | no |
| `mode` | `room` or `float` | room (when left out) takes its place off the page, float lies over it. | no |
| `size` | number (16 to 800) | Across the edge, in px. | no |
| `inset` | number (0 to 96) | The space to the edge, in px. | no |
| `drawer` | `true` or `false` | With float: hidden until it's swiped in from its edge. | no |
| `at` | list of whole number (0 to 96) | Instead of an edge: a place on the grid, which it keeps on its pages. | no |
| `pages` | list of [Id](README.md#id) | Only on these pages. Left out: on all. | no |

## RailItem

One thing in the rail.

| Starts with | Form | What it is |
| --- | --- | --- |
| `pages` | [RailPages](#railpages) | An object with `pages`. |
| `space` | [RailSpace](#railspace) | An object with `space`. |
| `id` | [RailKey](#railkey) | An object with `id`, `title`, `icon` and `tap`. |
| `id` | [RailWidget](#railwidget) | An object with `id` and `widget`. |

## RailPages

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `pages` | `true` | All pages, in their own order. A new page gets its item by itself. | yes |
| `which` | `all` or `together` | all (when left out) are the pages that are under no other. together are those that belong to the page that is shown: the page they are under, and all under it. Where none belongs to it there are no keys, and a rail with nothing else on it isn't there on that page and takes no room. | no |
| `labels` | `true` or `false` | Shows their names. | no |
| `shape` | `as-is`, `rounded` or `circle` | Of the icon. | no |
| `plate` | `none`, `card` or `contrast` | What lies behind the icon. | no |

## RailSpace

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `space` | `true` | Pushes what follows to the other end. | yes |

## RailKey

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What the studio calls it. | yes |
| `title` | text | The text on the key. | yes |
| `icon` | [AnyIcon](#anyicon) | The icon on it. | yes |
| `labels` | `true` or `false` | Shows its name. | no |
| `tint` | `true` or `false` | Drawn in the theme's colour. | no |
| `half` | `true` or `false` | Half as wide. Two that follow each other stand side by side, and one alone is in the middle. Where half a rail is less than 40 px of the display, they stand under each other. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does. | yes |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |
| `badge` | [Condition](conditions-and-actions.md#condition) | A mark on it while this holds. | no |
| `shape` | `as-is`, `rounded` or `circle` | Of the icon. | no |
| `plate` | `none`, `card` or `contrast` | What lies behind the icon. | no |

## RailWidget

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What rules, alerts and the studio call this card. | yes |
| `widget` | [PartName](README.md#partname) | Which widget. | yes |
| `connection` | text | Which of your connections it shows. Never in a package: the app asks. | no |
| `connections` | `all` or list of text | For a widget that can show several: which, or all. | no |
| `settings` | object | The widget's settings, where they differ from its defaults. | no |
| `layout` | [Id](README.md#id) | One of the widget's arrangements, instead of the one it would pick. | no |
| `hide` | list of [Id](README.md#id) | Optional parts that aren't shown, by id. | no |
| `values` | object of [ValueChange](elements.md#valuechange), by name | Changes to single values, by name. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a touch does, instead of what the widget says. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What holding a finger on it does. | no |
| `colors` | object of [FreeColor](README.md#freecolor), by name | Colours for this card, by role. | no |

## RailStyle

How a rail and its keys are drawn. What is left out is as the theme has it, and the colours are always the theme's.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `icons` | `S`, `M` or `L` | How large the icons are. With S the keys are shorter too. | no |
| `names` | `S`, `M` or `L` | How large the names on the keys are, where they are shown. | no |
| `current` | `filled`, `outlined`, `line` or `color` | How the key of the page that is shown is marked: filled in the accent, outlined with it, with a line at its side, or only by the colour of its icon and name. | no |
| `gap` | `close`, `usual` or `wide` | The space between the keys. | no |
| `stand` | `start`, `middle`, `end` or `spread` | Where the keys stand when there is more room than they need. It does nothing on a rail with a space in it, which takes that room. | no |
| `corners` | number (0 to 60) or `pill` | How round the corners of the rail are, in px, or pill for as round as they can be. It does nothing in a theme that draws the corners itself, such as cut ones. | no |
| `keyCorners` | number (0 to 60) or `pill` | The same for its keys. | no |

## Island

The Dynamic Island of a screen: a small sign that opens when something happens. It lies over the page unless you reserve room.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `off` | `true` or `false` | Whether it is off. Left out: false. | no |
| `idle` | `line` or `hidden` or list of `time`, `date`, `values` or `next` | What it shows when nothing happens: line (a line), hidden (nothing at all until something happens), or a list of what to show. Left out: [time]. | no |
| `values` | list of [IslandValue](#islandvalue) | With values: which. Left out: none. | no |
| `every` | number (0 to 60) | With values: seconds until the next of them is shown. 0 or left out: all side by side. | no |
| `edge` | `top`, `bottom`, `left` or `right` | Which edge it sits on. Left out: top. | no |
| `shape` | `pill` or `notch` | notch sits on the edge, pill floats. Left out: pill. | no |
| `inset` | number (0 to 64) | The space to the edge, in px, for a pill. Left out: 8. | no |
| `size` | `S`, `M` or `L` | How big it is. Left out: M. | no |
| `scale` | number (0.8 to 1.5) | Finer than size. Left out: 1. | no |
| `reserve` | `true` or `false` | Makes room for it, so nothing lies under it. Left out: false. | no |
| `colors` | `theme` or `black` or [IslandColors](#islandcolors) | As the theme has it, black, or your own. Left out: theme. | no |
| `opacity` | number (30 to 100) | In per cent. Below 100 what's behind it is blurred. Left out: 100. | no |
| `line` | `none`, `thin` or `glow` | The line round it. Left out: none. | no |
| `shadow` | `true` or `false` | Whether it casts a shadow. Left out: true. | no |
| `font` | text | A font of your own. Left out: the theme's. | no |
| `weight` | number (100 to 900) | How heavy the letters are. Left out: 600. | no |
| `showSeconds` | `true` or `false` | Seconds in the clock. Left out: as everywhere else. | no |
| `clock` | `12` or `24` | The hours of its clock. Left out: as everywhere else. | no |
| `motion` | `lively`, `smooth` or `none` | How it moves. Left out: lively. | no |
| `group` | `true` or `false` | Notices of one kind become one, with a number. Left out: false. | no |
| `close` | number (0 to 600) | Seconds an alert that waits for somebody keeps it open. Then it's a mark. 0 or left out: until a touch. | no |
| `rules` | list of [IslandRule](#islandrule) | When it shows something by itself, the first that holds first: music, a game, a timer, an agent that waits. Left out: none. | no |

## IslandValue

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `value` | [ValueName](README.md#valuename) | Which value. | yes |
| `label` | text | Left out: the value's own name. | no |
| `icon` | [AnyIcon](#anyicon) | Left out: the value's own. | no |
| `levels` | [Levels](values.md#levels) | Left out: the value's own. | no |

## IslandColors

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `back` | [FreeColor](README.md#freecolor) | What it is filled with. | yes |
| `text` | [FreeColor](README.md#freecolor) | What is written on it. | yes |

## IslandRule

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What the log and the studio call it. | yes |
| `title` | text | The name people see. | yes |
| `when` | [Condition](conditions-and-actions.md#condition) | What has to hold. | yes |
| `for` | number (0 to 3600) | Seconds it has to hold first. Left out: 0. | no |
| `seconds` | number (1 to 600) | How long it shows, then it's gone, also when it still holds. Needed with "changes", which is true for a moment only. | no |
| `show` | [Template](README.md#template) | What it says. | yes |
| `icon` | [AnyIcon](#anyicon) | Left out: none. | no |
| `open` | [Element](elements.md#element) | What it looks like when it's open. Left out: it does not open. | no |
| `tap` | [Actions](conditions-and-actions.md#actions) | What a tap does. Left out: nothing. | no |
| `hold` | [Actions](conditions-and-actions.md#actions) | What a hold does. Left out: nothing. | no |
| `off` | `true` or `false` | Whether it is off. Left out: false. | no |

## NoticeFilter

Instead of when: a Windows notification.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `apps` | list of text | Only from these programs. Left out: all that are allowed. | no |
| `without` | list of text | Never from these. Left out: none are left out. | no |
| `has` | text | The title or the text contains this. Left out: any. | no |

## AlertPage

The page the displays go to when it comes. Left out: the displays stay where they are.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `page` | [Id](README.md#id) | The page to open. | yes |
| `screen` | [PartName](README.md#partname) | Another screen, shown on the display for this. Left out: the page of the screen a display shows, where that has one. | no |
| `back` | `true` or `false` | Goes back to where the display was once the alert is over or somebody has seen it. | no |
