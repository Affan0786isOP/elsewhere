# Sync with Comet and Chrome

Bookmarks are kept the same in Elsewhere and in every other Chromium browser on the same PC that has the **Elsewhere Sync** extension. Their history comes into Elsewhere. Nothing leaves the PC: no account, no server.

## Turning it on

1. Elsewhere → Settings → Profiles and sync → **Sync with Comet and Chrome**.
2. **Show Folder** opens `%LOCALAPPDATA%\Elsewhere\elsewhere-sync`.
3. In Comet and in Chrome: open `chrome://extensions`, turn on **Developer mode**, **Load unpacked**, pick that folder. Once in each.

The extension's button says how it goes and can open the page in front in Elsewhere. Settings says when each browser last synced. Both browsers and Elsewhere have to be open at some time together; what changed meanwhile is caught up.

## What goes where

| | From Comet/Chrome | To Comet/Chrome |
| --- | --- | --- |
| Bookmarks and folders | yes | yes |
| History | yes (the first time, the last 90 days) | no, extensions may not write visits with their time |
| Passwords | by file, see below | no |
| Open tabs | one at a time with the button | no |

**Passwords.** Comet and Chrome encrypt them so that no other program and no extension can read them, and Elsewhere does not try to get around that. Export them in the other browser (its password manager → Settings → Export, a CSV file), then in Elsewhere: Settings → Passwords and autofill → **Choose File…**. Delete the CSV after. From then on Elsewhere saves and fills passwords by itself.

Signing in to Google in a page works; Google's own Chrome Sync is not open to other browsers.

## How it works

```
Comet  ── extension ──┐   POST http://127.0.0.1:47615/sync
                      ├──►  sync_door.rs ──► sync_work.rs ──► sync.rs (three-way merge) ──► library
Chrome ── extension ──┘   ◄── what to add, remove, rename
```

- `shell-core/src/sonari/sync.rs` decides. It compares three lists: what the browser has, what Elsewhere has, and what both had last time (`Partner.base`, kept in `elsewhere-sync.json`). In one and not in the last: added. Missing in one and in the last: deleted there, so deleted in the other. A changed title goes over; changed in both, Elsewhere's wins.
- If a browser suddenly has almost nothing, that is taken for a lost profile and not for thousands of deletions: it gets everything back.
- The base is saved after the library. Stopped halfway, the next sync finds things in both places and loses nothing.
- Before the very first sync the library is copied to `library-before-sync.json`.
- `shell-core/src/sonari/sync_door.rs` is the server. It listens on `127.0.0.1` only and answers only requests with the secret from `config.js` in `X-Elsewhere-Token`, the right `Host`, and no web page as `Origin`.
- `platform-windows/src/sonari/sync_work.rs` opens and shuts it with the setting, writes the extension's folder, and has a window of the first profile answer on the drawing thread. Private windows and other profiles have no part in it.
- `companion/sync.js` runs each minute, when the browser starts and 1.5 s after a bookmark changes. It asks `/mark` first and sends everything only when something changed.
- Only `http` and `https` pages go over.

## Changing it

The extension's files are inside the program and written out at every start. **Raise `COMPANION` in `sync.rs` whenever a file in `companion/` changes**: a loaded extension that hears of a higher number starts itself again with the new files.

Try it: `cargo test -p shell-core sync`, then `tools/sync-test/run.js` (a real Chromium with the real extension against the real merge). `scripts/look.ps1` speaks to the finished program the same way in CI.

## If it does not work

- *Another program is using what sync needs*: something else has port 47615. `netstat -ano | findstr 47615` says who.
- The extension says it cannot reach Elsewhere: it is closed, or the setting is off.
- The extension vanished: Chrome turns unpacked ones off when Developer mode is turned off.
