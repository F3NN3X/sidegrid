<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->

# The package file

`sidegrid.json` says who made a package and what it needs; the rest of a package is found by where it lies in its folder, which is named `publisher.name`.

```text
f3nn3x.proxmox/
  sidegrid.json               this page
  plugin/plugin.json          [plugin](plugin.md), with plugin.js beside it
  widgets/<name>/widget.json  [widgets](widget.md), one folder each
  themes/<name>/theme.json    [themes](theme.md), with drawings/, effects/, fonts/ and images/
  screens/<name>/screen.json  [ready-made screens](screen.md)
```

## An example

```json
{
  "format": 1,
  "title": "Everything",
  "about": "Uses every field and every form of the formats, to prove they all read and write.",
  "version": "1.0.0-test.1",
  "author": "F3NN3X",
  "license": "MIT",
  "homepage": "https://example.com/everything",
  "credits": ["Stand-in font and picture, public domain"],
  "tags": ["test", "everything"],
  "needs": { "sidegrid": "2.0.0", "packages": { "f3nn3x.other": "1.2.3" } }
}
```

From `crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/sidegrid.json`.

Back to [the index](README.md).

## Package

sidegrid.json: who made it and what it needs. What's inside is what lies in the folders, and its id is the folder's name.

| Field | Takes | What it does | Needed |
| --- | --- | --- | --- |
| `format` | `1` | The version of the format. | yes |
| `title` | text | The name people see. | yes |
| `about` | text | One or two sentences. | no |
| `version` | text | Three numbers, such as 1.2.0. Higher is newer. | yes |
| `author` | text | Who made it. | yes |
| `license` | text | An SPDX name, such as MIT, or "All rights reserved". | yes |
| `homepage` | a web address starting with `https://` | Where to read more. | no |
| `credits` | list of text | Fonts and pictures made by others, each with its licence. | no |
| `tags` | list of [Id](README.md#id) | Words to find it by. | no |
| `needs` | object | — | no |
| `needs.sidegrid` | text | The oldest version of Sidegrid it works in. | no |
| `needs.packages` | object of text, by name | Other packages it uses, each with the oldest version that works. | no |
