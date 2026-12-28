# How to add things

The compiler leads the way: most lists below are `match`es or structs that do not compile until every place knows the new thing.

## A text

Add the key to the list in `shell/shell-core/src/i18n/mod.rs` and its words to all of `en_us`, `pt_br`, `es_es`, `fr_fr`, `de_de`, `it_it`. `{0}`, `{1}` are filled in with `fill(t.key, &[...])`. The test `no_loose_text` fails on words written in the code; `fits.rs` (on Windows) on words that do not fit.

## A setting

1. `shell/shell-core/src/sonari/settings.rs`: a field in `SonariSettings` with a comment, and its value in `Default`.
2. The texts, as above.
3. `platform-windows/src/sonari/prefs.rs`: a `Key`; the row in `groups()` under its `Pane` (`toggle(Key::X, t.x, set.x)`, `choice(...)`, `button(...)`, with `.noted(text)` for the line under its name, which the search of the settings also looks in); for a switch, a line in `set_toggle`; for a choice, in the function that sets choices. Add the key to the list in the test near the end.
4. A button's action goes in `press_button` in `prefs_press.rs`.
5. Read it anywhere with `self.settings().x`. Windows get changed settings by themselves (`Order::Follow`).

`browser_sync` is a good one to copy: search for it.

## A button in the toolbar

`Item` in `shell-core/src/sonari/toolbar.rs` (its name in the file, its place, whether the presets have it); the compiler then asks for its place (`Pieces` and `place_pieces` in `tab_top.rs`) and its name (`prefs_toolbar.rs`). It is drawn in `draw_chrome` (`scene.rs`). What it does must be in the page's menu too when it is hidden (`Gone` in `menus.rs`).

## A command with keys

`enum Command` in `platform-windows/src/sonari/mod.rs`, its keys in `usual_command`, what it does where the commands are carried out in the same file, its name in `shortcuts.rs` (that puts it in Settings → General → Keyboard shortcuts, where the keys can be changed). A menu entry goes in `menus.rs`.

## A widget for the Start Page

1. `shell-core/src/sonari/start/mod.rs`: `Kind` and `WidgetKind` (what it remembers), its sizes and its group.
2. `platform-windows/src/sonari/widgets/`: `View` in `mod.rs` (what there is to draw), `live.rs` (fills it and says when it changes next), `draw.rs` (draws it), `rows.rs` (its options), `sample.rs` (its picture in the gallery).

`Countdown` is a small one that touches every place: search for it.

## Something that takes time or uses the network

On a thread of its own that sends its result over a channel and wakes the window; `update.rs` and `sync_work.rs` show how. Small requests: `crate::web::get`; with a token: `stream_with`, which never passes headers on to where a server redirects to.

## A script in pages

A `.js` file beside `web.rs`, given to the engine there. It talks back with `window.chrome.webview.postMessage`; a page can send the same messages, so never trust what comes.

## A change in the sync extension

See [SYNC.md](SYNC.md): raise `COMPANION`, or the browsers go on with the old files.

## A better idea from upstream

Sonari: https://github.com/trymakos/sonari, Mako: https://github.com/trymakos/mako (this tree started from commit `2d5e4be`). Identifiers are unchanged, so their patches mostly apply.
