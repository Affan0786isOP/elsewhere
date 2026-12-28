// Puts the PDF viewer into `ui.zip`: our page from `ui/` and what of pdf.js it needs.
//
//     node pack.mjs <pdfjs-dist, the npm package of version 6.5.438>
//
// pdf.js is Apache-2.0; its licence and those of its data files go into the zip with them.
// The same files make the same bytes.
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib";
import {fileURLToPath} from "node:url";

const VERSION = "6.5.438";
const here = path.dirname(fileURLToPath(import.meta.url));
if (!process.argv[2]) throw new Error("node pack.mjs <pdfjs-dist>");
const from = path.resolve(process.argv[2]);
const found = JSON.parse(fs.readFileSync(path.join(from, "package.json"), "utf8")).version;
if (found !== VERSION) throw new Error(`pdf.js ${VERSION} is wanted, this is ${found}`);

const files = new Map();
const take = (name, file) => files.set(name, fs.readFileSync(file));
for (const f of fs.readdirSync(path.join(here, "ui"))) take(f, path.join(here, "ui", f));
take("LICENSE", path.join(from, "LICENSE"));
take("pdf.min.mjs", path.join(from, "build/pdf.min.mjs"));
// The changes to pdf.js (see docs/PDF_VIEWER.md): its page merging keeps every page's turn,
// and "Arrange pages" turns pages. `turns` comes with the first of the page lists, in degrees
// by the new page's index.
function patched(file) {
    let text = fs.readFileSync(file, "utf8");
    const swap = (find, put) => {
        const found = text.match(new RegExp(find, "g"));
        if (found?.length !== 1) throw new Error(`pdf.js is not as expected: ${find} found ${found?.length || 0} times`);
        text = text.replace(new RegExp(find), put);
    };
    const at = /async#[\w$]+\(([\w$]+)\)\{const\{page:[\w$]+,documentData:/.exec(text)?.[1];
    if (!at) throw new Error("pdf.js is not as expected: the copying of a page");
    swap("(async extractPages\\(([\\w$]+)(?:,[\\w$]+){4}\\)\\{)", "$1this.turns=$2[0]?.turns;");
    swap('\\.set\\("Rotate",([\\w$]+)\\)', `.set("Rotate",($1+(this.turns?.[${at}]|0))%360)`);
    // A page of a PDF on the disk has no origin, and there a worker from a `blob:` may not be a
    // module: it is made a plain script.
    swap("export\\{WorkerMessageHandler\\};", "");
    text = text.replaceAll("import.meta.url", "self.location.href");
    if (/\bimport\.meta\b|\bexport\s*[{*]/.test(text)) throw new Error("pdf.js is not as expected: still a module");
    return Buffer.from(`/* Changed by Elsewhere: pages can be turned while they are merged, and this is a plain script. */\n(() => {"use strict";\n${text}\n})();\n`);
}
files.set("pdf.worker.js", patched(path.join(from, "build/pdf.worker.min.mjs")));
take("pdf_viewer.mjs", path.join(from, "web/pdf_viewer.mjs"));
// Left out of `wasm`: the engine for PDFs' own scripts, which never run, and the stand-ins for
// browsers without WebAssembly.
const skip = (dir, f) => dir === "wasm" && (/^quickjs|QUICKJS/.test(f) || f.endsWith(".js"));
for (const dir of ["cmaps", "standard_fonts", "wasm", "iccs"])
    for (const f of fs.readdirSync(path.join(from, dir))) if (!skip(dir, f)) take(`${dir}/${f}`, path.join(from, dir, f));

// Of pdf.js's styles, only those of the pages: text, annotations, forms, the editors and what
// they draw, layout. The blocks are whole, top level ones, with what is nested in them.
const KEEP = /^(\.textLayer|\.textLayerImages|\.annotationLayer|\.annotationEditorLayer|:is\(\.annotationLayer, \.annotationEditorLayer\)|\.page:has\(\.annotationEditorLayer|\.canvasWrapper|\[data-editor-rotation|\.pdfViewer|\.spread|\[data-main-rotation)/;
// Their variables are in `:root` blocks of their own, among those of pdf.js's whole interface.
const VARS = /^:root\s*\{[^]*--(editor|outline|resizer|freetext|ink|highlight)/;
function blocks(css) {
    const out = [];
    let depth = 0, start = 0, quote = "";
    for (let i = 0; i < css.length; i++) {
        const c = css[i];
        if (quote) { if (c === "\\") i++; else if (c === quote) quote = ""; }
        else if (c === '"' || c === "'") quote = c;
        else if (c === "{") depth++;
        else if (c === "}" && !--depth) { out.push(css.slice(start, i + 1).trim()); start = i + 1; }
    }
    return out;
}
const styles = fs.readFileSync(path.join(from, "web/pdf_viewer.css"), "utf8").replace(/\r\n/g, "\n").replace(/\/\*[^]*?\*\//g, "");
const kept = blocks(styles).filter((b) => (KEEP.test(b) || VARS.test(b)) && !/^[^{]*loading/.test(b));
// The pictures those styles name (cursors, the editors' buttons), and those of notes and pinned
// files that have none of their own.
const named = new Set(kept.flatMap((b) => [...b.matchAll(/url\(["']?images\/([\w.-]+)/g)].map((m) => m[1])));
for (const f of fs.readdirSync(path.join(from, "web/images"))) if (named.has(f) || /^annotation-.*\.svg$/.test(f)) take(`images/${f}`, path.join(from, "web/images", f));
files.set("pdf_viewer.css", Buffer.from(`/* From pdf.js ${VERSION}, Copyright Mozilla Foundation, Apache License 2.0 (see LICENSE). Only the pages' styles. */\n${kept.join("\n\n")}\n`));

// Line ends must not depend on who checked the files out.
for (const [name, data] of files) if (/\.(mjs|css|svg|json)$|LICENSE/.test(name)) files.set(name, Buffer.from(data.toString("latin1").replace(/\r\n/g, "\n"), "latin1"));

// A zip with no dates in it, in a fixed order.
const parted = [], index = []; let at = 0;
const names = [...files.keys()].sort();
for (const name of names) {
    const raw = files.get(name), small = zlib.deflateRawSync(raw, {level: 9}), title = Buffer.from(name);
    const about = Buffer.alloc(26); // version, flags, method, time, date, crc, sizes, name's length, extra's
    about.writeUInt16LE(20, 0); about.writeUInt16LE(0x800, 2); about.writeUInt16LE(8, 4); about.writeUInt16LE(0x21, 8);
    about.writeUInt32LE(zlib.crc32(raw), 10); about.writeUInt32LE(small.length, 14); about.writeUInt32LE(raw.length, 18); about.writeUInt16LE(title.length, 22);
    const end = Buffer.alloc(14); end.writeUInt32LE(at, 10); // comment's length, disk, attributes, where it is
    parted.push(Buffer.from("PK\x03\x04"), about, title, small);
    index.push(Buffer.from("PK\x01\x02\x14\x00", "latin1"), about, end, title);
    at += 30 + title.length + small.length;
}
const list = Buffer.concat(index), last = Buffer.alloc(18);
last.writeUInt16LE(names.length, 4); last.writeUInt16LE(names.length, 6); last.writeUInt32LE(list.length, 8); last.writeUInt32LE(at, 12);
const out = path.join(here, "ui.zip");
fs.writeFileSync(out, Buffer.concat([...parted, list, Buffer.from("PK\x05\x06"), last]));
console.log("ui.zip", names.length, "files,", fs.statSync(out).size, "bytes");
