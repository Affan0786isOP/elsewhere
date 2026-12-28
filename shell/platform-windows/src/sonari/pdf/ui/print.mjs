// Printing: every page drawn as a picture, then the engine's own print dialog.
import {pdfjs} from "./lib.mjs";
import {h, t} from "./dom.mjs";
import {progressCard, closeCard} from "./cards.mjs";

let running = false;

export async function print(view) {
    const doc = view.viewer.pdfDocument;
    if (!doc || running) return;
    running = true;
    let cancelled = false;
    const urls = [];
    const area = h("div", {id: "print-area", "aria-hidden": "true"});
    const size = h("style");
    const tidy = () => {
        area.remove();
        size.remove();
        for (const url of urls) URL.revokeObjectURL(url);
        running = false;
    };
    const progress = progressCard(t("print_preparing"), {cancel: () => { cancelled = true; }});
    try {
        // Long files are drawn a little coarser, so that memory lasts.
        const dpi = doc.numPages > 100 ? 110 : 150;
        const storage = doc.annotationStorage.print;
        // What is shown is what prints: the layers as they are ticked, in pdf.js's print intent.
        const layers = await doc.getOptionalContentConfig({intent: "print"});
        const shown = await view.viewer.optionalContentConfigPromise;
        for (const [id, group] of shown || []) layers.setVisibility(id, group.visible, false);
        const layered = Promise.resolve(layers);
        const canvas = document.createElement("canvas");
        for (let n = 1; n <= doc.numPages && !cancelled; n++) {
            progress((n - 1) / doc.numPages, t("print_page", n).replace("{total}", () => doc.numPages));
            const page = await doc.getPage(n);
            const rotation = (page.rotate + view.viewer.pagesRotation) % 360;
            const points = page.getViewport({scale: 1, rotation});
            const viewport = page.getViewport({scale: dpi / 72, rotation});
            canvas.width = Math.floor(viewport.width);
            canvas.height = Math.floor(viewport.height);
            await page.render({canvas, viewport, intent: "print", annotationMode: pdfjs.AnnotationMode.ENABLE_STORAGE, printAnnotationStorage: storage, optionalContentConfigPromise: layered}).promise;
            const blob = await new Promise((done) => canvas.toBlob(done));
            const url = URL.createObjectURL(blob);
            urls.push(url);
            const image = h("img", {src: url, alt: ""});
            await image.decode();
            area.append(h("div", {class: "print-page"}, image));
            // The paper is the first page's size; other pages are fitted into it.
            if (n === 1) size.textContent = `@page { size: ${points.width}pt ${points.height}pt; margin: 0; }`;
            page.cleanup();
        }
        canvas.width = 0;
        if (cancelled) return tidy();
        closeCard();
        document.head.append(size);
        document.body.append(area);
        addEventListener("afterprint", tidy, {once: true});
        window.print();
    } catch (e) {
        console.warn("print", e.message);
        closeCard();
        tidy();
    }
}
