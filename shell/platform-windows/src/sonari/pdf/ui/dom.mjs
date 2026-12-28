// Building elements, and the interface's words. Nothing here ever parses HTML: a PDF's strings
// only become text nodes and attribute values.
let texts = {};
export const missing = new Set();
export function setTexts(all) { texts = all || {}; }
export function t(key, n) {
    let text = texts[key];
    if (text === undefined) { missing.add(key); text = key; }
    return n === undefined ? text : text.replace(/\{n\}/g, () => String(n));
}

export function h(tag, props = {}, ...children) {
    const el = document.createElement(tag);
    for (const [name, value] of Object.entries(props)) {
        if (value === undefined || value === null || value === false) continue;
        if (name === "class") el.className = value;
        else if (name === "text") el.textContent = value;
        else if (name.startsWith("on")) el.addEventListener(name.slice(2), value);
        else el.setAttribute(name, value === true ? "" : value);
    }
    el.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
    return el;
}

// A file name a download can carry: no paths, no control or direction-turning characters.
export function safeName(name, fallback = "document.pdf") {
    const clean = String(name ?? "").replace(/[\u0000-\u001f\u007f\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, "").replace(/[\\/:*?"<>|]/g, "_").replace(/^\.+/, "").trim();
    return clean.slice(0, 180) || fallback;
}

// A download like any other: the viewer may do nothing a page cannot.
export function download(data, name, type = "application/octet-stream") {
    const url = URL.createObjectURL(new Blob([data], {type}));
    const a = h("a", {href: url, download: safeName(name)});
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

// Only these addresses leave the document.
export function outsideUrl(url) {
    const parsed = typeof url === "string" ? URL.parse(url) : null;
    return parsed && ["http:", "https:", "mailto:"].includes(parsed.protocol) ? parsed.href : null;
}

export function sizeText(bytes) {
    const units = ["unit_b", "unit_kb", "unit_mb", "unit_gb"];
    let i = 0;
    while (bytes >= 1024 && i < units.length - 1) { bytes /= 1024; i++; }
    return t(units[i], i ? bytes.toFixed(bytes < 10 ? 1 : 0) : bytes);
}
