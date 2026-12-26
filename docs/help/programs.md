# Programs you can control

A key on a display can switch OBS or Meld Studio, press a Stream Deck key, change the music and the sound, or start a program.

## What can be connected

- **OBS Studio**, **Meld Studio** and **Stream Deck** are added under [Connections](connections.md).
- Music and volumes come from Windows, and **Wave Link** is found while it runs.

## OBS and Meld Studio

The widgets **On air**, **Stream control** and **Stream stats** work with both. **Program** says which one they show. **Automatic** is the one that is on air, else the one that records, else the one that is connected, and OBS when both do the same.

A key goes to the program that the card showed when you touched it. If the card has gone on to the other one before you let go, nothing is done.

Meld Studio tells less than OBS: not how fast the stream is, how many frames it has or loses, or how loud the microphone is. How long you have been on air is shown only when it began while Sidegrid was connected.

## Make a key

1. In [Edit](studio:edit), add the **Buttons** widget and choose it.
2. Under **Keys**, press **Add**, or press a key that is there.
3. Under **When touched**, press **Choose what it does**, or **And then** for one more step.
4. Choose **Go to a page**, **Do something**, **Start a program**, **Open more keys** or **Show another screen**.

**When held** gives a key a second thing to do. Other widgets have the same under **Tap, hold and swipe**, as **When tapped** and **When held**. Under **Presets**, **OBS** puts keys for OBS in the place of the keys that are there.

For a key that stays on every page, put it on [the page rail](pinned.md#the-page-rail).

## What may need your yes

- To press Stream Deck keys, switch on **Press Stream Deck keys** for the display under [Screens](studio:screens).
- To start and stop a stream, switch on **Start and stop the stream in OBS or Meld Studio** in [Settings › Safety](settings:safety). The key has to be held.

## Starting a program

1. Under **When touched**, choose **Start a program**.
2. Choose one from the list, or **Another one, from its file**. Give the path of an `.exe` file, and press **Go on**.
3. Read all of what is started, and press **Allow it**.
4. If it says that starting programs is off, press **Switch it on**. It is one switch for all displays.

Your list is in [Settings › Safety](settings:safety), where you can also try keys with **Only write down what would start**, and see what keys started.

A display only says which program on your list it wants, and can't change what it is started with. A screen from somebody else brings no permission. Sidegrid starts nothing as administrator.

## Games

The widgets **Games** and **One game** show the games on this PC: those that Steam, Epic and Xbox have installed here, and those you add. Sidegrid reads what the shops keep on this PC, their covers too, and asks nobody. Epic keeps no covers, so its games stand there with their name.

To start them with a touch, do this once:

1. In [Settings › Safety](settings:safety), switch on **Start programs from a display** and **Start games from a display**.
2. Touch a game on the display, and then **Play**. In the widget's settings, **A touch** can start it at once instead.

A display only says which game it is. Sidegrid looks it up on this PC and hands its shop's address to Windows, one game every few seconds. **Handed to Windows** in the list of what was started says just that: whether the shop then starts the game, Sidegrid doesn't hear. The shop can ask you something first. If you have set the shop's program, or a game, to run as administrator, Windows may ask you on this PC whether to allow it. Sidegrid never answers that for you. **Only write down what would start** counts for games too.

A screen or a widget from somebody else can show your games with the widgets **Games** and **One game**, and starts none with a key of its own. When you copy one, choose the game for such a key yourself.

A game that no shop knows is added under **Games of your own**: a name, one of the programs you allowed, and a cover from your library if you like.

> [!WARNING]
> Whoever stands at the display can press the key, or start the game.
