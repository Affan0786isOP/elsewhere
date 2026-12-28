// Thumbnails. A button for every page, pictures only for those near the view.
import {pdfjs} from "./lib.mjs";
import {h, t} from "./dom.mjs";

const WIDTH = 132, KEEP = 60;

export function pagesPanel(view) {
    const {viewer, eventBus} = view;
    let doc, list, watcher, buttons = [], drawn = new Map(), wanted = new Set(), drawing = false, live = 0;

    const visible = new Set();
    let refresh, layers;
    // Display and print configurations have different rendering intents.
    async function printLayers() {
        const [display, print] = await Promise.all([viewer.optionalContentConfigPromise, doc.getOptionalContentConfig({intent: "print"})]);
        for (const [id, group] of display) print.setVisibility(id, group.visible, false);
        return print;
    }

    const current = (reveal) => {
        if (!list) return;
        list.querySelector("[aria-current]")?.removeAttribute("aria-current");
        const now = buttons[viewer.currentPageNumber - 1];
        for (const b of list.querySelectorAll("[tabindex='0']")) b.tabIndex = -1;
        now?.setAttribute("aria-current", "page");
        if (now) now.tabIndex = 0;
        if (reveal && now && !list.closest("[hidden]")) now.scrollIntoView({block: "nearest"});
    };

    // One picture at a time, the nearest to the current page first.
    async function draw() {
        if (drawing) return;
        drawing = true;
        const mine = live;
        while (wanted.size && mine === live) {
            const near = viewer.currentPageNumber;
            const n = [...wanted].reduce((a, b) => Math.abs(b - near) < Math.abs(a - near) ? b : a);
            wanted.delete(n);
            if (drawn.has(n)) continue;
            try {
                const page = await doc.getPage(n);
                const rotation = (page.rotate + viewer.pagesRotation) % 360;
                const size = page.getViewport({scale: 1, rotation});
                const viewport = page.getViewport({scale: WIDTH * Math.min(2, devicePixelRatio) / size.width, rotation});
                const canvas = h("canvas", {width: Math.ceil(viewport.width), height: Math.ceil(viewport.height)});
                if (mine !== live) break;
                await page.render({
                    canvas, viewport, intent: "print", annotationMode: pdfjs.AnnotationMode.ENABLE_STORAGE,
                    printAnnotationStorage: doc.annotationStorage.print,
                    optionalContentConfigPromise: layers ??= printLayers(),
                }).promise;
                if (mine !== live) break;
                const paper = buttons[n - 1].firstChild;
                paper.style.aspectRatio = `${size.width} / ${size.height}`;
                paper.replaceChildren(canvas);
                drawn.set(n, canvas);
            } catch (e) {
                if (mine === live) console.warn("thumbnail", n, e.message);
            }
            // Far pictures are dropped, so that a long file does not keep hundreds.
            while (drawn.size > KEEP) {
                const far = [...drawn.keys()].reduce((a, b) => Math.abs(b - n) > Math.abs(a - n) ? b : a);
                drawn.get(far).width = 0;
                drawn.get(far).remove();
                drawn.delete(far);
                watcher.unobserve(buttons[far - 1]);
                watcher.observe(buttons[far - 1]);
            }
        }
        drawing = false;
        if (mine !== live) draw();
    }

    function redraw() {
        if (!list) return;
        live++;
        // Leave the old picture in place until its replacement is ready.
        for (const n of drawn.keys()) {
            if (!visible.has(n)) buttons[n - 1].firstChild.replaceChildren();
        }
        drawn.clear();
        wanted = new Set(visible);
        draw();
    }
    eventBus.on("pagechanging", () => current(true));
    eventBus.on("annotationschanged", () => {
        clearTimeout(refresh);
        if (list) refresh = setTimeout(redraw, 250);
    });
    eventBus.on("rotationchanging", redraw);
    eventBus.on("optionalcontentconfigchanged", () => { layers = null; redraw(); });

    return {
        id: "pages", title: "panel_pages", icon: "pages",
        has: () => true,
        build(body, document_) {
            doc = document_;
            const first = viewer.getPageView(0);
            const ratio = first ? `${first.width} / ${first.height}` : "1 / 1.41";
            list = h("div", {class: "thumbs"});
            buttons = Array.from({length: doc.numPages}, (_, i) => {
                const paper = h("span", {class: "thumb-paper"});
                paper.style.aspectRatio = ratio;
                return h("button", {class: "thumb", tabindex: "-1", "data-page": i + 1, "aria-label": t("page_n", i + 1), onclick: () => view.goTo(i + 1)}, paper, h("span", {class: "thumb-number", "aria-hidden": "true", text: i + 1}));
            });
            list.append(...buttons);
            list.addEventListener("keydown", (e) => {
                const i = buttons.indexOf(document.activeElement);
                const to = {ArrowDown: i + 1, ArrowRight: i + 1, ArrowUp: i - 1, ArrowLeft: i - 1, Home: 0, End: buttons.length - 1}[e.key];
                if (i < 0 || to === undefined || !buttons[to]) return;
                e.preventDefault();
                view.goTo(to + 1);
                buttons[to].focus();
            });
            body.append(list);
            watcher = new IntersectionObserver((entries) => {
                for (const entry of entries) {
                    const n = Number(entry.target.dataset.page);
                    if (entry.isIntersecting) {
                        visible.add(n);
                        wanted.add(n);
                    } else {
                        visible.delete(n);
                        if (!drawn.has(n)) entry.target.firstChild.replaceChildren();
                        wanted.delete(n);
                    }
                }
                draw();
            }, {root: body, rootMargin: "300px 0px"});
            for (const b of buttons) watcher.observe(b);
        },
        shown() { current(true); },
        destroy() { clearTimeout(refresh); visible.clear(); layers = null; live++; watcher?.disconnect(); drawn.clear(); wanted.clear(); list = null; buttons = []; },
    };
}
