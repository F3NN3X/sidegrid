# Values and where they come from

A value is one thing that is known now: a temperature, a song, the next appointment. Widgets show them, and rules wait for them.

## Where they come from

- **A sensor program**: load, temperatures, fans, drives and the frame rate of games. Sidegrid doesn't read these from your PC itself: Rust Panel or InfoPanel does, and has to run beside it.
- **Sidegrid itself**: the time, timers, alerts and what the displays are doing.
- **Windows**: what is playing, and the volumes.
- **What you connect**: an account, an app or a server of yours. See [What you can connect](connections.md).

[Data sources](studio:sources) shows each of them, and whether it answers. Under **Gives nothing now** is what brings nothing at the moment, and why.

## Look at a value

Under [All values](studio:sources/values) is everything there is, with what it is now. Press one to see where it is used, and of a number its last minute too. Of some the readings are kept on this PC for graphs, and you can clear them there.

**Your name for it** is shown everywhere in place of the name it came with. Nothing that uses it has to be changed.

## Where the sensors come from

Sidegrid finds Rust Panel or InfoPanel on this PC by itself. If yours is at another address, press **Change** beside **Sensors of this PC**, or **Give an address** when none was found. Or type it in [Settings › Network](settings:network).

How full a mouse, a keyboard or a headset is comes only from Rust Panel, with its Battery plugin.

## Coding agents

Under [Coding agents](studio:sources/agents) you let Claude Code and Codex tell Sidegrid what they are doing. It adds a few lines to their settings, and **Show the lines** lets you see those before they are written. Sidegrid keeps names, times and numbers, and never what you or they write.
