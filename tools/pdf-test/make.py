#!/usr/bin/env python3
"""Build the PDF test set into ./files (next to this script).

Deterministic: reportlab invariant mode, fixed dates in every annotation and
attachment, deterministic_id when saving with pikepdf, and a hand-computed
AES-256 (R6) encryption dictionary with fixed keys and IVs for locked.pdf.
Run it twice and the bytes match.

Requires: reportlab, pikepdf, cryptography, pillow, arabic-reshaper, python-bidi.
Fonts are read from the system (DejaVu, IPAGothic, WenQuanYi Zen Hei).
"""
import hashlib
import io
import re
import struct
import tempfile
from pathlib import Path

from reportlab import rl_config

rl_config.invariant = 1  # fixed dates and IDs in reportlab output

import arabic_reshaper  # noqa: E402
import pikepdf  # noqa: E402
from bidi.algorithm import get_display  # noqa: E402
from PIL import Image  # noqa: E402
from pikepdf import Array, Dictionary, Name, String  # noqa: E402
from reportlab.lib.pagesizes import A4, A5, landscape, letter  # noqa: E402
from reportlab.lib.utils import ImageReader, simpleSplit  # noqa: E402
from reportlab.pdfbase import pdfmetrics  # noqa: E402
from reportlab.pdfbase.ttfonts import TTFont  # noqa: E402
from reportlab.pdfgen import canvas  # noqa: E402

HERE = Path(__file__).resolve().parent
OUT = HERE / "files"
FIXED = "D:20240105100000Z"
AUTHOR_A = "Reviewer A"
AUTHOR_B = "Reviewer B"

DEJAVU = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
IPAG = "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf"
WQY = "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc"
TITLE_EVIL = '<img src=x onerror=alert(1)> & "quotes"'


# ---------------------------------------------------------------- helpers

def new_canvas(buf, pagesize=A4, title=None):
    c = canvas.Canvas(buf, pagesize=pagesize, invariant=1, pageCompression=1)
    c.setCreator("pdf-test")
    c.setProducer("pdf-test")
    c.setAuthor("Test fixture")
    if title:
        c.setTitle(title)
    return c


def finish_canvas(c, buf) -> pikepdf.Pdf:
    c.save()
    return pikepdf.open(io.BytesIO(buf.getvalue()))


def wrap_draw(c, x, y, width, text, font="Helvetica", size=11, leading=15):
    c.setFont(font, size)
    for line in simpleSplit(text, font, size, width):
        c.drawString(x, y, line)
        y -= leading
    return y


def write_pdf(pdf: pikepdf.Pdf, name: str):
    buf = io.BytesIO()
    pdf.save(
        buf,
        deterministic_id=True,
        compress_streams=True,
        recompress_flate=True,
        object_stream_mode=pikepdf.ObjectStreamMode.generate,
    )
    (OUT / name).write_bytes(buf.getvalue())


def annot(pdf, subtype, rect, **entries):
    d = Dictionary(Type=Name.Annot, Subtype=Name("/" + subtype),
                   Rect=Array(rect), F=4, **entries)
    return pdf.make_indirect(d)


def form_stream(pdf, bbox, content: bytes, resources=None):
    s = pdf.make_stream(content)
    s.Type = Name.XObject
    s.Subtype = Name.Form
    s.BBox = Array(bbox)
    if resources is not None:
        s.Resources = resources
    return s


def add_annots(pdf, annots):
    page = pdf.pages[0].obj
    existing = list(page.Annots) if "/Annots" in page else []
    page.Annots = Array(existing + annots)


# ---------------------------------------------------------- 1. plain.pdf

PLAIN_PAGES = [
    ("1. Notes on the evening sky", [
        "This small document is invented test text. It has three A4 pages, "
        "real paragraphs and headings, so a viewer can check text search, "
        "scrolling and page turning.",
        "On the first evening a comet crossed the top of the field of view. "
        "The observers wrote down the time, the direction and the rough "
        "brightness, then compared their notes with a colleague in another town.",
        "The second night the sky was cloudy, and no comet was seen. The group spent the time "
        "reading old logbooks and sorting pencil sketches by date. Nothing "
        "was recorded except the weather, which was mild and damp.",
        "A short table of ideas for later: keep a clock with a seconds hand, "
        "write the place name on every sheet, and note the lens used. "
        "Each sheet should carry the same header so that they can be filed.",
    ]),
    ("2. Notes on lenses", [
        "A lens gathers light and forms an image on a sensor or a plate. A comet image is a good test subject. "
        "Short focal lengths show a wide view, long ones show a narrow view "
        "and a larger scale.",
        "The group tested three lenses on a bench. The first showed some "
        "colour fringing near the edge. The second was sharp in the centre. "
        "The third was heavy but very even across the frame.",
        "On the last day a comet photograph was checked against the star "
        "charts. The stars in the corners were shifted, which pointed to a "
        "small problem with the mount rather than the glass.",
        "The results were written into a plain table with one row per test "
        "and one column per measure: sharpness, fringing, weight and cost. "
        "Each row names its target, such as a comet, a star field or a test chart.",
    ]),
    ("3. Summary", [
        "This page closes the document. It repeats the main points in short "
        "sentences so that a reader can see the structure at a glance.",
        "First, the sky was observed on three nights. Second, the lenses were "
        "compared on a bench. Third, the notes were filed with headings. The comet notes were the most detailed.",
        "The word comet appears in the body text on purpose. It lets a test "
        "count how many times the search term is found in this file.",
    ]),
]


def make_plain() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Plain test document")
    for heading, paras in PLAIN_PAGES:
        c.setFont("Helvetica-Bold", 18)
        c.drawString(72, 780, heading)
        y = 745
        for para in paras:
            y = wrap_draw(c, 72, y, 451, para, size=11, leading=15) - 10
        c.setFont("Helvetica", 9)
        c.drawCentredString(297, 40, f"page {PLAIN_PAGES.index((heading, paras)) + 1} of 3")
        c.showPage()
    pdf = finish_canvas(c, buf)
    text = " ".join(h + " " + " ".join(p) for h, p in PLAIN_PAGES)
    assert len(re.findall(r"\bcomet\b", text, re.I)) == 7
    return pdf


# -------------------------------------------------------- 2. outline.pdf

OUTLINE_MARKS = [  # (title, 1-based page, level)
    ("Part A", 2, 0),
    ("Section A.1", 3, 1),
    ("Item A.1.a", 4, 2),
    ("Item A.1.b", 5, 2),
    ("Section A.2", 6, 1),
    ("Item A.2.a", 7, 2),
    ("Part B", 8, 0),
    ("Section B.1", 9, 1),
    ("Item B.1.a", 10, 2),
    ("Section B.2", 11, 1),
    ("Item B.2.a", 12, 2),
]
JS_HREF = "javascript:alert('outline test')"


def make_outline() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Outline test document")
    marks_by_page = {p: (t, lvl) for t, p, lvl in OUTLINE_MARKS}
    for n in range(1, 13):
        key = f"p{n}"
        c.bookmarkPage(key)
        c.setFont("Helvetica-Bold", 20)
        if n == 1:
            c.drawString(72, 700, "Cover")
            c.setFont("Helvetica", 12)
            c.drawString(72, 670, "Outline, page labels and links test. Page 1 of 12.")
        else:
            c.drawString(72, 780, f"Page {n} of 12")
            c.setFont("Helvetica", 12)
            if n in marks_by_page:
                c.drawString(72, 750, "Bookmark: " + marks_by_page[n][0])
            c.drawString(72, 730, "Invented body text for layout only.")
        # internal link back to the cover, always present
        c.linkRect("", "p1", (72, 600, 260, 618), relative=0)
        c.setFont("Helvetica", 11)
        c.drawString(72, 606, "Link: go to the cover (page 1)")
        if n == 2:
            c.drawString(72, 580, "Link: https://example.com/")
            c.linkURL("https://example.com/", (72, 574, 250, 590), relative=0)
        if n == 3:
            c.drawString(72, 580, "Link: javascript address (a viewer must refuse)")
            c.linkURL(JS_HREF, (72, 574, 330, 590), relative=0)
        if n == 12:
            c.linkRect("", "p2", (72, 560, 240, 578), relative=0)
            c.drawString(72, 564, "Link: go to page 2")
        c.showPage()
    for title, page, level in OUTLINE_MARKS:
        c.addOutlineEntry(title, f"p{page}", level=level, closed=False)
    pdf = finish_canvas(c, buf)
    # page labels: Cover, i, ii, then 1 ... 9
    pdf.Root.PageLabels = Dictionary(Nums=Array([
        0, Dictionary(P=String("Cover")),
        1, Dictionary(S=Name.r),
        3, Dictionary(S=Name.D),
    ]))
    return pdf


# ---------------------------------------------------------- 3. form.pdf

def make_form() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Form test document")
    c.setFont("Helvetica-Bold", 16)
    c.drawString(72, 790, "Invented test form")
    c.setFont("Helvetica", 11)
    rows = [
        (760, "Full name (text field)"),
        (700, "Notes (multi-line field)"),
        (640, "Agree to terms (checkbox, checked)"),
        (610, "Subscribe (checkbox, unchecked)"),
        (560, "Favourite colour (radio group)"),
        (470, "Country (drop-down)"),
        (400, "Topping (list)"),
    ]
    for y, label in rows:
        c.drawString(72, y + 8, label)
    f = c.acroForm
    f.textfield(name="full_name", tooltip="Full name", value="Test Person",
                x=260, y=750, width=260, height=22, fontSize=11,
                borderColor=None, forceBorder=True, maxlen=80)
    f.textfield(name="notes", tooltip="Notes", value="First line of a note.\nSecond line.",
                x=260, y=660, width=260, height=60, fontSize=10,
                fieldFlags="multiline", forceBorder=True, maxlen=500)
    f.checkbox(name="agree_terms", tooltip="Agree to terms", x=260, y=632,
               size=16, checked=True, forceBorder=True)
    f.checkbox(name="subscribe", tooltip="Subscribe", x=260, y=602,
               size=16, checked=False, forceBorder=True)
    f.radio(name="colour", value="red", tooltip="Red", x=260, y=552,
            size=16, selected=False, forceBorder=True)
    f.radio(name="colour", value="green", tooltip="Green", x=300, y=552,
            size=16, selected=True, forceBorder=True)
    f.radio(name="colour", value="blue", tooltip="Blue", x=340, y=552,
            size=16, selected=False, forceBorder=True)
    f.choice(name="country", value="Canada", options=["Canada", "Germany", "Japan"],
             tooltip="Country", x=260, y=462, width=160, height=22,
             fontSize=11, forceBorder=True)
    f.listbox(name="topping", value="Cheese",
              options=["Cheese", "Mushroom", "Pepper", "Onion"],
              tooltip="Topping", x=260, y=330, width=160, height=70,
              fontSize=11, forceBorder=True)
    c.showPage()
    return finish_canvas(c, buf)


# ------------------------------------------------------ 4. comments.pdf

def make_comments() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Comments test document")
    c.setFont("Helvetica-Bold", 16)
    c.drawString(72, 790, "Annotation test page")
    c.setFont("Helvetica", 12)
    lines = {
        "hl": (760, "Highlighted sentence: the quick invented sentence."),
        "note": (730, "A line with a text note attached to it."),
        "free": (700, "A line under the free text note."),
        "ul": (640, "Underlined words in this line."),
    }
    for _, (y, s) in lines.items():
        c.drawString(72, y, s)
    c.showPage()
    pdf = finish_canvas(c, buf)

    hl_w = pdfmetrics.stringWidth(lines["hl"][1], "Helvetica", 12)
    ul_w = pdfmetrics.stringWidth("Underlined words", "Helvetica", 12)
    font = pdf.make_indirect(Dictionary(Type=Name.Font, Subtype=Name.Type1,
                                        BaseFont=Name.Helvetica,
                                        Encoding=Name.WinAnsiEncoding))
    gs = pdf.make_indirect(Dictionary(Type=Name.ExtGState, BM=Name.Multiply))
    date = String(FIXED)

    def meta(author, contents):
        return dict(T=String(author), M=date, CreationDate=date,
                    Contents=String(contents))

    # 1. highlight over the first line
    y0 = 757
    hl_ap = form_stream(pdf, [0, 0, hl_w + 8, 16],
                        b"/GS gs 1 1 0 rg 0 0 %f 16 re f" % (hl_w + 8),
                        Dictionary(ExtGState=Dictionary(GS=gs)))
    highlight = annot(pdf, "Highlight", [72, y0, 72 + hl_w + 8, y0 + 16],
                      C=Array([1, 1, 0]),
                      QuadPoints=Array([72, y0 + 16, 72 + hl_w + 8, y0 + 16,
                                        72, y0, 72 + hl_w + 8, y0]),
                      AP=Dictionary(N=hl_ap),
                      **meta(AUTHOR_A, "Highlighted the first sentence."))

    # 2. text note with a reply
    note_ap = form_stream(pdf, [0, 0, 18, 18],
                          b"1 1 0 rg 0.5 w 0 0 18 18 re B 3 4 m 15 4 l 3 9 m 15 9 l S 3 14 m 11 14 l S")
    note = annot(pdf, "Text", [300, 722, 318, 740], Name=Name.Comment,
                 C=Array([1, 1, 0]), Open=False, AP=Dictionary(N=note_ap),
                 **meta(AUTHOR_A, "Check this line: is the wording right?"))
    reply = annot(pdf, "Text", [300, 706, 318, 724], Name=Name.Comment,
                  C=Array([0, 0.5, 1]), Open=False, AP=Dictionary(N=note_ap),
                  IRT=note, RT=Name.R, **meta(AUTHOR_B, "Agreed, the wording is fixed."))

    # 3. free text note under the third line
    ft_text = b"BT /Helv 11 Tf 0 0 1 rg 2 5 Td (Free text note here.) Tj ET"
    ft_ap = form_stream(pdf, [0, 0, 220, 20], ft_text,
                        Dictionary(Font=Dictionary(Helv=font)))
    freetext = annot(pdf, "FreeText", [72, 676, 292, 696],
                     DA=String("/Helv 11 Tf 0 0 1 rg"), AP=Dictionary(N=ft_ap),
                     DS=String("font: Helvetica 11pt"),
                     **meta(AUTHOR_A, "Free text note here."))

    # 4. ink stroke on the right side
    ink_pts = [350, 600, 390, 620, 420, 596, 460, 630, 500, 604]
    xs, ys = ink_pts[0::2], ink_pts[1::2]
    ink_path = " ".join(f"{x} {y} {'m' if i == 0 else 'l'}" for i, (x, y) in enumerate(zip(xs, ys)))
    ink_ap = form_stream(pdf, [340, 590, 510, 640],
                         f"1 0 0 RG 2 w {ink_path} S".encode())
    ink = annot(pdf, "Ink", [345, 595, 505, 635],
                InkList=Array([Array(ink_pts)]), C=Array([1, 0, 0]),
                BS=Dictionary(W=2), AP=Dictionary(N=ink_ap),
                **meta(AUTHOR_B, "Ink sketch."))

    # 5. underline under the fourth line
    uy = 638
    ul_ap = form_stream(pdf, [0, 0, ul_w + 2, 14],
                        b"0 0 1 RG 1 w 0 1 m %f 1 l S" % (ul_w + 2))
    underline = annot(pdf, "Underline", [72, uy - 2, 72 + ul_w + 2, uy + 12],
                      C=Array([0, 0, 1]),
                      QuadPoints=Array([72, uy + 12, 72 + ul_w + 2, uy + 12,
                                        72, uy - 2, 72 + ul_w + 2, uy - 2]),
                      AP=Dictionary(N=ul_ap),
                      **meta(AUTHOR_A, "Underlined."))

    add_annots(pdf, [highlight, note, reply, freetext, ink, underline])
    return pdf


# --------------------------------------------------------- 5. locked.pdf

USER_PW = b"open"
OWNER_PW = b"owner"
PERM_P = -3904


def _aes_cbc(key: bytes, iv: bytes, data: bytes, encrypt=True) -> bytes:
    from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
    cipher = Cipher(algorithms.AES(key), modes.CBC(iv))
    op = cipher.encryptor() if encrypt else cipher.decryptor()
    return op.update(data) + op.finalize()


def _hash_r6(pw: bytes, salt: bytes, udata: bytes = b"") -> bytes:
    """Algorithm 2.B (ISO 32000-2) for revision 6."""
    k = hashlib.sha256(pw + salt + udata).digest()
    i = 0
    e = b""
    while i < 64 or e[-1] > i - 32:
        k1 = (pw + k + udata) * 64
        e = _aes_cbc(k[:16], k[16:32], k1, encrypt=True)
        k = (hashlib.sha256, hashlib.sha384, hashlib.sha512)[sum(e[:16]) % 3](e).digest()
        i += 1
    return k[:32]


def _pad16(data: bytes) -> bytes:
    n = 16 - len(data) % 16
    return data + bytes([n]) * n


def make_locked() -> bytes:
    """Assemble locked.pdf by hand. qpdf drops /Encrypt when it is not
    encrypting, and it would pick a random key, so this file is written here.

    Objects: 1 catalog, 2 pages, 3 page, 4 content (AES-256 encrypted),
    5 font, 6 encryption dictionary (revision 6, AESV3).
    """
    file_key = hashlib.sha256(b"pdf-test locked.pdf file key v1").digest()
    uvs = hashlib.sha256(b"u validation salt").digest()[:8]
    uks = hashlib.sha256(b"u key salt").digest()[:8]
    ovs = hashlib.sha256(b"o validation salt").digest()[:8]
    oks = hashlib.sha256(b"o key salt").digest()[:8]
    zero_iv = b"\x00" * 16
    U = _hash_r6(USER_PW, uvs) + uvs + uks
    UE = _aes_cbc(_hash_r6(USER_PW, uks), zero_iv, file_key)
    O = _hash_r6(OWNER_PW, ovs, U) + ovs + oks
    OE = _aes_cbc(_hash_r6(OWNER_PW, oks, U), zero_iv, file_key)
    perms_plain = struct.pack("<i", PERM_P) + b"\xff" * 4 + b"T" + b"adb" + b"\x00" * 4
    Perms = _aes_cbc(file_key, zero_iv, perms_plain)

    def hexs(b: bytes) -> bytes:
        return b"<" + b.hex().encode() + b">"

    text = (
        b"BT /F1 16 Tf 72 780 Td (Locked test document) Tj ET\n"
        b"BT /F1 12 Tf 72 750 Td (AES-256 revision 6. User password: open. Owner password: owner.) Tj ET\n"
        b"BT /F1 12 Tf 72 730 Td (Invented text only. This page is the encrypted content.) Tj ET\n"
    )
    iv = hashlib.sha256(b"iv content").digest()[:16]
    enc = iv + _aes_cbc(file_key, iv, _pad16(text))

    objs = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: (b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R "
            b"/Resources << /Font << /F1 5 0 R >> >> >>"),
        4: b"<< /Length %d >>\nstream\n" % len(enc) + enc + b"\nendstream",
        5: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        6: (b"<< /Filter /Standard /V 5 /R 6 /Length 256 "
            b"/CF << /StdCF << /CFM /AESV3 /AuthEvent /DocOpen /Length 32 >> >> "
            b"/StmF /StdCF /StrF /StdCF /O " + hexs(O) + b" /U " + hexs(U)
            + b" /OE " + hexs(OE) + b" /UE " + hexs(UE) + b" /Perms " + hexs(Perms)
            + b" /P %d >>" % PERM_P),
    }
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = {}
    for num in sorted(objs):
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + objs[num] + b"\nendobj\n"
    xref_at = len(out)
    out += b"xref\n0 %d\n" % (len(objs) + 1)
    out += b"0000000000 65535 f \n"
    for num in sorted(objs):
        out += b"%010d 00000 n \n" % offsets[num]
    file_id = hexs(hashlib.sha256(b"pdf-test locked.pdf id").digest())
    out += (b"trailer\n<< /Size %d /Root 1 0 R /Encrypt 6 0 R /ID [%s %s] >>\n"
            % (len(objs) + 1, file_id, file_id))
    out += b"startxref\n%d\n%%%%EOF\n" % xref_at
    return bytes(out)


# ----------------------------------------------------------- 6. mixed.pdf

def make_mixed() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Mixed sizes test document")
    sizes = [A4, letter, landscape(A4), A5, A4]
    for n, size in enumerate(sizes, start=1):
        c.setPageSize(size)
        w, h = size
        c.setFont("Helvetica-Bold", 20)
        c.drawString(40, h - 60, f"Page {n}")
        c.setFont("Helvetica", 12)
        c.drawString(40, h - 84, f"Size {round(w)} x {round(h)} points. Invented text.")
        c.rect(40, 40, w - 80, h - 124)
        c.showPage()
    pdf = finish_canvas(c, buf)
    pdf.pages[4].obj.Rotate = 90
    return pdf


# ------------------------------------------------------------ 7. long.pdf

def make_long() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Long test document")
    total = 600
    for n in range(1, total + 1):
        c.setFont("Helvetica-Bold", 24)
        c.drawCentredString(297, 420, str(n))
        c.setFont("Helvetica", 12)
        c.drawCentredString(297, 390, f"Line of text on page {n} of {total}.")
        c.showPage()
    return finish_canvas(c, buf)


# -------------------------------------------------------- 8. attached.pdf

def make_attached() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Attachment test document")
    c.setFont("Helvetica-Bold", 16)
    c.drawString(72, 780, "Attachment test document")
    c.setFont("Helvetica", 12)
    c.drawString(72, 750, "Two files are embedded: notes.txt and data.csv.")
    c.showPage()
    pdf = finish_canvas(c, buf)
    txt = b"Invented note for the attachment test.\nNo real data here.\n"
    csv = b"id,name,value\n1,alpha,10\n2,beta,20\n3,gamma,30\n"
    pdf.attachments["notes.txt"] = pikepdf.AttachedFileSpec(
        pdf, txt, mime_type="text/plain", filename="notes.txt",
        description="Test note", creation_date=FIXED, mod_date=FIXED)
    pdf.attachments["data.csv"] = pikepdf.AttachedFileSpec(
        pdf, csv, mime_type="text/csv", filename="data.csv",
        description="Test table", creation_date=FIXED, mod_date=FIXED)
    return pdf


# -------------------------------------------------------- 9. layers.pdf

def make_layers() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Layers test document")
    c.setFont("Helvetica-Bold", 16)
    c.drawString(72, 780, "Optional content test")
    c.setFont("Helvetica", 12)
    c.drawString(72, 750, "The two coloured lines below are in separate layers.")
    c.showPage()
    pdf = finish_canvas(c, buf)
    page = pdf.pages[0].obj

    helv = pdf.make_indirect(Dictionary(Type=Name.Font, Subtype=Name.Type1,
                                        BaseFont=Name.Helvetica,
                                        Encoding=Name.WinAnsiEncoding))
    on = pdf.make_indirect(Dictionary(Type=Name.OCG, Name=String("Layer on by default")))
    off = pdf.make_indirect(Dictionary(Type=Name.OCG, Name=String("Layer off by default")))
    pdf.Root.OCProperties = Dictionary(
        OCGs=Array([on, off]),
        D=Dictionary(Name=String("Default"), Order=Array([on, off]),
                     ON=Array([on]), OFF=Array([off])),
    )
    content = (
        b"/OC /L1 BDC 0 0 1 rg BT /F9 16 Tf 72 620 Td (Layer one: on by default) Tj ET EMC\n"
        b"/OC /L2 BDC 1 0 0 rg BT /F9 16 Tf 72 590 Td (Layer two: off by default) Tj ET "
        b"72 570 200 20 re f EMC\n"
    )
    stream = pdf.make_stream(content)
    page.Contents = Array([page.Contents, stream])
    page.Resources.Font.F9 = helv
    page.Resources.Properties = Dictionary(L1=on, L2=off)
    return pdf


# ------------------------------------------------------- 10. scripts.pdf

def make_scripts() -> pikepdf.Pdf:
    pdfmetrics.registerFont(TTFont("DejaVu", DEJAVU))
    pdfmetrics.registerFont(TTFont("IPAG", IPAG))
    pdfmetrics.registerFont(TTFont("WQY", WQY, subfontIndex=0))

    def shaped(s):
        return get_display(arabic_reshaper.reshape(s))

    rows = [
        ("Greek", "DejaVu", "Καλημέρα, κόσμε. Αυτή είναι μια δοκιμή."),
        ("Cyrillic", "DejaVu", "Привет, мир. Это тестовая строка."),
        ("Arabic", "DejaVu", shaped("مرحبا بالعالم، هذا سطر اختبار.")),
        ("Hebrew", "DejaVu", get_display("שלום עולם, זו שורת בדיקה.")),
        # Devanagari: no Devanagari font on this machine, so the line is skipped.
        ("Chinese", "WQY", "你好，世界。这是一个测试句子。"),
        ("Japanese", "IPAG", "こんにちは、世界。これはテストです。"),
    ]
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Scripts test document")
    c.setFont("Helvetica-Bold", 16)
    c.drawString(72, 790, "Scripts test (one line each)")
    y = 740
    for label, font, text in rows:
        c.setFont("Helvetica", 10)
        c.drawString(72, y + 4, label)
        c.setFont(font, 18)
        c.drawString(180, y, text)
        y -= 50
    c.showPage()
    return finish_canvas(c, buf)


# -------------------------------------------------------- 11. picture.pdf

def make_picture() -> pikepdf.Pdf:
    w, h = 192, 128
    img = Image.new("RGB", (w, h))
    px = img.load()
    for x in range(w):
        for y in range(h):
            px[x, y] = (x * 255 // (w - 1), y * 255 // (h - 1), 128)
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Picture test document")
    c.setFont("Helvetica-Bold", 16)
    c.drawString(72, 780, "Gradient image and vector shapes")
    c.drawImage(ImageReader(img), 72, 560, width=w * 2, height=h * 2)
    c.setFillColorRGB(0.2, 0.4, 0.8)
    c.rect(72, 420, 120, 80, fill=1, stroke=0)
    c.setFillColorRGB(0.9, 0.5, 0.1)
    c.circle(300, 460, 40, fill=1, stroke=0)
    c.setStrokeColorRGB(0, 0, 0)
    c.setLineWidth(3)
    p = c.beginPath()
    p.moveTo(72, 360)
    p.lineTo(200, 300)
    p.lineTo(72, 240)
    p.close()
    c.drawPath(p, stroke=1, fill=0)
    c.line(300, 240, 500, 360)
    c.showPage()
    return finish_canvas(c, buf)


# --------------------------------------------- 12. broken.pdf / notpdf.pdf

def make_broken_source() -> bytes:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, "Broken test source")
    for n in (1, 2):
        c.setFont("Helvetica", 14)
        c.drawString(72, 700, f"Page {n}: this file is cut off on purpose.")
        c.showPage()
    c.save()
    return buf.getvalue()


def make_broken() -> bytes:
    full = make_broken_source()
    cut = int(len(full) * 0.6)
    return full[:cut]


NOTPDF = (
    "This file is plain text with a .pdf name.\n"
    "It has no PDF header, so a PDF reader should refuse it.\n"
)


# ------------------------------------------------------- 13. title.pdf

def make_title() -> pikepdf.Pdf:
    buf = io.BytesIO()
    c = new_canvas(buf, A4, TITLE_EVIL)
    c.bookmarkPage("t1")
    c.addOutlineEntry(TITLE_EVIL, "t1", level=0)
    c.setFont("Helvetica-Bold", 16)
    c.drawString(72, 780, "Title escaping test")
    c.setFont("Helvetica", 12)
    c.drawString(72, 750, "The document title, a bookmark and a comment all contain")
    c.drawString(72, 734, "the same markup. A viewer should show it as plain text.")
    c.showPage()
    pdf = finish_canvas(c, buf)
    date = String(FIXED)
    note = annot(pdf, "Text", [300, 700, 318, 718], Name=Name.Comment,
                 T=String(TITLE_EVIL), M=date, CreationDate=date,
                 Contents=String(TITLE_EVIL), Open=False)
    add_annots(pdf, [note])
    return pdf


# ---------------------------------------------------------------- main

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, build in [
        ("plain.pdf", make_plain),
        ("outline.pdf", make_outline),
        ("form.pdf", make_form),
        ("comments.pdf", make_comments),
        ("mixed.pdf", make_mixed),
        ("long.pdf", make_long),
        ("attached.pdf", make_attached),
        ("layers.pdf", make_layers),
        ("scripts.pdf", make_scripts),
        ("picture.pdf", make_picture),
        ("title.pdf", make_title),
    ]:
        write_pdf(build(), name)
        print("wrote", name)

    (OUT / "locked.pdf").write_bytes(make_locked())
    print("wrote locked.pdf")
    (OUT / "broken.pdf").write_bytes(make_broken())
    print("wrote broken.pdf")
    (OUT / "notpdf.pdf").write_bytes(NOTPDF.encode("ascii"))
    print("wrote notpdf.pdf")


if __name__ == "__main__":
    main()
