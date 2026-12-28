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
      "label": "Place in the track",
      "unit": "s",
      "min": 0,
      "max": "media.length",
      "format": "time"
    }
  },
  "commands": {
    "media.seek": {
      "title": "Go to a place in the track",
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
| `short` | text | A shorter name for tight places, such as CPU for the processor's load: the island and an alert say it. Left out: the label. | no |
| `icon` | [IconName](README.md#iconname) | The icon of what it is about, for an alert that says it. Left out: none, or the one of its unit. | no |
| `type` | `number`, `text`, `word`, `bool`, `time`, `list`, `series`, `picture`, `video`, `color`, `meter` or `id` | Left out, it's a number. time is milliseconds since 1970. Default: `number`. | no |
| `unit` | [Unit](README.md#unit) | What the number is in. | no |
| `network` | `true` or `false` | A speed over a network, in B/s. It's written in bits a second when the user has chosen that. Left out: false. | no |
| `min` | number, `auto` or [ValueName](README.md#valuename) | The lowest it can be. | no |
| `max` | number, `auto` or [ValueName](README.md#valuename) | The highest it can be. A gauge or a bar needs one. | no |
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
| `signIn` | `code`, `browser` or `account` | It is signed in to on the service's own page, and only Sidegrid's own sources have this. code: a code is typed in there. browser: its page sends the browser back. account: the page only says who the user is, and the field account can be filled in instead. | no |
| `example` | text | What an address looks like. | no |
| `default` | a web address starting with `http://` or `https://` | The address that is filled in already. | no |
| `one` | `true` or `false` | There is never more than one. | no |
| `decks` | `true` or `false` | It has virtual decks, which are added one by one, and Sidegrid makes the key for them itself. Only Sidegrid's own source has this. | no |
| `fields` | list of [ConnectionField](plugin.md#connectionfield) | What else the user fills in. | no |
| `setup` | list of text | How to get the key or turn it on, step by step. | no |

## The values Sidegrid brings

These are the values of Sidegrid's own sources. A widget reads them by name.

### Coding agents

Claude and Codex: sessions, limits and tokens.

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
| `agents.done` | Coding agent that is just done | text |

### Alerts

The notifications and warnings of this PC.

| Name | What it is | Takes |
| --- | --- | --- |
| `alerts` | Alerts | list of items with id, name, text, state, since, to, shown |
| `alerts.history` | Alerts there were | list of items with id, name, text, state, since, ended |

### This display

What a display is doing, and what a key on it can change.

| Name | What it is | Takes |
| --- | --- | --- |
| `screen.page` | Page that is shown | id |
| `screen.locked` | Page lock | bool |
| `screen.paused` | Rules waiting after a touch | bool |
| `screen.saved` | When the screen was saved last | time |
| `countdown.next` | Next countdown on the screen | text |
| `countdown.next.at` | When the next countdown is over | time |
| `countdown.over` | Countdown that is just over | text |
| `source.back` | The source that answers again | text |
| `source.returns` | Times a source has answered again | number |
| `screen.brightness` | Brightness of the display | number, % |

| Command | What it does | Needs |
| --- | --- | --- |
| `screen.lock` | Lock or unlock the page | nothing |
| `screen.next` | Next page | nothing |
| `screen.back` | Previous page | nothing |
| `screen.brightness` | Set the brightness | value (number) |
| `screen.island` | Show or hide the island | nothing |
| `screen.mute` | Mute alerts, or hear them again | minutes (number) |

### Sound

Sound outputs, microphones and apps with a volume, and how loud it is.

| Name | What it is | Takes |
| --- | --- | --- |
| `audio.spectrum` | Sound by pitch, of the output that plays | series |
| `audio.pitch.*` | Sound by pitch of one output, by its id | series |
| `audio.microphone.*` | A microphone's sound in 32 pitches, up to 20 times a second | series |
| `audio.soloed` | What sounds alone, by its id | id |
| `audio.silenced` | How many are muted by a solo | number |
| `audio.id` | Output in use, as in the list of them | id |
| `audio.device` | Output in use | text |
| `audio.outputs` | Sound outputs | list of items with id, name, kind, level, icon, muted, state |
| `audio.inputs` | Microphones | list of items with id, name, kind, level, icon, muted, state |
| `audio.apps` | Apps with sound | list of items with id, name, kind, level, icon, muted, state |
| `audio.channels` | Everything with a volume | list of items with id, name, kind, level, icon, muted, state |
| `audio.devices` | Sound levels | list of items with id, name, kind, meter, peak, rms, level |

| Command | What it does | Needs |
| --- | --- | --- |
| `audio.level` | Set a volume | channel (text), value (number) |
| `audio.mute` | Mute or unmute | channel (text) |
| `audio.solo` | Mute everything else | channel (text) |
| `audio.solo-all` | Mute all other apps and every microphone | channel (text) |
| `audio.use` | Use this output | channel (text) |
| `audio.settings` | Open Windows' sound settings | nothing |

### Batteries

The batteries of mice, keyboards, headsets and other devices, from Rust Panel's Battery plugin.

| Name | What it is | Takes |
| --- | --- | --- |
| `batteries` | Batteries | list of items with name, kind, icon, note, state, level |

### Appointments

What is in your calendar today.

| Name | What it is | Takes |
| --- | --- | --- |
| `calendar.events` | Appointments | list of items with id, title, place, start, end, day, last, allday, state |
| `calendar.next` | Next appointment | text |
| `calendar.next.at` | Time of the next appointment | time |
| `calendar.next.near` | How near the next appointment is | number, % |
| `calendar.month.*.days` | Days of a month, by now or such as 2026-11 | list of items with id, n, at, state, events, this-week |
| `calendar.month.*.at` | A month, by now or such as 2026-11 | time |
| `calendar.month.*.before` | The month before this one, to page to | id |
| `calendar.month.*.after` | The month after this one, to page to | id |

### Chat

The messages of your stream chat.

| Name | What it is | Takes |
| --- | --- | --- |
| `chat` | Chat messages | list of items with id, service, name, badge, mention, text, tint, at |
| `chat.channel` | Chat channel | text |
| `chat.viewers` | Viewers of all your streams | number |

### Clock

The time, how far the minute, day, week and year are, and the parts of this month.

| Name | What it is | Takes |
| --- | --- | --- |
| `now` | The time | time |
| `clock.minute` | How far the minute is | number, % |
| `clock.day` | How far the day is | number, % |
| `clock.week` | How far the week is | number, % |
| `clock.year` | How far the year is | number, % |
| `calendar.days` | Days of this month | list of items with id, n, state, this-week |
| `calendar.weekdays` | Weekday letters | list of items with id, name, at, state |
| `calendar.date` | Today | time |
| `calendar.month` | Month and year | text |
| `calendar.week` | Week number | number |

### Stream Deck

Virtual decks in the Stream Deck app: the keys you put on them there, to see and press on a screen.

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

### Game

The game being played: frame rate, frame times and what holds it back.

| Name | What it is | Takes |
| --- | --- | --- |
| `game.running` | A game is running | bool |
| `game.name` | Game being played | text |
| `game.since` | Playing since | time |
| `game.fps` | Frame rate | number, fps |
| `game.fps.mean` | Frame rate of this game, average | number, fps |
| `game.fps.min` | Frame rate of this game, lowest | number, fps |
| `game.fps.max` | Frame rate of this game, highest | number, fps |
| `game.low` | Frame rate, 1 % low | number, fps |
| `game.worst` | Frame rate, 0.1 % low | number, fps |
| `game.frametime` | Frame time | number, ms |
| `game.latency` | Time until a frame is on the display | number, ms |
| `game.api` | Graphics interface of the game | text |
| `game.resolution` | Resolution of the game | text |
| `game.limit` | What holds the game back | word: cpu, gpu, memory, heat, power, none |
| `game.why` | Why it is held back | text |
| `game.every` | The sensor program gives every frame | bool |
| `game.frames` | Every frame of the last 10 seconds | series, ms |
| `game.spread` | Frame times, sorted | list of items with from, share, state |
| `game.spread.10s` | Frame times of the last 10 seconds, sorted | list of items with from, share, state |
| `game.spread.1m` | Frame times of the last minute, sorted | list of items with from, share, state |
| `game.spread.5m` | Frame times of the last 5 minutes, sorted | list of items with from, share, state |

### Heart rate

The heart rate from a Bluetooth strap or watch, from Rust Panel's Heart rate plugin. Sidegrid keeps no history of it.

| Name | What it is | Takes |
| --- | --- | --- |
| `heart.rate` | Heart rate | number, bpm |
| `heart.lowest` | Heart rate since it connected, lowest | number, bpm |
| `heart.average` | Heart rate since it connected, average | number, bpm |
| `heart.highest` | Heart rate since it connected, highest | number, bpm |
| `heart.connected` | The strap or watch is connected | bool |

### Music

What is playing, in whatever app plays it.

| Name | What it is | Takes |
| --- | --- | --- |
| `media.title` | Track title | text |
| `media.artist` | Artist | text |
| `media.album` | Album | text |
| `media.app` | Music app | text |
| `media.cover` | Cover | picture |
| `media.tint` | Colour of the cover | color |
| `media.playing` | Music is playing | bool |
| `media.length` | Track length | number, s |
| `media.position` | Place in the track | number, s |

| Command | What it does | Needs |
| --- | --- | --- |
| `media.play` | Play or pause | nothing |
| `media.next` | Next track | nothing |
| `media.back` | Previous track | nothing |
| `media.seek` | Go to a place in the track | value (number) |

### Meld Studio

Meld Studio: whether you are on air, with the scenes and the microphone.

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
| `meld.mic` | Mute the microphone in Meld Studio | nothing |
| `meld.replay` | Save a clip | nothing |
| `meld.screenshot` | Take a screenshot | nothing |
| `meld.record` | Start or stop recording | nothing |
| `meld.stream` | Start or stop the stream | nothing |

### OBS

OBS Studio: whether you are on air, with the scenes and the speed of the stream.

| Name | What it is | Takes |
| --- | --- | --- |
| `obs.connected` | OBS is running | bool |
| `obs.streaming` | Streaming | bool |
| `obs.recording` | Recording | bool |
| `obs.state` | On air | word: live, recording, off |
| `obs.since` | On air since | time |
| `obs.recording-since` | Recording since | time |
| `obs.bitrate` | Stream speed | number, bit/s |
| `obs.fps` | Stream frame rate | number, fps |
| `obs.dropped` | Frames lost | number, % |
| `obs.muted` | Microphone muted in OBS | bool |
| `obs.paused` | Recording paused | bool |
| `obs.buffer` | Replay buffer running | bool |
| `obs.level` | Microphone level in OBS | number, % |
| `obs.scenes` | Scenes | list of items with id, name, state |

| Command | What it does | Needs |
| --- | --- | --- |
| `obs.scene` | Show a scene | scene (text) |
| `obs.mic` | Mute the microphone in OBS | nothing |
| `obs.replay` | Save the replay | nothing |
| `obs.record` | Start or stop recording | nothing |
| `obs.pause` | Pause or go on recording | nothing |
| `obs.stream` | Start or stop the stream | nothing |

### On air

OBS or Meld Studio, whichever is on air, else the one that records, else the one that is connected.

| Name | What it is | Takes |
| --- | --- | --- |
| `onair.auto.program` | Program | word: obs, meld |
| `onair.auto.connected` | Is running | bool |
| `onair.auto.streaming` | Streaming | bool |
| `onair.auto.recording` | Recording | bool |
| `onair.auto.state` | On air | word: live, recording, off |
| `onair.auto.since` | On air since | time |
| `onair.auto.recording-since` | Recording since | time |
| `onair.auto.bitrate` | Stream speed | number, bit/s |
| `onair.auto.fps` | Stream frame rate | number, fps |
| `onair.auto.dropped` | Frames lost | number, % |
| `onair.auto.muted` | Microphone muted | bool |
| `onair.auto.paused` | Recording paused | bool |
| `onair.auto.buffer` | Replay buffer running | bool |
| `onair.auto.level` | Microphone level | number, % |
| `onair.auto.scenes` | Scenes | list of items with id, name, state |

Each is there as `onair.obs.…` and `onair.meld.…` too, for one of the two.

| Command | What it does | Needs |
| --- | --- | --- |
| `onair.scene` | Show a scene | program (text), scene (text) |
| `onair.mic` | Mute the microphone | program (text) |
| `onair.replay` | Save the replay | program (text) |
| `onair.record` | Start or stop recording | program (text) |
| `onair.pause` | Pause or go on recording | program (text) |
| `onair.stream` | Start or stop the stream | program (text) |

### This PC

What the sensors of this PC say: processor, graphics card, memory, drives, network, fans, power and programs.

| Name | What it is | Takes |
| --- | --- | --- |
| `pc.name` | This PC | text |
| `pc.uptime` | Time since start | number, s |
| `cpu.id` | Processor in use, as in the list of them | id |
| `cpu.name` | Processor | text |
| `cpu.load` | Processor load | number, % |
| `cpu.temp` | Processor temperature | number, °C |
| `cpu.power` | Processor power | number, W |
| `cpu.clock` | Processor speed | number, Hz |
| `cpu.peak` | Busiest core | number, % |
| `cpu.cores` | Processor cores | list of items with id, load, clock, power, voltage |
| `cpu.*.cores` | Cores of one processor | list of items with id, load, clock, power, voltage |
| `cpus` | Processors | list of items with id, name, load, temp, power, clock, peak |
| `gpu.id` | Graphics card in use, as in the list of them | id |
| `gpu.name` | Graphics card | text |
| `gpu.load` | Graphics card load | number, % |
| `gpu.temp` | Graphics card temperature | number, °C |
| `gpu.hotspot` | Graphics card hot spot | number, °C |
| `gpu.memtemp` | Graphics memory temperature | number, °C |
| `gpu.power` | Graphics card power | number, W |
| `gpu.power.limit` | Graphics card power limit | number, W |
| `gpu.power.share` | Share of the graphics card's power limit | number, % |
| `gpu.clock` | Graphics card speed | number, Hz |
| `gpu.memclock` | Graphics memory speed | number, Hz |
| `gpu.fan` | Graphics card fan | number, rpm |
| `gpu.fan.duty` | Graphics fans, how hard they run | number, % |
| `gpu.vram` | Graphics memory used | number, iB |
| `gpu.vram.total` | Graphics memory | number, iB |
| `gpu.vram.load` | Graphics memory load | number, % |
| `gpu.vram.free` | Graphics memory free | number, iB |
| `gpus` | Graphics cards | list of items with id, name, load, temp, hotspot, memtemp, power, power-limit, power-share, clock, memclock, fan, fan-duty, vram, vram-total, vram-load, vram-free |
| `mem.load` | Memory load | number, % |
| `mem.used` | Memory used | number, iB |
| `mem.free` | Memory free | number, iB |
| `mem.total` | Memory | number, iB |
| `page.load` | Page file load | number, % |
| `page.used` | Page file used | number, iB |
| `page.total` | Page file | number, iB |
| `net.id` | Network adapter in use, as in the list of them | id |
| `net.name` | Network adapter | text |
| `net.down` | Download speed | number, B/s |
| `net.up` | Upload speed | number, B/s |
| `net.down.total` | Downloaded since start | number, B |
| `net.up.total` | Uploaded since start | number, B |
| `net.use` | Adapter use | number, % |
| `net.adapters` | Network adapters | list of items with id, name, down, up, down-total, up-total, use |
| `net.kind` | How this PC is connected | word: wifi, cable, none |
| `net.cards` | Network cards | list of items with name, description, state, speed, ip4, ip6 |
| `drives` | Drives | list of items with name, model, load, used, free, total, temp, life, read, write, busy, written, hours, spare, read-total, cycles, format, limit |
| `drives.read` | All drives, reading | number, B/s |
| `drives.write` | All drives, writing | number, B/s |
| `drives.hottest` | Hottest drive | number, °C |
| `temps` | Temperatures | list of items with name, temp, limit, kind |
| `power.total` | Processor and graphics power | number, W |
| `power.parts` | Power by part | list of items with name, power, limit |
| `fans` | Fans | list of items with name, speed, duty |
| `programs` | Programs | list of items with name, cpu, memory, count |
| `programs.count` | Processes | number |
| `programs.threads` | Threads | number |
| `programs.front` | Program in front | text |
| `display.hz` | Refresh rate | number, Hz |
| `display.size` | Resolution | text |

### Ping

How long hosts of your choice take to answer, such as your router, a server or a website.

| Name | What it is | Takes |
| --- | --- | --- |
| `ping.name` | Host | text |
| `ping.ms` | Time to answer | number, ms |
| `ping.mean` | Time to answer, average of the last tries | number, ms |
| `ping.jitter` | Jitter | number, ms |
| `ping.lost` | Tries without an answer | number, % |
| `ping.state` | Whether the host answers | word: waiting, ok, no-answer, not-found, no-network |

### Programs

Starts a program on this PC that you have allowed.

| Command | What it does | Needs |
| --- | --- | --- |
| `programs.start` | Start a program | program (text) |

### Sensors

Every reading of the sensor API, by the source and name it has there. Each says what it is when it is read.

| Name | What it is | Takes |
| --- | --- | --- |
| `sensors.*.*` | A reading of the sensor API | number |

### Services

Where Sidegrid gets its values from, and whether each one answers.

| Name | What it is | Takes |
| --- | --- | --- |
| `services` | Services | list of items with id, name, state, note |
| `services.ok` | Services that answer | number |

### Steam

Your Steam profile, friends, current game, achievements and library.

| Name | What it is | Takes |
| --- | --- | --- |
| `steam.name` | Steam name | text |
| `steam.picture` | Steam picture | picture |
| `steam.level` | Steam level | number |
| `steam.state` | Steam status | word: Online, In game, In-Game, Away, Snooze, Busy, Offline |
| `steam.friends` | Steam friends | list of items with name, state, game, seen |
| `steam.online` | Friends online | number |
| `steam.total` | Friends in all | number |
| `steam.playing` | Friends in a game | number |
| `steam.friend` | Friend who just came online or began a game | text |
| `steam.friend.game` | Game a friend just began | text |
| `steam.game` | Current game | text |
| `steam.status` | What Steam says about the game | text |
| `steam.session` | Time in this session | text |
| `steam.played` | Time in this game | number, s |
| `steam.started` | When this session began | time |
| `steam.average` | Average session | text |
| `steam.banner` | Game banner | picture |
| `steam.logo` | Game logo | picture |
| `steam.poster` | Game poster | picture |
| `steam.icon` | Game icon | picture |
| `steam.unlocked` | Achievements unlocked | number |
| `steam.all` | Achievements in the game | number |
| `steam.achievements` | Achievements done | number, % |
| `steam.latest` | Latest achievement | text |
| `steam.latest.picture` | Latest achievement picture | picture |
| `steam.today` | Played today | number, s |
| `steam.most` | Most played lately | text |
| `steam.news` | Game news | list of items with game, title, date |
| `steam.recent` | Recent games | list of items with name, two, all |
| `steam.recent.time` | Played in two weeks | number, s |
| `steam.recent.sessions` | Sessions in two weeks | number |
| `steam.games` | Games owned | number |
| `steam.lifetime` | Played in all | number, s |

### Timer

A timer that counts down, and focus rounds with breaks.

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
| `timer.pause` | Pause or go on | nothing |
| `timer.stop` | Stop the timer | nothing |

### Twitch

Whether your Twitch channel is live, and how many watch.

| Name | What it is | Takes |
| --- | --- | --- |
| `twitch.channel` | Twitch channel | text |
| `twitch.live` | Live on Twitch | bool |
| `twitch.viewers` | Twitch viewers | number |

### Wave Link

The channels and mixes of Elgato Wave Link.

| Name | What it is | Takes |
| --- | --- | --- |
| `wavelink.connected` | Wave Link is running | bool |
| `wavelink.channels` | Wave Link channels | list of items with id, name, level, db, muted, meter, peak, apps |
| `wavelink.mixes` | Wave Link mixes | list of items with id, name, level, db, muted, meter, peak, apps |
| `wavelink.inputs` | Wave Link microphones | list of items with id, name, gain, db, muted, meter, peak |
| `wavelink.soloed` | Channel that sounds alone in Wave Link, by its id | id |
| `wavelink.silenced` | How many are muted by a solo in Wave Link | number |
| `wavelink.muted` | Just muted in Wave Link | text |

| Command | What it does | Needs |
| --- | --- | --- |
| `wavelink.level` | Set a Wave Link volume | channel (text), value (number) |
| `wavelink.mute` | Mute or unmute in Wave Link | channel (text) |
| `wavelink.input.mute` | Mute or unmute a Wave Link microphone | channel (text) |
| `wavelink.input.gain` | Set the gain of a Wave Link microphone | channel (text), value (number) |
| `wavelink.solo` | Mute every other Wave Link channel | channel (text) |

### Weather

The weather where you are: now, the next hours and the next days. Weather data by MET Norway (https://api.met.no) and Open-Meteo.com (https://open-meteo.com), both under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/).

| Name | What it is | Takes |
| --- | --- | --- |
| `weather.place` | Weather place | text |
| `weather.text` | Weather in words | text |
| `weather.kind` | Weather kind | word: clear, clear-night, partly, partly-night, cloud, fog, drizzle, rain, sleet, snow, storm, wind |
| `weather.temp` | Outside temperature | number, °C |
| `weather.feels` | Feels like | number, °C |
| `weather.wind` | Wind speed | number, m/s |
| `weather.gust` | Wind gusts | number, m/s |
| `weather.wind.from` | Where the wind comes from, in degrees | number |
| `weather.wind.point` | Where the wind comes from | word: n, ne, e, se, s, sw, w, nw |
| `weather.clouds` | Clouds | number, % |
| `weather.tint` | Colour of the weather | color |
| `weather.humidity` | Humidity | number, % |
| `weather.pressure` | Air pressure | number, hPa |
| `weather.rain` | Rain today | number, mm |
| `weather.low` | Lowest temperature in the coming days | number, °C |
| `weather.high` | Highest temperature in the coming days | number, °C |
| `weather.uv` | UV index without clouds | number |
| `weather.uv-high` | Highest UV index today, without clouds | number |
| `weather.sun` | Whether the sun rises and sets today | word: usual, up, down |
| `weather.sunrise` | Sunrise | time |
| `weather.sunset` | Sunset | time |
| `weather.zone` | Time zone of the place | text |
| `weather.temps` | Temperature, next 24 hours | series, °C |
| `weather.days` | Forecast, by day | list of items with date, kind, high, low, rain, uv, sun, sunrise, sunset |
| `weather.hours` | Forecast, by hour | list of items with time, kind, temp, chance, uv |

### YouTube

Whether your YouTube stream is live, and how many watch.

| Name | What it is | Takes |
| --- | --- | --- |
| `youtube.channel` | YouTube channel | text |
| `youtube.live` | Live on YouTube | bool |
| `youtube.viewers` | YouTube viewers | number |
