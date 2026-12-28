# A widget of your own

Create a widget from scratch or customise a copy of an existing one.

![A widget of your own shown in three sizes, with its parts on the left and its settings on the right.](pictures/own-widget.png)

## Begin

- **From nothing**: press [New widget](studio:builder/new), type **Its name**, choose what **It begins as**, and press **Make it**.
- **From one that is there**: choose it under [Widgets](studio:widgets), press **Make your own**, name it and press **Make it**. The other one stays as it is.
- **From a card**: choose it in Edit, and press **Change this widget**. When it isn't yours, your changes are only in the studio until you press **Save as your own**, type a name and press **Save it**. That makes a copy.

Each change to your own widget is saved at once. To change it later, choose it under [Widgets](studio:widgets) and press **Change it**.

## Parts and values

A widget is made of parts, such as a text, a number, a gauge or a row of parts.

- Press **Add**, choose **Where it goes**, and then a kind.
- Press a part in the widget to change it, or drag it to where it should be.
- On the left, switch from **Parts** to **Values** to put a value into the chosen part.

On the right you say what the part shows, how it looks, and under **When it's shown** when it is there at all.

## Sizes

You see it at **Smallest that works**, **Usual** and **Large**. In place of **Usual** there is **On your page** when a page has it. When the parts need to lie otherwise on a small card, press **Add an arrangement** and say when it is used.

**When there is nothing** says what the widget waits for, and what it says until then.

## Settings and presets

Select **Customise per card** beside a field or **Add a setting**. To save a group of settings, choose them under **Preview settings**, then select **Create preset**. Find it in Edit under **Presets**.

## A web page in it

A web page needs an `https://` address without credentials. For a local page, add its address under [Settings](settings:network) › **Local web addresses**. Local addresses can use `http://` if you enter the address in a widget setting. Sidegrid cannot embed its own pages.

Settings in an address such as `https://example.com/?city={set.city}` are sent to the site. You cannot include PC readings. In a package, specify the host explicitly. A setting in or before the host triggers a warning that any site can open. A setting for the whole address shows the default site or explains who chooses the page.

## Its file as text

Press **As text**, or `Ctrl+E`, to see the widget's file beside it. Change the text and press **Save the text**. What is wrong in it is listed with its line.

## Use it, take it along, delete it

Select your widget in [Widgets](studio:widgets), export it and [open the file](files-and-backups.md#bring-in-a-file) on the other PC. Exported pages and screens already include their widgets.

To delete one, choose it under Widgets and press **Delete**.
