<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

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

# Reference

Everything a file of this kind may hold. Each thing is described once and linked where it is used.

## Plugin

plugin.json: what a plugin asks for and which values it brings. Readable without running it. What it may do is worked out from this file, so it can't be left out.

- `format` (`1`, needed): The version of the format.
- `connections` (list of Connection, needed): What the user adds.
- `hosts` (list of text): Other addresses its pictures and clips come from.
- `pictures` (list of text): Pictures and streams that need the sign-in: paths under the connection. The app fetches them. A * stands for one whole part of the path, such as Items/*/Images/Primary, and never for the first one, several, or anything after the ?.
- `asks` (object of Ask, by name, needed): What to ask, by name.
- `live` (object of LiveConnection, by name): Connections that stay open, by name. No name can also be one of asks.
- `values` (object of Value, by name, needed): Every value, by name. A widget reads them as this. and the name.
- `commands` (object of PluginCommand, by name): Every command, by name.

## Connection

Something the user adds: a server, an account or a place. The plugin runs once for each.

- `id` (Id, needed): What asks, commands and saved connections call this kind. Never change it once it is shared.
- `title` (text, needed): What it is, such as Proxmox server.
- `about` (text): A sentence more.
- `address` (`yours` or text, needed): yours: the user types where it is, on their own network. Or a fixed https address.
- `example` (text): With yours: what an address looks like.
- `speaks` (`snmp`): With yours: how the device is asked, when not over the web. snmp: a NAS, a switch, a router or a UPS, which can only be read. The app asks for the version, the user and the passwords itself, so there is no auth.
- `auth` (Auth): How it signs in. Left out: not at all.
- `fields` (list of ConnectionField): What else the user fills in. Secrets are only used for signing in.
- `rate` (RequestLimit): How many requests the service allows in what time. The app holds the rest back.
- `setup` (list of text): How to get the key or turn it on, step by step.
- `help` (a web address starting with `https://`): A page that explains more.

## Auth

How a connection signs in. The app does it. The plugin's code never sees the key. A sign-in whose secret was left empty is not sent.

- `bearer`: BearerAuth. An object with `bearer`.
- `basic`: BasicAuth. An object with `basic`.
- `headers`: HeaderAuth. An object with `headers`.
- `query`: QueryAuth. An object with `query`.
- `session`: SessionAuth. An object with `session`.

## BearerAuth

- `bearer` (text, needed): A token in the Authorization header: the id of a secret field.

## BasicAuth

- `basic` (list of text, needed): A name and a password: the ids of a text and a secret field.

## HeaderAuth

- `headers` (object of text, by name, needed): Headers and what they hold, with fields in braces: { "Authorization": "PVEAPIToken={user}={key}" }.

## QueryAuth

- `query` (object of text, by name, needed): Words in the address and what they hold, with fields in braces: { "apikey": "{key}" }.

## SessionAuth

- `session` (SessionLogin, needed): Signs in with a name and a password, and goes on with what the server gives for them. When the server no longer takes that, the app signs in once more.

## SessionLogin

Signs in with a name and a password, and goes on with what the server gives for them. When the server no longer takes that, the app signs in once more.

- `path` (text, needed): Where the name and the password go, always by POST.
- `form` (Form): What is sent there, with fields in braces: { "username": "{user}", "password": "{password}" }. Only here and in body may a secret be sent.
- `body` (object): The same as JSON, in place of form.
- `cookie` (text or list of text): The name of the cookie that comes back, or a list of names when the server needs several. All of them have to come. They go along with every request.
- `at` (text): In place of cookie: where the session stands in the JSON that comes back, such as data.sid. It is sent as headers or query say.
- `headers` (object of text, by name): With at: headers that hold it, as {session}.
- `query` (object of text, by name): With at: words in the address that hold it, as {session}.
- `ended` (SessionOver): For a server that says so in an answer of 200. An answer of 401 or 403, or one that sends the app on to another page, always means it.

## Form

Sent as a web form (application/x-www-form-urlencoded). Names in braces are filled in, and a part whose name has nothing is left out.

The names: text.

What each takes: text.

## SessionOver

For a server that says so in an answer of 200. An answer of 401 or 403, or one that sends the app on to another page, always means it.

- `at` (text, needed): Where a field stands in the JSON, such as error.code.
- `is` (text, number or `true` or `false` or list of text, number or `true` or `false`, needed): The session is over when it is this, or one of these.

## ConnectionField

Something the user fills in for a connection.

- `type: text`: TextField. Text.
- `type: secret`: SecretField. A key or a password.
- `type: number`: NumberField. A number.
- `type: switch`: SwitchField. On or off.
- `type: choice`: ChoiceField. One of several.
- `type: words`: WordsField. Several words, such as the symbols of a watchlist.

Every one of them also has:

- `id` (Id, needed): What braces and the plugin call it. Never change it once it is shared.
- `title` (text, needed): The name people see.
- `hint` (text): A sentence more.

## TextField

Text.

- `type` (`text`, needed): Which kind of field.
- `default` (text): What it is until somebody changes it.
- `required` (`true` or `false`): Has to be filled in.

It also has the fields every form of ConnectionField has.

## SecretField

A key or a password. Kept sealed on this PC, and never given to the plugin's code.

- `type` (`secret`, needed): Which kind of field.
- `required` (`true` or `false`): Has to be filled in.

It also has the fields every form of ConnectionField has.

## NumberField

A number.

- `type` (`number`, needed): Which kind of field.
- `default` (number): What it is until somebody changes it.
- `min` (number): The lowest it can be.
- `max` (number): The highest it can be.
- `unit` (Unit): Shown after the number.

It also has the fields every form of ConnectionField has.

## SwitchField

On or off.

- `type` (`switch`, needed): Which kind of field.
- `default` (`true` or `false`, needed): Whether it is on until somebody changes it.

It also has the fields every form of ConnectionField has.

## ChoiceField

One of several.

- `type` (`choice`, needed): Which kind of field.
- `default` (text, needed): The value that is chosen until somebody changes it.
- `options` (list of FieldOption, needed): What there is to choose from.

It also has the fields every form of ConnectionField has.

## FieldOption

- `value` (text, needed): What the plugin gets.
- `title` (text, needed): The name people see.

## WordsField

Several words, such as the symbols of a watchlist.

- `type` (`words`, needed): Which kind of field.
- `default` (list of text): Which words are there until somebody changes them.
- `max` (whole number (1 to 100)): At most this many.

It also has the fields every form of ConnectionField has.

## RequestLimit

How many requests the service allows in what time. The app holds the rest back.

- `requests` (whole number (1 to 10000), needed): At most this many requests.
- `seconds` (number (1 to 86400), needed): In so many seconds.

## Ask

What is asked together, and how often. plugin.js has a function with the same name that turns the answers into values. It gets the answers by the names in get, and in its second argument `last`: the raw answers of the asks that came before, as the server sent them, by ask name and then answer name (last.storage.volumes). An ask whose answer is missing is not in last.

- `every` (number (1 to 86400), needed): Seconds between.
- `keep` (number (1 to 604800)): Seconds until the last reading is too old to show. Ten times every when left out.
- `after` (text): The ask that has to be done before this one, by its name.
- `whenDown` (text): The connection under `live` that this ask stands in for, by its name. It rests while that one works.
- `connection` (Id): Which kind of connection this is for, when there are several kinds.
- `get` (object of Request, by name): What to ask, by the name the answer gets.
- `then` (object of text, by name): What the function may ask afterwards, such as once for each server: nodes/{node}/status.
- `watches` (list of text): Names under values with one *, such as plays.*. The function gets in its second argument `watched`: for each of these names a list of what stands for its * in what open pages show now, as watched["plays.*"]. 50 at most in all. When there is a new one, the ask is done at once. Whoever installs the plugin is told of it.
- `earlier` (number (10 to 86400)): For older readings, so that graphs don't begin empty: for how many seconds each one holds, such as 300. The ask is then done once for each connection, and never again once it worked. Its function returns for each name a list of [time, number] in place of a value, such as { "cpu": [[1767225600000, 12], [1767225900000, 15]] }. Only for values with history, up to 30 days back, and only from before Sidegrid's own first reading. All such asks of a connection together have room for 100 values and 30,000 readings, 3,000 of each, and one value takes them from one ask.

## Request

One question to the connection: a path under its address, in which fields and names in braces are filled in. Of a device that speaks SNMP: values or a table.

It is one of:

- text
- RequestOptions
- SnmpValues
- SnmpTable

## RequestOptions

- `path` (text, needed): Where it goes: a path under the address of the connection. Fields and names in braces are filled in.
- `mayFail` (`true` or `false`): true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it.
- `as` (`json` or `text`): How the answer is read. json when left out.
- `method` (`POST`): Only for a question that has to be sent and changes nothing on the server. Whoever installs the plugin is told of it. Left out: GET.
- `body` (object): With POST: sent as JSON. Fields in braces are filled in.
- `form` (Form): With POST: sent as a form, in place of body.

## SnmpValues

- `oids` (object of SnmpValue, by name, needed): With snmp: single values, by the names the function gets them by. What the device doesn't have is null.
- `mayFail` (`true` or `false`): true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it.

## SnmpValue

One value of a device, by its OID with all its parts, such as 1.3.6.1.2.1.1.5.0.

It is one of:

- text
- SnmpValueOptions

## SnmpValueOptions

- `oid` (text, needed): Which one.
- `as` (`rate`): rate: how much a counter grows in a second. The app works it out of two readings and the device's own clock. null the first time, after the device was started again, and when the counter went back.

## SnmpTable

- `table` (text, needed): With snmp: the entry of a table, such as 1.3.6.1.2.1.2.2.1. The function gets a list with a row for each, which has `index`, a text, and the columns by their names. What the device doesn't have is null.
- `columns` (object of SnmpColumn, by name, needed): Its columns, by name. None can be called index.
- `most` (whole number (1 to 1024)): So many rows at most. 256 when left out.
- `mayFail` (`true` or `false`): true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it.

## SnmpColumn

One column of a table, by its number.

It is one of:

- whole number (1 to 4294967295)
- SnmpColumnOptions

## SnmpColumnOptions

- `column` (whole number (1 to 4294967295), needed): Which one.
- `as` (`rate`): rate: how much a counter grows in a second. The app works it out of two readings and the device's own clock. null the first time, after the device was started again, and when the counter went back.

## LiveConnection

A connection that stays open, so a change is seen at once. The app opens it, signs in and sends what is written here. plugin.js has a function with the same name, which can't send anything. It gets `messages`, all that came since the last call, and in its second argument `kept`: what it writes there it has again at the next call, 1 MB at most, and it is empty each time the connection was opened again.

- `kind` (`websocket` or `events`, needed): A WebSocket, or server-sent events. An event is given as { event, id, data }.
- `path` (text, needed): Where it is: a path under the address of the connection. Fields are filled in, and never a secret.
- `connection` (Id): Which kind of connection this is for, when there are several kinds.
- `after` (text): The ask that is done each time before it is opened. In `last` is only the answer of this one.
- `keep` (number (1 to 604800)): Seconds until the last reading is too old to show, from when the connection was lost. 60 when left out. While it is open, no reading gets old.
- `signIn` (LiveSignIn): For a server that is signed in to with a message. Only for a WebSocket. What `auth` of the connection says goes along anyway when it is opened.
- `start` (list of object): What is sent when it is open and signed in, as JSON, with fields in braces and never a secret. Only for a WebSocket.
- `as` (`json` or `text`): How a message is given to the function, and of an event its data. json when left out.
- `only` (LiveMatch): Hand on only these messages. The others are thrown away at once, so a busy server costs little.
- `refresh` (text): The ask that is done again when a message came, at most once a second. The function can then be left out.
- `watches` (list of text): As in an ask. When there is a new name, the function is called with no messages.

## LiveSignIn

For a server that is signed in to with a message. Only for a WebSocket. What `auth` of the connection says goes along anyway when it is opened.

- `when` (LiveMatch): The message of the server to wait for. Left out: right after opening.
- `send` (object, needed): What is sent as JSON, with fields in braces: { "type": "auth", "token": "{token}" }. Only here may a secret be sent.
- `done` (LiveMatch, needed): The message that says that it is signed in. Nothing that comes before it reaches the function.
- `refused` (LiveMatch): The message that says no. It is then tried again after half an hour, and later each time up to a day.

## LiveMatch

Which message is meant: one that has this in a field.

- `at` (text, needed): Where the field stands in the JSON of the message, such as type.
- `is` (text, number or `true` or `false` or list of text, number or `true` or `false`, needed): What the field is, or one of these.

## Value

What is known about a value before it has been read: its type, unit, scale and name.

- `label` (text): The name people see when they choose a value.
- `short` (text): A shorter name for tight places, such as CPU for the processor's load: alerts show it, including on the island. If omitted, the label is used. Fields of a list don't need one: alerts show the name of the row.
- `icon` (IconName): The icon of what it is about, for an alert that says it. Left out: none, or the one of its unit.
- `type` (`number`, `text`, `word`, `bool`, `time`, `list`, `series`, `picture`, `video`, `color`, `meter` or `id`): Left out, it's a number. time is milliseconds since 1970. Default: `number`.
- `unit` (Unit): What the number is in.
- `network` (`true` or `false`): A speed over a network, in B/s. It's written in bits a second when the user has chosen that. Left out: false.
- `min` (number, `auto` or ValueName): The lowest it can be.
- `max` (number, `auto` or ValueName): The highest it can be. A gauge or a bar needs one.
- `step` (number (at least 0.001) or ValueName): What it goes in, in its own unit, such as 0.5 for a thermostat that goes in half degrees: a number, or the name of a value. What moves it, such as a fader, goes in these steps, counted from its lowest, and reaches its highest too. A value between two steps is shown as it is. Left out, or when that value isn't above 0: as finely as it is written.
- `levels` (Levels): When it is worth a colour.
- `format` (ValueFormat): How it is written.
- `states` (object of StateWord, by name): What each word means.
- `map` (object of text, by name): What people read for each word.
- `history` (`true` or `false`): Keeps its readings, for graphs and for @min, @mean and @max. On a field of a list it keeps them for each item, by the item's key, such as gpus.\<key>.load.
- `together` (`sum`, `max`, `min` or `mean`): How it's joined when a widget shows several connections.
- `private` (`true` or `false`): Asks before a widget from a package may show it. For notifications, appointments and agents.
- `key` (Id): For a list: the field that names an item. It stays the same for the same item, as its readings are kept by it.
- `fields` (object of Value, by name): For a list: what each item has.

## Levels

When a number is worth a colour. A name shared by the whole app (load, temp, drive-temp, full), or the numbers each level starts at, in the value's own unit. Without any of them it never has a colour.

It is one of:

- `load`, `temp`, `drive-temp` or `full`
- an object, with the fields below

- `lit` (number): Worth a look.
- `warning` (number): Not good.
- `danger` (number): Wrong.
- `low` (`true`): Low is what's bad: each level starts at its number and goes down.

## PluginCommand

Something the plugin can do. The app sends it, so what it does can be read here.

- `title` (text, needed): What it does, as on a key.
- `about` (text): A sentence more.
- `with` (object of CommandParameter, by name): What it needs to know.
- `confirm` (`hold` or `twice`): Has to be held, or touched twice. A widget can't leave that out.
- `send` (SendRequest, needed): What is sent to the connection.
- `connection` (Id): Which kind of connection this is for, when there are several kinds.
- `refresh` (text): The ask that is done again right after, by its name, so the change is seen at once.
- `done` (CommandDone): For a server that answers with 200 also when it refuses. Without it, every such answer means that it was done.

## CommandParameter

One thing a command needs to know: its type as a word, or the type with more. As a word it can be left out.

It is one of:

- `text`, `number` or `bool`
- Parameter

## Parameter

- `type` (`text`, `number` or `bool`, needed): What it takes.
- `required` (`true` or `false`): true: the command isn't sent without it. false: it does without. Left out: the same as false, and the checker asks about it when send uses it.
- `is` (`color`): What the text holds. color: one color, such as #ff8800. It stays when a layout is shared, where other text is taken out. This is for Sidegrid's own commands: in a package it changes nothing, and versions of Sidegrid that don't know it refuse the package.
- `about` (text): What it is.

## SendRequest

What is sent to the connection.

- `method` (`POST`, `PUT`, `PATCH` or `DELETE`, needed): How it is sent.
- `path` (text, needed): Where it goes: a path under the address of the connection. Names in braces are filled in.
- `body` (object): Sent as JSON. Names in braces are filled in.
- `form` (Form): Sent as a form, in place of body. Only with POST.

## CommandDone

For a server that answers with 200 also when it refuses. Without it, every such answer means that it was done.

- `at` (text, needed): Where a field stands in the JSON that comes back, such as status.
- `is` (text, number or `true` or `false` or list of text, number or `true` or `false`, needed): It was done when the field is this, or one of these.
- `why` (text): Where the reason stands when it wasn't, such as error. Left out: the text of the field itself.

## Answer

dev/answer.json: saved answers, so a plugin can be tried without its server. Never packed. Made-up names and addresses only.

- `connection` (Id): Which kind of connection it's for, when there are several kinds.
- `fields` (object): What the user would have filled in. Never a real secret.
- `answers` (object, needed): Each path that is asked, with its answer. null when it isn't there. A question that is sent can have its own name in place of its path, such as report.top: the ask, a dot, and the name under get.
- `watched` (object of list of text, by name): What an ask with watches is told that pages show, by the name as it stands in watches.
- `live` (object of list of object, list, text, number or `true` or `false`, by name): The messages of each connection under live, by its name. They are given to the function one after the other, as after signing in.

## Names and words

### IconName

The icons that come with Sidegrid. A theme may redraw any of them.

The words: `alert`, `back`, `battery`, `bell`, `bluetooth`, `bolt`, `box`, `calendar`, `camera`, `chart`, `chat`, `check`, `clear`, `clock`, `close`, `cloud`, `coin`, `cpu`, `database`, `disk`, `down`, `download`, `drizzle`, `drop`, `eye`, `fan`, `file`, `fog`, `folder`, `full-screen`, `game`, `gear`, `globe`, `gpu`, `headphones`, `headset`, `heart`, `heat`, `home`, `key`, `keyboard`, `laptop`, `light`, `link`, `list`, `lock`, `memory`, `mic`, `monitor`, `moon`, `mouse`, `music`, `mute`, `network`, `news`, `next`, `pause`, `phone`, `picture`, `play`, `plus`, `power`, `prev`, `rain`, `record`, `refresh`, `robot`, `scene`, `search`, `server`, `shield`, `sliders`, `snow`, `speaker`, `star`, `storm`, `sun`, `terminal`, `timer`, `train`, `trophy`, `unlock`, `up`, `upload`, `usb`, `user`, `users`, `video`, `volume`, `weather`, `wifi`, `wind`.

### Id

A name: small letters, digits and dashes, at most 48, not starting with a dash.

### StateWord

What a state means. current is the one that's chosen, or going on now. up and down only say which way something went: they have the colours of ok and danger, and are never an alarm. The theme decides how it looks.

The words: `ok`, `info`, `warning`, `danger`, `on`, `off`, `current`, `up`, `down`.

### Unit

The base unit of a number. Always this one, never a multiple: B/s and not KB/s, m and not km, Wh and not kWh. What is large or small is written in a unit that fits: 1500 m as 1.5 km, 0.4 m as 40 cm. B counts in thousands, iB in 1024. mm stays mm, as for rain.

The words: `%`, `°C`, `W`, `V`, `A`, `Hz`, `rpm`, `bpm`, `fps`, `B`, `iB`, `B/s`, `bit/s`, `s`, `ms`, `m/s`, `m`, `mm`, `g`, `l`, `Wh`, `ppm`, `lx`, `hPa`, `usd`, `dB`.

### ValueFormat

How a value is written. Left out, the unit decides. Of a moment, y, mo and md are the whole years, months and days between it and now, and calendar the two largest of them.

The words: `int`, `1`, `2`, `3`, `compact`, `signed`, `time`, `hours`, `days`, `ago`, `until`, `clock`, `seconds`, `short`, `day`, `daynumber`, `weekday`, `letter`, `date`, `month`, `calendar`, `y`, `mo`, `md`, `d`, `h`, `m`, `s`.

### ValueName

The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open. A part can be filled in: this.games.{set.league}. When a choice fills in all of it, its option none stands for no value. In a screen, a plugin's value is pkg.publisher.name.connection.path, with your own connection's name; in a package's ready-made screen the connection is *, which stands for the one the app asks for when the screen is added.
