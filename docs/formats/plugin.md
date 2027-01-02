<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The plugin file

`plugin/plugin.json` says what a plugin asks for and which values it brings, so what it may do can be read without running it.

## An example

A plugin with one connection that asks for a token, one ask, two values and a command.

```json
{
  "format": 1,
  "connections": [
    {
      "id": "cloud",
      "title": "Cloud account",
      "address": "https://api.example.com",
      "auth": { "bearer": "token" },
      "fields": [{ "type": "secret", "id": "token", "title": "Token" }]
    }
  ],
  "asks": { "account": { "every": 30, "connection": "cloud", "get": { "me": "me" } } },
  "values": {
    "account.name": { "label": "Account", "type": "text" },
    "cpu": {
      "label": "CPU",
      "unit": "%",
      "min": 0,
      "max": 100,
      "levels": "load",
      "format": "1",
      "history": true,
      "together": "mean"
    }
  },
  "commands": {
    "refresh": {
      "title": "Refresh the account",
      "connection": "cloud",
      "confirm": "twice",
      "send": { "method": "PUT", "path": "me/refresh" }
    }
  }
}
```

From `crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/plugin/plugin.json`, cut down.

Back to [the index](README.md).

## Plugin

plugin.json: what a plugin asks for and which values it brings. Readable without running it. What it may do is worked out from this file, so it can't be left out.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `connections` | list of [Connection](#connection) | What the user adds. | yes |
| `hosts` | list of text | Other addresses its pictures and clips come from. | no |
| `pictures` | list of text | Pictures and streams that need the sign-in: paths under the connection. The app fetches them. A * stands for one whole part of the path, such as Items/*/Images/Primary, and never for the first one, several, or anything after the ?. | no |
| `asks` | object of [Ask](#ask), by name | What to ask, by name. | yes |
| `live` | object of [LiveConnection](#liveconnection), by name | Connections that stay open, by name. No name can also be one of asks. | no |
| `values` | object of [Value](values.md#value), by name | Every value, by name. A widget reads them as this. and the name. | yes |
| `commands` | object of [PluginCommand](#plugincommand), by name | Every command, by name. | no |

## Connection

Something the user adds: a server, an account or a place. The plugin runs once for each.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What asks, commands and saved connections call this kind. Never change it once it is shared. | yes |
| `title` | text | What it is, such as Proxmox server. | yes |
| `about` | text | A sentence more. | no |
| `address` | `yours` or text | yours: the user types where it is, on their own network. Or a fixed https address. | yes |
| `example` | text | With yours: what an address looks like. | no |
| `speaks` | `snmp` | With yours: how the device is asked, when not over the web. snmp: a NAS, a switch, a router or a UPS, which can only be read. The app asks for the version, the user and the passwords itself, so there is no auth. | no |
| `auth` | [Auth](#auth) | How it signs in. Left out: not at all. | no |
| `fields` | list of [ConnectionField](#connectionfield) | What else the user fills in. Secrets are only used for signing in. | no |
| `rate` | [RequestLimit](#requestlimit) | How many requests the service allows in what time. The app holds the rest back. | no |
| `setup` | list of text | How to get the key or turn it on, step by step. | no |
| `help` | a web address starting with `https://` | A page that explains more. | no |

## Auth

How a connection signs in. The app does it. The plugin's code never sees the key. A sign-in whose secret was left empty is not sent.

| Starts with | Form | What it is |
| --- | --- | --- |
| `bearer` | [BearerAuth](#bearerauth) | An object with `bearer`. |
| `basic` | [BasicAuth](#basicauth) | An object with `basic`. |
| `headers` | [HeaderAuth](#headerauth) | An object with `headers`. |
| `query` | [QueryAuth](#queryauth) | An object with `query`. |
| `session` | [SessionAuth](#sessionauth) | An object with `session`. |

## BearerAuth

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `bearer` | text | A token in the Authorization header: the id of a secret field. | yes |

## BasicAuth

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `basic` | list of text | A name and a password: the ids of a text and a secret field. | yes |

## HeaderAuth

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `headers` | object of text, by name | Headers and what they hold, with fields in braces: { "Authorization": "PVEAPIToken={user}={key}" }. | yes |

## QueryAuth

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `query` | object of text, by name | Words in the address and what they hold, with fields in braces: { "apikey": "{key}" }. | yes |

## SessionAuth

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `session` | [SessionLogin](#sessionlogin) | Signs in with a name and a password, and goes on with what the server gives for them. When the server no longer takes that, the app signs in once more. | yes |

## SessionLogin

Signs in with a name and a password, and goes on with what the server gives for them. When the server no longer takes that, the app signs in once more.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `path` | text | Where the name and the password go, always by POST. | yes |
| `form` | [Form](#form) | What is sent there, with fields in braces: { "username": "{user}", "password": "{password}" }. Only here and in body may a secret be sent. | no |
| `body` | object | The same as JSON, in place of form. | no |
| `cookie` | text or list of text | The name of the cookie that comes back, or a list of names when the server needs several. All of them have to come. They go along with every request. | no |
| `at` | text | In place of cookie: where the session stands in the JSON that comes back, such as data.sid. It is sent as headers or query say. | no |
| `headers` | object of text, by name | With at: headers that hold it, as {session}. | no |
| `query` | object of text, by name | With at: words in the address that hold it, as {session}. | no |
| `ended` | [SessionOver](#sessionover) | For a server that says so in an answer of 200. An answer of 401 or 403, or one that sends the app on to another page, always means it. | no |

## Form

Sent as a web form (application/x-www-form-urlencoded). Names in braces are filled in, and a part whose name has nothing is left out.

The names: text.

What each takes: text.

## SessionOver

For a server that says so in an answer of 200. An answer of 401 or 403, or one that sends the app on to another page, always means it.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `at` | text | Where a field stands in the JSON, such as error.code. | yes |
| `is` | text, number or `true` or `false` or list of text, number or `true` or `false` | The session is over when it is this, or one of these. | yes |

## ConnectionField

Something the user fills in for a connection.

| Starts with | Form | What it is |
| --- | --- | --- |
| `type: text` | [TextField](#textfield) | Text. |
| `type: secret` | [SecretField](#secretfield) | A key or a password. |
| `type: number` | [NumberField](#numberfield) | A number. |
| `type: switch` | [SwitchField](#switchfield) | On or off. |
| `type: choice` | [ChoiceField](#choicefield) | One of several. |
| `type: words` | [WordsField](#wordsfield) | Several words, such as the symbols of a watchlist. |

Every one of them also has:

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What braces and the plugin call it. Never change it once it is shared. | yes |
| `title` | text | The name people see. | yes |
| `hint` | text | A sentence more. | no |

## TextField

Text.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `text` | Which kind of field. | yes |
| `default` | text | What it is until somebody changes it. | no |
| `required` | `true` or `false` | Has to be filled in. | no |

It also has the fields every form of [ConnectionField](#connectionfield) has.

## SecretField

A key or a password. Kept sealed on this PC, and never given to the plugin's code.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `secret` | Which kind of field. | yes |
| `required` | `true` or `false` | Has to be filled in. | no |

It also has the fields every form of [ConnectionField](#connectionfield) has.

## NumberField

A number.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `number` | Which kind of field. | yes |
| `default` | number | What it is until somebody changes it. | no |
| `min` | number | The lowest it can be. | no |
| `max` | number | The highest it can be. | no |
| `unit` | [Unit](README.md#unit) | Shown after the number. | no |

It also has the fields every form of [ConnectionField](#connectionfield) has.

## SwitchField

On or off.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `switch` | Which kind of field. | yes |
| `default` | `true` or `false` | Whether it is on until somebody changes it. | yes |

It also has the fields every form of [ConnectionField](#connectionfield) has.

## ChoiceField

One of several.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `choice` | Which kind of field. | yes |
| `default` | text | The value that is chosen until somebody changes it. | yes |
| `options` | list of [FieldOption](#fieldoption) | What there is to choose from. | yes |

It also has the fields every form of [ConnectionField](#connectionfield) has.

## FieldOption

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `value` | text | What the plugin gets. | yes |
| `title` | text | The name people see. | yes |

## WordsField

Several words, such as the symbols of a watchlist.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `words` | Which kind of field. | yes |
| `default` | list of text | Which words are there until somebody changes them. | no |
| `max` | whole number (1 to 100) | At most this many. | no |

It also has the fields every form of [ConnectionField](#connectionfield) has.

## RequestLimit

How many requests the service allows in what time. The app holds the rest back.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `requests` | whole number (1 to 10000) | At most this many requests. | yes |
| `seconds` | number (1 to 86400) | In so many seconds. | yes |

## Ask

What is asked together, and how often. plugin.js has a function with the same name that turns the answers into values. It gets the answers by the names in get, and in its second argument `last`: the raw answers of the asks that came before, as the server sent them, by ask name and then answer name (last.storage.volumes). An ask whose answer is missing is not in last.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `every` | number (1 to 86400) | Seconds between. | yes |
| `keep` | number (1 to 604800) | Seconds until the last reading is too old to show. Ten times every when left out. | no |
| `after` | text | The ask that has to be done before this one, by its name. | no |
| `whenDown` | text | The connection under `live` that this ask stands in for, by its name. It rests while that one works. | no |
| `connection` | [Id](README.md#id) | Which kind of connection this is for, when there are several kinds. | no |
| `get` | object of [Request](#request), by name | What to ask, by the name the answer gets. | no |
| `then` | object of text, by name | What the function may ask afterwards, such as once for each server: nodes/{node}/status. | no |
| `watches` | list of text | Names under values with one *, such as plays.*. The function gets in its second argument `watched`: for each of these names a list of what stands for its * in what open pages show now, as watched["plays.*"]. 50 at most in all. When there is a new one, the ask is done at once. Whoever installs the plugin is told of it. | no |
| `earlier` | number (10 to 86400) | For older readings, so that graphs don't begin empty: for how many seconds each one holds, such as 300. The ask is then done once for each connection, and never again once it worked. Its function returns for each name a list of [time, number] in place of a value, such as { "cpu": [[1767225600000, 12], [1767225900000, 15]] }. Only for values with history, up to 30 days back, and only from before Sidegrid's own first reading. All such asks of a connection together have room for 100 values and 30,000 readings, 3,000 of each, and one value takes them from one ask. | no |

## Request

One question to the connection: a path under its address, in which fields and names in braces are filled in. Of a device that speaks SNMP: values or a table.

It is one of:

- text
- [RequestOptions](#requestoptions)
- [SnmpValues](#snmpvalues)
- [SnmpTable](#snmptable)

## RequestOptions

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `path` | text | Where it goes: a path under the address of the connection. Fields and names in braces are filled in. | yes |
| `mayFail` | `true` or `false` | true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it. | no |
| `as` | `json` or `text` | How the answer is read. json when left out. | no |
| `method` | `POST` | Only for a question that has to be sent and changes nothing on the server. Whoever installs the plugin is told of it. Left out: GET. | no |
| `body` | object | With POST: sent as JSON. Fields in braces are filled in. | no |
| `form` | [Form](#form) | With POST: sent as a form, in place of body. | no |

## SnmpValues

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `oids` | object of [SnmpValue](#snmpvalue), by name | With snmp: single values, by the names the function gets them by. What the device doesn't have is null. | yes |
| `mayFail` | `true` or `false` | true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it. | no |

## SnmpValue

One value of a device, by its OID with all its parts, such as 1.3.6.1.2.1.1.5.0.

It is one of:

- text
- [SnmpValueOptions](#snmpvalueoptions)

## SnmpValueOptions

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `oid` | text | Which one. | yes |
| `as` | `rate` | rate: how much a counter grows in a second. The app works it out of two readings and the device's own clock. null the first time, after the device was started again, and when the counter went back. | no |

## SnmpTable

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `table` | text | With snmp: the entry of a table, such as 1.3.6.1.2.1.2.2.1. The function gets a list with a row for each, which has `index`, a text, and the columns by their names. What the device doesn't have is null. | yes |
| `columns` | object of [SnmpColumn](#snmpcolumn), by name | Its columns, by name. None can be called index. | yes |
| `most` | whole number (1 to 1024) | So many rows at most. 256 when left out. | no |
| `mayFail` | `true` or `false` | true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it. | no |

## SnmpColumn

One column of a table, by its number.

It is one of:

- whole number (1 to 4294967295)
- [SnmpColumnOptions](#snmpcolumnoptions)

## SnmpColumnOptions

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `column` | whole number (1 to 4294967295) | Which one. | yes |
| `as` | `rate` | rate: how much a counter grows in a second. The app works it out of two readings and the device's own clock. null the first time, after the device was started again, and when the counter went back. | no |

## LiveConnection

A connection that stays open, so a change is seen at once. The app opens it, signs in and sends what is written here. plugin.js has a function with the same name, which can't send anything. It gets `messages`, all that came since the last call, and in its second argument `kept`: what it writes there it has again at the next call, 1 MB at most, and it is empty each time the connection was opened again.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `kind` | `websocket` or `events` | A WebSocket, or server-sent events. An event is given as { event, id, data }. | yes |
| `path` | text | Where it is: a path under the address of the connection. Fields are filled in, and never a secret. | yes |
| `connection` | [Id](README.md#id) | Which kind of connection this is for, when there are several kinds. | no |
| `after` | text | The ask that is done each time before it is opened. In `last` is only the answer of this one. | no |
| `keep` | number (1 to 604800) | Seconds until the last reading is too old to show, from when the connection was lost. 60 when left out. While it is open, no reading gets old. | no |
| `signIn` | [LiveSignIn](#livesignin) | For a server that is signed in to with a message. Only for a WebSocket. What `auth` of the connection says goes along anyway when it is opened. | no |
| `start` | list of object | What is sent when it is open and signed in, as JSON, with fields in braces and never a secret. Only for a WebSocket. | no |
| `as` | `json` or `text` | How a message is given to the function, and of an event its data. json when left out. | no |
| `only` | [LiveMatch](#livematch) | Hand on only these messages. The others are thrown away at once, so a busy server costs little. | no |
| `refresh` | text | The ask that is done again when a message came, at most once a second. The function can then be left out. | no |
| `watches` | list of text | As in an ask. When there is a new name, the function is called with no messages. | no |

## LiveSignIn

For a server that is signed in to with a message. Only for a WebSocket. What `auth` of the connection says goes along anyway when it is opened.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `when` | [LiveMatch](#livematch) | The message of the server to wait for. Left out: right after opening. | no |
| `send` | object | What is sent as JSON, with fields in braces: { "type": "auth", "token": "{token}" }. Only here may a secret be sent. | yes |
| `done` | [LiveMatch](#livematch) | The message that says that it is signed in. Nothing that comes before it reaches the function. | yes |
| `refused` | [LiveMatch](#livematch) | The message that says no. It is then tried again after half an hour, and later each time up to a day. | no |

## LiveMatch

Which message is meant: one that has this in a field.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `at` | text | Where the field stands in the JSON of the message, such as type. | yes |
| `is` | text, number or `true` or `false` or list of text, number or `true` or `false` | What the field is, or one of these. | yes |

## PluginCommand

Something the plugin can do. The app sends it, so what it does can be read here.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `title` | text | What it does, as on a key. | yes |
| `about` | text | A sentence more. | no |
| `with` | object of [CommandParameter](#commandparameter), by name | What it needs to know. | no |
| `confirm` | `hold` or `twice` | Has to be held, or touched twice. A widget can't leave that out. | no |
| `send` | [SendRequest](#sendrequest) | What is sent to the connection. | yes |
| `connection` | [Id](README.md#id) | Which kind of connection this is for, when there are several kinds. | no |
| `refresh` | text | The ask that is done again right after, by its name, so the change is seen at once. | no |
| `done` | [CommandDone](#commanddone) | For a server that answers with 200 also when it refuses. Without it, every such answer means that it was done. | no |

## CommandParameter

One thing a command needs to know: its type as a word, or the type with more. As a word it can be left out.

It is one of:

- `text`, `number` or `bool`
- [Parameter](#parameter)

## Parameter

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `type` | `text`, `number` or `bool` | What it takes. | yes |
| `required` | `true` or `false` | true: the command isn't sent without it. false: it does without. Left out: the same as false, and the checker asks about it when send uses it. | no |
| `is` | `color` | What the text holds. color: one color, such as #ff8800. It stays when a layout is shared, where other text is taken out. This is for Sidegrid's own commands: in a package it changes nothing, and versions of Sidegrid that don't know it refuse the package. | no |
| `about` | text | What it is. | no |

## SendRequest

What is sent to the connection.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `method` | `POST`, `PUT`, `PATCH` or `DELETE` | How it is sent. | yes |
| `path` | text | Where it goes: a path under the address of the connection. Names in braces are filled in. | yes |
| `body` | object | Sent as JSON. Names in braces are filled in. | no |
| `form` | [Form](#form) | Sent as a form, in place of body. Only with POST. | no |

## CommandDone

For a server that answers with 200 also when it refuses. Without it, every such answer means that it was done.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `at` | text | Where a field stands in the JSON that comes back, such as status. | yes |
| `is` | text, number or `true` or `false` or list of text, number or `true` or `false` | It was done when the field is this, or one of these. | yes |
| `why` | text | Where the reason stands when it wasn't, such as error. Left out: the text of the field itself. | no |

## Answer

dev/answer.json: saved answers, so a plugin can be tried without its server. Never packed. Made-up names and addresses only.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `connection` | [Id](README.md#id) | Which kind of connection it's for, when there are several kinds. | no |
| `fields` | object | What the user would have filled in. Never a real secret. | no |
| `answers` | object | Each path that is asked, with its answer. null when it isn't there. A question that is sent can have its own name in place of its path, such as report.top: the ask, a dot, and the name under get. | yes |
| `watched` | object of list of text, by name | What an ask with watches is told that pages show, by the name as it stands in watches. | no |
| `live` | object of list of object, list, text, number or `true` or `false`, by name | The messages of each connection under live, by its name. They are given to the function one after the other, as after signing in. | no |
