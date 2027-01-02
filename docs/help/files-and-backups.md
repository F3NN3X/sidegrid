# Files and backups

Give a page, screen, theme or widget to somebody else as a file, bring one in, and keep a backup of everything.

## Bring in a file

Drag a file into Studio or choose **File** in Edit to open it. Review the contents before importing. A `.sidegrid` file contains a screen, theme, widget or [package](own-packages.md#from-a-file-or-a-folder). Imported widgets appear in [Widgets](studio:widgets), themes under **From packages** in [Theme](studio:theme), and media and fonts in the [library](library.md).

## Give something away

1. Use **File** in Edit to export a page or screen. To export a theme, open **File** in Theme. For a custom widget, select it in [Widgets](studio:widgets) or open **File** in the widget editor.
2. Type a **Name**. **Author** can be left blank.
3. For a page or a screen, choose under **Include alerts** which alerts go along: **None**, **This page only** or **This screen only** (those that reference it), or **All**.
4. Review **In the file** and **Left out**, then select **Save file**. Your browser puts it in Downloads, unless you chose another folder there.

An alert that shows notifications goes without the programs it is for. What you allowed on this PC never goes along.

[Share something you made](own-packages.md#share-something-you-made) says what the file holds, what you have to check yourself before you give it away, and how to send it to Themely.

**Save as template**, under **File** in Edit, keeps a screen as something new screens can start from.

## Make a backup

In [Settings › Backups](settings:backups), select **Back up now**. This saves screens, widgets, themes, library, displays, connections and settings. Select **Download copy**, then move the file from Downloads to another drive.

## Back up on a schedule

1. In [Settings › Backups](settings:backups), set **Scheduled backups** to **Daily** or **Weekly**. Daily is at 12:00, weekly is Monday at 12:00.
2. Choose how many **Scheduled backups to keep**. When a new one is made, the oldest scheduled ones above that number are deleted.

If the PC is off or asleep at that time, or Sidegrid isn't running, one backup is made when it's back, however many were missed.

Backups you make yourself, imported ones and those made before an update, restore or reset are never deleted by the schedule.

If a scheduled backup fails, for example because the disk is almost full, Studio says why, and Sidegrid tries again every hour. No backup is deleted then.

A backup leaves out linked folders and files whose names are too long or not allowed. If that happens, or a screen, widget or settings file is damaged, or the connections, the list of your packages or the list of what you sent to Themely can't be read, Studio says which, and keeps the older scheduled backups until one is complete.

Scheduled backups are on the same drive as Sidegrid. Now and then, use **Download copy** and keep one on another drive.

## Put one back

1. In Settings › Backups, select **Restore…** beside the backup. For a file from another PC, select **Browse…** first.
2. Review the data that will be replaced, then select **Restore**.

When your latest changes aren't saved yet, **Restore** and **Back up now** stop and say so. Try again in a moment, or go on without those changes.

Sidegrid first makes a backup of how it is now, so you can go back. **Safety** and the backup schedule stay as they are now.

An older backup from this PC can turn on **Let other devices connect** again. The review says so before you restore it.

## Not in a backup

- Passwords and keys. A connection asks for its key again on another PC.
- The keys of your displays. A display that is paired now and is also in the backup stays paired, and where it is stays as it is now. A display that isn't in the backup is removed, so pair it again with a new code. Restoring the safety backup that Sidegrid made just before doesn't pair it again either. On another PC every display is paired again.
- What you have allowed on this PC, under Safety, and whether another PC may edit: a backup can turn that off, but not on.
- Sign-ins to websites on a **Web page** widget. **Reset everything** deletes them too.
- Installed packages on this PC stay installed. On another PC, install them again in [Marketplace](studio:marketplace).
- The history of values.

## To another PC

Save a copy of the backup. On the new PC, select **Restore backup…** during [initial setup](studio:first-run) or import the file in Settings › Backups.

What is set under **Start**, **Network**, **Updates** and **Safety**, the backup schedule, which programs' notifications are read, and what a display may do on the PC, don't come along. Set them again on the new PC.

## Reset everything

[Settings › Troubleshoot](settings:trouble) includes **Reset everything…**. This backs up first. If backup fails, reset stops. Reset removes screens, widgets, themes, library, settings, rules, alerts, displays, editor access and connections. It keeps installed packages, remotes, connection keys and your Themely sign-in. Sign out in [Marketplace](studio:marketplace).
