# Where things are

## Crates that make Elsewhere

| Folder | What it is |
| --- | --- |
| `shell/sonari-bin` | The program: `main.rs`, the version, the icons (`assets/`), the resources (`build.rs`) |
| `shell/platform-windows/src/sonari` | The browser: windows, drawing, WebView2, updates |
| `shell/platform-windows/src` | What it stands on: `app_window.rs` (a window and its message loop), `app_kit/` (clipboard, menus), `web.rs` (HTTPS requests), `default_apps.rs` (default browser) |
| `shell/shell-core/src/sonari` | The logic, with tests that run anywhere: tabs, library, settings, sync, versions |
| `shell/shell-core/src/i18n` | All texts, in English (`en_us.rs`), the only language |
| `crates/mako-ui`, `mako-chrome`, `tidal-glass` | Drawing on the CPU canvas, text fields, springs, the glass |

The other crates (`finder-*`, `notes-*`, `shell-bin`, `space-*`…) are Mako's other programs. They compile, are not shipped, and can be left alone.

## The browser: `shell/platform-windows/src/sonari`

Each file starts with `//!` lines that say what it is for; `head -5 *.rs` is a good tour.

| About | Files |
| --- | --- |
| Program and windows | `together.rs` (all windows of one program, what one asks of the others: `Order`), `mod.rs` (`SonariApp`, the state of one window, its frame loop and commands), `desk.rs` (a second start hands its address to the first) |
| Pages | `web.rs` and `web_*.rs` (WebView2), `*.js` (what is put into pages), `page_rules.rs` |
| Toolbar and tabs | `scene.rs` (drawing), `layout.rs`, `input.rs`, `tab_*.rs` (`tab_top.rs` is the usual look: tabs on top and a glass toolbar with Chrome's controls, each of which can be hidden, `Pieces` saying which show and fit; the others are choices in Settings), `colours.rs` (Comet's colours), `drops_view.rs`, `group_*.rs`, `halves.rs` (two pages side by side) |
| Start Page | `pages.rs`, `corner.rs` (Settings and Customize, which come when the pointer touches the corner), `start_*.rs`, `sky/` (the four pictures), `widgets/` |
| Settings | `prefs.rs` (the sections and what each has), `prefs_lists.rs` (the pages and lists inside them), `prefs_place.rs` (where everything goes), `prefs_form.rs` (how it looks), `prefs_list.rs` (a list), `prefs_press.rs` (what a click does), `prefs_work.rs` (going from page to page, the keyboard), `prefs_window.rs` (their window, or their tab when `settings_in_tab`), `prefs_toolbar.rs` (the group "Toolbar"; `toolbar_menu.rs` is the same by a right click on the toolbar, `toolbar_drag.rs` its order by dragging), `pane_marks.rs` (the sections' icons) |
| Full screen | `whole_window.rs`: F11, the page alone on the display, the toolbar when the pointer touches the top. A page that fills the display by itself (a film) is `full_screen` in `mod.rs` |
| Sync with other browsers | `sync_work.rs`, `companion/` (the extension) → [SYNC.md](SYNC.md) |
| Import | `import.rs` (the other browsers' files), `import_icons.rs`, `welcome*.rs` |
| Passwords and forms | `autofill.rs`, `autofill.js`; the choosing and matching in `shell-core/src/sonari/autofill.rs` |
| PDF viewer (1.4) | `pdf/` (`mod.rs`: takes PDFs over, serves `ui.zip` and local files, hears the page), `web_pdf.rs`; what is taken over, the messages and the places in `shell-core/src/sonari/pdf.rs`, its texts in `shell-core/src/i18n/pdf/en.json` → [PDF_VIEWER.md](PDF_VIEWER.md) |
| Extensions | `extensions.rs` (getting one), `extensions_ui.rs`, `extension_buttons.rs`, `store.rs` + `store.js` (the Chrome Web Store's own button); a side panel is the popup that stays (`panel` in `web.rs`) |
| Blocking | `guard.rs`, `block_lists.rs`, `blocklists/`, `hide_*.rs`, `consent.js` (cookie notices) |
| Updates | `update.rs`, `update_ui.rs`, `github_token.rs` → [RELEASES.md](RELEASES.md) |
| Memory | `thrift.rs` (how much room the PC has, what is given back), `game.rs` (whether a game fills the screen), `sleep_idle_tabs` in `mod.rs` with `work.rs` (which pages are paused, and which tabs may sleep; `Web::pause`) and `drafts.js` (what was typed and not sent), `engine_flags` in `web.rs` (how many renderers), `tab_weight.rs` (what a tab takes) |
| Languages of pages | `translat*.rs`, `translator/` |
| Reading aloud, reader | `voice.rs`, `listen_*.rs`, `reader*` |

## The logic: `shell/shell-core/src/sonari`

`settings.rs` (every setting, and the sky that follows the time), `library.rs`/`favorites.rs`/`history.rs`, `site_names.rs` (what a site is called), `open_tabs.rs`, `groups.rs`, `omnibox.rs` + `suggest.rs` (the address field), `start/` (the widgets), `sync.rs` + `sync_door.rs`, `update.rs`, `autofill.rs`, `profiles.rs`, `toolbar.rs` (the toolbar's buttons: which show, their order; its looks).

## What it keeps on the PC

| Where | What |
| --- | --- |
| `%APPDATA%\Elsewhere\sonari.json` | settings and windows |
| `%APPDATA%\Elsewhere\sonari-library.json` | bookmarks, history, reading list |
| `%APPDATA%\Elsewhere\sonari-pdf.json` | where PDFs were left (at most 200) |
| `%APPDATA%\Elsewhere\sonari-autofill.dat` | passwords and form entries, encrypted by the Windows account (DPAPI) |
| `%APPDATA%\Elsewhere\github-token.dat` | the GitHub token, encrypted the same way |
| `%APPDATA%\Elsewhere\elsewhere-sync.json` | the sync secret and what was last had in common with each browser |
| `%APPDATA%\Elsewhere\SonariExtensions` | the extensions that were added |
| `%LOCALAPPDATA%\Elsewhere\Elsewhere` | the engine's profile: cookies, caches, logins to sites |
| `%LOCALAPPDATA%\Elsewhere\elsewhere-sync` | the extension the other browsers load |
| `%LOCALAPPDATA%\Programs\Elsewhere` | the program, when installed with the setup |

Other profiles have the same files with the profile's id in the name.
