# Packages of your own

A package doesn't have to come from the [Marketplace](packages.md). It can be a file that ends in `.sidegrid`, or a folder on this PC. That is also how you give somebody else what you made.

## From a file or a folder

Open [Installed](studio:marketplace/installed), and press **Install from a file**. You can also drop the file on the studio. Sidegrid says what is in it before anything happens.

- A file with a new data source has to be signed by Themely. One that isn't can't be installed.
- If you are making a data source yourself, type its folder under **Or the folder of a package**, and press **Look**.
- When nobody has signed a package that has code, such as a data source or the script of a widget, you press and hold **Hold to install**. Install it only when you trust where you got it.

A folder, or a file that Themely hasn't signed, is never updated by itself. Press **Update from a file** beside it, and choose the newer file.

## Share something you made

1. Export it: a page or a screen in Edit, a theme in Theme, a widget of your own in Widgets. [Give something away](files-and-backups.md#give-something-away) says how.
2. Give the file to whoever wants it. They drop it on their studio.

What goes into the file:

- A widget, with its pictures, and its script when it has one.
- A theme, with the pictures and fonts it uses. A font goes along only when its file says that others may have it.
- A page or a screen, with the widgets, theme and pictures of yours that it shows, and its alerts when you choose so. What a camera wrote in a picture is taken out.
- The name you type, and **Made by**. Left empty, whoever opens it reads that it was made by Somebody.

What stays on your PC:

- Your connections and their keys, and what you allowed on this PC.
- The addresses, keys, places of files and names of yours that Sidegrid recognises. It can't recognise them all, so read what is **In the file** and what is **Left out**, and look at your texts and pictures.
- What belongs to a package, such as its widgets and themes. Whoever opens your file needs that package too. Only what came in a file somebody shared with you goes along. To give away a theme from a package, first save it as a theme of your own.

A data source can't be exported.

## Publish on Themely

A file you export names no publisher. Somebody who opens it sees **No publisher stands behind it**. A package on Themely has a publisher and a version, and Themely signs it after it has looked at it. Until then, share it as a file, or for a data source as its folder. Sidegrid has no button that sends a package to Themely.

A package for Themely needs:

- A name in two parts, such as `acme.gauge`: yours first, then the package's.
- A title, a sentence or two about it, your name and a version.
- A licence, and in its credits each font and picture that somebody else made, with its licence.
- Pictures of it, with made-up values and nothing of yours in them.

[The package file](https://github.com/F3NN3X/sidegrid/blob/main/docs/formats/package.md) says how to make one from a file you exported. The **sidegrid** command checks it, draws its pictures and packs it. Switch it on in [Settings](settings:start).
