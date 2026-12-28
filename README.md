# Elsewhere

A personal web browser for Windows 11, written in Rust. It draws its own window, tabs, menus and glass; pages run on WebView2, the Chromium engine that comes with Windows and is kept up to date by it.

- A Start Page whose sky follows the time of day, with widgets
- Tabs and controls where Comet and Chrome have them, in glass
- Extensions from the Chrome Web Store, with their side panels
- Bookmarks shared with Comet and Chrome on the same PC, and their history: [docs/SYNC.md](docs/SYNC.md)
- PDFs in its own viewer: find, forms, marking up, arranging pages
- Saved passwords, encrypted by the Windows account
- Updates itself from this repository's releases: [docs/RELEASES.md](docs/RELEASES.md)

## Install

Get `Elsewhere-Setup.exe` from the [latest release](https://github.com/Affan0786isOP/elsewhere/releases/latest). Windows may warn that it does not know the program: *More info* → *Run anyway*.

## Work on it

Start with [CLAUDE.md](CLAUDE.md), which leads to everything else.

## License

[GPL-3.0-only](LICENSE). Elsewhere is a modified version of [Sonari](https://github.com/trymakos/sonari) 1.0.6 by trymakos, built on [Mako](https://github.com/trymakos/mako). The first commit is their code as it was; every commit after it is a change made here from December 2026 on.
