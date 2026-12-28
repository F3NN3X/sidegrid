# Alerts

An alert tells you on your displays when something is so: the graphics card gets too hot, a drive is almost full, the network is gone. You find them under [Rules › Alerts](studio:rules/alerts).

## Make one

The quickest way, for a graphics card that gets too hot:

1. Select **New alert**, then **Graphics card is hot**. It warns over 85 °C for 10 seconds, until it is under 80 °C.
2. Change the numbers if you like, and select **Add the alert**.

For any other value:

1. Select **New alert**, then **Choose a value**. Type a part of its name, such as `memory load`, and press `Enter`.
2. Under **Warn me when**, choose whether it has to be over or under, and type the number.
3. Set **Condition duration (seconds)** to ignore brief spikes.
4. Select **Clear below** (or **Clear above**) and enter a value slightly inside your limit. Without it the alert comes and goes when the value stays around the limit.
5. Select **Add the alert**.

Later changes save automatically. Press `Ctrl+Z` to undo.

## How often would it have warned me?

The graph shows the value over the last five minutes with your limits, and estimates how often the alert would have triggered.

- Without history, Sidegrid can't estimate how often an alert would have triggered. It can still alert you now.
- Missing data prevents an alert from triggering. Check its source in [When a widget shows nothing](shows-nothing.md).

**Test alert** shows it on your displays.

## What it says

Without a message of your own, leave **Message below name** blank:

- When it watches one value, that is its number, such as 91 °C.
- When it watches several, it names those that are over their limit: **Memory 82 % · GPU 78 °C**.
- About something without a number, such as a network that is gone, it says its name.

The message updates while the alert is active: when memory falls and the processor goes over, it says so, without a new alert. History keeps the original message.

A message of your own is shown as you write it. **Value** inserts the reading, and **Problem** the value name and reading.

CPU and memory alerts on cards, banners and full-screen displays identify the app using the most resources. Anyone looking at the display can see its name. The island and alert history omit it.

The icon is that of what is wrong, such as a processor or a drive, in the colour of how serious it is. A small triangle beside it means a warning, and a small square on its corner a danger.

## Who sees it

On a page with [the island](island.md) an alert comes there. Elsewhere it is a card. **Appearance** changes that for one alert.

The displays that show it are listed below the message. Anyone who sees one can read all of the alert, including private text. Under **More**, **Screens** limits it to some of your screens.

Under **More** you also choose the page to open, the cards to highlight and the repeat delay.

Displays show one alert at a time, highest severity first. Select **Seen** on the display or under **Active alerts**. An alert can return if the condition clears and recurs or a different value crosses its limit.

## Warn me, from where you are

Where you see a number, you can be warned of it:

- At a value, under [Data sources](studio:sources/values), select **Create alert**.
- In Edit, select **Create alert…** from a card's menu to monitor its first numeric value. For list-only cards such as **Temperatures**, select **New alert** in Rules and choose a value.

A new alert opens with the value filled in. Nothing is saved until you select **Add the alert**, and the back button returns you.

## While something is wrong

The **Rules** badge counts active alerts you haven't acknowledged. Select the display status at the top of Studio or press `Ctrl+K` to lock a page, reload a display or mute alerts for an hour.

## What there was

[Rules › History](studio:rules/history) has the last 200 alerts, with how each ended. Select one to open its alert, if it still exists. Filter by severity, and turn on **Include tests** to see test alerts.

**Save as CSV** saves what is listed as a file for a spreadsheet. A text that a spreadsheet would run as a formula has a `'` before it.

The history, and the file, have all that an alert said. For an alert that shows notifications that is also what a message said, so look before you give the file to somebody.

## For all alerts

Under the list of alerts:

- **Alert appearance** applies unless an alert overrides it: island, card, banner or full screen, and for how long.
- During **Quiet hours** only the most severe alerts appear, or those you choose. Active alerts appear when quiet hours end.
- **Mute** keeps all of them quiet for a while, and the switch beside it turns all of them off.

## Windows notifications

An alert can also show a notification of a program, such as a message.

1. Select **New alert**, then **Windows notification**.
2. Under **Another program**, enter the name shown above its notifications, and select **Allow**.
3. Under **Contains**, enter a word to match. Then select **Add the alert**.

Without a text of its own it says the program and the title of the notification.

The alert is for the programs you tick. With **Any you allow** it also shows those you allow later, for another alert.

Sidegrid reads notifications only from apps you allow. Permissions apply when you add the alert. Removing an app revokes access for **all alerts**. Check the message here if Windows blocks access.

### Every program

**Hold to allow all** gives Sidegrid access to notifications from every program, including future installations. Displays can show private messages and sign-in codes. Select **Only those I allow** to revoke this access. The filter above controls only this alert. Files and backups can't enable this permission.
