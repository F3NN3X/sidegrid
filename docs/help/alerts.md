# Alerts

An alert tells you on your displays when something is so: the graphics card gets too hot, a drive is almost full, the network is gone. You find them under [Rules › Alerts](studio:rules/alerts).

## Make one

The quickest way, for a graphics card that gets too hot:

1. Press **New alert**, then **Graphics card is hot**. It warns over 85 °C for 10 seconds, until it is under 80 °C.
2. Change the numbers if you like, and press **Add the alert**.

For any other value:

1. Press **New alert**, then **Choose a value**. Type a part of its name, such as `memory load`, and press `Enter`.
2. Under **Warn me when**, choose whether it has to be over or under, and type the number.
3. Set **Condition duration (seconds)** to ignore brief spikes.
4. Press **Until it is under another number**, and type one that is a little lower. Without it the alert comes and goes when the value stays around your limit.
5. Press **Add the alert**.

What you change later is saved by itself, and `Ctrl+Z` takes it back.

## How often would it have warned me?

The graph shows the value over the last five minutes, with your limits across it. Under it stands how often the alert would have come in that time.

- Without history, Sidegrid can't estimate how often an alert would have triggered. It can still alert you now.
- Missing data prevents an alert from triggering. Check its source in [When a widget shows nothing](shows-nothing.md).

**Show it now** puts it on your displays as a try-out.

## What it says

An alert says what is wrong by itself, so you can leave **What it says under its name** empty:

- When it watches one value, that is its number, such as 91 °C.
- When it watches several, it names those that are over their limit: **Memory 82 % · GPU 78 °C**.
- About something without a number, such as a network that is gone, it says its name.

While the alert is there, this follows: when memory falls and the processor goes over, it says so, without a new alert. In the history stands what it said when it came.

A text of your own is shown as you write it. **Its value** puts the number into it, and **What is wrong** the number with its name.

CPU and memory alerts on cards, banners and full-screen displays identify the app using the most resources. Anyone looking at the display can see its name. The island and alert history omit it.

The icon is that of what is wrong, such as a processor or a drive, in the colour of how serious it is. A small triangle beside it means a warning, and a small square on its corner a danger.

## Who sees it

On a page with [the island](island.md) an alert comes there. Elsewhere it is a card. **How it looks** changes that for one alert.

Under the text stands which displays it comes on now. Whoever sees one of them can read all that the alert says, also when it is something private. With **On which screens**, under **More**, it comes on some of your screens only.

Under **More** you also choose a page that the display goes to and the cards that light up, and for how long an alert doesn't come again.

Displays show one alert at a time, highest severity first. Select **Seen** on the display or under **Active alerts**. An alert can return if the condition clears and recurs or a different value crosses its limit.

## Warn me, from where you are

Where you see a number, you can be warned of it:

- At a value, under [Data sources](studio:sources/values), press **Warn me**.
- In Edit, select **Create alert…** from a card's menu to monitor its first numeric value. For list-only cards such as **Temperatures**, select **New alert** in Rules and choose a value.

A new alert opens with it filled in. Nothing is saved before you press **Add the alert**, and the back button leads to where you were.

## While something is wrong

The **Rules** badge counts active alerts you haven't acknowledged. Select the display status at the top of Studio or press `Ctrl+K` to lock a page, reload a display or mute alerts for an hour.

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

Sidegrid reads notifications only from apps you allow. Permissions apply when you add the alert. Removing an app revokes access for **all alerts**. Check the message here if Windows blocks access.

### Every program

**Hold to allow all** gives Sidegrid access to notifications from every program, including future installations. Displays can show private messages and sign-in codes. Select **Only those I allow** to revoke this access. The filter above controls only this alert. Files and backups can't enable this permission.
