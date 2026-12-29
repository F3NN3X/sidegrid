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
  dev/answer.json             saved answers to try a plugin on, never packed (see [Answer](plugin.md#answer))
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
  "credits": ["Stand-in font and picture, public domain"],
  "tags": ["test", "everything"],
  "needs": { "sidegrid": "2026.1228.1", "packages": { "f3nn3x.other": "1.2.3" } }
}
```

From `crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/sidegrid.json`.

## Sharing it

A plugin and a script run when Themely has signed the package, or when whoever installs it says so: a plugin only from its folder, and a script also from a file, by pressing and holding. Only Themely signs.

A file that Sidegrid's **Export** made is a zip with one folder, named `shared.` and a name of its own. `shared` is no publisher. **File › Send to Themely…** in Sidegrid makes one under your name of a widget or a theme, and sends it. By hand:

1. Unpack it, and name the folder `yourname.name`, in small letters, digits and dashes.
2. Its files name each other with the old name, such as `shared.desk-1a2b3c4d/widget-1`. Put the new name in each of those places. The folders of the widgets and themes can be named anew too, together with what names them.
3. In `sidegrid.json`, write `about`, `author`, `license` (the export says `All rights reserved`), `version`, and in `credits` each font and picture made by others, with its licence.
4. Run `sidegrid check <folder> --strict`, then `sidegrid picture <folder>` and look at every picture, then `sidegrid pack <folder>`.

`sidegrid pack <folder>` writes the package as one file, `<id>-<version>.sidegrid`. It refuses a package with errors, and leaves out `dev/`, hidden files and everything the format has no place for.

To share a package on Themely, keep it small: at most 8 MB as a file, 256 files, and 4 MB for each of them. Sidegrid itself opens a package of up to 64 MB unpacked, with 2,000 files.

Themely reads the package with the same checker, but runs nothing of it: no plugin's script, no effect. `sidegrid check <file> --read` shows what it is told, and `--json` gives it as Themely gets it:

| Field | What it is |
| --- | --- |
| `checksVersion` | A number that rises when the checks change. |
| `id`, `title`, `version`, `needs` | From the folder's name and `sidegrid.json`. |
| `kinds` | What lies in it: `plugin`, `widgets`, `themes`, `screens`. |
| `moves` | Whether a theme in it has something that moves, and may flash. |
| `may` | What it may do, each with an `id`, a `title` and a `detail`. It is `null` when there are errors. |
| `digest` | A number for the unpacked folder. It is another one when any file in it is. |
| `notRun` | The scripts in it. None of them was run. |
| `findings` | What is wrong, each with `level`, `rule`, `file`, `at`, `problem` and `fix`. |

When the PC could not look, for a full drive or a missing folder, that says nothing of the package. The command then exits 2, and the JSON has only `checksVersion` and `couldNotLook`, which says why.

What could not be read is `null`. A script that breaks is not found this way, so run `sidegrid check <folder> --strict` and `sidegrid picture <folder>` yourself first: those do run it, shut in.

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
| `credits` | list of text | Fonts and pictures made by others, each with its licence. | no |
| `tags` | list of [Id](README.md#id) | Words to find it by. | no |
| `needs` | object | What has to be there for it to work. | no |
| `needs.sidegrid` | text | The oldest version of Sidegrid it works in. | no |
| `needs.packages` | object of text, by name | Other packages it uses, each with the oldest version that works. | no |
