# Making a plugin

A plugin brings values from a server or an account. It does not draw anything: widgets show its values. What a plugin may do is read from `plugin.json` alone, without running it.

## How to work

1. `sidegrid new plugin acme.status` makes a package folder that already passes `sidegrid check`. The name is `publisher.name`: small letters, digits and dashes, with a dot between. Run it where the folder is to lie, and not inside another package. In it is `AGENTS.md`: this guide with everything a plugin may hold.
2. Say in `plugin/plugin.json` what the plugin connects to, what it asks, and which values it brings.
3. Write `plugin/plugin.js`: one function for each ask, with the same name, that turns the answers into values.
4. Save an answer in `dev/answer.json` (made-up names and addresses only, never a real key; it is never packed). `check` runs your function on it and holds what it returns against `plugin.json`. `sidegrid check <folder> --values` shows what came out: each value, and the first rows of a list.
5. Make a widget for the values: write `widgets/<name>/widget.json` in the same package yourself, as the guide to widgets says. `sidegrid picture <folder>` draws it, and what is called "usual" there is what your plugin gives for the saved answer.
6. Run `sidegrid check <folder> --strict` before you share.

## A small plugin

`plugin/plugin.json`: a connection the user adds, one ask every ten seconds, and three values.

```json
{
  "format": 1,
  "connections": [
    {
      "id": "server",
      "title": "Status server",
      "address": "https://status.example.com",
      "auth": { "bearer": "token" },
      "fields": [{ "type": "secret", "id": "token", "title": "Token" }],
      "setup": ["Open the server's settings.", "Make a token and copy it."]
    }
  ],
  "asks": {
    "overview": { "every": 10, "get": { "overview": "api/overview" } }
  },
  "values": {
    "name": { "label": "Name", "type": "text" },
    "cpu": { "label": "Processor", "unit": "%", "min": 0, "max": 100, "levels": "load", "history": true },
    "health": {
      "label": "Health",
      "type": "word",
      "states": { "ok": "ok", "degraded": "warning", "broken": "danger" },
      "map": { "ok": "Fine", "degraded": "Slow", "broken": "Broken" }
    }
  }
}
```

`plugin/plugin.js`:

```js
// Turns the answers into values. The app signs in and asks; this only reads what came back.
export function overview({ overview }) {
  return {
    name: overview.name,
    cpu: overview.cpu * 100,
    health: overview.health,
  };
}
```

`dev/answer.json`:

```json
{
  "fields": {},
  "answers": { "api/overview": { "name": "Demo server", "cpu": 0.12, "health": "ok" } }
}
```

A widget in the same package then reads the values as `this.cpu`, `this.name` and `this.health`.

## How it fits together

- The app signs in and asks, from `connections` and `asks`. The plugin's code never sees a key, and reaches nothing but what `plugin.json` lists.
- An answer that repeats the key isn't given to the code, for example when a server sends back the headers it was asked with, and the connection says so. The app looks for the key as it was sent: as it is, in the codes of an address, and in the sign-in of a name with a password. It can't find every form a server could write it in, so don't ask for a page that shows keys. A key, a password or a session shorter than 8 characters is only looked for in that sign-in and beside the name it is sent by, such as `password=…`. By itself it would be found in many answers, so a server that writes a short one alone gives it to the code.
- The function named like an ask gets the answers by the names in `get`. A second argument has more: the `fields` the user filled in, the `last` answers of earlier asks, what is `watched`, `ask` for a question that depends on an answer (listed under `then`), and `notes` to remember things between calls.
- It returns an object with the names of `values`. What is not known is `null`, never 0 and never "N/A".
- A list value declares every field of its items and names the one that names an item with `key`. Call no field `key` or `from`: when a card shows several connections, Sidegrid writes those two into every row itself.
- An ask waits for another one with `after`, and a request the plugin can do without has `"mayFail": true`. A command names in `refresh` the asks that are done again after it.
- A name with `*` in it, such as `temp.*`, stands for values that come in kinds; publish only the kinds you have.
- A command is a `commands` entry: the app sends it, so what it does can be read in `plugin.json`. Say with `confirm` whether it has to be held or touched twice. What it is given `with` can be missing unless it says `"required": true`; then its field is left out of a body or a form, so write `"required": false` only when the server does the right thing without it. A command is never sent without what its `path` names, so that is always `"required": true`.

## When a server asks for more

**It gives a session for a name and a password.** Sign in with `session`: where they go, what is sent, and the cookie that comes back. The app holds it, sends it along, and signs in once more when the server answers with 401 or 403, or sends it on to another page, as many do with their page for signing in.

```json
"auth": {
  "session": {
    "path": "api/login",
    "form": { "username": "{user}", "password": "{password}" },
    "cookie": "SID"
  }
}
```

When the server needs several cookies, name them all: `"cookie": ["session", "xsrf"]`, 8 at most. All of them have to come with the answer to the sign-in, or it counts as not taken, so leave out those that only come sometimes; the log names the first that was missing. Name only those the server needs, and of them only secrets where you can: an answer with the text of a cookie in it isn't given to the code, so one such as `user=administrator` or `d=1` blocks every answer that says `administrator` or `d=1`. The connection then names the cookie. Together they have room for 8 KB, and they go only to the address of the connection. A cookie that comes with a later answer isn't taken. A package with such a list has to say in `needs` which Sidegrid it needs: `check` names the version.

Send a `body` in place of `form` when the server wants JSON. When the session comes in the answer and not as a cookie, say where it stands and how it goes along: `"at": "data.sid", "query": { "_sid": "{session}" }`. When the server says with 200 that the session is over, name the field: `"ended": { "at": "error.code", "is": [106, 119] }`. A name and password that weren't taken are tried again after half an hour, then after an hour, and so on up to a day, since some servers lock out whoever tries often. Saving the connection tries them at once. A key that is answered with 401 waits the same way. When something else of the connection got a yes with it, only the ask that was refused waits: the path may be closed to that key. When two were refused and none got a yes, or there is only one, all of them wait. An ask that worked before has all wait too, for a minute at first and up to half an hour. A 401 that your script catches counts as nothing, so let it through. When the server doesn't answer, or answers with 502, 503 or 504, it is tried again after a minute, and later each time up to half an hour. A command that is answered with another page isn't sent a second time, because it may have been done: give one the address that answers with 200. An answer that sends the app on to a page counts as signed in when the session comes with it. Give the page of the sign-in as `path`: whoever installs the plugin reads where the name and the password go.

**The key is optional.** Leave `required` out of the secret field. While it is empty, the header, the query word or the session that holds it isn't sent at all, also when it holds more than that, so one kind of connection does for a server with a key and one without.

**There is a picture for each item.** Write a `*` for the part of the path that differs, and return the whole path as the value. Encode the part: `` `api/items/${encodeURIComponent(id)}/cover?size=300` ``. A part with a slash, a `?`, a `#`, a `%` or a `;` in it isn't shown, encoded or not. What stands after the `?` has to be the same in both. A `*` in `pictures` always is such a pattern. Whoever installs the plugin is told of it.

```json
"pictures": ["api/items/*/cover?size=300"]
```

**A picture from `hosts` can be kept.** When its server says for how long it may be, it isn't fetched again in that time, an hour at most. Give a picture that changes another address.

**A question has to be sent.** Some servers take a search or a report only with POST. Name it under `get`, and only when it changes nothing there: whoever installs the plugin reads that you say so. Whatever changes something is a command. In `dev/answer.json` its answer stands under its path, or under its own name such as `report.top`, the ask and the name under `get`, when several are sent to one path.

```json
"get": { "top": { "path": "api/report", "method": "POST", "body": { "query": "SELECT title FROM plays LIMIT 3" } } }
```

**A command wants a form, or says no with 200.** `form` stands in the place of `body`. `done` names the field that says whether it worked, and `why` the one with the reason, which is then shown on the key.

```json
"send": { "method": "POST", "path": "api/pause", "form": { "ids": "{item}" } },
"done": { "at": "status", "is": true, "why": "error" }
```

**It is too much to ask for everything.** Let an ask watch the names that pages show. With the values `plays.*` and a widget whose details read `this.plays.{my.open}`, the ask is done as soon as somebody opens one, and `watched["plays.*"]` has what stands for the `*`, a list for each name you watch. It is written as in the name of a value: small letters, digits and dashes. Without an open page the list is empty. All lists together have 50 at most. Remotes aren't counted, and whoever installs the plugin is told that it watches.

```json
"asks": { "plays": { "every": 30, "watches": ["plays.*"], "then": { "plays": "games/{game}/plays" } } }
```

```js
export async function plays(_, { ask, watched }) {
  const shown = {};
  for (const game of watched["plays.*"]) shown[`plays.${game}`] = (await ask("plays", { game })).items;
  return shown;
}
```

To try it with `check`, put `"watched": { "plays.*": ["game-1"] }` in `dev/answer.json`.

**It has older readings.** Many servers keep their own history. Hand it over once, and graphs don't begin empty. Give an ask of its own `earlier`: for how many seconds each reading holds, which is how far apart the server keeps them. The function returns for each name a list of `[time, number]`, with the time in milliseconds since 1970.

```json
"asks": { "past": { "every": 60, "earlier": 300, "get": { "cpu": "api/history?hours=24" } } }
```

```js
export const past = ({ cpu }) => ({ cpu: cpu.map(({ time, load }) => [time * 1000, load * 100]) });
```

- It is for values with `history: true`. A field in a list has the name that a page reads it by, such as `disks.sda.used`, with the `key` in small letters, digits and dashes.
- It is asked once for each connection, as soon as the other asks were done, and never again once it worked, also after a new start or when the user clears the history. Only values that have a reading by then can take older ones; the rest is left out. When it fails, or nothing of what came can be used, it is tried again after ten minutes and later each time, 8 times until the next start. So nothing can wait for it with `after` or ask for it with `refresh`.
- Sidegrid takes only what is from before its own first reading of that value. What it measured itself always stays.
- The order doesn't matter: they are sorted by time. Of two with the same time the first counts. What lies in the future, or is older than 30 days, is left out.
- **A gap stays a gap.** Where the next reading is later than `earlier` says, nothing is drawn between them. Leave out what the server doesn't know, or write `null`, and never 0.
- Bring all older readings of a value with one ask. Of two asks only the first to come counts, and `check` says so.
- A connection has room for older readings of 100 values, 3,000 of each (the newest stay) and 30,000 in all, whatever the number of asks. That is less than 1 MB. Of a list only the items that have a history can take some: 32 at most. Ask for five minutes or an hour as one reading rather than for each second. An answer is 4 MB at most.

`check` tries the function with the answers in `dev/answer.json`. Such a package has to say in `needs` which Sidegrid it needs, and `check` names the version.

**It says by itself when something changes.** Keep a connection open with `live`, a WebSocket or server-sent events, and the values change at once. The app opens it, signs in and sends what `start` says. A function with the same name gets `messages`, all that came since the last call, and only reads them: it can't send or ask. A server often tells just what changed, so remember the rest in `kept`: change it in place, 1 MB at most. It is empty each time the connection was opened again. Until you know enough to show something, return `{}` and what is shown stays.

```json
"asks": { "states": { "every": 10, "whenDown": "changes", "get": { "all": "api/states" } } },
"live": {
  "changes": {
    "kind": "websocket",
    "path": "api/events",
    "signIn": {
      "send": { "type": "auth", "token": "{token}" },
      "done": { "at": "type", "is": "ready" },
      "refused": { "at": "type", "is": "denied" }
    },
    "start": [{ "type": "subscribe", "to": "states" }]
  }
}
```

```js
export function changes({ messages }, { kept }) {
  for (const { id, state } of messages) kept[id] = state;
  return shown(kept);
}
```

`whenDown` makes an ask stand in: it rests while the connection works and goes on when that is lost, so a server or a proxy that lets none through still works. Without one, the values are shown as old when the connection is lost, and are gone after `keep`. When the function throws, the connection is closed too, so throw when the server says no in a message. When a message only says that something changed, name an ask in `refresh` and leave the function out. Name in `refused` how the server says no to a key, or a wrong one is tried again too soon. `only` throws away what you don't need before it costs anything. While nobody looks at the values, the connection may be closed.

A package with `live` or `whenDown` needs a Sidegrid that knows them: say so in `sidegrid.json` with `"needs": { "sidegrid": "…" }`. `check` names the version. To try the function, put messages in `dev/answer.json`: `"live": { "changes": [{ "id": "door", "state": "open" }] }`. Whoever installs the plugin reads what `signIn` and `start` send, word for word, so keep it under 2,000 characters.

## A device that speaks SNMP

A NAS, a switch, a router, a printer or a UPS often answers over SNMP. Write `"speaks": "snmp"` on the connection. The app then asks for the version, the user and the passwords itself, so there is no `auth`, and your script never sees them.

```json
"connections": [
  {
    "id": "snmp", "title": "NAS over SNMP", "address": "yours", "speaks": "snmp", "example": "192.168.1.20",
    "setup": ["Open the control panel of your NAS and turn on SNMP.", "Add a user with SHA and AES."]
  }
],
"asks": {
  "about": { "every": 60, "get": { "system": { "oids": { "name": "1.3.6.1.2.1.1.5.0" } } } },
  "storage": {
    "every": 30,
    "get": { "volumes": { "table": "1.3.6.1.2.1.25.2.3.1", "columns": { "name": 3, "unit": 4, "size": 5, "used": 6 } } }
  },
  "traffic": {
    "every": 10,
    "get": {
      "ports": {
        "table": "1.3.6.1.2.1.31.1.1.1",
        "columns": { "name": 1, "in": { "column": 6, "as": "rate" }, "out": { "column": 10, "as": "rate" } }
      }
    }
  }
}
```

```js
export const storage = ({ volumes }) => ({
  volumes: volumes
    .filter((one) => one.name?.startsWith("/") && one.unit && one.size)
    .map((one) => ({
      id: one.index,
      name: one.name,
      size: one.unit * one.size,
      used: one.used === null ? null : one.unit * one.used,
    })),
});
```

- `oids` asks for single values, each by its whole OID, which mostly ends in `.0`. `table` is the entry of one table and `columns` the numbers of its columns. A larger part of what the device has, such as all of `1.3.6.1.2.1.25`, is refused. Each row also has `index`, a text.
- **What the device doesn't have is `null`.** Pass it on as `null` and never as 0: devices leave out a lot.
- **For a counter, write `"as": "rate"`.** The app works out how much it grows in a second. It is `null` the first time, after the device was started again, when the counter went back and after a long time without a reading, such as while the PC slept. Use the 64-bit columns where the device has them, such as 6 and 10 of `1.3.6.1.2.1.31.1.1.1`: a 32-bit counter is full after 34 seconds at 1 Gbit/s and begins again.
- A number above 9007199254740991 comes as text. So does a text, and one that isn't readable, such as a network address, comes as `{ "hex": "001132…" }`. A time comes in seconds.
- A device is only read. It has no `commands`, `live` or `pictures`, and no `then`: what is read all stands in `plugin.json`, and whoever installs the plugin reads it in words, such as "storage and memory" or "the command lines of running programs (can hold passwords)", or as an OID when nobody knows the words.
- `every` is 5 seconds or more. Ask for what hardly changes once a minute.
- The device has to be on the user's own network.

In `dev/answer.json` an answer stands under the ask and the name under `get`: `"storage.volumes": [{ "index": "1", "name": "/", "unit": 4096, "size": 1000, "used": 400 }]`. A package with this needs a Sidegrid that knows it: `check` names the version for `needs`.

## What makes a good plugin

- Each value has a `label`, because people choose values by name, and its base `unit`: `B/s`, never "MB/s". The widget shows it in whatever size fits.
- Say what the value ranges over with `min` and `max` (a number, or the name of another value), so a gauge or a bar knows its top. Give a value that can be set its `step` when it only goes in such steps, as a thermostat does. Give `levels` where a colour is worth it.
- Keep readings for graphs with `history: true`, on a value or on a field of a list. A list keeps them for each item by its `key`, for 32 items at most, and all lists of one plugin together for 128 fields of items. An item that goes keeps its place for a day, so use a `key` that stays the same.
- Words for people belong here, as a value of their own, such as a count and its noun, so a widget never shows "1 drives". Say a state as a `word` with `states`, so it has a colour and a word.
- A value is worked out once, here. Widgets only choose and arrange.
- Ask as little and as seldom as the values need: `every` is in seconds, and the `rate` of a connection holds the rest back.
- Ask for no address you don't need: `hosts` lists what pictures and clips come from.
- Bring only what is shown. One connection has room for 2,000 names and 16 MB of values, counted as they lie in memory, which is a few megabytes of JSON. All connections of one plugin together have 4,000 names. A path is at most 8 KB long. What is over is left out, and the connection or Sidegrid's log says so.
- Never put a key in a file. A secret is a `secret` field and is used only for signing in.

## Common mistakes

- Returning a name `plugin.json` does not declare. `check` suggests the right one.
- A value of another kind than declared: text where a number is declared.
- A word without an entry under `states`.
- A real key, address or name in `dev/answer.json`.
- A function whose name is not the name of an ask or of a connection under `live`.
