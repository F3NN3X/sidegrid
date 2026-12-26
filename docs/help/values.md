# Values and where they come from

A value is one thing that is known now: a temperature, a song, the next appointment. Widgets show them, and rules wait for them.

## Where they come from

- **A sensor program**: load, temperatures, fans, drives and the frame rate of games. Sidegrid doesn't read these from your PC itself: Rust Panel does, and has to run beside it.
- **Sidegrid itself**: the time, timers, alerts and what the displays are doing.
- **Windows**: what is playing, and the volumes.
- **What you connect**: an account, an app or a server of yours. See [What you can connect](connections.md).

[Data sources](studio:sources) shows each of them, and whether it answers. Under **Gives nothing now** is what brings nothing at the moment, and why.

## Look at a value

Under [All values](studio:sources/values) is everything there is, with what it is now. Press one to see where it is used, and of a number its last minute too. Of some the readings are kept on this PC for graphs, and you can clear them there.

**Your name for it** is shown everywhere in place of the name it came with. Nothing that uses it has to be changed.

## Name a source, or hide it

Under [All values](studio:sources/values) choose a source on the left. On the right you give it **your name**, which is shown wherever the source is named.

Switch **Offer its values** off, and its values aren't in the list any more where you choose one. Cards and rules that use them go on as they are. Under that list stands which sources are hidden, and **Show again** leads back to the switch.

## Where the sensors come from

Sidegrid finds Rust Panel on this PC by itself. If yours is at another address, press **Change** beside **Sensors of this PC**, or **Give an address** when none was found. Or type it in [Settings › Network](settings:network).

When your PC has several processors, graphics cards or network adapters, **Which one Auto means** says which one a widget shows that has **Auto** chosen. Left at Auto, Sidegrid takes the first processor, and the graphics card and the network adapter that do the most.

How full a mouse, a keyboard or a headset is comes only from Rust Panel, with its Battery plugin.

## When an appointment is near

Under your calendars, in [Connections](studio:sources/connections), you set from how many minutes before it an appointment is near. It is the same for all of them, and 15 until you change it.

## Coding agents

Claude Code and Codex can be values too: see [Coding agents](coding-agents.md).

## Be told when one is too high

Press **Warn me** at a value: see [Alerts](alerts.md).
