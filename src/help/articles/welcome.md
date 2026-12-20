---
id: welcome
title: Welcome to Sidegrid
icon: waving_hand
related: [quickstart, concepts, kiosk]
verified: 1.3.1-beta.8
---

Sidegrid, by Themely, designs live dashboards for the small screen next to your monitor, and serves them to InfoPanel as a kiosk page.

Its editor is Sidegrid Studio, called Studio in this help. The app was called InfoPanel Studio before. InfoPanel is a separate app: Sidegrid reads sensors from it, or from Rust Panel, and can import its profiles.

## How the pieces fit

:::flow
Sensors — InfoPanel and its plugins publish readings on the Data API
Studio — You lay out widgets and panels and style them
Server — A local server on the PC running Sidegrid hosts the result
Kiosk — InfoPanel shows the kiosk URL on your display
:::

Everything runs on the PC running Sidegrid, and you don't need an account. The studio saves to the local server as you edit, and every open kiosk updates within a second. Fonts, and the widgets and themes you choose to download from the Marketplace, use the network; your dashboards stay on that PC.

## What you can do

- Start a screen from a template, which brings its own look as a theme, or build dashboards from ready-made widgets (system, media, weather, FPS, network and more) or from panels you compose yourself, or build your own widgets on the Widgets page. See [Widgets](widgets), [The Widgets page](widgets-page) and [Panels](panels).
- Make one dashboard fit several screens with a screen per display size. See [Screens and the grid](profiles).
- Style everything at once with a theme, then let single widgets differ where you want. See [Themes](themes).
- Import existing InfoPanel profiles, keep them pixel-exact or turn items into native widgets. See [Importing and exporting](import).
- Keep your files in one place with the [Library](library), and build your own [Gauges](gauges).
- Show Claude Code and Codex sessions on your dashboard. See [Coding agents](agents).

## Where to go next

New here? The [Quick start](quickstart) gets a working dashboard onto your display in about five minutes. [Core concepts](concepts) explains the words used everywhere else in this help.

## Opening this help

:::tip
Open this help from **Help and shortcuts** in the sidebar, or from **Help** in the tray menu. Press `F1` in the studio or in Settings to open the article for where you are.
:::
