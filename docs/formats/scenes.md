<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# Scenes

`state/scenes.json` in the data folder holds every scene; check it with `sidegrid check <data folder>`. Sidegrid does the steps in their order, and a button runs a scene with the command `scenes.run`, ends it with `scenes.stop` and puts back what it changed with `scenes.back`. A step can't open more keys, fill the display, change what a widget remembers, or run, stop or go back from another scene, and a value can't choose the program or the game it starts. Text in `with` is written out, or is one value in braces and nothing beside it. All waits together are 300 seconds at most. A scene brings no permission: a program is started only when it's allowed in the settings, and a step that has to be held makes the whole scene held.

## An example

A scene that unmutes the microphone in OBS, shows another OBS scene two seconds later and then opens a page. Written for this page: the repository holds no scenes file.

```json
{
  "format": 1,
  "scenes": [
    {
      "id": "stream",
      "title": "Start streaming",
      "icon": "video",
      "steps": [
        { "do": { "do": "obs.mic", "with": { "on": false } } },
        {
          "do": { "do": "obs.scene", "with": { "scene": "Live" } },
          "wait": 2,
          "else": "go-on"
        },
        { "do": { "page": "stream" } }
      ]
    }
  ]
}
```

Back to [the index](README.md).

## Scenes

state/scenes.json: every scene.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `savedBy` | [SavedBy](README.md#savedby) | The version of Sidegrid that saved it. Sidegrid writes it. | no |
| `scenes` | list of [Scene](#scene) | Every scene, in the order they are listed. | yes |

## Scene

Several actions with one name, done one after another by Sidegrid.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `id` | [Id](README.md#id) | What a button calls it. Never change it. | yes |
| `title` | text | Its name. | yes |
| `icon` | [IconName](README.md#iconname) | Shown with its name. Left out: none. | no |
| `steps` | list of [SceneStep](#scenestep) | What it does, in this order. | yes |

## SceneStep

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `do` | [Action](conditions-and-actions.md#action) | What is done. Not more keys, nor another scene. A page or a screen opens on the display that was touched. | yes |
| `wait` | number (0 to 60) | Seconds to wait before it. Left out: none. | no |
| `else` | `stop` or `go-on` | What happens when it fails: the scene stops there, or goes on with the next step. Left out: stop. | no |
