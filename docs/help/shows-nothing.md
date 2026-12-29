# When a widget shows nothing

A card that is empty, that shows `–`, or that says what it needs is nearly always missing its values. Go through these from the top.

## It says what it needs

- **Start Rust Panel or connect InfoPanel 2 for sensor readings**: neither is responding. Start Rust Panel and turn on its Data API, or [connect InfoPanel 2](values.md#from-infopanel-2). Then check **Sensors of this PC** under [Data sources](studio:sources) for the number of readings.
- **This needs the package …**: the widget's package isn't installed. Choose the card in Edit and select **Install in Marketplace**. Its position and settings are kept.
- **Scripts disabled**: some widgets use scripts. Turn them on in [Settings › Safety](settings:safety).

## It shows a dash

`–` means that the value is unavailable right now.

1. Find it under [All values](studio:sources/values). If it shows a dash there too, its source isn't providing it.
2. Is the right device selected? A PC with two graphics cards has two of everything. **Auto** picks the busiest one.
3. Does it need a connection? See [What you can connect](connections.md).
4. Does its card under [Data sources](studio:sources) say **Live connection lost**? Sidegrid keeps trying by itself. If it stays, check that the server is on, and that a proxy in front of it lets WebSockets through.

## Nothing of anything comes in

If all widgets freeze, check the Studio status bar. If the server is offline, select **Restart** in [Settings › Network](settings:network). Displays reconnect automatically. If Sidegrid fails to start, follow the troubleshooting window.

## It has nothing to show

Some widgets are empty because nothing is happening: no song plays, no game runs, no appointment is today. That is as it should be, and it fills by itself when something is there.

## It is there in Edit, but not on the display

- Is it hidden? A hidden widget is only listed in the page contents.
- Is the display on another page or screen? Select it under [Screens](studio:screens) to see.
- Does the status at the top of Studio say something isn't saved? It also says why.
