// pdf.js first: its viewer half reads it from `globalThis` as it is loaded.
import "./pdf.min.mjs";

export const pdfjs = globalThis.pdfjsLib;
const here = (path) => new URL(path, import.meta.url).href;

// The worker is of another origin than the page, and on `file:` a worker may import nothing, nor
// be a module: its text, made a plain script by `pack.mjs`, is fetched and run from a `blob:`.
// One worker for every document, and it is given to each: letting a document go then leaves
// the worker alone.
let worker;
export async function startWorker() {
    const answer = await fetch(here("pdf.worker.js"));
    if (!answer.ok) throw new Error("worker " + answer.status);
    const url = URL.createObjectURL(new Blob([await answer.text()], {type: "text/javascript"}));
    const port = new Worker(url);
    // It says it is there by itself; one that cannot start would keep the page waiting for good.
    const there = new Promise((done, fail) => {
        port.addEventListener("message", done, {once: true});
        port.addEventListener("error", () => fail(new Error("worker")), {once: true});
    });
    worker = pdfjs.PDFWorker.create({port});
    await there;
}

// What every opening of a document takes. The data files are fetched by the page, not the
// worker, so the host sees every request come from the document.
export const documentOptions = () => ({
    worker,
    cMapUrl: here("cmaps/"),
    cMapPacked: true,
    standardFontDataUrl: here("standard_fonts/"),
    wasmUrl: here("wasm/"),
    iccUrl: here("iccs/"),
    useWorkerFetch: false,
    enableXfa: false,
});
export const imagesUrl = here("images/");
