<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Alerts

`state/alerts.json` in the data folder holds every alert, which is something that calls for attention when it happens, and how alerts are shown; check it with `sidegrid check <data folder>`. An alert has exactly one of `when` (a value) and `notice` (a Windows notification). `until` goes only with `when`. `changes` in a condition is for alerts and the island's rules, nowhere else. Quiet hours are written `HH:MM`, and may end the next morning.

## An example

An alert that shows when the processor has been over 90 degrees for ten seconds, and may come back after five minutes. Written for this page: the repository holds no alerts file.

```json
{
  "format": 1,
  "look": { "style": "auto", "seconds": 8 },
  "quiet": { "from": "22:00", "to": "07:00", "severity": "danger" },
  "alerts": [
    {
      "id": "pc-hot",
      "title": "The processor is hot",
      "when": { "value": "cpu.temp", "above": 90 },
      "severity": "danger",
      "for": 10,
      "again": 300,
      "text": "The processor has been over 90 for a while: {alert.value}."
    }
  ]
}
```

Back to [the index](README.md).

## Alerts

state/alerts.json: every alert, and how they are shown.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `savedBy` | [SavedBy](README.md#savedby) | The version of Sidegrid that saved it. Sidegrid writes it. | no |
| `off` | `true` or `false` | No alerts at all. Left out: false. | no |
| `look` | [AlertLook](#alertlook) | The usual look. Left out: auto, at t, behind nothing, size M, 8 seconds. | no |
| `quiet` | [QuietHours](#quiethours) | Hours when alerts keep quiet. Left out: there are none. | no |
| `alerts` | list of [Alert](#alert) | Every alert. | yes |

## AlertLook

How an alert is shown.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `style` | `auto`, `island`, `card`, `banner` or `full` | auto takes the island where there is one, and a card elsewhere. Left out: auto. | no |
| `at` | `tl`, `t`, `tr`, `l`, `c`, `r`, `bl`, `b` or `br` | Where a card or a banner stands. Left out: t, the top middle. | no |
| `behind` | `nothing`, `dim` or `blur` | What happens to the page behind it. Left out: nothing. | no |
| `size` | `S`, `M` or `L` | How big it is. Left out: M. | no |
| `seconds` | number (0 to 3600) | How long it stays. 0: until somebody has seen it. Left out: 8. | no |

## QuietHours

Hours when alerts keep quiet. Left out: there are none.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `from` | a time written `HH:MM`, such as `22:00` | Such as 22:00. | yes |
| `to` | a time written `HH:MM`, such as `22:00` | May be the next morning. | yes |
| `severity` | `info`, `warning` or `danger` | Still shown when at least this serious. The others only go in the history. Left out: danger, so only the most serious. | no |

## Alert

Something that calls for attention when it happens.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What the history and the studio call it. Never change it. | yes |
| `title` | text | Its name, and what it says when there's no text. | yes |
| `severity` | `info`, `warning` or `danger` | How serious it is. It gives the alert its colour, and quiet hours go by it. | yes |
| `when` | [Condition](conditions-and-actions.md#condition) | What has to hold. | no |
| `notice` | [NoticeFilter](screen.md#noticefilter) | Instead of when: a Windows notification. | no |
| `for` | number (0 to 86400) | Seconds it has to hold first. Left out: 0, it comes at once. | no |
| `until` | [Condition](conditions-and-actions.md#condition) | Over when this holds. Left out: as soon as when no longer does. Keeps an alert from going on and off round a limit. | no |
| `again` | number (0 to 86400) | Seconds after it's over before it may come back. Left out: 0, it may come back at once. | no |
| `text` | [Template](README.md#template) | What it says. {alert.value} is the value that is wrong, {alert.cause} that with its name, and {alert.title} the title. A notification has {notice.app}, {notice.title} and {notice.text}. Left out: what is wrong with its number, or the title when it has none, and of a notification the program and its title. | no |
| `look` | [AlertLook](#alertlook) | Where it differs from the usual. Left out: the usual one of all alerts. | no |
| `highlight` | `auto` or list of [Id](README.md#id) | Cards that light up: those that show the value (auto), or these. Left out: nothing lights up. | no |
| `go` | [AlertPage](screen.md#alertpage) | The page the displays go to when it comes. Left out: the displays stay where they are. | no |
| `screens` | list of [PartName](README.md#partname) | Only on these screens. Left out: on all. | no |
| `off` | `true` or `false` | Kept, but not used. Left out: false, it is used. | no |
