# The PDF viewer (1.4)

Since 1.4 a PDF in a tab opens in our own viewer. This is what was decided for it, and the contract between its parts. The model for what it does and how it is laid out is [PdfCraft](https://github.com/storytold/pdfcraft) (MIT or Apache-2.0); no code of it is used.

## Decisions

- **An interface of ours over Mozilla's pdf.js** (Apache-2.0, `pdfjs-dist` 6.5.438, pinned). PdfCraft's engine is 650,000 lines with an interface toolkit of its own. pdf.js has the rendering, text, forms, markup and page extraction, and a broken or hostile file stays in the engine's sandbox, not in our process.
- **The address stays the PDF's.** DevTools' `Fetch.enable` with `{resourceType: "Document", requestStage: "Response"}` pauses each page's response. A PDF for the tab itself is answered with our page (`Fetch.fulfillRequest`, 200, `text/html`); everything else is continued at once. Seen in WebView2: a site's PDF, one from the disk, Back and Forward.
- **The viewer runs with the site's origin, so it is trusted no more than the site.** No message from it may do what a page cannot. Saving is a download like any other.
- **Left to the engine's viewer**: PDFs in frames, answers to a form (POST), and whatever ours fails to open. An answer with `Content-Disposition: attachment` stays a download.
- Scripts inside PDFs never run. No assistant, no accounts, nothing sent anywhere.
- A setting chooses between ours (the usual) and the engine's.

## Parts

| Part | Where | What |
| --- | --- | --- |
| The page | `shell/platform-windows/src/sonari/pdf/ui/` | `viewer.css`, `viewer.mjs` and one module for each thing it does; no framework, no build but the packing |
| Packing | `pdf/pack.mjs` | makes `pdf/ui.zip` from `ui/` and pdf.js: `pdf.min.mjs`, `pdf.worker.js` (with the one change below), `pdf_viewer.mjs`, what is used of `pdf_viewer.css` and the pictures it names, `cmaps`, `standard_fonts`, `wasm`, `iccs`. Same bytes each time. As `inspector/pack.mjs` |
| The host | `pdf/mod.rs` and small hooks in `web.rs` | takes PDFs over, serves the files, hands over settings and texts, remembers the place |
| Decisions | `shell/shell-core/src/sonari/pdf.rs` | whether an answer is ours to show, the document's name, what is remembered; with tests |
| Texts | `shell/shell-core/src/i18n/pdf/en.json` | flat `{"key": "text"}`, `{n}`-style marks for what is filled in; English only, none empty, checked by a test |
| Its tests | `tools/pdf-test/` | made PDFs, and Playwright over the page with a small server in the host's place |

## Marks and pages

- **Mark up** is pdf.js's own annotation editors (highlight, ink, free text, stamp for pictures and signatures), so what is made is saved into the PDF. There is no sticky note: pdf.js has no editor that makes one. A signature is drawn in a card and kept nowhere. pdf.js's words for its editors are replaced by ours (`ui/l10n.mjs`).
- **Arrange pages** changes nothing until Done. Then the file as it stands (marks and filled in fields written in) goes through pdf.js's page merging (`extractPages`) with any added files; a blank page is that merging's page of a picture, the picture being one white point.
- **The one change to pdf.js**: its merging cannot turn a page, so `pack.mjs` edits two places of the worker to take a turn for each new page, and stops if it does not find them.
- What merging does not carry over: layers (the grid says so when it opens), XMP metadata, how the file asks to be opened. With pages from another file it also drops the password, the title and other properties, and the page labels. Signatures in a file no longer hold after any change.

## Contract

Files come from `https://pdf.elsewhere.invalid/`, answered in the program (`WebResourceRequested`) with `Access-Control-Allow-Origin: *`. Nothing goes to the network.

- `/ui/<path>`: what is in `ui.zip`.
- `/file/<token>`: a local PDF, for `file:` pages only, which may not read themselves. The token is random, for one path and one tab, and dies with the page. With `Accept-Ranges`.

The page the host answers with is only this:

```html
<!doctype html><html lang="en" data-theme="dark"><meta charset="utf-8"><title>NAME</title>
<link rel="stylesheet" href="https://pdf.elsewhere.invalid/ui/viewer.css">
<script type="application/json" id="setup">{…}</script>
<script type="module" src="https://pdf.elsewhere.invalid/ui/viewer.mjs"></script>
```

`setup`: `{"file": address to read, "name": "x.pdf", "lang": "en", "texts": {…}, "theme": "dark"|"light", "accent": "#2BB3C0", "place": null | {"page":1,"top":0,"zoom":"auto"|"page-width"|"page-fit"|1.25,"layout":"scroll"|"single"|"two","side":""|"pages"|"outline"|…,"paper":"plain"|"sepia"|"night"}}`. `<` in it is written `\u003c`.

Its policy: `default-src 'none'; script-src https://pdf.elsewhere.invalid blob: 'wasm-unsafe-eval'; worker-src blob:; style-src https://pdf.elsewhere.invalid 'unsafe-inline'; img-src blob: data: https://pdf.elsewhere.invalid; font-src blob: data: https://pdf.elsewhere.invalid; connect-src 'self' https://pdf.elsewhere.invalid blob:; form-action 'none'; base-uri 'none'`.

The worker is of another origin, and on `file:` a worker may import nothing and a `blob:` one may not be a module: `pack.mjs` makes it a plain script, whose text is fetched and run from a `blob:`.

Page to host, `window.chrome.webview.postMessage(object)`, each with `"sonari":"pdf"`. Without `chrome.webview` (the tests) nothing is sent.

| `do` | With | Means |
| --- | --- | --- |
| `ready` | `pages` | the first page shows |
| `place` | `place` | as in `setup`, at most once a second |
| `engine` | | it could not be opened: load it again in the engine's viewer |
| `dirty` | `on` | there are changes not saved |

Host to page, `PostWebMessageAsJson`: `{"sonari":"pdf","do":…}` with `find`, `print`, `save`, `zoom` (`by`: 1, -1 or 0), `theme` (`theme`, `accent`).

## What the host adds to this

- A response is the tab's own when its address is where the main frame last set off for (`NavigationStarting`), and `Sec-Fetch-Dest` does not say a frame. It is decided with no further question to the engine.
- While the Web Inspector uses `Fetch` on a tab, the host stands back (one DevTools session, one `Fetch`): PDFs loaded then go to the engine's viewer.
- With JavaScript off in the settings, PDFs are the engine's.
- `/ui/` answers only in a tab that shows, or is about to show, the viewer; elsewhere 404.
- The page is answered with `Cache-Control: no-store`, and the server's `Set-Cookie` and `Strict-Transport-Security`.
- `find`, `print`, `save` and `zoom` come from the app's keys and menus; Ctrl+G stays with the page.
- A dirty tab is not put to sleep. Closing it, or its window, asks first (`ask_unsaved`); closing many tabs at once leaves it open. Restarting for an update asks first if any window, a private one too, has unsaved PDF changes.

## What it looks like

Quiet glass, as the rest of Elsewhere: teal, rounded, few things in sight. The page is what one looks at.

- **Bar** on top, 44 px, floating glass: side panel, the name; page `n / N` (typed in) and zoom in the middle; find, mark up, arrange pages and ⋮ at the end. It goes away while scrolling down to read and comes back going up, or when the pointer touches the top.
- **Side panel** left: Pages, Outline (with a filter), Comments, Attachments, Layers. Only those the file has.
- **Mark up** (M): a floating rail with select, highlight, draw, text, signature, picture, undo and redo; beside the chosen tool its colour, width or size, and for drawing its opacity. Escape leaves the tool, then the rail.
- **Arrange pages** (A): a grid to choose, drag (or Alt and an arrow), turn (R), delete, take out into a new file, insert a blank page, add other PDFs, with undo; Done or Cancel. Only the thumbnails in view are drawn.
- **Way back** (B): after a link or an outline entry jumps inside the file, "Back to page N" at the bottom, until it is taken or closed.
- **Find**: a pill on the right, "3 of 16", as one types; case, whole words, all marked.
- **Ctrl+K**: every command by name. ⋮: layouts, paper (plain, sepia, night), turn, properties, print, save a copy, open in the engine's viewer.
- Password, error and progress are cards in the middle. Changes not saved: a dot at the name, and a question before leaving.
- Keyboard for everything, visible focus, names for screen readers, `prefers-reduced-motion`.

## Working on it

- The page: change `ui/`, then `node shell/platform-windows/src/sonari/pdf/pack.mjs <pdfjs-dist 6.5.438, unpacked>` and commit `ui.zip` with it. `npm pack pdfjs-dist@6.5.438` gets the package; it is not kept here.
- Its tests: `node tools/pdf-test/run.js <folder for screenshots>`, under a minute, with Playwright. They use the packed `ui.zip`, so pack first. `ONLY=arrange` runs some of them.
- A new thing the page does is a module of `FEATURES`; what it is given is at the top of `ui/viewer.mjs`.
- The host: only Windows runs it. `look.ps1` opens PDFs there (`pdf-*` screenshots) and prints what its small server was asked.
- A paused response must always be let go: keep it in a `Held`.

## Limits

It fills in, marks up, arranges and saves a copy. It does not edit the text of a PDF, recognise scans, redact, or sign with a certificate, which PdfCraft does.
