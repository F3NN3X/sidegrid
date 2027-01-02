# Programs you can control

A display button can control OBS or Meld Studio, press a Stream Deck key, control audio or start an approved program.

## What can be connected

- **OBS Studio**, **Meld Studio** and **Stream Deck** are added under [Data sources](connections.md).
- **Discord** is added there too: see [Your Discord call](#your-discord-call).
- **Spotify** too: see [Music from Spotify](#music-from-spotify), and [your playlists](#playlists-from-spotify).
- **Streamer.bot** is added there: see [Streamer.bot](#streamerbot).
- **Twitch** can do more than show your stream: see [Your Twitch channel](#your-twitch-channel).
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
- Your lights stay on while your PC sleeps. To have them off, turn on **Turn lights off while the PC sleeps** under Data sources › OpenRGB. It turns off only lights you changed with Sidegrid since it started, and they come back on after the PC wakes and OpenRGB runs. Lights that write every change to their own memory stay on.
- **All lights** shows the average brightness. If only some lights could be changed, OpenRGB says so under Data sources.
- OpenRGB doesn't say whether a light did what it was told. Sidegrid shows what OpenRGB believes.
- The last one to change a light is right. The programs of the makers, Windows' Dynamic Lighting, a game or an effect in OpenRGB can change it again, and Sidegrid doesn't win it back.
- Some lights write every change to their own memory, which wears out in time. Where OpenRGB says so, Sidegrid changes such a light at most every 2 seconds. This hasn't been tried with a real light yet, and an older OpenRGB may not say it. It never saves to a light itself, and never changes your profiles.

## Music from Spotify

The widget **Now playing** shows any player of this PC and needs nothing from you. The widget **Music from Spotify** shows what plays in your Spotify wherever it plays, also on your phone or a speaker. It has shuffle, repeat, Liked Songs, what comes next, and moves the music to another device. The list button at the top opens the whole title and more buttons, also on a small card. Add Spotify [under Data sources](connections.md#spotify) first. You need Spotify Premium.

- It's read every 10 seconds while it plays and a display shows it, and every 30 seconds while it's paused or nothing plays. So a change made on your phone can take that long.
- **Spotify signs you out every six months.** Data sources says so two weeks ahead. Press **Sign in** again there.
- If Spotify wants a break, the card says until when. Meanwhile play, pause, next and previous still work while Spotify plays on this PC, and nothing new is read.
- An episode has 15 seconds back and ahead instead of previous and next. A button that Spotify doesn't allow right now isn't there.
- **Open Spotify** opens it on this PC, whichever display you touch.
- Spotify's rules allow only touches on this widget. So your own buttons, gestures, scenes, rules and remotes can't control it, no package can use any of it, and a theme's effects don't lie over the cover.
- What plays is kept only in memory, and there is no history of it.

Sidegrid isn't made or approved by Spotify. Spotify's name and logo belong to Spotify AB. The app you made there is yours, under Spotify's terms, and Spotify can end it. To stop using it, remove Spotify under [Data sources](studio:sources), and then your app at [spotify.com/account/apps](https://www.spotify.com/account/apps/), because Sidegrid can't do that for you.

## Playlists from Spotify

The widget **Playlists from Spotify** has your playlists and Liked Songs. Touch one to look into it, then a song to play from there, or the play button for all of it. It uses the same connection and has the same rules as **Music from Spotify**.

- If you signed in to Spotify before Sidegrid had playlists, the widget asks you to sign in again [under Data sources](studio:sources). Spotify then also asks for your playlists. Liked Songs and **Music from Spotify** work without it, so you only need to if you want your playlists here.
- There are 20 on a page, because Spotify wants no more at once. The arrows at the bottom go to the ones before and after, and **Open Spotify** opens Spotify, with the playlist you are looking into. Under Liked Songs and the list of playlists it opens only Spotify.
- Spotify needs a device to play on. If it isn't open anywhere, touch **Open Spotify** first.
- A song from Liked Songs plays, and then those after it, 50 in all. A playlist plays to its end.
- Spotify doesn't show apps what is in the playlists it makes itself. They still play.
- Files of your own in a playlist aren't listed. They still play when Spotify comes to them.
- Whoever can touch the display can read the names of your playlists and start them. They can also search and play what they find.

### Search in Spotify

Touch the magnifying glass at the top of the card. Type, touch **Search** (the magnifying glass among the keys), and touch what you want to play. An album, an artist or a playlist plays from its start. Spotify gives at most 10 of each kind.

- On a display of this PC, Sidegrid shows its own keys, because the program you work in keeps the keyboard. They follow the region set in Windows (Settings › Time & language › Language & region › Regional format): QWERTY, QWERTZ or AZERTY with the letters of your language, Cyrillic or Greek. **áëñ** has more accents, and **123** has digits and signs. Hold the delete key to go on deleting.
- On a phone, a tablet or in a browser, touch the field and use the keyboard of the device. If it has none, touch **Keys**.
- There are no keys for other scripts yet, such as Arabic, Chinese, Hebrew, Hindi, Japanese, Korean and Thai. The search says so, and has Latin letters if you want them. A phone or tablet as a display can type them. Vietnamese has its letters, but not every one with a tone.
- What you type and find is only on that display. It is gone when you close the search, and after a minute without a touch. This PC keeps what Spotify answered in memory for up to 5 minutes, without your words, so that the same search again doesn't ask Spotify.
- An **E** marks a song that Spotify calls explicit.

## Your Discord call

The widget **Call** shows who is in your call and who talks, and has buttons for mute, deafen and leave. On a small card it shows how many people there are, and mute. A button of your own can do the same: choose **Run action**, then one of those for Discord. It works only with Discord on this PC. Add it [under Data sources](connections.md#discord) first.

The widget **Voice channels** shows who is in the channels you choose, and has buttons to join them. Choose the channels in [Edit](studio:edit), while Discord runs: the list has those of all your servers, and says so when a server didn't answer. A card can have up to 24. Who is in a channel is asked every half minute, and shown at once only for the call you are in.

- **Joining takes two taps**, because the others can hear you as soon as you are in. When you are in a call already, the button asks **Leave this call and join?** first.
- The preset **Discord call** of the **Buttons** widget has mute, deafen and leave, and the first two light up while they are on. **Lit while this is on** does that for any other button too.
- **Quitting Sidegrid probably unmutes you.** Discord undoes what a program changed as soon as that program closes. When Sidegrid muted you in a call, **Quit** and an update ask first: mute yourself in Discord before you go on. The same happens when you sign in to Discord again here, change its Client ID, or turn off or remove it, and its form warns you. After a crash nobody can ask. To be sure, mute the microphone in Windows instead, with **Mute or unmute** for sound: that stays.
- Only one program at a time can control Discord's sound. If a Stream Deck plugin does so already, Sidegrid shows your call but can't mute you. Close the plugin first.
- **Names are hidden while you record or stream**, so that nobody sees them in a video. The card then shows only how many people there are, and mute, deafen and leave go on working. Sidegrid knows only of OBS and Meld Studio, connected under Data sources, and if one of them closes while it records, names stay hidden until it is back and says that it's over. They are hidden too as long as a connected one doesn't answer, for example because its password is wrong or its PC is off: it could be recording. Turn this off in the Discord connection.
- The names of the others are shown to whoever sees the display. Sidegrid shows no pictures of them, keeps no list of who was there, and can't read or send messages. No package can use any of it.
- If Discord ends the sign-in, Data sources says so. Press **Sign in** again there.

Sidegrid isn't made or approved by Discord. The app you made there is yours, under Discord's terms, and its name must not look like one of Discord's or Sidegrid's own. To stop using it, remove Discord under [Data sources](studio:sources). In Discord, under **User Settings › Authorized Apps**, you can also take back what you allowed, and on the page for developers you can delete the app.

## Your Twitch channel

The widget **Twitch buttons** makes a clip, sets a marker, changes your title and category, runs an ad or gives a shout-out to another channel. What your viewers notice needs two taps: the title, the ad and the shout-out. After the first tap the display says what goes out.

1. Turn on **Twitch buttons** in [Settings › Safety](settings:safety).
2. Press **Sign in** at Twitch under [Data sources](studio:sources), also if you are signed in already. Twitch then lists what Sidegrid may do. Until you do this, Sidegrid only reads.
3. Add the widget, and enter your titles and the channels for shout-outs in its settings.

The buttons always work on the channel you signed in with, even if you entered another one to show. Clips, markers and shout-outs need a live stream, markers also past broadcasts, and ads a Twitch affiliate or partner. On a screen from a package the buttons do nothing. Make a copy of the screen, then enter your own titles and channels there.

When Twitch doesn't answer in time, the button says whether nothing was sent, or that you have to look on Twitch before you try again.

To take the rights back, turn the setting off and sign in again, or remove Sidegrid under Connections on Twitch.

## Streamer.bot

The widget **Streamer.bot** has a button for each of its actions that you choose. A button of your own can run one too.

1. In Streamer.bot, open **Servers/Clients** and then **WebSocket Server**. Leave **Endpoint** at `/`. Turn on **Authentication** and **Enforce**, enter a password and press **Start Server**. Without **Enforce**, every program on this PC can run your actions, also with a password: Data sources tells you so.
2. Add **Streamer.bot** under [Data sources](studio:sources), with the same password.
3. Turn on **Streamer.bot actions** in [Settings › Safety](settings:safety).
4. Add the widget and choose the actions.

An action can do anything you made it do there, such as write in your chat or start a program. Sidegrid only says which one to run. Displays can run only the actions on their own buttons, and screens and widgets from somebody else can't run any. Make a copy of such a screen, and choose your own actions there. An action that is gone or turned off in Streamer.bot isn't run. **Sent to Streamer.bot** means that it has taken the action. Neither the button nor a scene waits for its end: the next step of a scene follows at once. If Streamer.bot doesn't answer at all, the button says so: look there before you try again.

## Make a button

1. In [Edit](studio:edit), add the **Buttons** widget and choose it.
2. Under **Buttons**, select **Add**, or select an existing button.
3. Under **On tap**, select **Choose action**, or **Next action** for one more step.
4. Choose **Go to a page**, **Run action**, **Start a program**, **Open more buttons** or **Show another screen**.

For the same actions on several buttons, make a [scene](scenes.md).

Actions run in the order of the list, also after **Show another screen**. If one fails, the rest are skipped, and the button says why. When the button is no longer shown, the display says it at the bottom.

These actions have **Set to**: mute, solo, stream, record, pause a recording, play, lock the page, show the island and mute alerts. **Toggle** changes whatever it is now. **On** and **Off** always lead to the same result, so use them when a button does several things. Some plugins only offer a toggle.

- Play and pause go to the player that Windows shows as current, which is the one in **Now playing**. If no player is open, **Next track** and **Previous track** fail, and the actions after them are skipped.
- Muting a microphone, app or output is done once Windows says so. If you mute your microphone before **Record**, the recording starts only after that. A volume doesn't wait as long, so use mute there.
- Muting alerts for some minutes starts that time again each time.
- Meld Studio can only be told to toggle. Until it confirms a change, another press changes nothing and says so.

**On hold** gives a button a second action. Other widgets have the same under **Tap, hold and swipe**, as **On tap** and **On hold**. Under **Presets**, **OBS** replaces the buttons with OBS buttons.

For a button on every page, put it on [the page rail](pinned.md#the-page-rail).

## What may need your permission

- To press Stream Deck keys, switch on **Press Stream Deck keys** for the display under [Screens](studio:screens).
- To start and stop a stream, turn on **Start and stop the stream in OBS or Meld Studio** in [Settings › Safety](settings:safety). The button has to be held.
- For clips, titles, ads and shout-outs on Twitch, turn on **Twitch buttons** there too, and sign in to Twitch again.
- To run actions of Streamer.bot, turn on **Streamer.bot actions** there.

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
