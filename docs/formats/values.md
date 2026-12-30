<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Values

A value is one thing that is known, such as the load of the processor; a plugin or Sidegrid itself brings it and a widget shows it.

## An example

A source with two values and a command.

```json
{
  "format": 1,
  "title": "Music",
  "values": {
    "media.title": { "label": "Track title", "type": "text" },
    "media.position": {
      "label": "Playback position",
      "unit": "s",
      "min": 0,
      "max": "media.length",
      "format": "time"
    }
  },
  "commands": {
    "media.seek": {
      "title": "Seek to position",
      "with": { "value": { "type": "number", "required": true } }
    }
  }
}
```

From `builtin/sources/media/source.json`, cut down.

## Reading a value by name

A widget reads a value by its name. Where the name starts says where the value comes from:

| Name | Is |
| --- | --- |
| `cpu.load`, `now` | A value of Sidegrid's own, from the list at the end of this page |
| `this.cpu` | A value of the plugin in the widget's own package, from the connection the card was given. A widget with a `source` reads that source's values this way too |
| `set.hot` | A setting of the widget, by its id |
| `set.game.auto` | For a choice with an Auto that is a row of a list: whether it is on Auto now, also because the chosen row is gone |
| `set.at.ago` | For a setting that is a date and a time: the seconds since then, below 0 as long as it is still to come |
| `my.open` | The widget's own memory, from `my` in widget.json |
| `item.name` | A field of the item being drawn, inside `repeat` and `table` |
| `this.drives.disk-1.temp` | One field of one item of a list, by the item's key |
| `this.games.{set.league}` | A name with a part filled in from another value |

In a text, a value stands in braces: `"{this.name}"`. After a colon comes how it is written, with one of the words of [ValueFormat](README.md#valueformat) such as `{item.at:ago}` or `{cpu.temp:1}`; `{set.value:label}` is the name people see for a value or for the option that is chosen, `{this.drives:count}` is how many items a list has, and `{media.position:left}` is what a number still has to its top. A time with `:seconds` always has its seconds, and one with `:clock` never. A name in braces is only read in a text; an element that shows a value takes the bare name.

Back to [the index](README.md).

## Value

What is known about a value before it has been read: its type, unit, scale and name.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `label` | text | The name people see when they choose a value. | no |
| `short` | text | A shorter name for tight places, such as CPU for the processor's load: alerts show it, including on the island. If omitted, the label is used. Fields of a list don't need one: alerts show the name of the row. | no |
| `icon` | [IconName](README.md#iconname) | The icon of what it is about, for an alert that says it. Left out: none, or the one of its unit. | no |
| `type` | `number`, `text`, `word`, `bool`, `time`, `list`, `series`, `picture`, `video`, `color`, `meter` or `id` | Left out, it's a number. time is milliseconds since 1970. Default: `number`. | no |
| `unit` | [Unit](README.md#unit) | What the number is in. | no |
| `network` | `true` or `false` | A speed over a network, in B/s. It's written in bits a second when the user has chosen that. Left out: false. | no |
| `min` | number, `auto` or [ValueName](README.md#valuename) | The lowest it can be. | no |
| `max` | number, `auto` or [ValueName](README.md#valuename) | The highest it can be. A gauge or a bar needs one. | no |
| `step` | number (at least 0.001) or [ValueName](README.md#valuename) | What it goes in, in its own unit, such as 0.5 for a thermostat that goes in half degrees: a number, or the name of a value. What moves it, such as a fader, goes in these steps, counted from its lowest, and reaches its highest too. A value between two steps is shown as it is. Left out, or when that value isn't above 0: as finely as it is written. | no |
| `levels` | [Levels](#levels) | When it is worth a colour. | no |
| `format` | [ValueFormat](README.md#valueformat) | How it is written. | no |
| `states` | object of [StateWord](README.md#stateword), by name | What each word means. | no |
| `map` | object of text, by name | What people read for each word. | no |
| `history` | `true` or `false` | Keeps its readings, for graphs and for @min, @mean and @max. On a field of a list it keeps them for each item, by the item's key, such as gpus.\<key>.load. | no |
| `together` | `sum`, `max`, `min` or `mean` | How it's joined when a widget shows several connections. | no |
| `private` | `true` or `false` | Asks before a widget from a package may show it. For notifications, appointments and agents. | no |
| `key` | [Id](README.md#id) | For a list: the field that names an item. It stays the same for the same item, as its readings are kept by it. | no |
| `fields` | object of [Value](#value), by name | For a list: what each item has. | no |

## Levels

When a number is worth a colour. A name shared by the whole app (load, temp, drive-temp, full), or the numbers each level starts at, in the value's own unit. Without any of them it never has a colour.

It is one of:

- `load`, `temp`, `drive-temp` or `full`
- an object, with the fields below

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `lit` | number | Worth a look. | no |
| `warning` | number | Not good. | no |
| `danger` | number | Wrong. | no |
| `low` | `true` | Low is what's bad: each level starts at its number and goes down. | no |

## Source

source.json: the values and commands of something Sidegrid itself reads. The same shape a plugin uses.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `title` | text | The name people see. | yes |
| `about` | text | What it brings. | no |
| `keep` | number (1 to 604800) | Seconds until a reading of this source is too old to show, and its values are empty. Left out: a reading never gets old. | no |
| `values` | object of [Value](#value), by name | Every value, by name. | no |
| `commands` | object of [Command](#command), by name | Every command, by name. | no |
| `places` | [Places](#places) | For a source that can be read for several places, such as the weather. weather.temp is the first place's, weather.\<place>.temp another's, and a widget with this source reads its card's place as this.temp. | no |
| `connection` | [SourceConnection](#sourceconnection) | For a source that has to be told where something is, or how to get in, such as OBS. | no |

## Command

Something a plugin or Sidegrid can do.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `title` | text | What it does, as on a key. | yes |
| `about` | text | A sentence more. | no |
| `with` | object of [CommandParameter](plugin.md#commandparameter), by name | What it needs to know. | no |
| `confirm` | `hold` or `twice` | Has to be held, or touched twice. A widget can't leave that out. | no |
| `ask` | text | With confirm twice: what is said after the first touch, instead of Tap again to confirm. A name from with in braces is what this touch gives, as in Stop {scene}? · {reason}. Of parts with · between them, one that comes out empty is left out. | no |
| `tells` | text | What is said once it is done, when that is less than it seems, such as Clip started. | no |

## Places

For a source that can be read for several places, such as the weather. weather.temp is the first place's, weather.\<place>.temp another's, and a widget with this source reads its card's place as this.temp.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `title` | text | What one is called, such as Place or Computer. | yes |
| `fields` | list of [ConnectionField](plugin.md#connectionfield) | What the user fills in for each. | yes |

## SourceConnection

For a source that has to be told where something is, or how to get in, such as OBS.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `title` | text | What it is, such as OBS. | yes |
| `about` | text | A sentence more. | no |
| `address` | `yours` or `link` | yours: the user types where it is. link: a private link, which is a key itself. It is kept sealed, and only its host is shown. | no |
| `signIn` | `code`, `browser`, `account` or `program` | It is signed in to on the service's own page, and only Sidegrid's own sources have this. code: a code is typed in there. browser: its page sends the browser back. account: the page only says who the user is, and the field account can be filled in instead. program: a program on this PC asks the user, and there is no page. | no |
| `example` | text | What an address looks like. | no |
| `default` | a web address starting with `http://` or `https://` | The address that is filled in already. | no |
| `one` | `true` or `false` | There is never more than one. | no |
| `decks` | `true` or `false` | It has virtual decks, which are added one by one, and Sidegrid makes the key for them itself. Only Sidegrid's own source has this. | no |
| `fields` | list of [ConnectionField](plugin.md#connectionfield) | What else the user fills in. | no |
| `setup` | list of text | How to get the key or turn it on, step by step. | no |
| `copy` | text | A text that has to be filled in at the service, exactly as it is. It is shown after the steps, with a button that copies it. | no |

## The values Sidegrid brings

These are the values of Sidegrid's own sources. A widget reads them by name.

### Coding agents

Claude Code and Codex sessions, usage limits and tokens.

| Name | What it is | Takes |
| --- | --- | --- |
| `agents.sessions` | Coding agents | list of items with id, name, agent, model, state, tool, since, context, cost |
| `agents.limits` | Agent limits | list of items with id, agent, name, used, left, resets, runs-out, as-of |
| `agents.claude.limits` | Claude limits | list of items with name, used, left, resets, runs-out, as-of |
| `agents.claude.today` | Claude tokens today | number |
| `agents.claude.today-in` | Claude tokens today, read | number |
| `agents.claude.today-out` | Claude tokens today, written | number |
| `agents.claude.today-cache` | Claude tokens today, from the cache | number |
| `agents.claude.week` | Claude tokens this week | number |
| `agents.claude.days` | Claude tokens by day | list of items with day, tokens |
| `agents.claude.models` | Claude tokens by model | list of items with name, tokens, share |
| `agents.claude.projects` | Claude tokens by project | list of items with name, tokens, share |
| `agents.codex.limits` | Codex limits | list of items with name, used, left, resets, runs-out, as-of |
| `agents.codex.today` | Codex tokens today | number |
| `agents.codex.today-in` | Codex tokens today, read | number |
| `agents.codex.today-out` | Codex tokens today, written | number |
| `agents.codex.today-cache` | Codex tokens today, from the cache | number |
| `agents.codex.week` | Codex tokens this week | number |
| `agents.codex.days` | Codex tokens by day | list of items with day, tokens |
| `agents.codex.models` | Codex tokens by model | list of items with name, tokens, share |
| `agents.codex.projects` | Codex tokens by project | list of items with name, tokens, share |
| `agents.waiting` | Agents waiting for an answer | number |
| `agents.done` | Last completed coding agent | text |

### Alerts

Alerts and Windows notifications on this PC.

| Name | What it is | Takes |
| --- | --- | --- |
| `alerts` | Alerts | list of items with id, name, text, state, since, to, shown |
| `alerts.history` | Alert history | list of items with id, name, text, state, since, ended |

### This display

Display status and available controls.

| Name | What it is | Takes |
| --- | --- | --- |
| `screen.page` | Current page | id |
| `screen.locked` | Page lock | bool |
| `screen.muted` | Alerts muted | bool |
| `screen.paused` | Rules paused after touch | bool |
| `screen.saved` | Screen last saved | time |
| `countdown.next` | Next countdown on the screen | text |
| `countdown.next.at` | Next countdown finishes at | time |
| `countdown.over` | Countdown just finished | text |
| `source.back` | Last reconnected source | text |
| `source.returns` | Source reconnections | number |
| `screen.brightness` | Display brightness | number, % |

| Command | What it does | Needs |
| --- | --- | --- |
| `screen.lock` | Lock or unlock the page | on (bool) |
| `screen.next` | Next page | nothing |
| `screen.back` | Previous page | nothing |
| `screen.brightness` | Set the brightness | value (number) |
| `screen.island` | Show or hide the island | on (bool) |
| `screen.mute` | Mute or unmute alerts | minutes (number), on (bool) |

### Sound

Volume and sound levels for outputs, microphones and apps.

| Name | What it is | Takes |
| --- | --- | --- |
| `audio.spectrum` | Active output spectrum | series |
| `audio.pitch.*` | Output spectrum by ID | series |
| `audio.microphone.*` | Microphone spectrum in 32 bands, up to 20 times per second | series |
| `audio.soloed` | Solo audio source ID | id |
| `audio.silenced` | Sources muted by solo | number |
| `audio.id` | Active output list entry | id |
| `audio.device` | Output in use | text |
| `audio.input.id` | Active microphone list entry | id |
| `audio.input.name` | Microphone in use | text |
| `audio.input.calls.id` | List entry of the microphone for calls | id |
| `audio.input.calls.name` | Microphone for calls | text |
| `audio.outputs` | Sound outputs | list of items with id, name, kind, level, icon, muted, state |
| `audio.inputs` | Microphones | list of items with id, name, kind, level, icon, muted, state |
| `audio.apps` | Apps with sound | list of items with id, name, kind, level, icon, muted, state |
| `audio.channels` | All volume controls | list of items with id, name, kind, level, icon, muted, state |
| `audio.devices` | Sound levels | list of items with id, name, kind, meter, peak, rms, level |

| Command | What it does | Needs |
| --- | --- | --- |
| `audio.level` | Set a volume | channel (text), value (number) |
| `audio.mute` | Mute or unmute | channel (text), on (bool) |
| `audio.solo` | Mute everything else | channel (text), on (bool) |
| `audio.solo-all` | Mute all other apps and every microphone | channel (text), on (bool) |
| `audio.use` | Use this output or microphone | channel (text) |
| `audio.settings` | Open Windows sound settings | nothing |

### Batteries

Device battery levels from the Rust Panel Battery plugin.

| Name | What it is | Takes |
| --- | --- | --- |
| `batteries` | Batteries | list of items with name, kind, icon, note, state, level |

### Appointments

Today's calendar events.

| Name | What it is | Takes |
| --- | --- | --- |
| `calendar.events` | Appointments | list of items with id, title, place, start, end, day, last, allday, state |
| `calendar.next` | Next appointment | text |
| `calendar.next.at` | Time of the next appointment | time |
| `calendar.next.near` | Next appointment progress | number, % |
| `calendar.month.*.days` | Days in month (current or YYYY-MM) | list of items with id, n, at, state, events, this-week |
| `calendar.month.*.at` | Calendar month (current or YYYY-MM) | time |
| `calendar.month.*.before` | Previous month | id |
| `calendar.month.*.after` | Next month | id |

### Chat

Live stream chat messages.

| Name | What it is | Takes |
| --- | --- | --- |
| `chat` | Chat messages | list of items with id, service, name, badge, mention, text, tint, at |
| `chat.channel` | Chat channel | text |
| `chat.viewers` | Total stream viewers | number |

### Clock

Current time, calendar and progress through the minute, day, week and year.

| Name | What it is | Takes |
| --- | --- | --- |
| `now` | The time | time |
| `clock.minute` | Minute progress | number, % |
| `clock.day` | Day progress | number, % |
| `clock.week` | Week progress | number, % |
| `clock.year` | Year progress | number, % |
| `calendar.days` | Days of this month | list of items with id, n, state, this-week |
| `calendar.weekdays` | Weekday letters | list of items with id, name, at, state |
| `calendar.date` | Today | time |
| `calendar.month` | Month and year | text |
| `calendar.week` | Week number | number |

### Stream Deck

Virtual Stream Deck keys you can use on a Sidegrid screen.

| Name | What it is | Takes |
| --- | --- | --- |
| `deck.connected` | A Stream Deck is ready | bool |
| `deck.decks` | Stream Decks | list of items with id, name, columns, rows, state |
| `deck.*.name` | Stream Deck name | text |
| `deck.*.columns` | Stream Deck columns | number |
| `deck.*.page` | Stream Deck page | number |
| `deck.*.pages` | Stream Deck pages | number |
| `deck.*.keys` | Stream Deck keys | list of items with id, title, picture |

| Command | What it does | Needs |
| --- | --- | --- |
| `deck.press` | Press a key | deck (text), key (text) |
| `deck.page` | Show another page of a deck | deck (text), to (text) |

### Discord

Who is in your call and who talks, with mute, deafen and leave, and the voice channels you choose.

| Name | What it is | Takes |
| --- | --- | --- |
| `discord.in-call` | In a Discord call | bool |
| `discord.muted` | Muted in Discord | bool |
| `discord.deafened` | Deafened in Discord | bool |
| `discord.channel` | Discord channel | text |
| `discord.server` | Discord server | text |
| `discord.count` | People in the Discord call | number |
| `discord.hidden` | Discord names are hidden | bool |
| `discord.people` | People in the Discord call | list of items with id, name, talks, muted, deafened, me |
| `discord.channels` | Discord voice channels | list of items with id, name |
| `discord.unlisted` | What is missing in the list of Discord channels | text |
| `discord.room.*.name` | Name of a Discord channel | text |
| `discord.room.*.server` | Server of a Discord channel | text |
| `discord.room.*.count` | People in a Discord channel | number |
| `discord.room.*.here` | You are in this Discord channel | bool |
| `discord.room.*.people` | Who is in a Discord channel | list of items with id, name, muted, deafened, me |

| Command | What it does | Needs |
| --- | --- | --- |
| `discord.mute` | Mute or unmute yourself in Discord | on (bool) |
| `discord.deafen` | Deafen or undeafen yourself in Discord | on (bool) |
| `discord.leave` | Leave the Discord call | nothing |
| `discord.join` | Join a Discord voice channel | channel (text) |
| `discord.move` | Go to another Discord voice channel | channel (text) |

### Energy used

Energy and cost today, yesterday and this month, counted from the power readings.

| Name | What it is | Takes |
| --- | --- | --- |
| `energy.today` | Energy used today | number, Wh |
| `energy.today.cost` | Energy cost today | number |
| `energy.today.time` | Time measured today | number, s |
| `energy.yesterday` | Energy used yesterday | number, Wh |
| `energy.yesterday.cost` | Energy cost yesterday | number |
| `energy.yesterday.time` | Time measured yesterday | number, s |
| `energy.month` | Energy used this month | number, Wh |
| `energy.month.cost` | Energy cost this month | number |
| `energy.month.time` | Time measured this month | number, s |
| `energy.of` | What the energy is measured by | word: cpu, gpu, parts, whole, mixed |
| `energy.month.of` | What the energy this month is measured by | word: cpu, gpu, parts, whole, mixed |
| `energy.currency` | Currency of the energy cost | text |

### Game

Current frame rate, frame times and performance limits.

| Name | What it is | Takes |
| --- | --- | --- |
| `game.running` | A game is running | bool |
| `game.name` | Game being played | text |
| `game.since` | Playing since | time |
| `game.fps` | Frame rate | number, fps |
| `game.fps.mean` | Average frame rate this game | number, fps |
| `game.fps.min` | Minimum frame rate this game | number, fps |
| `game.fps.max` | Maximum frame rate this game | number, fps |
| `game.low` | Frame rate, 1 % low | number, fps |
| `game.worst` | Frame rate, 0.1 % low | number, fps |
| `game.frametime` | Frame time | number, ms |
| `game.latency` | Frame display latency | number, ms |
| `game.api` | Graphics interface of the game | text |
| `game.resolution` | Resolution of the game | text |
| `game.limit` | Game performance limit | word: cpu, gpu, memory, heat, power, none |
| `game.why` | Cause of slowdown | text |
| `game.every` | Per-frame data available | bool |
| `game.frames` | Every frame of the last 10 seconds | series, ms |
| `game.spread` | Frame times, sorted | list of items with from, share, state |
| `game.spread.10s` | Frame times of the last 10 seconds, sorted | list of items with from, share, state |
| `game.spread.1m` | Frame times of the last minute, sorted | list of items with from, share, state |
| `game.spread.5m` | Frame times of the last 5 minutes, sorted | list of items with from, share, state |

### Games

Games installed on this PC from Steam, Epic and Xbox, and those you add. Read from files on this PC. Nothing is sent.

| Name | What it is | Takes |
| --- | --- | --- |
| `games` | Games on this PC | list of items with id, name, shop, cover, wide, color, played, time, size, running |
| `games.last` | Last played game | id |
| `games.pick` | Last played game, or the first by name if unknown | id |
| `games.shops` | Stores with games on this PC | list of items with id, name, count |

| Command | What it does | Needs |
| --- | --- | --- |
| `games.start` | Start a game | game (text) |

### Heart rate

Heart rate from a Bluetooth strap or watch, through Rust Panel's Heart rate plugin. Sidegrid keeps no history of it.

| Name | What it is | Takes |
| --- | --- | --- |
| `heart.rate` | Heart rate | number, bpm |
| `heart.lowest` | Lowest heart rate since connecting | number, bpm |
| `heart.average` | Average heart rate since connecting | number, bpm |
| `heart.highest` | Highest heart rate since connecting | number, bpm |
| `heart.connected` | Heart rate device connected | bool |

### Connection health

Whether the network, the router, the provider or the internet is in trouble. While it is shown, Sidegrid pings your router and Cloudflare (1.1.1.1 and 1.0.0.1).

| Name | What it is | Takes |
| --- | --- | --- |
| `internet.state` | Where the connection has trouble | word: waiting, ok, link, unsure, router-gone, router-losing, router-slow, provider-gone, provider-losing, provider-slow, internet-gone, internet-losing, internet-slow, ipv6, vpn-ok, vpn-gone, vpn-losing, vpn-slow |
| `internet.ms` | Response time of the internet | number, ms |
| `internet.lost` | Data lost on the way to the internet | number, % |
| `internet.parts` | Parts of the connection | list of items with id, name, state, ms, lost |

### Music

Track and playback status from the active media app.

| Name | What it is | Takes |
| --- | --- | --- |
| `media.title` | Track title | text |
| `media.artist` | Artist | text |
| `media.album` | Album | text |
| `media.app` | Music app | text |
| `media.cover` | Cover | picture |
| `media.tint` | Cover colour | color |
| `media.playing` | Music is playing | bool |
| `media.length` | Track length | number, s |
| `media.position` | Playback position | number, s |

| Command | What it does | Needs |
| --- | --- | --- |
| `media.play` | Play or pause | on (bool) |
| `media.next` | Next track | nothing |
| `media.back` | Previous track | nothing |
| `media.seek` | Seek to position | value (number) |

### Meld Studio

Meld Studio stream status, scenes and microphone controls.

| Name | What it is | Takes |
| --- | --- | --- |
| `meld.connected` | Meld Studio is running | bool |
| `meld.streaming` | Streaming | bool |
| `meld.recording` | Recording | bool |
| `meld.state` | On air | word: live, recording, off |
| `meld.since` | On air since | time |
| `meld.recording-since` | Recording since | time |
| `meld.muted` | Microphone muted in Meld Studio | bool |
| `meld.level` | Microphone volume in Meld Studio | number, % |
| `meld.scenes` | Scenes | list of items with id, name, state |

| Command | What it does | Needs |
| --- | --- | --- |
| `meld.scene` | Show a scene | scene (text) |
| `meld.mic` | Mute the microphone in Meld Studio | on (bool) |
| `meld.replay` | Save a clip | nothing |
| `meld.screenshot` | Take a screenshot | nothing |
| `meld.record` | Start or stop recording | on (bool) |
| `meld.stream` | Start or stop the stream | on (bool) |

### Monitors

How the monitors of this PC are arranged. Only a scene can change it.

| Command | What it does | Needs |
| --- | --- | --- |
| `monitors.arrange` | Arrange the monitors | arrangement (text) |

### News headlines

The latest headlines from the news sites you choose.

| Name | What it is | Takes |
| --- | --- | --- |
| `news.list` | Headlines | list of items with id, feed, source, title, text, at, again |
| `news.feeds` | News feeds | list of items with id, name |

### OBS

OBS Studio stream status, scenes and bitrate.

| Name | What it is | Takes |
| --- | --- | --- |
| `obs.connected` | OBS is running | bool |
| `obs.streaming` | Streaming | bool |
| `obs.recording` | Recording | bool |
| `obs.state` | On air | word: live, recording, off |
| `obs.since` | On air since | time |
| `obs.recording-since` | Recording since | time |
| `obs.bitrate` | Stream bitrate | number, bit/s |
| `obs.fps` | Stream frame rate | number, fps |
| `obs.dropped` | Dropped frames | number, % |
| `obs.muted` | Microphone muted in OBS | bool |
| `obs.paused` | Recording paused | bool |
| `obs.buffer` | Replay buffer running | bool |
| `obs.level` | Microphone level in OBS | number, % |
| `obs.scenes` | Scenes | list of items with id, name, state |

| Command | What it does | Needs |
| --- | --- | --- |
| `obs.scene` | Show a scene | scene (text) |
| `obs.mic` | Mute the microphone in OBS | on (bool) |
| `obs.replay` | Save the replay | nothing |
| `obs.record` | Start or stop recording | on (bool) |
| `obs.pause` | Pause or resume recording | on (bool) |
| `obs.stream` | Start or stop the stream | on (bool) |

### On air

Uses the live app first, then the recording app, then the connected app (OBS or Meld Studio).

| Name | What it is | Takes |
| --- | --- | --- |
| `onair.auto.program` | Program | word: obs, meld |
| `onair.auto.connected` | Is running | bool |
| `onair.auto.streaming` | Streaming | bool |
| `onair.auto.recording` | Recording | bool |
| `onair.auto.state` | On air | word: live, recording, off |
| `onair.auto.since` | On air since | time |
| `onair.auto.recording-since` | Recording since | time |
| `onair.auto.bitrate` | Stream bitrate | number, bit/s |
| `onair.auto.fps` | Stream frame rate | number, fps |
| `onair.auto.dropped` | Dropped frames | number, % |
| `onair.auto.muted` | Microphone muted | bool |
| `onair.auto.paused` | Recording paused | bool |
| `onair.auto.buffer` | Replay buffer running | bool |
| `onair.auto.level` | Microphone level | number, % |
| `onair.auto.scenes` | Scenes | list of items with id, name, state |

Each is there as `onair.obs.…` and `onair.meld.…` too, for one of the two.

| Command | What it does | Needs |
| --- | --- | --- |
| `onair.scene` | Show a scene | program (text), scene (text) |
| `onair.mic` | Mute the microphone | program (text), on (bool) |
| `onair.replay` | Save the replay | program (text) |
| `onair.record` | Start or stop recording | program (text), on (bool) |
| `onair.pause` | Pause or resume recording | program (text), on (bool) |
| `onair.stream` | Start or stop the stream | program (text), on (bool) |

### PC lights

The lights and profiles of OpenRGB.

| Name | What it is | Takes |
| --- | --- | --- |
| `openrgb.connected` | OpenRGB is connected | bool |
| `openrgb.main` | All lights together, as in the list | id |
| `openrgb.devices` | Lights | list of items with id, name, kind, lights, color, brightness, state, saves, changed |
| `openrgb.profiles` | Profiles of OpenRGB | list of items with id, name |

| Command | What it does | Needs |
| --- | --- | --- |
| `openrgb.profile` | Load a profile of OpenRGB | profile (text) |
| `openrgb.color` | Set lights to a color | color (text), device (text) |
| `openrgb.brightness` | Set the brightness of lights | value (number), device (text) |
| `openrgb.off` | Turn lights off | device (text) |
| `openrgb.back` | Give lights back | device (text) |

### This PC

What the sensors of this PC say: processor, graphics card, memory, drives, network, fans, power and programs.

| Name | What it is | Takes |
| --- | --- | --- |
| `pc.name` | This PC | text |
| `pc.uptime` | Uptime | number, s |
| `cpu.id` | Active processor list entry | id |
| `cpu.name` | Processor | text |
| `cpu.load` | Processor load | number, % |
| `cpu.temp` | Processor temperature | number, °C |
| `cpu.power` | Processor power | number, W |
| `cpu.clock` | Processor speed | number, Hz |
| `cpu.peak` | Busiest core | number, % |
| `cpu.cores` | Processor cores | list of items with id, load, clock, power, voltage |
| `cpu.*.cores` | Cores of one processor | list of items with id, load, clock, power, voltage |
| `cpus` | Processors | list of items with id, name, load, temp, power, clock, peak |
| `gpu.id` | Active graphics card list entry | id |
| `gpu.name` | Graphics card | text |
| `gpu.load` | Graphics card load | number, % |
| `gpu.temp` | Graphics card temperature | number, °C |
| `gpu.hotspot` | Graphics card hot spot | number, °C |
| `gpu.memtemp` | Graphics memory temperature | number, °C |
| `gpu.power` | Graphics card power | number, W |
| `gpu.power.limit` | Graphics card power limit | number, W |
| `gpu.power.share` | GPU power limit usage | number, % |
| `gpu.clock` | Graphics card speed | number, Hz |
| `gpu.memclock` | Graphics memory speed | number, Hz |
| `gpu.fan` | Graphics card fan | number, rpm |
| `gpu.fan.duty` | GPU fan speed | number, % |
| `gpu.vram` | Graphics memory used | number, iB |
| `gpu.vram.total` | Graphics memory | number, iB |
| `gpu.vram.load` | Graphics memory load | number, % |
| `gpu.vram.free` | Graphics memory free | number, iB |
| `gpu.bus.to` | Data to the graphics card (PCIe) | number, B/s |
| `gpu.bus.from` | Data from the graphics card (PCIe) | number, B/s |
| `gpu.engine.3d` | Graphics card load, 3D | number, % |
| `gpu.engine.copy` | Graphics card load, copy | number, % |
| `gpu.engine.compute` | Graphics card load, compute | number, % |
| `gpu.engine.decode` | Graphics card load, video decoding | number, % |
| `gpu.engine.encode` | Graphics card load, video encoding | number, % |
| `gpus` | Graphics cards | list of items with id, name, load, temp, hotspot, memtemp, power, power-limit, power-share, clock, memclock, fan, fan-duty, vram, vram-total, vram-load, vram-free, bus-to, bus-from, engine-3d, engine-copy, engine-compute, engine-decode, engine-encode |
| `mem.load` | Memory load | number, % |
| `mem.used` | Memory used | number, iB |
| `mem.free` | Memory free | number, iB |
| `mem.total` | Memory | number, iB |
| `page.load` | Page file load | number, % |
| `page.used` | Page file used | number, iB |
| `page.total` | Page file | number, iB |
| `net.id` | Active network adapter list entry | id |
| `net.name` | Network adapter | text |
| `net.down` | Download speed | number, B/s |
| `net.up` | Upload speed | number, B/s |
| `net.down.total` | Downloaded since start | number, B |
| `net.up.total` | Uploaded since start | number, B |
| `net.use` | Adapter use | number, % |
| `net.adapters` | Network adapters | list of items with id, name, down, up, down-total, up-total, use |
| `net.kind` | Network connection type | word: wifi, cable, none |
| `net.cards` | Network cards | list of items with name, description, state, speed, ip4, ip6 |
| `drives` | Drives | list of items with name, model, load, used, free, total, temp, life, read, write, busy, written, hours, spare, read-total, cycles, format, limit |
| `drives.read` | Combined drive read speed | number, B/s |
| `drives.write` | Combined drive write speed | number, B/s |
| `drives.hottest` | Hottest drive | number, °C |
| `pc.sensors` | All temperatures, fans and power | list of items with id, name, kind, temp, fan, power, part |
| `temps` | Temperatures | list of items with name, temp, limit, kind |
| `power.total` | Processor and graphics power | number, W |
| `power.parts` | Power by component | list of items with name, power, limit, kind |
| `fans` | Fans | list of items with name, speed, duty |
| `programs` | Programs | list of items with name, cpu, memory, count |
| `programs.count` | Processes | number |
| `programs.threads` | Threads | number |
| `programs.front` | Foreground app | text |
| `display.hz` | Refresh rate | number, Hz |
| `display.size` | Resolution | text |

### Ping

Measure response times for a router, server or website.

| Name | What it is | Takes |
| --- | --- | --- |
| `ping.name` | Host | text |
| `ping.ms` | Response time | number, ms |
| `ping.mean` | Recent average response time | number, ms |
| `ping.jitter` | Jitter | number, ms |
| `ping.lost` | Unanswered requests | number, % |
| `ping.state` | Host reachable | word: waiting, ok, no-answer, not-found, no-network |

### Programs

Launch an approved program on this PC.

| Command | What it does | Needs |
| --- | --- | --- |
| `programs.start` | Start a program | program (text) |

### Scenes

Your scenes, and how each is going.

| Name | What it is | Takes |
| --- | --- | --- |
| `scenes.list` | Scenes | list of items with id, name, icon, state, text, back |

| Command | What it does | Needs |
| --- | --- | --- |
| `scenes.run` | Run a scene | scene (text) |
| `scenes.stop` | Stop a scene | scene (text) |
| `scenes.back` | Go back from a scene | scene (text) |

### Sensors

Every reading of the sensor API, by the source and name it has there. Each says what it is when it is read.

| Name | What it is | Takes |
| --- | --- | --- |
| `sensors.*.*` | A reading of the sensor API | number |

### InfoPanel 2

Every reading of InfoPanel 2, even when another program is your sensor source.

| Name | What it is | Takes |
| --- | --- | --- |
| `sensors-infopanel.*.*` | A reading of InfoPanel 2 | number |

### Sensors of another PC

Readings of other PCs with Rust Panel, beside those of this one.

| Name | What it is | Takes |
| --- | --- | --- |
| `sensors-pc.*.*.*` | A reading of Rust Panel on another PC | number |

### Rust Panel

Every reading of Rust Panel on this PC, even when another program is your sensor source.

| Name | What it is | Takes |
| --- | --- | --- |
| `sensors-rust-panel.*.*` | A reading of Rust Panel | number |

### Services

Data sources and their connection status.

| Name | What it is | Takes |
| --- | --- | --- |
| `services` | Services | list of items with id, name, state, note |
| `services.ok` | Responsive services | number |

### Spotify

What plays in your Spotify on any device, with buttons for it.

| Name | What it is | Takes |
| --- | --- | --- |
| `spotify.on` | Spotify plays or is paused | bool |
| `spotify.song` | Which one plays in Spotify | id |
| `spotify.title` | Title in Spotify | text |
| `spotify.artist` | Artist or show in Spotify | text |
| `spotify.album` | Album in Spotify | text |
| `spotify.cover` | Cover in Spotify | picture |
| `spotify.playing` | Spotify is playing | bool |
| `spotify.length` | Length in Spotify | number, s |
| `spotify.position` | Position in Spotify | number, s |
| `spotify.explicit` | Marked as explicit in Spotify | bool |
| `spotify.episode` | An episode plays in Spotify | bool |
| `spotify.shuffle` | Shuffle in Spotify | bool |
| `spotify.repeat` | Repeat in Spotify | word: off, all, one |
| `spotify.liked` | In Liked Songs | bool |
| `spotify.device` | Device Spotify plays on | text |
| `spotify.can-next` | Next is allowed in Spotify now | bool |
| `spotify.can-back` | Previous is allowed in Spotify now | bool |
| `spotify.can-seek` | Moving within it is allowed in Spotify now | bool |
| `spotify.can-shuffle` | Shuffle is allowed in Spotify now | bool |
| `spotify.can-repeat` | Repeat is allowed in Spotify now | bool |
| `spotify.says` | What is wrong with Spotify now | text |
| `spotify.told` | What a press did in Spotify | text |
| `spotify.devices` | Devices with Spotify | list of items with id, name, active |
| `spotify.no-devices` | Why there are no devices with Spotify | text |
| `spotify.queue` | Next in Spotify | list of items with id, title, artist |
| `spotify.no-queue` | Why nothing is next in Spotify | text |
| `spotify.lists.*.rows` | Your Spotify playlists | list of items with id, title, count |
| `spotify.lists.*.place` | Which of them are on this page | text |
| `spotify.lists.*.before` | The page before | id |
| `spotify.lists.*.after` | The page after | id |
| `spotify.lists.*.says` | Why this page is missing | text |
| `spotify.songs.*.title` | Title of a Spotify playlist | text |
| `spotify.songs.*.rows` | Songs in a Spotify playlist | list of items with id, title, artist, explicit |
| `spotify.songs.*.place` | Which of them are on this page | text |
| `spotify.songs.*.before` | The page before | id |
| `spotify.songs.*.after` | The page after | id |
| `spotify.songs.*.says` | Why this page is missing | text |

| Command | What it does | Needs |
| --- | --- | --- |
| `spotify.play` | Play or pause Spotify | on (bool) |
| `spotify.next` | Next in Spotify | nothing |
| `spotify.back` | Previous in Spotify | nothing |
| `spotify.skip` | Move 15 seconds in an episode | ahead (bool) |
| `spotify.shuffle` | Shuffle in Spotify | on (bool) |
| `spotify.repeat` | Change repeat in Spotify | nothing |
| `spotify.like` | Add to or remove from Liked Songs | on (bool), song (text) |
| `spotify.move` | Play on another device | device (text) |
| `spotify.look` | Look for devices with Spotify | nothing |
| `spotify.start` | Play a Spotify playlist | from (text), song (text) |
| `spotify.search` | Search in Spotify | nothing |
| `spotify.open` | Open Spotify on this PC | from (text) |

### Steam

Your Steam profile, friends, current game, achievements and library.

| Name | What it is | Takes |
| --- | --- | --- |
| `steam.name` | Steam name | text |
| `steam.picture` | Steam picture | picture |
| `steam.level` | Steam level | number |
| `steam.state` | Steam status | word: Online, In game, In-Game, Away, Snooze, Busy, Offline |
| `steam.friends` | Steam friends | list of items with id, name, state, game, seen |
| `steam.faces` | Pictures of Steam friends | list of items with id, picture |
| `steam.online` | Friends online | number |
| `steam.total` | Total friends | number |
| `steam.playing` | Friends in a game | number |
| `steam.friend` | Friend who just came online or began a game | text |
| `steam.friend.game` | Game a friend just began | text |
| `steam.game` | Current game | text |
| `steam.status` | Playing now or last played | text |
| `steam.session` | Time in this session | text |
| `steam.played` | Time in this game | number, s |
| `steam.started` | Session start | time |
| `steam.average` | Average session | text |
| `steam.banner` | Game banner | picture |
| `steam.logo` | Game logo | picture |
| `steam.poster` | Game poster | picture |
| `steam.icon` | Game icon | picture |
| `steam.unlocked` | Achievements unlocked | number |
| `steam.all` | Achievements in the game | number |
| `steam.achievements` | Completed achievements | number, % |
| `steam.latest` | Latest achievement | text |
| `steam.latest.picture` | Latest achievement picture | picture |
| `steam.today` | Played today | number, s |
| `steam.most` | Most played lately | text |
| `steam.news` | Game news | list of items with game, title, date |
| `steam.recent` | Recent games | list of items with name, two, all |
| `steam.recent.time` | Playtime in last two weeks | number, s |
| `steam.recent.sessions` | Sessions in last two weeks | number |
| `steam.games` | Games owned | number |
| `steam.lifetime` | Total playtime | number, s |

### Streamer.bot

The actions of Streamer.bot, to run them with a button.

| Name | What it is | Takes |
| --- | --- | --- |
| `streamerbot.connected` | Streamer.bot is connected | bool |
| `streamerbot.actions` | Actions of Streamer.bot | list of items with id, name, group |

| Command | What it does | Needs |
| --- | --- | --- |
| `streamerbot.run` | Run an action of Streamer.bot | action (text) |

### Timer

Countdown timer and repeating focus sessions with breaks.

| Name | What it is | Takes |
| --- | --- | --- |
| `timer.length` | Timer length | number, s |
| `timer.left` | Time left | number, s |
| `timer.state` | Timer state | word: running, paused, done, off |
| `timer.ends` | When the timer ends | time |
| `timer.round` | Focus round | number |
| `timer.round.kind` | Focus or break | word: focus, break |

| Command | What it does | Needs |
| --- | --- | --- |
| `timer.start` | Start a timer | minutes (number) |
| `timer.focus` | Start focus rounds | focus (number), break (number) |
| `timer.pause` | Pause or resume | nothing |
| `timer.stop` | Stop the timer | nothing |

### Twitch

Twitch live status and viewer count.

| Name | What it is | Takes |
| --- | --- | --- |
| `twitch.channel` | Twitch channel | text |
| `twitch.live` | Live on Twitch | bool |
| `twitch.own` | Your own stream is live on Twitch | bool |
| `twitch.viewers` | Twitch viewers | number |

| Command | What it does | Needs |
| --- | --- | --- |
| `twitch.clip` | Make a Twitch clip | nothing |
| `twitch.marker` | Set a stream marker | nothing |
| `twitch.info` | Set the title and category on Twitch | title (text), category (text) |
| `twitch.ad` | Run an ad on Twitch | seconds (number) |
| `twitch.shoutout` | Give a shout-out | channel (text) |

### Wallpaper

The picture behind your windows. Only a scene can change it.

| Command | What it does | Needs |
| --- | --- | --- |
| `wallpaper.set` | Set the wallpaper | picture (text) |

### Wave Link

The channels and mixes of Elgato Wave Link.

| Name | What it is | Takes |
| --- | --- | --- |
| `wavelink.connected` | Wave Link is running | bool |
| `wavelink.channels` | Wave Link channels | list of items with id, name, level, db, muted, meter, peak, apps |
| `wavelink.mixes` | Wave Link mixes | list of items with id, name, level, db, muted, meter, peak, apps |
| `wavelink.inputs` | Wave Link microphones | list of items with id, name, gain, db, muted, meter, peak |
| `wavelink.sends` | Wave Link channels in each mix | list of items with id, channel, mix, name, in, level, db, muted |
| `wavelink.mix` | First Wave Link mix ID | id |
| `wavelink.soloed` | Solo Wave Link channel ID | id |
| `wavelink.silenced` | Wave Link channels muted by solo | number |
| `wavelink.muted` | Just muted in Wave Link | text |

| Command | What it does | Needs |
| --- | --- | --- |
| `wavelink.level` | Set a Wave Link volume | channel (text), value (number) |
| `wavelink.mute` | Mute or unmute in Wave Link | channel (text), on (bool) |
| `wavelink.input.mute` | Mute or unmute a Wave Link microphone | channel (text), on (bool) |
| `wavelink.input.gain` | Set the gain of a Wave Link microphone | channel (text), value (number) |
| `wavelink.send.level` | Set a channel's volume in one Wave Link mix | channel (text), mix (text), value (number) |
| `wavelink.send.mute` | Mute or unmute a channel in one Wave Link mix | channel (text), mix (text), on (bool) |
| `wavelink.solo` | Mute every other Wave Link channel | channel (text), on (bool) |

### Weather

The weather where you are: now, the next hours and the next days. Weather data by MET Norway (https://api.met.no) and Open-Meteo.com (https://open-meteo.com), both under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/).

| Name | What it is | Takes |
| --- | --- | --- |
| `weather.place` | Weather location | text |
| `weather.text` | Weather description | text |
| `weather.kind` | Weather condition | word: clear, clear-night, partly, partly-night, cloud, fog, drizzle, rain, sleet, snow, storm, wind |
| `weather.temp` | Outside temperature | number, °C |
| `weather.feels` | Feels like | number, °C |
| `weather.wind` | Wind speed | number, m/s |
| `weather.gust` | Wind gusts | number, m/s |
| `weather.wind.from` | Wind direction (degrees) | number |
| `weather.wind.point` | Wind direction | word: n, ne, e, se, s, sw, w, nw |
| `weather.clouds` | Clouds | number, % |
| `weather.tint` | Colour of the weather | color |
| `weather.humidity` | Humidity | number, % |
| `weather.pressure` | Air pressure | number, hPa |
| `weather.rain` | Rain today | number, mm |
| `weather.low` | Lowest temperature in the coming days | number, °C |
| `weather.high` | Highest temperature in the coming days | number, °C |
| `weather.uv` | Clear-sky UV index | number |
| `weather.uv-high` | Today's peak clear-sky UV index | number |
| `weather.sun` | Whether the sun rises and sets today | word: usual, up, down |
| `weather.sunrise` | Sunrise | time |
| `weather.sunset` | Sunset | time |
| `weather.zone` | Local time zone | text |
| `weather.temps` | Temperature, next 24 hours | series, °C |
| `weather.days` | Forecast, by day | list of items with date, kind, high, low, rain, uv, sun, sunrise, sunset |
| `weather.hours` | Forecast, by hour | list of items with time, kind, temp, chance, uv |

### YouTube

YouTube live status and viewer count.

| Name | What it is | Takes |
| --- | --- | --- |
| `youtube.channel` | YouTube channel | text |
| `youtube.live` | Live on YouTube | bool |
| `youtube.viewers` | YouTube viewers | number |
