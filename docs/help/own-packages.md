# Packages of your own

A package doesn't have to come from the [Marketplace](packages.md). It can be a file that ends in `.sidegrid`, or a folder on this PC. That is also how you give somebody else what you made.

## From a file or a folder

Open [Installed](studio:marketplace/installed), and select **Install from a file**. You can also drop the file on Studio. Sidegrid shows what is in it before anything happens.

- A file with a new data source has to be signed by Themely. One that isn't can't be installed.
- If you are making a data source yourself, select **Install from folder…**, enter its location and select **Review**.
- When nobody has signed a package that has code, such as a data source or the script of a widget, you press and hold **Hold to install**. Install it only when you trust where you got it.

A folder, or a file that Themely hasn't signed, is never updated by itself: see [A newer one](packages.md#a-newer-one).

## Share something you made

1. Export it: a page or a screen in Edit, a theme in Theme, a widget of your own in Widgets. [Give something away](files-and-backups.md#give-something-away) says how.
2. Give the file to whoever wants it. They drop it on Studio.

What goes into the file:

- A widget, with its pictures, and its script when it has one.
- A theme, with the pictures and fonts it uses. A font goes along only when its file says that others may have it.
- A page or a screen, with the widgets, theme and pictures of yours that it shows, and its alerts when you choose so. What a camera wrote in a picture is taken out.
- The name you type, and **Author**. Left blank, your name is omitted.

What stays on your PC:

- Your connections and their keys, and what you allowed on this PC.
- The addresses, keys, places of files and names of yours that Sidegrid recognises. It can't recognise them all, so read what is **In the file** and what is **Left out**, and look at your texts and pictures.
- What belongs to a package, such as its widgets and themes. Whoever opens your file needs that package too. Only what is listed under **Shared files** goes along. To give away a theme from a package, first save it as a theme of your own.

A data source can't be exported. Its folder can be shared, or sent to Themely as below.

## Publish on Themely

You can send a widget, a theme or a screen of your own to Themely, and a data source that you installed from its folder.

You need an account on Themely that is an author, and a publisher name there, such as `acme`. The name of each of your packages begins with it.

1. Open the widget, the theme or the screen, and select **File › Send to Themely…**. For a data source, choose it under [Installed](studio:marketplace/installed) and select **Send to Themely…**.
2. Select **Get a code**, and enter it on Themely's page. This sign-in is only for sending. Sidegrid forgets it when it closes, and after a day at the latest.
3. Fill in what the package says of itself. It says that it is by your publisher name, not by the name of your account. **Name on Themely** can't be changed later. If a package has that name already and Sidegrid doesn't know it as this one, for example because you deleted what it was made from, you are asked whether this is its next version. Under **Made by others**, name each font and picture that somebody else made, with its licence.
4. Look at what is **In the file** and what is **Left out**, at what it may do, and at your titles, texts and pictures. Everybody can see them. Sidegrid warns you when a text you typed has an address, a key or a name of yours in it.
   Some things stay out until you tick them: see [What everybody sees](#what-everybody-sees).
5. Read what happens then, and select **Send** or **Send and publish**.

What happens then:

- The first version waits for a person at Themely.
- A version that may do more than the one before waits for a person too. When Themely uses other checks than this Sidegrid has, that isn't certain, and you are told that it may go live by itself.
- While the page of a package isn't published, a person looks at each version. If you publish the page before the checks are over, the version may go live by itself.
- Any other version goes live by itself once Themely's checks pass. When Themely uses other checks than this Sidegrid has, you are told that it may. Everyone who has the package gets it as an update. You can't take it back from Sidegrid. If something is wrong, send a higher version, or ask Themely to withdraw this one.
- After the first version, select **Add pictures, text and a price**. Nobody sees the package before you publish its page on Themely.

[Yours](studio:marketplace/yours) in the Marketplace shows how each one stands: **Being checked**, **Waits for a person**, **Accepted, not public yet**, **Live** or **Not accepted**, with Themely's reason. If the connection breaks off while you send, it shows **Not known whether it arrived**. Sign in to send, and Sidegrid asks Themely.

Good to know:

- A data source is sent as its folder is. Sidegrid removes nothing from it. The last step lists every file, and the lines of its texts where it found an address, a key or a name of yours. It doesn't look into pictures and other files that aren't text.
- When it has code in it, such as a data source or a script, the last step says so: that code runs on the PC of everybody who installs it.
- Sidegrid asks Themely once more when you select the button. If what happens to the version has changed since you looked, nothing is sent and you look again.
- Themely takes packages of up to 8 MB, with 256 files of up to 4 MB each. It takes no theme that the checker has a warning for.
- One version can wait at a time.
- Themely signs the package. You need no key for that.
- What is in a package keeps its name there from version to version, also when you give it another title, so what people made with it goes on working. Backups have these names.
- What it needs has to be on Themely too.

### What everybody sees

A screen goes with the widgets and themes of yours that are on it. What you made can say more about you than you think, so Sidegrid leaves these out of a screen, a widget and a theme until you tick them:

- **Pictures and videos** from your library. Each is shown large. Tick one only if you made it or may share it, and say who made it when somebody else did. What a camera wrote in a picture is taken out.
- **Web pages and pictures from the internet**, each with its address. Addresses in your own network, those that lead on to one, and those with a name or a key of yours in them, can't be ticked and always stay out.
- **Touches that do something on the PC**, such as playing or pausing music, each with all that it sends. What is chosen from things of your PC, such as a program, a game or a scene, always stays out.
- **Alerts** of this screen, one by one. An alert that shows notifications is off until its new user has chosen the programs.

After a tick, select **Look again**: the file is put together anew. If it doesn't work without something you haven't ticked, such as the touch of its only button, Sidegrid says so and doesn't send it. **Your texts** lists every text that you typed, on the screen and in the widgets and themes that go with it. It also lists the numbers and the time zone you chose, and names in the file that were made from a title of yours, such as `emma-s-room` for a layout. Read all of them, because Sidegrid can't know that the name of a room or a person is private. It doesn't list what is written in a script, so read that yourself: the list **In the file** says which widget or theme has one.

**In the file** also says what each widget and theme is called there, which everybody can see. It is made from its title, unless something of yours is in that.

Pictures in a theme of your own are asked about one by one too. They get other names, except where an option or an effect of the theme uses the name. Pictures that the theme doesn't use stay out. A widget or a theme that somebody gave you in a file is theirs to send, so take it out of the screen first. A data source that the screen needs has to be on Themely, and whoever uses the screen chooses a connection of their own.

[The package file](https://github.com/F3NN3X/sidegrid/blob/main/docs/formats/package.md) says how to make a package by hand, from a file you exported. The **sidegrid** command checks it, draws its pictures and packs it. Switch it on in [Settings](settings:start).
