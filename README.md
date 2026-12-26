# Sidegrid

Your own dashboard on a small display beside your screen: PC sensors, music, games, weather, servers and more. For the sensors it needs [Rust Panel](https://rustpanel.themely.dev) or [InfoPanel](https://github.com/habibrehmansg/infopanel) running beside it.

**Sidegrid is in beta.** It is written from scratch, and comes after InfoPanel Studio, whose last version, 1.4, was already called Sidegrid.

| Looking for | Where |
| --- | --- |
| The app | [Download](https://sidegrid.themely.dev/download) |
| How it works | [Help](docs/help/README.md) |
| The code and guides of InfoPanel Studio | The branch [`release/1.x`](https://github.com/F3NN3X/sidegrid/tree/release/1.x) |
| Widgets and themes | [Themely](https://themely.dev) |

## Working on it

Windows, Node 24 and Rust.

```text
npm ci              once
npm run app         the app, with live reload
npm run check       everything GitHub checks: types, lint, tests, build, a short browser run, Rust
npm run app:build   the installer
```

`npm run app` needs a data folder of its own: set `SIDEGRID_DATA_DIR` to an empty one first. A debug build never uses the real one.

The coding agents of the PC are left alone then too. To try them, set `SIDEGRID_HOME` to a folder with a made-up `.claude` or `.codex` in it. Only a debug build looks at it.

The games of the PC are left alone as well. To try them, set `SIDEGRID_GAMES` to a folder with made-up shops in it, as `crates/sidegrid-sources/src/games/tests.rs` makes them. A debug build starts no real game either: it gives the address to `opener.exe` in that folder.

`crates/sidegrid-build/app.json` says in one place what is built: Sidegrid itself, or the preview, which installs beside it with a name and a data folder of its own.

The weather is from [MET Norway](https://api.met.no) and [Open-Meteo](https://open-meteo.com), both under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The code is public to read, all rights reserved. See [LICENSE](LICENSE).
