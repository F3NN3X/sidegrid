# Values and where they come from

A value is one thing that is known now: a temperature, a song, the next appointment. Widgets show them, and rules wait for them.

## Where they come from

- **A sensor program**: load, temperatures, fans, drives and the frame rate of games. Sidegrid doesn't read these from your PC itself: Rust Panel or InfoPanel 2 does, and has to run beside it.
- **Sidegrid itself**: the time, timers, alerts and what the displays are doing.
- **Windows**: what is playing, and the volumes.
- **What you connect**: an account, an app or a server of yours. See [What you can connect](connections.md).

[Data sources](studio:sources) shows each of them, and whether it answers. Under **Needs you** is what brings nothing until you do something, and what helps.

## Look at a value

Under [All values](studio:sources/values) is everything there is, with what it is now, and of a number a small line of its last minute. Where no readings are kept of it, the line begins when you see it. The buttons over the list show the values of one source. The list is in groups, by source, and the sensors also by the device they are of. Press the name of a group to fold it. A search looks in the folded ones too. Press a value to see where it is used. Of some the readings are kept on this PC for graphs, and you can clear them there.

**Your name for it** is shown everywhere in place of the name it came with. Nothing that uses it has to be changed.

## Name a source, or hide it

Under [Data sources](studio:sources) press the card of a source, or choose the source over the list of [All values](studio:sources/values) and press **Name or hide it**. On the right you give it **your name**, which is shown wherever the source is named.

Switch **Offer its values** off, and its values aren't in the list any more where you choose one. Cards and rules that use them go on as they are. Under that list stands which sources are hidden, and **Show again** leads back to the switch.

## Where the sensors come from

Under [Data sources](studio:sources), **Sensors of this PC** has three choices. Beside each stands how it is doing. What you choose is saved and used at once.

- **Rust Panel**: its sensors, and no others. **Change** is for a Rust Panel on another PC: choose **Another PC**, type its address, and press **Save**. **Try** says first whether it answers. See [Rust Panel on another PC](#from-rust-panel-on-another-pc).
- **InfoPanel 2**: its sensors, and no others. It has to be connected once, see below. When it isn't yet, its form opens, and your choice counts once that is saved.
- **Found by itself**: whichever answers on this PC, Rust Panel first. It is so until you choose.

When the one you chose doesn't answer and the other does, Sidegrid says so, with a button to switch. It never switches by itself then. Only one of the two is read at a time.

Once you save the form of Rust Panel, it is the one that is chosen. The choice is also in [Settings › Network](settings:network), as an address.

When your PC has several processors, graphics cards or network adapters, **Which one Auto means**, below them, says which one a widget shows that has **Auto** chosen. Left at Auto, Sidegrid takes the first processor, and the graphics card and the network adapter that do the most.

### From Rust Panel on another PC

Rust Panel lets another PC in with a code. An older Rust Panel has none, and goes on working without one.

1. On the other PC, open the settings of Rust Panel, **Data API**, and press **Let a PC in**. It shows six letters, which are good for five minutes and once.
2. Here, under [Data sources](studio:sources), press **Change** beside Rust Panel, choose **Another PC** and type its address.
3. Press **Try** or **Save**. When Rust Panel there wants a code, a field for it opens. Type the letters and press **Save**.

Rust Panel gives Sidegrid a key for the code. It is kept encrypted, goes only to that address, and is never shown again. The readings themselves travel unencrypted, and the key with them, so do this only in your own network.

- **It doesn't let this PC in any more**: somebody pressed **Take back** there. Press **Enter a code** beside Rust Panel, and type a new one.
- **The right code isn't taken either**: after three wrong ones Rust Panel wants a new code. Get one there and try again.
- **When you choose InfoPanel 2 and come back**, the address is still there, with its key. When you save another address for Rust Panel, or **This PC**, Sidegrid forgets the key. To end it on the other side too, press **Take back** in Rust Panel.

### From InfoPanel 2

InfoPanel 2 has to be connected once. Versions 1.x can't do this. Its editor is by invitation for now, so the way in is a link that InfoPanel prints when it is started from a terminal:

1. Quit InfoPanel: right-click its icon beside the clock.
2. Open Terminal, paste `& "C:\Program Files\InfoPanel\InfoPanel.exe"` and press Enter.
3. It prints a line with **Pair the client at**. Copy the link behind that, to its very end.
4. Under [Data sources](studio:sources), choose **InfoPanel 2**, paste the link, and press **Save**.
5. Close Terminal, which ends InfoPanel, and start InfoPanel as always. Sidegrid finds it again by itself.

Whoever has the editor can paste a token instead, which begins with `ipi_`. The right to read is enough: Sidegrid keeps the token as it is, with every right that you gave it.

The link can do everything in InfoPanel. Sidegrid uses it once, to make itself a key that can only read, and forgets it. Only that key is kept, encrypted. It goes to nothing but InfoPanel on this PC: before each request Sidegrid looks whether the port still belongs to a program called `InfoPanel.exe` that your own Windows user started.

To read is more than the sensors in InfoPanel: whoever has such a key can also see your profiles there, with their pictures, and your displays. Sidegrid asks only for the sensors. InfoPanel has no smaller right to give.

When you remove the connection, or paste another link, InfoPanel still lists the old key as "Sidegrid": it stays there until it is removed in InfoPanel's editor. A token that you made yourself can still do all that you allowed it.

- **When both run**, the one you chose is read. While you have chosen none, that is Rust Panel.
- **Your screens go on** when you change from one to the other: a sensor that both have has the same name. The sensors of the mainboard, such as its fans, are the exception. InfoPanel names the board and not the chip on it, so a card that shows one of them by its own name has to be given the new one.
- **What it doesn't have**: batteries, every single frame of a game (the frame rate needs a plugin in InfoPanel), and the temperature, clock and power of the processor until its driver PawnIO is installed and **Read all sensors** is on in InfoPanel. The fans and temperatures of the mainboard need that too. Until then they are empty here, and Data sources says so.
- **What it costs**: Sidegrid asks once a second, and InfoPanel then reads all of its sensors, also those that no card shows. That keeps its weather awake too: when you have set that up in InfoPanel, it asks its service again every 10 to 60 minutes for as long as Sidegrid runs.

### Batteries

How full a mouse, a keyboard or a headset is comes only from Rust Panel, with its Battery plugin.

## When an appointment is near

Under [Data sources](studio:sources), press one of your calendars. At the end of its details you set from how many minutes before it an appointment is near. It is the same for all of them, and 15 until you change it.

## Coding agents

Claude Code and Codex can be values too: see [Coding agents](coding-agents.md).

## Be told when one is too high

Press **Warn me** at a value: see [Alerts](alerts.md).
