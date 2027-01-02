# The Marketplace

Packages add widgets, themes, screens or data sources. Browse Themely packages in [Marketplace](studio:marketplace) or open a `.sidegrid` file. See [Create and share packages](own-packages.md).

![The Marketplace with its packages as tiles, and on the right one that is chosen, with Install and what it does.](pictures/marketplace.png)

## Find one on Themely

1. Open [Marketplace](studio:marketplace) and search by name, author, tag or description. The arrow keys move from the search to the packages.
2. Choose **Data sources**, **Widgets**, **Themes** or **Screens** on the left to see only those. A package with several kinds in it is listed under each of them.
3. Choose a package to see its contents, permissions, requirements and author, whether Themely knows the publisher, and how it was reviewed.

**Recommended** has first what you have and can update, and then what was downloaded most. The other orders are beside the search.

Themely supplies pictures, ratings, prices and descriptions. Signatures determine which releases Sidegrid can install. Checking the catalogue doesn't disclose installed packages. Viewing pictures, previewing, installing, updating or requesting a new signature identifies the package to Themely.

A package that costs something says its price. See [Buy one](#buy-one).

The Marketplace opens with the last list, and shows the new one when it is there. When Themely can't be reached, you keep the last list, and installed packages still work. An expired list can't be installed from until it is refreshed. Select **Check again** to retry.

## Your favourites and downloads

While you are signed in to Themely, there is a choice beside the search:

- **Favourites** has the packages you marked with a heart on Themely, latest first. They show a small heart in every list. To add or remove one, open its page on Themely: **Manage on Themely** opens it from a favourite.
- **My downloads** has what you downloaded on Themely, and what you installed here while you were signed in.
- **Purchases** has what you bought there.

To sign in, select **Sign in to Themely** at the top right, and then **Get a code**. If Sidegrid says **Sign in again to see your favourites**, you signed in before it could request them.

What you install while you are signed in is added to your downloads on Themely, also when it is free. An update of what is free tells Themely nothing of your account. Sign out if you don't want that.

Withdrawn packages are in none of the lists. Without a network they are as Themely last reported them. Select **Check again** to retry.

## Try one first

A free theme, or a free widget, can be seen in the studio before you install it.

1. Choose a package and select **Preview**. Sidegrid downloads and checks it. Select **Cancel** to stop.
2. Themes preview on your last open page. Clear **Keep my background** to see the theme background. Sidegrid clears it automatically if the text would be hard to read. Widget previews show one card with sample or **Live data**. Choose a widget if the package includes several.
3. **Install…** opens the confirmation. **Back** ends the preview without installing.

A preview affects only Studio. It ends when you leave, preview another package, restart Sidegrid or reach the one-day limit.

**Preview** isn't offered for a package that costs something, includes a data source, shows a web page or requires another package.

## Install one

1. Choose it, and select **Install**.
2. Review its author, **Contents** and **Permissions**. Required packages are listed and installed with it.
3. Select **Install**.

A package from a file asks too: see [From a file or a folder](own-packages.md#from-a-file-or-a-folder).

Review the scripts and services listed before installation. Scripts run in isolation with the listed access. A Themely signature identifies reviewed packages. For POST requests, the author says the request leaves server data unchanged.

A theme with animation may contain flashing, and Sidegrid says so before you install it.

When a package needs a newer Sidegrid, it says which. [Settings](settings:updates) has Sidegrid's own updates.

## Buy one

A package that costs something is bought on Themely, in your browser. Sidegrid never sees a card or your password. It has to know which account is yours, so that it can install what you paid for.

1. Choose the package, and select **Buy on Themely**.
2. If you aren't signed in, select **Get a code**, and then **Open Themely's page**. Sign in there, enter the code and confirm. If the code expired, select **Get a new code**.
3. Select **Buy on Themely**, and complete the purchase in the browser.
4. Return to Sidegrid. **Install** appears after a few seconds. If it doesn't, select **Already purchased**.

Purchases are marked in the list, also on another PC where you are signed in. The button at the top right of Marketplace opens your account with all purchases.

- After a refund, installed copies keep working without updates.
- When Sidegrid says **Sign in again**, your session expired after a year or access was revoked on Themely. It can also predate favourites and downloads. Installed packages still work.
- When Themely can't be reached, installed packages still work. A new purchase appears once it can be reached again.
- When you reach the download limit for a purchase, Sidegrid says so. Installed packages still work.

Windows protects your local sign-in details. Backups exclude them. Sidegrid sends them only to Themely to check purchases, favourites and downloads, install packages or authorise updates. **Sign out** removes local access immediately. To revoke access on Themely too, open Account settings › Security › Connected apps.

## Its screens

Choose the package under [Installed](studio:marketplace/installed), and select **Use its screen**, then **Add to my screens** for your own copy. If it needs a connection you don't have, Sidegrid offers **Connect**.

With several connections of a kind and several pages using one, check **Choose it for each page** to use a different one on each.

Review which screens each included alert affects before adding it. Windows notification alerts and alerts missing a connection start disabled. If pages use different connections, Sidegrid uses the target page or highlighted cards to identify the connection. If it cannot, the alert starts disabled. Review these in [Rules › Alerts](studio:rules/alerts).

## What is installed

[Installed](studio:marketplace/installed) has every package on this PC, in one of three views:

- **Grid** shows each as a picture.
- **List** has a line for each, with who made it, its version and what is in it.
- **Details** says all there is of each, one under the other.

In Grid and List, choose a package to see its permissions, requirements and where it is used, and to update or remove it. Close it to return. Sidegrid remembers the view and order on this PC.

Search by package contents, name or publisher. Beside **All** are the types with their counts. The arrow keys move from the search to the packages.

**Needs attention** lists updates awaiting approval, withdrawn releases, changed files and missing dependencies. **Shared files** lists exported and standalone files.

Each package shows its licence, and whose fonts and pictures it includes when the author names them.

## A newer one

With a Themely package installed, Sidegrid checks two minutes after startup and every six hours. Otherwise it checks when you use Marketplace or open a package file. Automatic updates apply only if no extra permissions are needed. Displays use the old version until installation finishes. See **Update history** under [Installed](studio:marketplace/installed).

A version that requests more permissions waits for your approval, and [Marketplace](studio:marketplace) shows a badge. Choose the package under [Installed](studio:marketplace/installed), select **Update to**, read what's new, and select **Update**.

Purchases also update automatically while you are signed in. Otherwise the package says **Sign in to update**. Unpurchased or refunded packages stay as they are.

- Select **Check now** to check for package updates.
- **Everything is up to date** appears only when every package could be checked. When some aren't from Themely, it says **Everything from Themely is up to date**.
- A failed update shows why. Retry it there. Sidegrid also retries automatically, and after a day it is counted in the badge.
- Turn off **Update automatically** to approve each update yourself. Sidegrid still checks for withdrawn packages.

Packages installed from a folder, or changed by you, never update automatically. For one that isn't on Themely, choose it, select **Update from a file** and choose the newer file.

When an installed package's files changed, it is disabled until you choose it, select **Review** and approve it.

## Withdrawn releases

When Themely withdraws a release, Sidegrid disables its data source and marks affected content on displays. Check the red Marketplace badge, [Installed](studio:marketplace/installed) and the package details for the reason. The release stays disabled offline and after restart. Sidegrid offers or installs a replacement when available.

**Themely no longer verifies this package** means that its signing key is no longer valid. Sidegrid requests the same version signed again and uses it once it arrives.

What you made yourself or installed from a folder isn't touched by this. What you set up for a package that is off stays, and is there again with the next version.

## Take one away

Under [Installed](studio:marketplace/installed), check **Used in**. Affected items keep their settings but appear blank until you reinstall. Choose **Remove** and confirm. **Also delete package data, connections and saved keys** permanently removes that data. When reinstalling, choose **Keep data** or **Delete data** for any remaining data.

To make one widget yourself, see [A widget of your own](own-widgets.md).
