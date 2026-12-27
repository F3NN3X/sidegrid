# When a widget shows nothing

A card that is empty, that shows `–`, or that says what it needs is nearly always missing its values. Go through these from the top.

## It says what it needs

- **Needs a program that reads the sensors: Rust Panel or InfoPanel**: neither answers. Start Rust Panel, and turn on its Data API, or [connect InfoPanel 2](values.md#from-infopanel-2). Then look under [Data sources](studio:sources): **Sensors of this PC** says how many readings come in.
- **This needs the package …**: the widget is from a package that isn't installed. Choose the card in Edit and press **Install it in the Marketplace**. Its place and its settings are kept.
- **Scripts are switched off**: some widgets are small programs. Turn them on in [Settings › Safety](settings:safety).

## It shows a dash

`–` means that this value isn't known now.

1. Look for it under [All values](studio:sources/values). Is there a dash too? Then its source doesn't give it at the moment.
2. Is the right one chosen? A PC with two graphics cards has two of everything. **Auto** takes the one that does the work.
3. Does it belong to something you have to connect? Then it isn't there before that: see [What you can connect](connections.md).

## Nothing of anything comes in

If every widget stands still, the server is away. The studio says so in its top line, and **Start again** is in [Settings › Network](settings:network). Your displays wait, and go on by themselves. When Sidegrid can't start at all, a page of its own opens that says what is wrong and what helps.

## It has nothing to show

Some widgets are empty because nothing is happening: no song plays, no game runs, no appointment is today. That is as it should be, and it fills by itself when something is there.

## It is there in Edit, but not on the display

- Is it hidden? A hidden widget is only in the list of what is on the page.
- Is the display on another page, or another screen? Press it under [Screens](studio:screens) to see.
- Does the top line say that something isn't saved? Then it says why too.
