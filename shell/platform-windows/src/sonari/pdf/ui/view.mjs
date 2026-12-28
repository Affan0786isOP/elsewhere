// The pages: pdf.js's viewer, and what our interface asks of it (zoom, layout, paper, turning,
// going to a page, remembering the place).
import {pdfjs, imagesUrl} from "./lib.mjs";
import {EventBus, PDFFindController, PDFViewer, ScrollMode, SpreadMode} from "./pdf_viewer.mjs";
import {Links, downloads} from "./links.mjs";
import {l10n} from "./l10n.mjs";

// The height the floating bar covers at the top.
export const PAD = 60;
const MIN = 0.25, MAX = 8;
export const PAPERS = ["plain", "sepia", "night"], LAYOUTS = ["scroll", "single", "two"];
export const zoomValue = (z) => ["auto", "page-width", "page-fit"].includes(z) || (typeof z === "number" && z >= MIN && z <= MAX) ? z : "auto";

export function createView(container, inner, state) {
    const eventBus = new EventBus();
    const links = new Links({eventBus});
    const findController = new PDFFindController({eventBus, linkService: links, updateMatchesCountOnProgress: true});
    const viewer = new PDFViewer({
        container, viewer: inner, eventBus, linkService: links, findController,
        downloadManager: downloads,
        // The editors are there, and off until "Mark up" asks for one.
        annotationEditorMode: pdfjs.AnnotationEditorType.NONE,
        l10n,
        annotationMode: pdfjs.AnnotationMode.ENABLE_FORMS,
        imageResourcesPath: imagesUrl,
        // pdf.js needs a list of the highlighter colours; "Mark up" offers the same ones.
        annotationEditorHighlightColors: "yellow=#FFF066,green=#53FFBC,blue=#80EBFF,pink=#FFCBE6,red=#FF4F5F",
        enableSelectionRendering: false,
        // Scripts inside PDFs never run: no scripting manager is given.
    });
    links.setViewer(viewer);
    // pdf.js leaves the words to whoever gave it `l10n`.
    l10n.translate(container);

    // Jumps of our own are not "scrolling down to read": the bar stays as it is.
    let jumping = 0;
    const jumped = () => { jumping = performance.now(); };

    // A destination from a link or the outline lands below the bar, not under it.
    const into = viewer.scrollPageIntoView.bind(viewer);
    viewer.scrollPageIntoView = (args) => {
        into(args);
        if (args.destArray && !args.allowNegativeOffset) {
            jumped();
            if (args.destArray[1]?.name !== "Fit" && state.layout !== "single") container.scrollTop -= PAD;
        }
    };

    const pageDiv = (n) => viewer.getPageView(n - 1)?.div;

    // "Fit" leaves room for the bar, which pdf.js does not know of.
    function fitScale() {
        const view = viewer.getPageView(viewer.currentPageNumber - 1);
        if (!view) return 1;
        const width = view.width / view.scale * (state.layout === "two" ? 2 : 1), height = view.height / view.scale;
        const scale = Math.min((container.clientWidth - 40) / width, (container.clientHeight - PAD - 16) / height);
        return Math.min(MAX, Math.max(0.05, scale));
    }
    function applyZoom() {
        if (!viewer.pdfDocument || !viewer.pagesCount) return;
        jumped();
        // A fitted page is shown whole, from its top.
        if (state.zoom === "page-fit") { viewer.currentScale = fitScale(); goTo(viewer.currentPageNumber); }
        else viewer.currentScaleValue = String(state.zoom);
    }
    function setZoom(zoom) {
        state.zoom = zoomValue(zoom);
        applyZoom();
        eventBus.dispatch("uizoom", {});
    }
    // Zoom around a point of the window, or around the middle.
    let waiting = 1;
    function zoomBy(factor, origin) {
        if (!viewer.pagesCount) return;
        const now = viewer.currentScale;
        waiting *= factor;
        const next = Math.min(MAX, Math.max(MIN, Math.round(now * waiting * 100) / 100));
        // Small steps of a touchpad add up until they are a whole percent.
        if (next === now) { if (now >= MAX || now <= MIN) waiting = 1; return; }
        waiting = 1;
        const box = container.getBoundingClientRect();
        jumped();
        viewer.updateScale({scaleFactor: next / now, drawingDelay: 300, origin: origin || [box.left + box.width / 2, box.top + box.height / 2]});
        state.zoom = viewer.currentScale;
        eventBus.dispatch("uizoom", {});
    }
    const STEPS = [0.25, 0.33, 0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4, 5, 6, 8];
    function zoomStep(by) {
        const now = viewer.currentScale;
        const next = by > 0 ? STEPS.find((s) => s > now + 0.001) : STEPS.findLast((s) => s < now - 0.001);
        if (next) zoomBy(next / now);
    }

    function goTo(page, top = 0) {
        const count = viewer.pagesCount;
        if (!count) return;
        page = Math.min(count, Math.max(1, Math.round(page) || 1));
        jumped();
        viewer.currentPageNumber = page;
        const div = pageDiv(page);
        const offset = top * div.clientHeight;
        if (state.layout === "single") container.scrollTop = Math.max(0, offset);
        else container.scrollTop = div.offsetTop + div.clientTop + offset - PAD;
    }
    function step(by) {
        const two = state.layout === "two";
        goTo(two ? (Math.floor((viewer.currentPageNumber - 1) / 2) + by) * 2 + 1 : viewer.currentPageNumber + by);
    }

    function setLayout(layout) {
        if (!LAYOUTS.includes(layout)) return;
        const page = viewer.currentPageNumber;
        state.layout = layout;
        if (!viewer.pagesCount) return;
        jumped();
        viewer.scrollMode = layout === "single" ? ScrollMode.PAGE : ScrollMode.VERTICAL;
        viewer.spreadMode = layout === "two" ? SpreadMode.ODD : SpreadMode.NONE;
        applyZoom();
        goTo(page);
        eventBus.dispatch("uilayout", {});
    }
    function setPaper(paper) {
        state.paper = PAPERS.includes(paper) ? paper : "plain";
        document.documentElement.dataset.paper = state.paper;
        eventBus.dispatch("uipaper", {});
    }
    function turn(degrees) {
        const page = viewer.currentPageNumber;
        viewer.pagesRotation = (viewer.pagesRotation + degrees + 360) % 360;
        applyZoom();
        goTo(page);
    }

    // `top` is how far down the page the view's top edge is, as a part of the page's height.
    function place() {
        if (!viewer.pagesCount) return null;
        const page = viewer.currentPageNumber, div = pageDiv(page);
        if (!div?.clientHeight) return null;
        const at = state.layout === "single" ? container.scrollTop : container.scrollTop + PAD - div.offsetTop - div.clientTop;
        const top = Math.round(at / div.clientHeight * 1000) / 1000;
        return {page, top: Math.abs(top) < 0.005 ? 0 : top, zoom: typeof state.zoom === "number" ? Math.round(state.zoom * 100) / 100 : state.zoom, layout: state.layout, side: state.side, paper: state.paper};
    }

    // Where the links and outline entries were followed from, the last one on top.
    let trail = [];
    const setTrail = (next) => { trail = next; eventBus.dispatch("uitrail", {}); };
    function back() {
        const at = trail.at(-1);
        if (!at) return;
        goTo(at.page, at.top);
        setTrail(trail.slice(0, -1));
    }
    // pdf.js reports every jump here before it scrolls.
    links.setHistory({
        pushCurrentPosition() {
            const at = place(), last = trail.at(-1);
            if (at && (at.page !== last?.page || at.top !== last.top)) setTrail([...trail, at]);
        },
        push() {}, pushPage() {}, back, forward() {},
    });

    // Refit when the room changes: a window resized, the side panel.
    let width = 0, height = 0;
    new ResizeObserver(() => {
        if (container.clientWidth === width && container.clientHeight === height) return;
        const first = !width;
        width = container.clientWidth;
        height = container.clientHeight;
        if (!first && typeof state.zoom !== "number") applyZoom();
        viewer.update();
    }).observe(container);
    eventBus.on("pagechanging", () => { if (state.zoom === "page-fit" && state.layout === "single") requestAnimationFrame(applyZoom); });

    return {
        eventBus, viewer, links, findController, container,
        setZoom, zoomBy, zoomStep, applyZoom, goTo, step, setLayout, setPaper, turn, place, back,
        cameFrom: () => trail.at(-1)?.page,
        forgetTrail: () => setTrail([]),
        isJumping: () => performance.now() - jumping < 250,
        // Gives the viewer a document, and resolves when its first page can be placed.
        setDocument(doc) {
            const ready = new Promise((done) => eventBus.on("pagesinit", done, {once: true}));
            setTrail([]);
            viewer.setDocument(doc);
            links.setDocument(doc, null);
            return ready;
        },
    };
}
