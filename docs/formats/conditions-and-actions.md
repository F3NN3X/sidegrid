<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Conditions and actions

A condition says when something holds, and an action says what a touch or a rule does.

## An example

Three keys of the widget `now-playing`. The first does a command when it is touched. The other two take turns: one shows while the music plays, the other while it does not.

```json
{
  "row": [
    { "button": "", "icon": "prev", "tap": { "do": "media.back" } },
    {
      "button": "",
      "icon": "pause",
      "tap": { "do": "media.play" },
      "if": "media.playing"
    },
    {
      "button": "",
      "icon": "play",
      "tap": { "do": "media.play" },
      "if": "!media.playing"
    }
  ]
}
```

From `builtin/widgets/now-playing/widget.json`, cut down.

A command with what it needs to know, from the widget `deck`:

```json
{ "do": "deck.press", "with": { "deck": "{set.deck}", "key": "{item.id}" } }
```

From `builtin/widgets/deck/widget.json`.

A condition that compares: this setting shows while the setting `style` is `gauge`. From the widget `value`:

```json
{ "value": "set.style", "is": "gauge" }
```

From `builtin/widgets/value/widget.json`.

Back to [the index](README.md).

## Condition

Something that is true or not. A name alone: there is one, and it isn't empty, off or 0. With ! in front: the opposite.

| Form | What it is |
| --- | --- |
| [ValueName](README.md#valuename) | The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open. |
| [Comparison](#comparison) | What a value is, held against something. |
| [AllOf](#allof) | True when all of them are. |
| [AnyOf](#anyof) | True when at least one of them is. |

## Comparison

What a value is, held against something. More than one of these: all of them.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `value` | [ValueName](README.md#valuename) | The value that is looked at. | yes |
| `is` | text, number or `true` or `false` or list of text, number or `true` or `false` | It is this, or one of these. A name in braces stands for what that value is now, and for all of them when it is a list or a setting with several choices: "{set.devices}". | no |
| `not` | text, number or `true` or `false` or list of text, number or `true` or `false` | It is none of these. | no |
| `above` | number, `auto` or [ValueName](README.md#valuename) | More than this. | no |
| `below` | number, `auto` or [ValueName](README.md#valuename) | Less than this. | no |
| `has` | text or number | The text or the list contains this. | no |
| `missing` | `true` | Nobody knows it: the source stopped, or never said. | no |
| `changes` | `true` | It has just become something else. For alerts, and for the island's rules. | no |

## AllOf

True when all of them are.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `all` | list of [Condition](#condition) | Every one of these. | yes |

## AnyOf

True when at least one of them is.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `any` | list of [Condition](#condition) | At least one of these. | yes |

## Action

What happens on a touch, or when a rule says so.

| Starts with | Form | What it is |
| --- | --- | --- |
| `page` | [OpenPage](#openpage) | Opens a page of the screen. |
| `screen` | [ShowScreen](#showscreen) | Shows another screen. |
| `remember` | [Remember](#remember) | Changes what the widget remembers. |
| `do` | [Action Command](#action-command) | Sends a command. |
| `keys` | [MoreKeys](#morekeys) | Shows more keys to choose from. |
| `full` | [FillDisplay](#filldisplay) | Has this card fill the display, or go back when it does. |

## OpenPage

Opens a page of the screen.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `page` | [Template](README.md#template) | Opens this page. | yes |

## ShowScreen

Shows another screen.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `screen` | [Template](README.md#template) | Shows another screen on this display. | yes |

## Remember

Changes what the widget remembers.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `remember` | object of text, number or `true` or `false`, by name | Changes the widget's own memory (my). | yes |

## Action Command

Sends a command.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `do` | [ValueName](README.md#valuename) | A command, such as this.restart or media.next. The command itself says whether it has to be held. | yes |
| `with` | object of text, number or `true` or `false`, by name | What the command needs to know. Text may hold values in braces. | no |

## MoreKeys

Shows more keys to choose from.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `keys` | list of [Key](#key) | Opens more keys to choose from. | yes |

## Key

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `title` | [Template](README.md#template) | The text on the key. | no |
| `icon` | [IconName](README.md#iconname) or text | The icon on the key. | no |
| `tap` | [Actions](#actions) | What the key does. | yes |

## Actions

One action, several that follow each other, or the name of a setting or field that holds them.

It is one of:

- [Action](#action): What happens on a touch, or when a rule says so.
- list of [Action](#action)
- [ValueName](README.md#valuename): A setting of type action, or an item field that holds one, such as item.do.

## FillDisplay

Has this card fill the display, or go back when it does. A button on it and Escape close it, and so does another page or a display that dims.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `full` | whole number (0 to 1440) | After so many minutes without a touch it goes back by itself. 0: it stays until somebody closes it. | yes |
