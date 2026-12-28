// The host's part of the PDF viewer, small, for the tests: a PDF address answered with our
// page under its policy, and https://pdf.elsewhere.invalid answered by Playwright's routing
// from the packed ui.zip. See docs/PDF_VIEWER.md, "Contract".
//
//     node serve.js [port]      serves files/ ; a browser still needs `route(context)`
"use strict";
const fs = require("fs"), path = require("path"), http = require("http"), zlib = require("zlib"), crypto = require("crypto");

const ROOT = path.join(__dirname, "../..");
const ZIP = path.join(ROOT, "shell/platform-windows/src/sonari/pdf/ui.zip");
const TEXTS = path.join(ROOT, "shell/shell-core/src/i18n/pdf/en.json");
const FILES = path.join(__dirname, "files");
const HOST = "https://pdf.elsewhere.invalid";
const POLICY = "default-src 'none'; script-src https://pdf.elsewhere.invalid blob: 'wasm-unsafe-eval'; worker-src blob:; style-src https://pdf.elsewhere.invalid 'unsafe-inline'; img-src blob: data: https://pdf.elsewhere.invalid; font-src blob: data: https://pdf.elsewhere.invalid; connect-src 'self' https://pdf.elsewhere.invalid blob:; form-action 'none'; base-uri 'none'";
const TYPES = {".js": "text/javascript", ".mjs": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".svg": "image/svg+xml"};

function unzip(file) {
    const bytes = fs.readFileSync(file), out = new Map();
    const end = bytes.lastIndexOf(Buffer.from("PK\x05\x06"));
    let at = bytes.readUInt32LE(end + 16);
    for (let i = bytes.readUInt16LE(end + 10); i > 0; i--) {
        const size = bytes.readUInt32LE(at + 20), length = bytes.readUInt16LE(at + 28), where = bytes.readUInt32LE(at + 42);
        const name = bytes.toString("utf8", at + 46, at + 46 + length);
        const data = where + 30 + bytes.readUInt16LE(where + 26) + bytes.readUInt16LE(where + 28);
        out.set(name, zlib.inflateRawSync(bytes.subarray(data, data + size)));
        at += 46 + length + bytes.readUInt16LE(at + 30) + bytes.readUInt16LE(at + 32);
    }
    return out;
}

// The only thing the host answers a PDF's address with.
function page(setup) {
    const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
    return `<!doctype html><html lang="en" data-theme="dark"><meta charset="utf-8"><title>${escape(setup.name)}</title>
<link rel="stylesheet" href="${HOST}/ui/viewer.css">
<script type="application/json" id="setup">${JSON.stringify(setup).replace(/</g, "\\u003c")}</script>
<script type="module" src="${HOST}/ui/viewer.mjs"></script>`;
}

function ranged(headers, body) {
    const m = /^bytes=(\d+)-(\d*)$/.exec(headers.range || "");
    const base = {"Content-Type": "application/pdf", "Accept-Ranges": "bytes"};
    if (!m) return {status: 200, headers: {...base, "Content-Length": String(body.length)}, body};
    const from = Number(m[1]), to = Math.min(body.length - 1, m[2] ? Number(m[2]) : body.length - 1);
    return {status: 206, headers: {...base, "Content-Length": String(to - from + 1), "Content-Range": `bytes ${from}-${to}/${body.length}`}, body: body.subarray(from, to + 1)};
}

/// Starts the server. `options` of one address are set with `set(name, {...})` before opening:
/// `theme`, `accent`, `place`, `asFile` (read through /file/<token>), `bytes`, `shown` (name),
/// `delay` (milliseconds before the file comes).
async function start({files = FILES, port = 0} = {}) {
    const ui = unzip(ZIP), texts = JSON.parse(fs.readFileSync(TEXTS, "utf8"));
    const options = new Map(), tokens = new Map();
    const read = (name) => options.get(name)?.bytes ?? (fs.existsSync(path.join(files, name)) ? fs.readFileSync(path.join(files, name)) : null);
    const server = http.createServer((req, res) => {
        const name = path.basename(decodeURIComponent(new URL(req.url, "http://x").pathname));
        const body = read(name);
        if (!body) { res.writeHead(404); return res.end(); }
        // The host takes over only a page's own answer; the viewer's fetch gets the file.
        if (req.headers["sec-fetch-dest"] === "document") {
            const o = options.get(name) || {};
            let file = `${address}/${encodeURIComponent(name)}`;
            if (o.asFile) {
                const token = crypto.randomBytes(16).toString("hex");
                tokens.set(token, name);
                file = `${HOST}/file/${token}`;
            }
            const setup = {file, name: o.shown || name, lang: "en", texts, theme: o.theme || "dark", accent: o.accent || "#2BB3C0", place: o.place ?? null};
            res.writeHead(200, {"Content-Type": "text/html; charset=utf-8", "Content-Security-Policy": POLICY, "Cache-Control": "no-store"});
            return res.end(page(setup));
        }
        const answer = ranged(req.headers, body);
        setTimeout(() => { res.writeHead(answer.status, answer.headers); res.end(answer.body); }, options.get(name)?.delay || 0);
    });
    await new Promise((done) => server.listen(port, "127.0.0.1", done));
    const address = `http://127.0.0.1:${server.address().port}`;

    // What the program answers in WebResourceRequested; nothing goes to the network.
    const route = (context) => context.route(`${HOST}/**`, (r) => {
        const url = new URL(r.request().url()), cors = {"Access-Control-Allow-Origin": "*"};
        if (url.pathname.startsWith("/ui/")) {
            const name = url.pathname.slice(4), body = ui.get(name);
            if (body) return r.fulfill({status: 200, headers: {...cors, "Content-Type": TYPES[path.extname(name)] || "application/octet-stream"}, body});
        }
        const file = url.pathname.startsWith("/file/") && tokens.get(url.pathname.slice(6));
        if (file) {
            const answer = ranged(r.request().headers(), read(file));
            return r.fulfill({...answer, headers: {...answer.headers, ...cors}});
        }
        return r.fulfill({status: 404, headers: cors, body: ""});
    });

    return {address, route, set: (name, o) => options.set(name, o), url: (name) => `${address}/${encodeURIComponent(name)}`, names: () => [...ui.keys()], close: () => new Promise((done) => server.close(done))};
}

module.exports = {start, page, POLICY, HOST};
if (require.main === module) start({port: Number(process.argv[2]) || 8930}).then((s) => console.log(s.address));
