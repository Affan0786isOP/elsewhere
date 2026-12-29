# Elsewhere: start here

Elsewhere is a personal web browser for Windows 11, written in Rust, for one person: the owner of this repository. This file and `docs/` are all the technical context there is. Read this first, then the doc the task needs. The owner's wishes and decisions across projects are in their private MemoryForge repository (`docs/projects/elsewhere/README.md` there): read it when you have access, and bring it up to date after a release or a decision. This repository is public, and stays so: nothing personal from there comes here.

| Doc | Read it when |
| --- | --- |
| [docs/CODE_MAP.md](docs/CODE_MAP.md) | you look for where something is |
| [docs/HOW_TO.md](docs/HOW_TO.md) | you add a setting, a text, a command, a widget, an extension file |
| [docs/SYNC.md](docs/SYNC.md) | it is about Comet, Chrome, bookmarks, history or passwords from them |
| [docs/PDF_VIEWER.md](docs/PDF_VIEWER.md) | it is about PDFs |
| [docs/RELEASES.md](docs/RELEASES.md) | you build, test, release, or something is wrong with updates |
| [docs/STATUS.md](docs/STATUS.md) | you want to know what works, what was never tried, what is next |
| [docs/HANDOFF.md](docs/HANDOFF.md) | you start in a fresh chat: what was just done, what is next, what cost time |
| [docs/mako/](docs/mako/README.md) | the browser's code leads you into the older code it came from |

## What it is

- A changed version of **Sonari** 1.0.6 (GPL-3.0-only), a browser inside **Mako**, a Rust desktop for Windows. Everything the user sees says Elsewhere; names in the code still say `sonari` and `mako`. That is on purpose: do not rename identifiers, it only makes taking fixes from upstream harder.
- Its window, tabs, menus, settings and Start Page are drawn by our own Rust code. Pages run on **WebView2**, the Chromium that comes with Windows and is updated by it. There is no Chromium to build here.
- The package is `sonari-bin`, the program `elsewhere.exe`. The UI is `shell/platform-windows/src/sonari/`, the logic without Windows in it `shell/shell-core/src/sonari/`.

## What the owner wants

- Smooth, no lag. Nothing may wait for the disk, the network or another program on the thread that draws.
- Everything customisable: a new feature gets a setting in the settings window.
- Easy to extend, and the docs right: **when you change how something works, change its doc in the same commit.**
- The bookmarks and history shared with Comet and Chrome on the same PC; passwords saved in Elsewhere.
- Updates from GitHub releases. The personal access token is not needed while the repository is public, but **keep all there is for it**: the owner has plans for it. Not Vercel, not any other service: that was offered and turned down.
- The look and the controls of Comet and Chrome, in quiet glass; few buttons, one flat menu, and **no assistant or AI button**.
- Images are the owner's: ask for one with a prompt for an image generator, do not draw it. Icons in code are fine.
- Their e-mail address and tokens go nowhere: not in code, commits, logs, or requests.

## Working on it

```bash
# On any system: logic, texts, sync, architecture
cargo test -p shell-core -p sonari-bin
# On Linux: does the Windows part compile? (cargo install cargo-xwin; needs clang and lld)
cargo xwin check --target x86_64-pc-windows-msvc -p platform-windows --tests
# The sync extension against the real merge code, in a real Chromium (needs Playwright)
cargo build -p shell-core --example sync_serve && node tools/sync-test/run.js
# What a page says of text that was not sent, in a real Chromium (needs Playwright)
node tools/draft-test/run.js
# What is seen to go on in a page before it is paused: calls, uploads, answers (needs Playwright)
node tools/work-test/run.js
# The PDF viewer's page, in a real Chromium (needs Playwright)
node tools/pdf-test/run.js /tmp/pdf-shots
```

On Windows with the Visual Studio C++ build tools: `cargo build --release -p sonari-bin`.

The tests of `platform-windows` and the program itself only run on Windows. Without one, open a pull request: GitHub Actions runs the tests, builds, opens the browser, visits pages, syncs, measures and keeps screenshots in the run's `elsewhere` artifact. **Look at the screenshots**, a green run does not say it is pretty.

To ship: raise `version` in `shell/sonari-bin/Cargo.toml`, run `cargo update -p sonari-bin`, merge to `main`. The rest happens by itself ([docs/RELEASES.md](docs/RELEASES.md)).

## Rules the code keeps

- `shell-core` forbids `unsafe` and knows nothing of Windows. Decisions go there, with tests; `platform-windows` carries them out.
- Every `unsafe` block has a `// SAFETY:` line.
- No text of the UI in the code: all in `shell/shell-core/src/i18n/`, in English only, the owner's choice: no other languages.
- One thread draws all windows. What takes time runs on its own thread and wakes the windows (`AppWakeHandle`). WebView2 may only be touched from the drawing thread.
- WebView2 objects: hold on to a collection for as long as its iterator is in use. Letting go early crashed the whole browser once (`tab_weight.rs`).
- Settings are read with `#[serde(default)]`: a new field never breaks an old file.
