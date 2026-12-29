# How it stands

Keep this file true: it is what a fresh start knows of the state of things.

## Works, seen on Windows by GitHub Actions (December 2026)

- Starts, shows the Start Page with the owner's sky and icon, opens pages, closes cleanly.
- Sync: answers what the extension asks, keeps the bookmark, refuses who lacks the secret (`look.ps1`); the extension itself in a real Chromium against the same merge code (`tools/sync-test`).
- A password is offered to be saved after signing in, and is filled in the next time (`try-ui.ps1`).
- The Chrome Web Store's own button adds the Claude extension, and its button opens its side panel as far as signing in (`store-*`).
- F11 gives the page the whole display and back (`whole-*`).
- uBlock Origin Lite is added from the Chrome Web Store with **Add** in the address field, and is there after a restart.
- PDFs in our own viewer, from a server and from the disk: opening, find, Back and Forward with the place kept, a form, marking up, arranging, and the question before changes are lost (`pdf-*`).
- Updates: each release job sees the release before update itself with a token.
- Measured on the slow machine of Actions, which has no graphics card: a window after 0.9 s (1.6 s the first time ever), 0.0 to 0.4% of a processor at rest, about 110 MB for Elsewhere itself and 550 MB with the engine and 6 tabs. Compare with the `MEASURED` lines of a run before and after a change. `scripts/ram.ps1` adds a repeatable per-process-tree memory and CPU report (`looks/ram/ram.json` in the `elsewhere` artifact) using isolated temp profiles and local fixtures, and compares the latest release with the build of a pull request (12 tabs, Memory Saver off, pages paused after a minute: the scene `paused`, with `beats` telling that a page's script stood still and went on; run by hand, the workflow also compares Off with Maximum).

## The latest versions

- **1.4.1**: less memory and processor time. Pages in the back are paused, whatever Memory Saver does: after 5 minutes, 3 or 1 when memory is short (Settings, Performance, *Pause background tabs*; `PauseTabs`, `work.rs`, `Web::pause`). They stand still and go on without loading again. Not paused: a page with sound, a call, something captured, a film out of its window, a request that is not answered, a file the user gave it, an answer still written (`SIGNS` in `work.rs`) or notifications allowed, one that is inspected, and none while a file downloads. Sites that ring (`RINGING` in `settings.rs`: Discord, WhatsApp, Teams and such) are neither paused nor put to sleep; each site can be set otherwise (*Pause in the background*). While a game or another program fills the screen (*Make room for games*, `game.rs`) pages are paused after a minute, and a window it hides wholly is as one put away. The page in front is paused too while its window is minimized. With Memory Saver on, tabs in the back sleep sooner when the PC is short of it: Moderate after 60, 30 or 10 minutes, Balanced 20, 8 or 3, Maximum 5, 3 or 1, by whether less than 80%, 80% or 90% of the memory is used (`Room`, `MemorySaver::minutes`). A tab with something typed and not sent does not sleep. Tabs of one site share a renderer once 8 run (Off, Moderate, Balanced) or always (Maximum), after a restart. A minimized window gives its memory back after a minute. Also what was merged after 1.4.0: tabs opened together load when first looked at, and private windows never open as ordinary ones.
- 1.4.0: PDFs open in Elsewhere's own viewer ([PDF_VIEWER.md](PDF_VIEWER.md)), and the interface is English only.
- 1.3.4: the toolbar's buttons are dragged into order, names in Recently Closed Tabs, and `elsewhere://` in the address field (kept and stored as `mako://`, `shown` in `shell-core/src/sonari/mod.rs`).
- 1.3.3: the toolbar whose buttons can be hidden and the new settings screen (`toolbar-*` and `*-settings-*` screenshots). Not tried: sizing the settings by hand, and changing between a window and a tab while they are open.

## Never tried

- Tabs opened together (a favorites folder, several links from another program) load when they are first looked at, but for the one in front, like the tabs of the last session. A link among them that is a download starts only then.
- Whether the Claude extension does all it does in Chrome: it wants sign-in, tab groups and a native program.
- On the owner's own PC, with real Comet and Chrome in use, a graphics card, or several screens.
- Scrolling, videos and animations: a machine without a graphics card says nothing about how smooth they are.
- Comet's folder for the import (`%LOCALAPPDATA%\Perplexity\Comet\User Data`) comes from public guides, not from a look at a PC.

- In the PDF viewer on Windows: the print dialog to the end, a screen reader, touch, the Web Inspector on a PDF, PDFs on network paths, a tab with a PDF moved to another window, the question before an update starts Elsewhere again with unsaved PDF changes.

- Pausing a page with a real site in it that keeps a line open (a chat, a mail): it does what it does after the PC slept.
- A real game over Elsewhere, and a real call in Discord while one is on: a window that fills the screen stands in for the game in `ram.ps1`.
- Tabs sleeping sooner on a PC that is short of memory: the rule is tested, the machines of Actions have too much room to see it happen.

## Known limits

- A game is known by filling its screen without a frame for 40 seconds, seen when the window wakes, so within two minutes. One in a window is not known. Work that only computes, without sound, network or a file (a film being made in the page), is not seen before a page is paused: set the site not to be.
- A paused page tells nothing: a title that counts new messages stands still until the tab is looked at, unless the site may send notifications.
- Tabs of one site may share a process: one that hangs or crashes takes those with it. Different sites never share. What is typed in a frame of another site is not seen as a draft, and neither is a search or a password.
- PDFs in frames, ones a form's answer brings, and ones ours cannot open are shown by the engine's viewer. A PDF is asked for twice, once for the tab and once by the viewer: one whose address works only once cannot be read by ours.
- Arranging the pages of a PDF drops its layers (it says so) and some of its properties. There are no sticky notes: pdf.js has none that are saved.
- WebView2 does not give extensions everything Chrome does. Most work; ones that need `chrome.identity`, `chrome.tabGroups` or native programs may not. A side panel is opened by Elsewhere itself, as a popup that stays at the page's end; the extension's own `chrome.sidePanel` calls are the engine's to answer.
- Extensions cannot read or write the other browsers' passwords; they come once, by a CSV file.
- Elsewhere's history does not go to Comet and Chrome.
- Films with strong copy protection (some 4K streams) depend on WebView2.
- Windows says "unknown publisher" at the first install: the program has no paid certificate.

## Decided, and why

- **It looks like Comet and Chrome** (since 1.3.0): tabs on top and every control where they have it, but of glass; Windows' buttons, teal, a centred search field on the Start Page. The top is part of what is under it: the page's colour and what scrolled out of it, or the sky's own picture on the Start Page (`Backdrop::above`, `scene::Sky`). `SonariSettings::wear_comet` put it once on settings from before; Safari's look is still there (Settings: Tabs, Colours, Window buttons).
- **Every button of the toolbar can be hidden** (Settings, Toolbar, or a right click on the toolbar), and all but the sidebar's and the ⋮ dragged into another order (`toolbar_drag.rs`), all at once with Usual, which puts the order back too, or Minimal; what is hidden, or has no room in a narrow window, is in the page's menu. Downloads still comes while a file does. There too: the address field in the middle, a lower top, stronger icons, and the × always on the tab in front; all off, which is the look there was. The settings' file has an order for them too (`toolbar.order`) and the toolbar goes by it, but nothing in the browser changes it yet.
- **The settings are laid out as Chrome's and Comet's**: the sections down the left (their icons alone in a window under 820 DIPs), a search over the page, and glass cards with a switch, a pop-up or a button at the end of each row. The window can be sized and comes back as it was left; or they open in a tab (Settings: General, *Settings open in*), and what is asked for from a private window or an app then opens in one that browses. Old addresses (`chrome://settings/passwords`, `/security`…) lead to where their settings are now.
- **Favorites are in the toolbar's button, not on the Start Page.** One without a name shows its icon alone, as in Comet's bar.
- **Quiet, as Comet is** (since 1.3.2): faint signs, no lines between tabs, a × under the pointer only, a site's own icon in place of the lock. Settings and Customize on the Start Page come when its top right edge is touched (`corner.rs`). The page's menu is one menu, with no More Options.
- **English only** (since 1.4): the owner uses no other language. Translating web pages stays. A language kept in an old settings file is read as English.
- **PDFs in a viewer of our own** (since 1.4), over Mozilla's pdf.js, with PdfCraft as the model: its engine is far too large to take in, and pdf.js keeps a hostile file inside the page.
- **No assistant.** One was tried in 1.3.0 and taken out at once.
- **WebView2, not a Chromium of our own.** Building Chromium takes hours and 100 GB, and its security fixes every week. Windows does that for us.
- **Based on Sonari**, instead of from nothing: it had the tabs, settings, blocking and AutoFill already.
- **Updates from GitHub**, not Vercel: one service less. The repository is public for good (28 December 2026): GitHub builds a public one for nothing, and would not start a private one's jobs. The token stays in the program for what the owner plans later.
- **Sync on the PC only**: Comet has no public sync, and Google's is closed to others.
- **No way around the encryption of the other browsers' passwords**: it is there against password thieves, and programs that do it are treated as such by antivirus programs.

## Ideas for later

- Sync between two PCs, through a file in the owner's private repository or a folder in a cloud drive.
- The widgets of the owner's old new tab page (`Affan0786isOP/comet-newtab`), above all the list of GitHub repositories.
- Send all open tabs from Comet or Chrome at once.
