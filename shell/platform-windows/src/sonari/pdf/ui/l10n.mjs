// pdf.js names what it makes (editors, their handles, a note's picture) by ids of its own.
// Its built-in words are English only, so ours are given instead.
import {t} from "./dom.mjs";

const RESIZERS = ["top-left", "top-middle", "top-right", "middle-right", "bottom-right", "bottom-middle", "bottom-left", "middle-left"];
const WORDS = {
    "pdfjs-free-text2": [["aria-label", "edit_text_box"], ["default-content", "edit_text_start"]],
    "pdfjs-editor-ink-editor": [["aria-label", "edit_drawing"]],
    "pdfjs-editor-highlight-editor": [["aria-label", "edit_highlight"]],
    "pdfjs-editor-stamp-editor": [["aria-label", "edit_picture"]],
    "pdfjs-editor-signature-editor1": [["aria-label", "edit_signature"]],
    "pdfjs-text-annotation-type": [["alt", "comment_note"]],
};
for (const kind of ["freetext", "highlight", "ink", "stamp", "signature"]) WORDS[`pdfjs-editor-remove-${kind}-button`] = [["title", "edit_remove"], ["aria-label", "edit_remove"]];
for (const corner of RESIZERS) WORDS[`pdfjs-editor-resizer-${corner}`] = [["aria-label", `edit_resize_${corner.replace("-", "_")}`]];

function translate(el) {
    const id = el.getAttribute("data-l10n-id");
    if (id === "pdfjs-page-landmark" || id === "pdfjs-annotation-date-time-string") {
        let args = {};
        try { args = JSON.parse(el.getAttribute("data-l10n-args")) || {}; } catch {}
        if (id === "pdfjs-page-landmark") el.setAttribute("aria-label", t("page_n", args.page));
        else if (args.dateObj) el.textContent = new Date(args.dateObj).toLocaleString(document.documentElement.lang);
        return;
    }
    for (const [name, key] of WORDS[id] || []) el.setAttribute(name, t(key));
}
const all = (root) => {
    if (root.nodeType !== 1) return;
    if (root.hasAttribute("data-l10n-id")) translate(root);
    for (const el of root.querySelectorAll("[data-l10n-id]")) translate(el);
};
const watcher = new MutationObserver((changes) => {
    for (const change of changes) {
        if (change.type === "attributes") translate(change.target);
        else change.addedNodes.forEach(all);
    }
});

export const l10n = {
    getLanguage: () => document.documentElement.lang,
    getDirection: () => "ltr",
    get: async () => "",
    async translate(element) {
        watcher.observe(element, {subtree: true, childList: true, attributes: true, attributeFilter: ["data-l10n-id"]});
        all(element);
    },
    async translateOnce(element) { all(element); },
    pause() {},
    resume() {},
    async destroy() { watcher.disconnect(); },
};
