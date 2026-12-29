# Programs you can control

A display button can control OBS or Meld Studio, press a Stream Deck key, control audio or start an approved program.

## What can be connected

- **OBS Studio**, **Meld Studio** and **Stream Deck** are added under [Data sources](connections.md).
- Music and volumes come from Windows, and **Wave Link** is found while it runs.

## OBS and Meld Studio

The widgets **On air**, **Stream control** and **Stream stats** work with both. **Program** says which one they show. **Automatic** is the one that is on air, else the one that records, else the one that is connected, and OBS when both do the same.

A button acts on the program that the card showed when you touched it. If the card switched to the other one before you let go, nothing happens.

Meld Studio reports less than OBS: not the bitrate, frame or dropped frame counts, or microphone level. Elapsed time shows only when the stream began while Sidegrid was connected.

## The lights of this PC

Sidegrid asks [OpenRGB](connections.md#openrgb), a free program for lights of many makers, and never talks to the lights itself. OpenRGB has to run, with its SDK server on. Save a profile in it first: loading that brings your lights back, whatever happens.

The widget **PC lights** sets one light or all of them to a color, dims them, and turns them off. Turn on **Profiles** in its settings for a button for each profile of OpenRGB. A button of your own can do the same: choose **Run action**, then one of those for lights.

- **Give back** has the lights as they were before Sidegrid first changed them. It works until Sidegrid quits. After that, or when the light has changed in OpenRGB, load a profile.
- A light that can't be dimmed gets a darker color.
- **All lights** shows the average brightness. If only some lights could be changed, OpenRGB says so under Data sources.
- OpenRGB doesn't say whether a light did what it was told. Sidegrid shows what OpenRGB believes.
- The last one to change a light is right. The programs of the makers, Windows' Dynamic Lighting, a game or an effect in OpenRGB can change it again, and Sidegrid doesn't win it back.
- Some lights write every change to their own memory, which wears out in time. Where OpenRGB says so, Sidegrid changes such a light at most every 2 seconds. This hasn't been tried with a real light yet, and an older OpenRGB may not say it. It never saves to a light itself, and never changes your profiles.

## Make a button

1. In [Edit](studio:edit), add the **Buttons** widget and choose it.
2. Under **Buttons**, select **Add**, or select an existing button.
3. Under **On tap**, select **Choose action**, or **Next action** for one more step.
4. Choose **Go to a page**, **Run action**, **Start a program**, **Open more buttons** or **Show another screen**.

For the same actions on several buttons, make a [scene](scenes.md).

Actions run in the order of the list, also after **Show another screen**. If one fails, the rest are skipped, and the button says why. When the button is no longer shown, the display says it at the bottom.

These actions have **Set to**: mute, solo, stream, record, pause a recording, play, lock the page, show the island and mute alerts. **Toggle** changes whatever it is now. **On** and **Off** always lead to the same result, so use them when a button does several things. Some plugins only offer a toggle.

- Play and pause go to the player that Windows shows as current, which is the one in **Now playing**.
- Muting alerts for some minutes starts that time again each time.
- Meld Studio can only be told to toggle. Until it confirms a change, another press changes nothing and says so.

**On hold** gives a button a second action. Other widgets have the same under **Tap, hold and swipe**, as **On tap** and **On hold**. Under **Presets**, **OBS** replaces the buttons with OBS buttons.

For a button on every page, put it on [the page rail](pinned.md#the-page-rail).

## What may need your permission

- To press Stream Deck keys, switch on **Press Stream Deck keys** for the display under [Screens](studio:screens).
- To start and stop a stream, turn on **Start and stop the stream in OBS or Meld Studio** in [Settings › Safety](settings:safety). The button has to be held.

## Starting a program

1. Under **On tap**, choose **Start a program**.
2. Choose one from the list, or select **Browse…**. Enter the path of an `.exe` file, and select **Continue**.
3. Review what will start, and select **Allow program**.
4. If starting programs is off, select **Enable launches**. The switch applies to all displays.

Your list is in [Settings › Safety](settings:safety), where you can also use **Test without starting programs** and see the **Program launch history**.

A display only says which program on your list it wants, and can't change what it is started with. A screen from somebody else brings no permission. Sidegrid starts nothing as administrator.

## Games

The widgets **Games** and **One game** show the games installed on this PC from Steam, Epic and Xbox, and those you add. Sidegrid reads them, with their covers, from files on this PC. Nothing is sent. Epic keeps no covers here, so its games show their name instead.

To start a game from a display:

1. In [Settings › Safety](settings:safety), turn on **Start programs from a display** and **Start games from a display**.
2. On the display, tap a game and then **Play**. To start games with one tap, set **On tap** to **Start the game** in the widget's settings.

A display only says which game it wants. If you choose a game for **One game**, that card can start only that game. If the game is uninstalled, the card says **Game not found on this PC**. A display with either widget can read the names and details of all your games.

Sidegrid finds the game on this PC and passes its store address to Windows, at most one game every few seconds. **Sent to Windows** in **Program launch history** means just that: Sidegrid can't tell whether the store started the game. The store may ask you something first. If the store or a game is set to run as administrator, Windows may ask for permission on this PC. **Test without starting programs** covers games too.

Screens and widgets from somebody else can't start a game with a button of their own. They can include **Games** and **One game**, which can.

To add a game that isn't from one of these stores, allow its program first. Then select **Add a game** under **Your own games** and enter a name. You can choose a cover and a wide picture from your library.

> [!WARNING]
> Anyone at the display can press the button or start the game.
