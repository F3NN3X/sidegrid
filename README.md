# Sidegrid

Your own dashboard on a small display beside your screen: PC sensors, music, games, weather, servers and more.

**This branch is Sidegrid 2.0, written from scratch. There is nothing to use here yet.**

| Looking for | Where |
| --- | --- |
| The app | [Releases](https://github.com/F3NN3X/sidegrid/releases) |
| The code and guides of 1.x | The branch [`release/1.x`](https://github.com/F3NN3X/sidegrid/tree/release/1.x) |
| Widgets and themes | [Themely](https://themely.dev) |

## Working on it

Windows, Node 24 and Rust.

```text
npm ci              once
npm run app         the preview app, with live reload
npm run check       everything GitHub checks: types, lint, tests, build, a short browser run, Rust
npm run app:build   the installer
```

`npm run app` needs a data folder of its own: set `SIDEGRID_DATA_DIR` to an empty one first. A debug build never uses the real one.

The coding agents of the PC are left alone then too. To try them, set `SIDEGRID_HOME` to a folder with a made-up `.claude` or `.codex` in it. Only a debug build looks at it.

The preview installs beside Sidegrid 1.x, with its own name and data folder. `crates/sidegrid-build/app.json` says in one place whether the preview or Sidegrid itself is built.

The weather is from [MET Norway](https://api.met.no) and [Open-Meteo](https://open-meteo.com), both under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The code is public to read, all rights reserved. See [LICENSE](LICENSE).
