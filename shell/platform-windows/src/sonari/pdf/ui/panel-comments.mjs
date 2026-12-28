// Comments: the markup annotations, page by page, with their replies.
import {pdfjs} from "./lib.mjs";
import {h, t} from "./dom.mjs";

export function commentsPanel(view) {
    const T = pdfjs.AnnotationType;
    const KINDS = new Map([["TEXT", "note"], ["FREETEXT", "text"], ["HIGHLIGHT", "highlight"], ["UNDERLINE", "underline"], ["SQUIGGLY", "squiggly"], ["STRIKEOUT", "strikeout"], ["SQUARE", "shape"], ["CIRCLE", "shape"], ["LINE", "shape"], ["POLYGON", "shape"], ["POLYLINE", "shape"], ["INK", "drawing"], ["STAMP", "stamp"], ["CARET", "insert"]].map(([type, kind]) => [T[type], kind]));
    let found = [], complete = false, list = null, live = 0, amount = null;

    const when = (date) => {
        const d = date && pdfjs.PDFDateString.toDateObject(date);
        return d ? d.toLocaleString(document.documentElement.lang, {dateStyle: "medium", timeStyle: "short"}) : "";
    };
    const words = (a) => [h("div", {class: "who"}, h("strong", {text: a.titleObj?.str || t("comment_no_author")}), h("span", {text: when(a.modificationDate || a.creationDate)}))].concat(a.contentsObj?.str ? h("p", {text: a.contentsObj.str}) : []);

    function add(n, annotations) {
        if (!list) return;
        const replies = Map.groupBy(annotations.filter((a) => a.inReplyTo), (a) => a.inReplyTo);
        const heads = annotations.filter((a) => !a.inReplyTo);
        const section = h("section", {}, h("h3", {text: t("page_n", n)}), heads.map((a) => {
            const color = a.color ? `rgb(${Array.from(a.color).slice(0, 3).join(" ")})` : "";
            const mark = h("span", {class: "mark"});
            if (color) mark.style.background = color;
            return h("button", {class: "comment", "data-page": n, onclick: () => view.viewer.scrollPageIntoView({pageNumber: n, destArray: [null, {name: "XYZ"}, a.rect[0], a.rect[3] + 20, null]})},
                h("span", {class: "kind"}, mark, h("span", {text: t(`comment_${KINDS.get(a.annotationType)}`)})),
                words(a),
                (replies.get(a.id) || []).map((r) => h("span", {class: "reply"}, words(r))));
        }));
        list.append(section);
        amount.textContent = t("comments_count", found.reduce((sum, [, a]) => sum + a.length, 0));
    }

    // The pages are read one after another in the background; the tab comes with the first find.
    async function scan(doc, first) {
        const mine = ++live;
        for (let n = 1; n <= doc.numPages; n++) {
            const page = await doc.getPage(n);
            const annotations = (await page.getAnnotations()).filter((a) => KINDS.has(a.annotationType));
            if (mine !== live) return false;
            if (annotations.length) {
                found.push([n, annotations]);
                add(n, annotations);
                first();
            }
            if (n % 8 === 0) await new Promise((done) => setTimeout(done, 16));
        }
        complete = true;
        return found.length > 0;
    }

    return {
        id: "comments", title: "panel_comments", icon: "comments",
        has: (doc, first) => scan(doc, first).catch((e) => { if (e.name !== "UnknownErrorException") console.warn("comments", e.message); return false; }),
        build(body) {
            amount = h("p", {class: "amount", role: "status"});
            list = h("div", {class: "comments"});
            body.append(amount, list);
            for (const [n, annotations] of found) add(n, annotations);
        },
        destroy() { live++; found = []; complete = false; list = null; },
        complete: () => complete,
    };
}
