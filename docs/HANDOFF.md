# Handoff, 28 December 2026

For a fresh chat that continues Elsewhere. Read [CLAUDE.md](../CLAUDE.md) first, then this, then [STATUS.md](STATUS.md). This is a snapshot of one day: check GitHub for what changed since, and rewrite or delete it when it is no longer true.

## Where it stands

- **1.4.1** saves memory: see [STATUS.md](STATUS.md).
- **1.4.0** is the version before: PDFs in Elsewhere's own viewer ([PDF_VIEWER.md](PDF_VIEWER.md)) and English as the only language. See that it is on the [releases page](https://github.com/Affan0786isOP/elsewhere/releases) with `Elsewhere-Setup.exe`.
- [Pull request 9](https://github.com/Affan0786isOP/elsewhere/pull/9) brought 1.4; it has all of [pull request 8](https://github.com/Affan0786isOP/elsewhere/pull/8). The branches `claude/*` are merged and may go.

## What was asked for on the way here

| Asked | Where it is |
| --- | --- |
| A toolbar whose buttons can be hidden and dragged, new settings | 1.3.3, 1.3.4 |
| Only English | 1.4.0. Translating web pages stays |
| The PDF viewer redesigned completely, PdfCraft as the model | 1.4.0 |
| Tabs that stay open and do not close by themselves | Was there. Settings, Tabs: *Close tabs automatically* on Manually, *Reopen tabs when Elsewhere opens* on. Settings, Performance: *Memory Saver* off, so that none reloads. The owner wants little memory and processor time with it off too: since 1.4.1 pages in the back are paused instead, and tabs of one site share a renderer |

Dropped by the owner, do not start: the desktop home page, and changing the Windows wallpaper to match the sky. Their MemoryForge page has one more idea that waits for planning with them.

## What to do next

Nothing is promised. In this order it helps most:

1. What the owner finds on their own PC. Everything so far was seen on GitHub's Windows machines, which have no graphics card, and never with their real Comet and Chrome.
2. The PDF viewer's rough edges:
   - No way back after a jump by a link inside the PDF.
   - The dot for changes not saved stays after everything is undone.
   - The thumbnails at the side do not show new marks.
   - No key for Arrange pages; a signature cannot be drawn with the keyboard.
   - An update that starts Elsewhere again does not ask about a PDF's changes (`Order::Restart` in `together.rs`; the question is `ask_unsaved` in `download_work.rs`).
3. What was *never tried*: the list in [STATUS.md](STATUS.md).

## Things that cost time once

- **PDFs from the disk have no origin.** There a worker from a `blob:` may not be a module: `pack.mjs` makes pdf.js's a plain script. The test *a PDF on the disk* in `tools/pdf-test/run.js` keeps it so.
- pdf.js is pinned to 6.5.438 and changed in a few places by `pack.mjs`, which stops when it does not find them. Expect work there when raising it.
- Compiling the Windows code on Linux: `cargo xwin check`, see [CLAUDE.md](../CLAUDE.md). Its tests can be run under Wine, where some fail because of Wine alone: `app_identity`, `app_notices`, `desk::addresses…`, `in_parts::a_file_comes_whole…`, `monitor`, `start_backdrop`, `whole_page`, all that need Direct3D, and `activity::sampler`, which ends the whole run. GitHub Actions has the last word.
- The tests of Mako's other programs (calendar, notes, launcher, emoji panel) are not run by Actions, and those programs do not ship. The emoji panel's fail under Wine; whether that is Wine's fonts or the change to English was not looked into.
- A run takes about 20 minutes, a release somewhat longer. A push to a pull request cancels its run; `[skip ci]` in the message of a push of docs alone leaves it be.
- In `look.ps1`, a job that waits for a request cannot be stopped: ask it to stop (`/stop`), or the run hangs.

## How the owner likes to work

Short answers, the answer first, few and larger steps. Screenshots before a release, and their yes. "Plan first" means stop after the plan. Images: give a prompt, they make them. Everything adjustable, few buttons, no AI button. Keep the GitHub token feature. Docs change with the code. The rest is in their private MemoryForge repository; nothing personal from there comes here.

## To start the next chat

> Continue my browser Elsewhere: https://github.com/Affan0786isOP/elsewhere. Read CLAUDE.md, docs/HANDOFF.md and docs/STATUS.md first and check what is open on GitHub. Then ask me what I want next.
