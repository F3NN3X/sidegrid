# Making a remote

A remote is anything that changes what your displays show: a script, an app on your phone, a key of a Stream Deck. It has a key of its own, and the addresses on this page are all it can use.

A remote is told which displays there are, what they show, how many alerts and requests of coding agents wait, and what your screens and alerts are called. It reads no text of an alert and nothing that an agent asks, and [values](#reading-values) only when you let it.

A remote ignores every field, event and type of a value that it doesn't know, as later versions of Sidegrid can add some.

The limits on this page are today's, and a later version can have others: how many connections and values there can be, how often something is sent, and how long a code is good.

## Where it asks

The examples use `http://127.0.0.1:3922`. Sidegrid says its port in Settings, under Network. From another device, use the PC's name or address, and switch on "Let other devices connect" there first. What goes over the network isn't encrypted, and that includes the key.

Keep the key to yourself, and never write it in an address: it goes in a header.

Every answer that isn't good has a reason in it. `code` stays the same, and `say` is a sentence for people:

```json
{ "error": { "code": "locked", "say": "The page of this display is locked, so it stays. Unlock it first." } }
```

| Status | What it means |
| --- | --- |
| 400 | The request isn't written right, or doesn't say what to change |
| 401 | The key is no good: the remote isn't let in, was sent away, or didn't come along to another port |
| 403 | The key is good, but this address isn't for a remote, or the remote may not read values (`values`) |
| 404 | There is no such display, page, screen, alert or connection |
| 409 | The page is locked (`locked`), the display is set to show one page only (`fixed`), or there is no island here to show or hide (`island`) |
| 421 | The server is at another port now (`moved`), and `Location` says where. Or this isn't a name of the PC (`host`) |
| 422 | A number is too small or too large, or a name can't be one of a value (`names`) |
| 429, 503 | Too much at once. Try again in a moment |

## Getting a key

This is done once. Ask for a code:

```bash
curl -X POST http://127.0.0.1:3922/api/pair
```

```json
{ "code": "KDRMWA", "secret": "5f0c…", "seconds": 600, "pc": "DESK-PC" }
```

Show the code. In Sidegrid, under Screens, press **Add a display**, then **A browser or another device**, type the code and choose **A remote**. Meanwhile ask every second or two whether it is let in, with the secret:

```bash
curl http://127.0.0.1:3922/api/pair -H "Authorization: Bearer 5f0c…"
```

The status is 202 until somebody has typed the code, and 404 when the code is too old. Then it is 200, once, with the key:

```json
{ "as": "remote", "id": "phone", "key": "9a41…" }
```

Keep the key: nobody can show it again. It is good until you press **Send away** beside the remote, under Screens, and as long as the remote comes along when Sidegrid moves to another port: some seconds after that, the key of a remote that hasn't shown it at the new port is no good any more, and you let it in again. When `as` is `display`, it was let in as a display, and its key doesn't open what follows.

## GET /api/control: how it is now

```bash
curl http://127.0.0.1:3922/api/control -H "Authorization: Bearer 9a41…"
```

```json
{
  "displays": [
    {
      "id": "desk",
      "title": "Desk",
      "connected": true,
      "screen": "mine/desk",
      "page": "pc",
      "pages": [
        { "id": "pc", "title": "PC", "icon": "home" },
        { "id": "game", "title": "Game", "icon": { "letters": "GO" } },
        { "id": "photos", "title": "Photos" }
      ],
      "locked": false,
      "waits": 1767225600000,
      "brightness": 80,
      "island": true
    }
  ],
  "alerts": 1,
  "agents": 0,
  "screens": [
    { "name": "mine/desk", "title": "Desk" },
    { "name": "sidegrid/starter", "title": "Starter" }
  ],
  "tests": [
    { "id": "disk-full", "title": "The disk is nearly full" }
  ],
  "muted": 1767229200000
}
```

| Field | What it is |
| --- | --- |
| `displays` | Every display, also those that aren't connected |
| `connected` | A page of it is open now |
| `screen` | The screen it shows now. Left out when there is none |
| `page` | The page it shows now. Empty when there is no screen |
| `pages` | The pages of that screen, in their order. `icon` is one of Sidegrid's [icons](README.md#iconname) or a few letters. It is left out when the page has none, or a picture |
| `locked` | No rule and no finger turns the page |
| `waits` | Until when its rules wait, because somebody chose a page. Left out when they don't |
| `brightness` | In per cent. 100 is the brightest |
| `island` | The island can be seen: this page has one, it isn't off for this display, and nobody hid it |
| `alerts` | How many alerts are open that nobody has seen. Those that are muted, or quiet at this hour, don't count, so 0 doesn't say that all is well |
| `agents` | How many requests of coding agents wait for an answer |
| `screens` | Every screen that can be shown, for `screen` below |
| `tests` | Every alert there is, for `test` below. Its title is as it was written, and nothing says how it stands |
| `muted` | Until when the alerts are muted. Left out when they aren't. When they are muted until somebody ends it, as with `"mute": true`, this is a time years away |

Times are in milliseconds since 1970.

## GET /api/control/live: how it is from now on

The same, over a connection that stays open, so nobody has to ask again and again. It sends [server-sent events](https://developer.mozilla.org/docs/Web/API/Server-sent_events). `EventSource` in a browser can't send the key, so read it with `fetch` or a library that can.

```bash
curl -N http://127.0.0.1:3922/api/control/live -H "Authorization: Bearer 9a41…"
```

```text
event: open
data: {"connection":"3f9c2a417be05d68","version":1,"every":10000}

event: state
data: {"displays":[…],"alerts":0,"agents":0,"screens":[…],"tests":[…]}

: still here
```

| Event | What it says |
| --- | --- |
| `open` | The first one. `connection` is its name, for [asking for values](#reading-values). `version` is the version of what this connection says, and is 1. `every` is how often the server speaks at least, in milliseconds. When nothing comes for three times as long, the connection is dead: open another one |
| `state` | All of it, as GET /api/control has it: at the start, and whenever any of it changes, at most four times a second |
| `values` | The values that the remote asked for: see [Reading values](#reading-values) |
| `moved` | The server is at port `to` now, and this connection ends. Connect there |
| `pair` | The remote was sent away, or the server left its port, and this connection ends. Its key is no good any more |

A line that begins with a colon only says that the connection is still there. A remote can have three such connections, and with one more the oldest ends. All remotes together can have 32.

## POST /api/control: changing something

The body says what to change, and whatever is left out stays as it is. It is done in the order of this table: all of it, or nothing. The answer is 204.

| Field | Takes | What it does |
| --- | --- | --- |
| `display` | the id of a display | Which one. Left out: all of them |
| `screen` | the name of a screen, such as `mine/desk` | Shows this screen, until Sidegrid starts again or the display is given another |
| `own` | `true` | Shows the display's own screen again |
| `page` | the id of a page | Opens this page. The rules wait, as after a touch |
| `turn` | `next` or `back` | The page after this one, or before it, all the way round |
| `lock` | `true` or `false` | Locks the page that is shown, or unlocks it |
| `brightness` | 0 to 100 | How bright, in per cent. 100 is the brightest |
| `island` | `true` or `false` | Shows or hides the island, where the page has one |
| `mute` | `true`, `false`, or 0 to 10080 | Mutes all alerts until it is told `false`, or for so many minutes |
| `seen` | `true` | Somebody has seen the alerts that the display shows, or without `display` all that are open |
| `test` | the id of an alert | Tries this alert out |
| `reload` | `true` | Has the page of the display load anew |

Asked of all displays, a page is opened wherever there is one with this id. Displays that can't do what is asked, such as one whose page is locked, are skipped, and only when none of them can is the answer 409 or 404. The alerts are the same for all displays, so `mute` and `test` count for all of them.

The next page on one display:

```bash
curl -X POST http://127.0.0.1:3922/api/control -H "Authorization: Bearer 9a41…" -d '{ "display": "desk", "turn": "next" }'
```

And some other bodies:

```json
{ "display": "desk", "page": "game", "lock": true }
```

```json
{ "display": "desk", "own": true, "brightness": 40 }
```

```json
{ "mute": 30, "seen": true }
```

```json
{ "test": "disk-full" }
```

```json
{ "reload": true }
```

To unlock a page and open another one, send two requests: the first with `"lock": false`, the second with `page`.

## Reading values

A remote may do this once you switch on **May read values** beside it in Sidegrid, under Screens. Until then every address here answers 403 with the code `values`. What it reads goes over the network unencrypted when the remote is on another PC.

**Which there are.** `GET /api/control/values` lists them:

```bash
curl http://127.0.0.1:3922/api/control/values -H "Authorization: Bearer 9a41…"
```

```json
{
  "values": [
    { "name": "cpu.temp", "title": "Processor temperature", "from": "This PC", "type": "number", "unit": "°C" },
    { "name": "obs.recording", "title": "Recording", "from": "OBS", "type": "bool" }
  ]
}
```

`title` is what people call it, and `from` is what they call the source it comes from, such as the name you gave a connection. Two values can have the same title and the same `from`; `name` is what tells them apart. `type` is one of those in [Values](values.md#value), and `unit` is left out when there is none. Private values, such as appointments, aren't in the list, and neither are pictures. A value with more names than Sidegrid can know beforehand, such as `ping.nas.ms`, can be read by its name without being in the list.

**As they change.** Say on the live connection which ones you want, with the `connection` that its `open` event gave:

```bash
curl -X POST http://127.0.0.1:3922/api/control/live/3f9c2a417be05d68/values -H "Authorization: Bearer 9a41…" -d '{ "names": ["cpu.temp", "obs.recording"] }'
```

The answer is 204. The connection then tells all of them once, and after that only those that changed, at most four times a second:

```text
event: values
data: {"values":{"cpu.temp":61.5,"obs.recording":false}}

event: values
data: {"values":{"cpu.temp":62}}
```

Each request takes the place of the one before, so name all you want, up to 200, and wait for the answer before you send another one. An empty list ends it. A new connection has to be asked anew. Names are written out: there is no star for several.

`null` says that there is no value by this name for a remote, or that nothing is known of it now. That is also how a value ends that becomes private, and all of them when you switch **May read values** off.

**Only once.** Without a live connection, ask for up to 200 at a time:

```bash
curl "http://127.0.0.1:3922/api/control/values/now?names=cpu.temp,obs.recording" -H "Authorization: Bearer 9a41…"
```

```json
{ "values": { "cpu.temp": 61.5, "obs.recording": false } }
```

Some values, such as the pitch of a sound, are read only while a display or a live connection wants them, and are `null` here otherwise.

## A small remote

This follows the displays, and turns the page of the first one each time you press Enter. It needs Node 22 or newer. Save it as `remote.mjs`, and give it the key in `SIDEGRID_KEY`.

```js
const server = "http://127.0.0.1:3922";
const headers = { Authorization: `Bearer ${process.env.SIDEGRID_KEY}` };
let first;

process.stdin.on("data", async () => {
  const body = JSON.stringify({ display: first, turn: "next" });
  const answer = await fetch(`${server}/api/control`, { method: "POST", headers, body });
  if (!answer.ok) console.log((await answer.json()).error.say);
});

const live = await fetch(`${server}/api/control/live`, { headers });
if (!live.ok) throw new Error((await live.json()).error.say);
let text = "";
for await (const part of live.body.pipeThrough(new TextDecoderStream())) {
  text += part;
  const events = text.split("\n\n");
  text = events.pop();
  for (const event of events) {
    const [, name, data] = /^event: (\w+)\ndata: (.*)$/.exec(event) ?? [];
    if (name !== "state") continue;
    const { displays, alerts } = JSON.parse(data);
    first = displays[0]?.id;
    for (const { title, page } of displays) console.log(`${title} shows ${page}`);
    console.log(`${alerts} alerts`);
  }
}
```
