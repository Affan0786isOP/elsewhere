# PDF test files

Made by `../make.py`. Everything is invented; no real people or copyrighted text.

- `plain.pdf`: 3 A4 pages, headings "1. Notes on the evening sky", "2. Notes on lenses", "3. Summary"; the word "comet" appears exactly 7 times (whole word, any case); no text layers beyond Helvetica.
- `outline.pdf`: 12 pages; page labels Cover (p1), i (p2), ii (p3), then 1 to 9 (p4 to p12); bookmarks, 3 levels: Part A > Section A.1 > Item A.1.a, Item A.1.b; Section A.2 > Item A.2.a; Part B > Section B.1 > Item B.1.a; Section B.2 > Item B.2.a; internal link to p1 on every page, p12 links to p2; URI link https://example.com/ on p2; URI link `javascript:alert('outline test')` on p3 (a viewer must refuse it).
- `form.pdf`: 1 page, AcroForm with appearances; text field `full_name` (= "Test Person"); multi-line text `notes` (2 lines); checkboxes `agree_terms` (checked) and `subscribe` (unchecked); radio group `colour` (red, green, blue; green selected); combo `country` (Canada, Germany, Japan; Canada); list `topping` (Cheese, Mushroom, Pepper, Onion; Cheese).
- `comments.pdf`: 1 page, 6 annotations, authors "Reviewer A" / "Reviewer B", dated 2024-01-05 10:00 UTC: Highlight (A), Text note "Check this line: is the wording right?" (A), Text reply to that note (B, /IRT), FreeText "Free text note here." (A), Ink (B), Underline (A).
- `locked.pdf`: 1 page, AES-256 (V5, R6); user password `open`, owner password `owner`; wrong or no password is refused; text "Locked test document".
- `mixed.pdf`: 5 pages: A4 portrait, US Letter, A4 landscape, A5, A4 portrait with /Rotate 90.
- `long.pdf`: 600 pages, each with its number (1 to 600) and the line "Line of text on page N of 600."
- `attached.pdf`: 1 page; 2 embedded files: `notes.txt` (text/plain) and `data.csv` (text/csv, 3 rows).
- `layers.pdf`: 1 page; 2 optional content groups: "Layer on by default" (ON, text "Layer one: on by default") and "Layer off by default" (OFF, text "Layer two: off by default", with a red bar).
- `scripts.pdf`: 1 page, one line each: Greek, Cyrillic, Arabic (shaped, visual order), Hebrew (visual order), Chinese (WenQuanYi Zen Hei), Japanese (IPAGothic). Devanagari is missing: no Devanagari font on this machine and none fetched.
- `picture.pdf`: 1 page; 192 x 128 RGB gradient image (generated) plus a rectangle, a circle, a triangle path and a line.
- `broken.pdf`: a 2-page PDF cut at 60 percent of its length (1119 bytes); no xref or trailer. pdftotext fails; qpdf/pikepdf repair it and open 2 pages.
- `notpdf.pdf`: plain text (98 bytes) with a .pdf name and no %PDF header; a reader must refuse it.
- `title.pdf`: 1 page; Info /Title, the single bookmark and the text note's /T and /Contents are all `<img src=x onerror=alert(1)> & "quotes"`; a viewer must show it as text.
