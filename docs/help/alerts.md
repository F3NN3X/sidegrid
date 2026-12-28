# Alerts

An alert tells you on your displays when something is so: the graphics card gets too hot, a drive is almost full, the network is gone. You find them under [Rules › Alerts](studio:rules/alerts).

## Make one

The quickest way, for a graphics card that gets too hot:

1. Press **New alert**, then **Graphics card is hot**. It warns over 85 °C for 10 seconds, until it is under 80 °C.
2. Change the numbers if you like, and press **Add the alert**.

For any other value:

1. Press **New alert**, then **Choose a value**. Type a part of its name, such as `memory load`, and press `Enter`.
2. Under **Warn me when**, choose whether it has to be over or under, and type the number.
3. Beside **Once that has been so for, in seconds**, say how long. Then a short peak warns nobody.
4. Press **Until it is under another number**, and type one that is a little lower. Without it the alert comes and goes when the value stays around your limit.
5. Press **Add the alert**.

What you change later is saved by itself, and `Ctrl+Z` takes it back.

## How often would it have warned me?

The graph shows the value over the last five minutes, with your limits across it. Under it stands how often the alert would have come in that time.

- When a value **has no history**, nobody can say how often. The alert works all the same.
- When **nobody says what a value is**, the alert can't come until somebody does. The program or the connection that it is from isn't there: see [When a widget shows nothing](shows-nothing.md).

**Show it now** puts it on your displays as a try-out.

## What it says

An alert says what is wrong by itself, so you can leave **What it says under its name** empty:

- When it watches one value, that is its number, such as 91 °C.
- When it watches several, it names those that are over their limit: **Memory 82 % · GPU 78 °C**.
- About something without a number, such as a network that is gone, it says its name.

While the alert is there, this follows: when memory falls and the processor goes over, it says so, without a new alert. In the history stands what it said when it came.

A text of your own is shown as you write it. **Its value** puts the number into it, and **What is wrong** the number with its name.

On a card, a banner and the full screen a line under it names the program that uses the most, when it is about the load of the processor or about memory. It is there on every display that shows the alert like that, so whoever sees one can read the name of that program. The island doesn't name it, and the history doesn't keep it.

The icon is that of what is wrong, such as a processor or a drive, in the colour of how serious it is. A small triangle beside it means a warning, and a small square on its corner a danger.

## Who sees it

On a page with [the island](island.md) an alert comes there. Elsewhere it is a card. **How it looks** changes that for one alert.

Under the text stands which displays it comes on now. Whoever sees one of them can read all that the alert says, also when it is something private. With **On which screens**, under **More**, it comes on some of your screens only.

Under **More** you also choose a page that the display goes to and the cards that light up, and for how long an alert doesn't come again.

A display shows one alert at a time, the most serious first. A touch on **Seen** there, or **Seen** in the list under **Wrong now**, takes it away. It comes again only after it was over once, or, when it watches several values, when another of them goes over its limit.

## Warn me, from where you are

Where you see a number, you can be warned of it:

- At a value, under [Data sources](studio:sources/values), press **Warn me**.
- In Edit, open the menu of a card and choose **Warn me…**. It is about the first number on the card that is a value of its own. A card that has only a list, such as **Temperatures**, has no **Warn me…**: press **New alert** under Rules, and choose the value there.

A new alert opens with it filled in. Nothing is saved before you press **Add the alert**, and the back button leads to where you were.

## While something is wrong

**Rules**, down the left side, carries the number of alerts that hold now and nobody has seen. Press what stands at the top about your displays, such as **Live on 1 display**, to lock a page, load a display again, or mute the alerts for an hour. `Ctrl+K` does the same.

## What there was

[Rules › History](studio:rules/history) has the last 200 alerts that came, with how each ended. A press on one opens its alert, when that is still there. Choose how serious, and switch on **With try-outs** to see those too.

**Save as CSV** saves what is listed as a file for a spreadsheet. A text that a spreadsheet would run as a formula has a `'` before it.

The history, and the file, have all that an alert said. For an alert that shows notifications that is also what a message said, so look before you give the file to somebody.

## For all alerts

Under the list of alerts:

- **How alerts look** is for each alert that says nothing else: island, card, banner or full screen, and for how long.
- In **Quiet hours** only the most serious come, or those you choose. What is still so when they end is shown then.
- **Mute** keeps all of them quiet for a while, and the switch beside it turns all of them off.

## A notification of Windows

An alert can also show a notification of a program, such as a message.

1. Press **New alert**, then **A notification of Windows**.
2. Under **Another program**, type its name as it stands over its notifications, and press **Allow**.
3. With **Only when it says** you choose a word that has to be in it. Then press **Add the alert**.

Without a text of its own it says the program and the title of the notification.

The alert is for the programs you tick. With **Any you allow** it also shows those you allow later, for another alert.

Sidegrid reads no notification until you allow a program, and then only those of the programs you allowed. What you allow in a new alert counts once you add it. The cross beside a program ends that for all alerts. Windows has to allow it too: when it doesn't, that stands here.

### Every program

To name none of them, press and hold **Hold to allow** beside **Every program**. Then Sidegrid reads the notifications of all programs, those you install later too, and what they say can be read on your displays: private messages and codes to sign in as well. **Only those I allow** ends it. It is off until you hold that, and no file and no backup switches it on. While it is on, the field above only chooses programs for this alert, or leaves them out.
