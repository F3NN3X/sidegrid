# Values and where they come from

A value is one thing that is known now: a temperature, a song, the next appointment. Widgets show them, and rules wait for them.

## Where they come from

- **A sensor program**: load, temperatures, fans, drives and the frame rate of games. Sidegrid doesn't read these from your PC itself: Rust Panel or InfoPanel 2 does, and has to run beside it.
- **Sidegrid itself**: the time, timers, alerts and what the displays are doing.
- **Windows**: what is playing, and the volumes.
- **What you connect**: an account, an app or a server of yours. See [What you can connect](connections.md).

[Data sources](studio:sources) shows each of them and whether it responds. **Needs attention** lists those that need action from you. To see only these, or only what is connected, choose it beside the search.

## Look at a value

[All values](studio:sources/values) groups readings by source and device. To see those of one source, choose it beside the search: type a part of its name to find it. The cross beside it shows all sources again. Search includes collapsed groups. A number's graph shows the last minute or starts when you open the view if no history exists. Select a value to see where it's used or clear its saved history.

**Display name** replaces the original name everywhere. Nothing that uses the value needs changing.

## Name a source, or hide it

Under [Data sources](studio:sources), select a source's card, or choose the source in [All values](studio:sources/values) and select **Rename or hide**. **Display name** on the right is used wherever the source is named.

Turn off **Show in value picker** to hide readings from the list. Existing cards and rules still work. Select **Show again** to return to the switch.

### When a virus scanner warns about a sensor program

Temperatures and fans can only be read with a driver. Sidegrid has none and installs none: the driver belongs to the sensor program or another tool for fans and lights. Several of those use **WinRing0**, an old driver with a known security hole, and Microsoft Defender reports it as `VulnerableDriver:WinNT/Winring0`. The [warning is right](https://support.microsoft.com/windows/security/threat-malware-protection/microsoft-defender-antivirus-alert-vulnerabledriver-winnt-winring0). Update the program that the warning names, or ask its maker for a version without that driver. Until then some readings can be missing.

## Sensor source

Under [Data sources](studio:sources), **Sensors of this PC** has three choices, each with its status. Your choice saves and applies at once.

- **Rust Panel**: only its sensors. **Change** is for Rust Panel on another PC: choose **Another PC**, enter its address and select **Save**. **Test** checks the connection first. See [Rust Panel on another PC](#from-rust-panel-on-another-pc).
- **InfoPanel 2**: only its sensors. Connect it once, see below. If it isn't connected, its form opens, and your choice applies once saved.
- **Auto-detect** uses Rust Panel first, then InfoPanel 2 on this PC.

When the one you chose doesn't answer and the other does, Sidegrid says so, with a button to switch. It never switches by itself then. With **Auto-detect**, the sensors can come from the other program when the first one is gone.

Plugins of Rust Panel can give pictures, such as a cover. Of each program and each other PC, Sidegrid shows up to 50 at once. Those on your displays, and those in view in the Studio, come first. Any others stay empty.

### Values of both programs at once

While Rust Panel and InfoPanel 2 both run on this PC, you can choose values of either. Widgets such as **CPU**, batteries, games and heart rate always use the program chosen above.

1. Select a value in a widget's settings, or open **Values** when you add a widget.
2. The values of the other program appear near the end of the list after about two seconds. Type its name to see only those, such as `infopanel gpu`.
3. Choose one. It stays with that program, also when you choose another sensor source later.

When that program isn't running, the value is empty. The other program's reading never takes its place. [Data sources](studio:sources) shows how many of its values are in use.

The other program is read every two seconds, and only while something uses its values or a list of values is open. InfoPanel 2 has to be [connected](#from-infopanel-2) first. To add the readings of another PC, see [Other PCs beside this one](#other-pcs-beside-this-one).

Once you save the form of Rust Panel, it is the one that is chosen. The choice is also in [Settings › Network](settings:network), as an address.

**Automatic device selection** controls which device widgets use for **Auto**. By default, Sidegrid chooses the first CPU and the busiest graphics card and network adapter.

### From Rust Panel on another PC

Rust Panel lets another PC in with a code. An older Rust Panel has none, and goes on working without one.

1. On the other PC, open Rust Panel's settings, **Data API**, and select **Let a PC in**. It shows six letters, valid once for five minutes.
2. Here, under [Data sources](studio:sources), select **Change** beside Rust Panel, choose **Another PC** and enter its address.
3. Select **Test** or **Save**. If Rust Panel wants a code, a field appears. Enter the letters and select **Save**.

Rust Panel gives Sidegrid a key for the code. It is kept encrypted, goes only to that address, and is never shown again. The readings themselves travel unencrypted, and the key with them, so do this only in your own network.

- **Access revoked**: somebody revoked it in Rust Panel. Select **Enter a code** beside Rust Panel and enter a new one.
- **The right code isn't taken either**: after three wrong ones Rust Panel wants a new code. Get one there and try again.
- **When you choose InfoPanel 2 and come back**, the address is still there, with its key. When you save another address for Rust Panel, or **This PC**, Sidegrid forgets the key. To end it on the other side too, press **Take back** in Rust Panel. If you also added that PC under [Other PCs beside this one](#other-pcs-beside-this-one), it keeps a key there, which can be the same one. **Take back** then ends both.

### Other PCs beside this one

Show the readings of up to four other PCs beside those of this one, such as the temperature of a server or a second gaming PC. Rust Panel has to run there. The sensor source of this PC stays as it is.

1. On the other PC, open Rust Panel's settings, **Data API**, and select **Let a PC in**.
2. Here, under [Data sources](studio:sources), select **Sensors of another PC**. For the next PC, open the first one and select **Add another**.
3. Enter a name for that PC, its address and the six letters, then select **Save**. An older Rust Panel needs no letters.
4. Select a value in a widget's settings. The values of that PC appear near the end of the list after about two seconds, with its name behind them. Type the name to see only those, such as `gaming gpu`.

You can change the name or the address later: your widgets keep their values. Another address needs a new code, if Rust Panel there asks for one. If a PC is off, its values become empty and its card says why. The other PCs go on. Another PC is read every two seconds, and only while something uses its values or a list of values is open, and for half a minute after that. While it doesn't answer, it is asked less often.

- **What isn't shown**: heart rates. Sidegrid also leaves out texts that look like the name of a user or a PC, an e-mail address or the place of a file. It can't recognize all of them, so others can come through.
- **Who can read these values**: your displays, as far as their screens show them, [remotes](remotes.md#let-it-read-values) that may read values, and [other PCs that you let edit](displays.md#edit-from-another-pc).
- **How much**: the first 2,000 readings of each PC, and [50 pictures](#sensor-source) at once.
- **Widgets such as CPU** always show this PC. For another PC, choose its values in **Value**, **Values** or your own widgets.
- **When you remove a PC**, Sidegrid deletes its key. To end the access on the other side too, press **Take back** in Rust Panel there. If that PC is your sensor source too, the source still has a key for it, and **Take back** can end both.
- The readings and the key travel unencrypted, as [above](#from-rust-panel-on-another-pc), so do this only in your own network.

### From InfoPanel 2

InfoPanel 2 has to be connected once. Versions 1.x can't do this. Its editor is by invitation for now, so the way in is a link that InfoPanel prints when it is started from a terminal:

1. Quit InfoPanel: right-click its icon beside the clock.
2. Open Terminal, paste `& "C:\Program Files\InfoPanel\InfoPanel.exe"` and press Enter.
3. It prints a line with **Pair the client at**. Copy the link behind that, to its very end.
4. Under [Data sources](studio:sources), choose **InfoPanel 2**, paste the link and select **Save**.
5. Close Terminal, which ends InfoPanel, and start InfoPanel as always. Sidegrid finds it again by itself.

Whoever has the editor can paste a token instead, which begins with `ipi_`. The right to read is enough: Sidegrid keeps the token as it is, with every right that you gave it.

This link grants full InfoPanel access. Sidegrid uses it once to create a read-only key, discards the link and stores the key encrypted. Before sending the key, Sidegrid checks that the local port belongs to `InfoPanel.exe` running under your Windows account.

To read is more than the sensors in InfoPanel: whoever has such a key can also see your profiles there, with their pictures, and your displays. Sidegrid asks only for the sensors. InfoPanel has no smaller right to give.

When you remove the connection, or paste another link, InfoPanel still lists the old key as "Sidegrid": it stays there until it is removed in InfoPanel's editor. A token that you made yourself can still do all that you allowed it.

- **When both run**, the one you chose is used. While you have chosen none, that is Rust Panel. Single values can come from the other: see [Values of both programs at once](#values-of-both-programs-at-once).
- **Switching sources** preserves most sensor assignments. For motherboard sensors such as fans, select the new name. InfoPanel uses the board name instead of the chip name.
- **Unavailable readings** include batteries and individual game frames. Frame rate requires an InfoPanel plugin. For CPU temperature, clock and power, motherboard temperatures and fans, install PawnIO and enable **Read all sensors** in InfoPanel. Check Data sources for missing readings.
- **Polling** happens once a second. InfoPanel reads all sensors, including those absent from the screen. If configured, its weather service also refreshes every 10–60 minutes while Sidegrid runs.

### Batteries

How full a mouse, a keyboard or a headset is comes only from Rust Panel, with its Battery plugin.

### Connection health on a VPN

On a VPN, Connection health checks only whether the internet answers through it. Some VPN programs look like an ordinary network card to Windows. Then it calls the VPN your router, and what it says of the router and the provider is about the VPN.

### From your own scripts

A script or program on this PC can send values to Rust Panel, and Sidegrid reads them from there. Turn on the Data API in Rust Panel's settings, and choose Rust Panel or **Auto-detect** as [sensor source](#sensor-source). For example, in PowerShell:

`Invoke-RestMethod http://127.0.0.1:39210/api/push -Method Post -ContentType "application/json" -Body '{"source": "My script", "sensors": {"myscript.pump": {"name": "Pump", "value": 21.5, "unit": "W"}}}'`

- **Find it** by its name in [All values](studio:sources/values). `myscript.pump` becomes `sensors.myscript.pump` here.
- **A number or a text** is enough instead of name, value and unit: `"myscript.state": "Open"`.
- **The last value stays** when your script stops, until Rust Panel closes. To remove values that a script no longer sends, send all the others with `"replace": true`.
- **Only from the same PC.** Rust Panel refuses values from another one.

## What energy costs

**Energy used** counts the energy of your PC today, yesterday and this month. It counts while Sidegrid and your sensor app run, also when no display shows it.

1. Open [Data sources](studio:sources) and select **Energy price**.
2. Enter the price of one kWh and your currency.
3. If your power supply has a power sensor, choose it as **Power sensor of the whole PC**.

Sensors of the processor or graphics card alone aren't offered there. Without one for the whole PC, only the processor and graphics card are counted, or the one of them that has a power reading. Graphics inside the processor count as part of it. The screen, drives, fans and what the power supply itself uses are missing, so the PC takes more from the socket. The widget says what was measured.

Time without a reading, such as sleep, isn't counted or estimated. The widget shows for how long it was measured. The price applies to all days shown, also those before you changed it.

## When an appointment is near

Open a calendar in [Data sources](studio:sources) and set the upcoming appointment window. The default is 15 minutes and applies to all calendars.

## Coding agents

Claude Code and Codex can be values too: see [Coding agents](coding-agents.md).

## Be told when one is too high

Select **Create alert** at a value: see [Alerts](alerts.md).
