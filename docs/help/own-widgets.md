# A widget of your own

Create a widget from scratch or customise a copy of an existing one.

![A widget of your own shown in three sizes, with its parts on the left and its settings on the right.](pictures/own-widget.png)

## Begin

- **From scratch**: select [New widget](studio:builder/new), enter a **Name**, choose under **Start with**, and select **Create widget**.
- **From an existing one**: choose it under [Widgets](studio:widgets), select **Customise a copy**, name it and select **Create copy**. The original stays unchanged.
- **From a card**: choose it in Edit, and select **Edit widget**. When it isn't yours, your changes stay in Studio until you select **Save a copy**, enter a name and select **Save**.

Changes to your own widget save automatically. To edit it later, choose it under [Widgets](studio:widgets) and select **Edit**.

## Parts and values

A widget is made of parts, such as a text, a number, a gauge or a row of parts.

- Select **Add**, choose **Where it goes**, and then a type.
- Select a part in the widget to edit it, or drag it into place.
- On the left, switch from **Parts** to **Values** to assign a value to the selected part.

On the right you choose what the part shows and how it looks. Under **Visibility**, **Show when** says when it is there at all.

## Shared parts

A part that you use in several widgets, such as a gauge with its name above it, can be shared. Then you change it in one place.

- **Make one**: select the part and choose **Make shared part…**. Enter a **Name**, and tick the values and texts that may differ from widget to widget. The widget looks the same afterwards.
- **Use it**: in another widget of your own, select **Add** and choose it under **Shared parts**. On the right you choose what differs there.
- **Change it**: select it in a widget and choose **Edit shared part**, or open [Shared parts](studio:widgets/shared-parts) and select **Edit**. Changes save automatically and show in every widget that uses it. To let another value or text differ, select a part in it and choose **May differ per widget** beside the field. If a widget can't show the change, Studio says which one and why.
- **Go back to normal parts**: select it in a widget and choose **Turn into normal parts**. The other widgets keep the shared one.

When you delete a shared part, the widgets that use it keep a copy of it. **Undo** brings it back in all of them, except where you changed the copy meanwhile. A shared part can't be deleted while the file of one of your widgets can't be read.

A shared part can't contain another shared part, or anything that uses what a widget remembers. A widget that you export or send contains normal parts, so whoever opens it doesn't need your shared parts.

## Sizes

You see it at **Minimum size**, **Usual** and **Large**. **On your page** replaces **Usual** when a page has it. When the parts need another arrangement on a small card, select **Add layout** and set when it applies.

**Empty state** sets what the widget waits for, and its message until then.

## Settings and presets

Select **Customise per card** beside a field or **Add a setting**. To save a group of settings, choose them under **Preview settings**, then select **Create preset**. Find it in Edit under **Presets**.

## A web page in it

A web page needs an `https://` address without credentials. For a local page, add its address under [Settings](settings:network) › **Local web addresses**. Local addresses can use `http://` if you enter the address in a widget setting. Sidegrid cannot embed its own pages.

### Full screen

Turn on **Full screen button** in the **Web page** widget's settings to put a button on the card. New Web page cards have it on. Select it to fill the display with the card. The page isn't loaded again, so a video goes on. To go back, use the button at the top right or press Escape, or choose a time under **Close full screen**. If you last clicked in the page itself, the page gets the keys: use the button instead.

On a touchscreen that Sidegrid [reads over USB](touch.md#its-driver), you can tap and scroll inside a web page when the display is a window of the Sidegrid app. See [Touch on web pages](touch.md#touch-on-web-pages).

Changing page or screen, or a display that dims, also ends full screen. Alerts and the island stay on top.

Any card can do this: select it in Edit and choose **Full screen** under **Tap, hold and swipe**. Items on a rail can't.

### Reload button

Turn on **Reload button** in the **Web page** widget's settings to put a button on the card that loads the page again. Use it when something on the page stopped by itself, such as a video that says something went wrong. In Sidegrid's own browser it loads the page that is open there, and you stay signed in. On any other card it goes back to the card's address. The button is also there in full screen.

If the same thing keeps going wrong in Sidegrid's own browser, press the button right after it happens, then look in the [log](troubleshooting.md#the-log-and-the-report) for **a site, before that**. These lines say what Sidegrid stopped, where the page went to renew your sign-in and which of its requests failed, up to 30 of them. **Pressed**, **by itself** and **sent on** say how a page came to go to another site. Some failed requests are usual, for example when your network blocks ads. After a second press the log says only what happened since the first.

### Zoom

**Zoom** in the **Web page** widget's settings makes the page smaller or larger. Smaller shows more of it. A YouTube video always fits its card.

### Sidegrid's own browser

A web page on a card usually opens in a closed frame without cookies or saved data, so that a site can't follow you or reach your displays. Many sites refuse to be shown that way, and the card then says something like "refused to connect". When a site on the internet says so itself, Edit tells you.

The **Web page** widget can show such a site in Sidegrid's own browser and keep you signed in, on a display that is a Sidegrid window (**Screens › Add a display › Monitor on this PC**):

1. In Edit, select the card and turn on **Show in Sidegrid's own browser**.
2. Sidegrid names the site. Select **Allow**.
3. If the site needs a sign-in, select **Sign in…** and sign in with your keyboard. The top line of that window shows which site you are at. Close it when you are done.

**Whoever can touch the display uses the site as you.** They can read, send, change and buy what you can there. Don't allow a site where that would be a problem, such as your bank. All cards and displays of this PC share one sign-in for each site.

- A tablet, a browser and other PCs don't show such a card's page.
- You can tap, scroll and click on the display, but not type there.
- The page stays on its own site and the others you allowed. `music.example.com` and `accounts.example.com` count as one site, so allowing one allows all of `example.com`. Names at home work the same: `https://photos.home.lan` also allows `https://router.home.lan`. An IP address, a name without a dot or an `http://` address allows only itself. Other links aren't opened, and the card says so.
- If the site sends the page to another one to sign in again, the card says that. Sign in again with **Sign in…** in Edit.
- A page of YouTube may go to Google's sign-in (`accounts.google.com`) by itself to renew yours. The card is empty for that moment and can't be touched. If you have to sign in yourself, the page comes back after 10 seconds and the card says so. Selecting **Sign in** on the page itself opens nothing: use **Sign in…** in Edit.
- **Reload interval** isn't used for these cards.
- **Site sees** is the device that the site is told it is on, such as an iPhone. Many sites have a phone layout, which suits a narrow card. **Your own text** is sent as the browser's name (user agent). Some sites still turn you away: this doesn't get past a site's own rules or sign-in checks. A page in a closed frame always sees the device it is shown on.
- **When not shown** is what happens while another page of the screen is open. **Stop after 5 minutes** closes the web page, and it loads again when it's shown. **Keep running** leaves it open, so music goes on. If the display shows another screen, for example for an alert, the page goes on for up to 5 minutes with both choices.
- Each open page uses as much memory as a browser tab, often several hundred MB. A display keeps at most eight open.
- If a page stops, select **Load again** on the card. If something on the page stops by itself, such as a video, use the [reload button](#reload-button).
- The site gets no microphone, camera, location, notifications or downloads. It can only open another window while you sign in.
- You can use a passkey in the sign-in window. A site that asks for it again on the display won't work there.
- Some sites ask you to sign in again after Sidegrid was closed.

[Settings › Safety](settings:safety) › **Signed-in web pages** lists the sites. **Remove** takes the permission back and closes its sign-in window. **Sign out and clear** signs you out of all of them and deletes what they stored. Sign-ins are kept by the web engine in Sidegrid's data folder on this PC. Other programs running under your Windows account may be able to read them.

Settings in an address such as `https://example.com/?city={set.city}` are sent to the site. You cannot include PC readings. In a package, specify the host explicitly. A setting in or before the host triggers a warning that any site can open. A setting for the whole address shows the default site or explains who chooses the page.

## Its file as text

Select **Text view**, or press `Ctrl+E`, to edit the widget's file beside the previews. Then select **Save text**. Errors are listed with their line.

## Use it, take it along, delete it

Select your widget in [Widgets](studio:widgets), export it and [open the file](files-and-backups.md#bring-in-a-file) on the other PC. Exported pages and screens already include their widgets.

To delete one, choose it under Widgets and select **Delete**.
