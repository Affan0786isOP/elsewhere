// Elsewhere's PDF viewer: an interface of ours over pdf.js. See docs/PDF_VIEWER.md.
//
// For modules added on top ("Mark up", "Arrange pages"): name the file in FEATURES below and
// export `install(api)`. It runs once, before the document opens. `api` is:
//
//   commands.add(command)      a command (commands.mjs); in: ["bar"] puts a button in the bar,
//                              ["menu"] a line in ⋮, ["palette"] in Ctrl+K
//   view                       view.mjs: viewer (pdf.js's PDFViewer), eventBus, container,
//                              goTo(page), place(), setLayout(), zoomBy() ...
//   state                      {layout, zoom, side, paper}
//   doc()                      the open PDFDocumentProxy, or null
//   onDocument(fn)             fn(doc) each time a document opens
//   side.add(panel)            a side panel (side.mjs)
//   setDirty(on)               there are changes that only this module knows of
//   replaceDocument(bytes)     opens other bytes in place of the file (arranged pages); they
//                              count as not saved, and "Save a copy" saves them
//   save()                     save a copy
//   bytes()                    the file as it stands now: marks and filled in fields written in
//   password()                 what opened it, or undefined
//   onCommit(fn), commit()     whatever is half typed or drawn is finished before it is read
//   t(key, n), icon(name), h(tag, props, ...children), card / closeCard
//
import {pdfjs, startWorker, documentOptions} from "./lib.mjs";
import {h, t, setTexts, missing, download, safeName} from "./dom.mjs";
import {icon} from "./icons.mjs";
import {commands, keydown} from "./commands.mjs";
import {card, closeCard, cardOpen, progressCard, passwordCard, errorCard} from "./cards.mjs";
import {popup, popupOpen} from "./popup.mjs";
import {openPalette} from "./palette.mjs";
import * as host from "./host.mjs";
import {createView, zoomValue, LAYOUTS, PAPERS} from "./view.mjs";
import {createBar} from "./bar.mjs";
import {createFind} from "./find.mjs";
import {createSide} from "./side.mjs";
import {pagesPanel} from "./panel-pages.mjs";
import {outlinePanel} from "./panel-outline.mjs";
import {commentsPanel} from "./panel-comments.mjs";
import {attachmentsPanel} from "./panel-attachments.mjs";
import {layersPanel} from "./panel-layers.mjs";
import {print} from "./print.mjs";
import {properties} from "./properties.mjs";

const FEATURES = ["./markup.mjs", "./arrange.mjs"];

const setup = JSON.parse(document.getElementById("setup").textContent);
setTexts(setup.texts);
const root = document.documentElement;
root.lang = setup.lang || "en";
const name = setup.name || "document.pdf";

function setTheme(theme, accent) {
    root.dataset.theme = theme === "light" ? "light" : "dark";
    if (/^#[0-9a-f]{3,8}$/i.test(accent || "")) root.style.setProperty("--accent", accent);
}
setTheme(setup.theme, setup.accent);

const was = setup.place || {};
const state = {
    layout: LAYOUTS.includes(was.layout) ? was.layout : "scroll",
    zoom: zoomValue(was.zoom),
    side: typeof was.side === "string" ? was.side : "",
    paper: PAPERS.includes(was.paper) ? was.paper : "plain",
};

const inner = h("div", {class: "pdfViewer"});
const container = h("div", {class: "pages", tabindex: "0", role: "main", "aria-label": name}, inner);
document.body.append(container);
const view = createView(container, inner, state);
const {viewer, eventBus} = view;
view.setPaper(state.paper);

let doc = null, loading = null, edited = false, told = false, password;
const listeners = new Set();

// Changes not saved: form values, or what a module says of its own. pdf.js writes to its
// storage while drawing a form too, so it is the reader's own input that counts.
let formDirty = false, moduleDirty = false, dirty = false, touched = false;
let savedHash = "", revision = 0;
function changed() {
    revision++;
    eventBus.dispatch("annotationschanged", {});
    updateDirty();
}
function updateDirty() {
    const now = formDirty || moduleDirty || edited;
    if (now === dirty) return;
    dirty = now;
    bar.dirty(now);
    host.send("dirty", {on: now});
}
function formChanged() { formDirty = touched = true; changed(); }
for (const type of ["input", "change"]) container.addEventListener(type, (e) => { if (e.target.closest(".annotationLayer")) formChanged(); }, true);
// A form's own reset button.
container.addEventListener("click", (e) => { if (e.target.closest(".annotationLayer .pushButton, .annotationLayer a[data-element-id]:not([data-internal-link] a, [target])")) formChanged(); }, true);
addEventListener("beforeunload", (e) => { if (dirty) { e.preventDefault(); e.returnValue = ""; } });

const find = createFind(view);
const side = createSide(state, {onChange: () => {
    document.querySelector(".bar [data-command='side']")?.setAttribute("aria-expanded", String(root.classList.contains("has-side")));
    commands.changed();
    tellPlace();
}});
const tellPlace = host.placeSender(() => told ? view.place() : null);

const commits = new Set();
const commit = () => { for (const fn of commits) fn(); };
const bytes = () => touched && doc.annotationStorage.size ? doc.saveDocument() : doc.getData();
async function save() {
    if (!doc) return;
    try {
        commit();
        const source = doc, version = revision;
        const hash = doc.annotationStorage.serializable.hash;
        const data = await bytes();
        if (source !== doc) return;
        download(data, safeName(name.toLowerCase().endsWith(".pdf") ? name : `${name}.pdf`), "application/pdf");
        savedHash = hash;
        if (version === revision) formDirty = moduleDirty = edited = false;
        else moduleDirty = true;
        updateDirty();
    } catch (e) {
        console.warn("save", e.message);
        card("error", t("save_failed"), h("div", {class: "buttons"}, h("button", {class: "button primary", text: t("close"), autofocus: true, onclick: () => closeCard()})), {cancel: () => {}});
    }
}

// The commands.
const ready = () => !!doc;
const add = (id, title, iconName, extra) => commands.add({id, title, icon: iconName, in: ["palette"], enabled: ready, ...extra});
const inMenu = ["menu", "palette"];
add("side", "cmd_side", "side", {keys: ["F4"], run: () => side.toggle()});
add("find", "cmd_find", "search", {keys: ["Mod+F"], in: ["bar", "palette"], order: 10, run: () => find.show()});
add("find.next", "find_next", "down", {keys: ["Mod+G", "F3"], run: () => find.next(false)});
add("find.previous", "find_prev", "up", {keys: ["Mod+Shift+G", "Shift+F3"], run: () => find.next(true)});
for (const layout of LAYOUTS) add(`layout.${layout}`, `cmd_layout_${layout}`, layout, {in: inMenu, group: "layout", checked: () => state.layout === layout, run: () => view.setLayout(layout)});
for (const paper of PAPERS) add(`paper.${paper}`, `cmd_paper_${paper}`, `paper_${paper}`, {in: inMenu, group: "paper", checked: () => state.paper === paper, run: () => { view.setPaper(paper); tellPlace(); }});
add("turn.right", "cmd_turn_right", "turnRight", {in: inMenu, group: "turn", keys: ["Mod+Shift+R"], run: () => view.turn(90)});
add("turn.left", "cmd_turn_left", "turnLeft", {in: inMenu, group: "turn", run: () => view.turn(-90)});
add("properties", "cmd_properties", "info", {in: inMenu, group: "file", keys: ["Mod+D"], run: () => properties(view, name)});
add("print", "cmd_print", "print", {in: inMenu, group: "file", keys: ["Mod+P"], run: () => print(view)});
add("save", "cmd_save", "save", {in: inMenu, group: "file", keys: ["Mod+S"], run: save});
add("engine", "cmd_engine", "engine", {in: inMenu, group: "file", enabled: () => true, run: () => host.send("engine")});
add("zoom.in", "cmd_zoom_in", "plus", {keys: ["Mod+Plus"], run: () => view.zoomStep(1)});
add("zoom.out", "cmd_zoom_out", "minus", {keys: ["Mod+Minus"], run: () => view.zoomStep(-1)});
add("zoom.auto", "cmd_zoom_auto", "search", {keys: ["Mod+0"], checked: () => state.zoom === "auto", run: () => view.setZoom("auto")});
add("zoom.width", "cmd_zoom_width", "width", {checked: () => state.zoom === "page-width", run: () => view.setZoom("page-width")});
add("zoom.fit", "cmd_zoom_fit", "fit", {checked: () => state.zoom === "page-fit", run: () => view.setZoom("page-fit")});
const PERCENTS = [50, 75, 100, 125, 150, 200, 400];
for (const percent of PERCENTS) add(`zoom.${percent}`, "cmd_zoom_percent", "search", {n: percent, checked: () => state.zoom === percent / 100, run: () => view.setZoom(percent / 100)});
// Arrows and Page keys turn pages only where scrolling cannot: one page at a time.
const single = (e) => state.layout === "single" && !!e.target.closest?.(".pages");
const sideways = (e) => single(e) && container.scrollWidth <= container.clientWidth + 1 && !container.querySelector(".selectedEditor");
add("page.prev", "cmd_page_prev", "up", {keys: ["ArrowLeft"], when: sideways, run: () => view.step(-1)});
add("page.next", "cmd_page_next", "down", {keys: ["ArrowRight"], when: sideways, run: () => view.step(1)});
add("page.first", "cmd_page_first", "first", {keys: ["Mod+Home", "Home"], run: () => view.goTo(1)});
add("page.last", "cmd_page_last", "last", {keys: ["Mod+End", "End"], run: () => view.goTo(viewer.pagesCount)});
add("page.back", "cmd_page_back", "left", {keys: ["B"], enabled: () => !!view.cameFrom(), run: () => { view.back(); container.focus({preventScroll: true}); }});
add("page.go", "cmd_page_go", "command", {keys: ["Mod+Alt+G"], run: () => setTimeout(() => bar.focusPage())});
for (const panel of ["pages", "outline", "comments", "attachments", "layers"]) add(`panel.${panel}`, `cmd_panel_${panel}`, panel, {enabled: () => side.has(panel), run: () => side.show(panel)});
add("palette", "cmd_palette", "command", {keys: ["Mod+K"], in: inMenu, group: "commands", enabled: () => true, run: () => openPalette()});

const ids = (group) => commands.list("menu").filter((c) => c.group === group).map((c) => c.id);
const menuGroups = () => {
    const known = ["layout", "paper", "turn", "file", "commands"];
    const others = [...new Set(commands.list("menu").map((c) => c.group))].filter((g) => !known.includes(g));
    return [...known.slice(0, 3), ...others, ...known.slice(3)].map((g) => ({
        title: g === "layout" ? t("menu_layout") : g === "paper" ? t("menu_paper") : undefined,
        ids: ids(g).filter((id) => id !== "engine" || host.hasHost()),
    })).filter((g) => g.ids.length);
};
const zoomGroups = () => [{ids: ["zoom.auto", "zoom.width", "zoom.fit"]}, {ids: PERCENTS.map((p) => `zoom.${p}`)}];

const bar = createBar(view, state, {name, menuGroups, zoomGroups, busy: () => find.isOpen() || cardOpen()});

// After a link inside the document: the way back, until it is taken or closed.
const backText = h("span", {text: t("cmd_page_back")});
const back = h("div", {class: "back glass", hidden: true},
    h("button", {class: "back-go", title: "B", onclick: () => commands.run("page.back")}, icon("left"), backText),
    h("button", {class: "tool small", title: t("close"), "aria-label": t("close"), onclick: () => { view.forgetTrail(); container.focus({preventScroll: true}); }}, icon("close")));
document.body.append(back);
eventBus.on("uitrail", () => {
    const page = view.cameFrom();
    back.hidden = !page;
    if (page) backText.textContent = t("back_to_page", viewer.getPageView(page - 1)?.pageLabel ?? page);
    commands.changed();
});

const comments = commentsPanel(view);
for (const panel of [pagesPanel(view), outlinePanel(view), comments, attachmentsPanel(), layersPanel(view)]) side.add(panel);

export const api = {
    commands, view, state, side, t, h, icon, card, closeCard, save, commit, bytes, name,
    password: () => password,
    onCommit: (fn) => commits.add(fn),
    doc: () => doc,
    onDocument: (fn) => { listeners.add(fn); if (doc) fn(doc); },
    // Compare the actual storage on undo/redo. History indices can be reused,
    // merged or evicted, and an empty history needn't mean the original file.
    setDirty(on) {
        touched = true;
        moduleDirty = true;
        if (!on) {
            // Never throw through pdf.js's locked undo/redo callback.
            try { moduleDirty = doc.annotationStorage.serializable.hash !== savedHash; }
            catch (e) { console.warn("annotation storage", e.message); }
        }
        changed();
    },
    async replaceDocument(bytes) {
        const at = view.place();
        const next = pdfjs.getDocument({...documentOptions(), data: bytes, password});
        const opened = await next.promise;
        const old = loading;
        loading = next;
        edited = true;
        savedHash = "";
        formDirty = moduleDirty = touched = false;
        await show(opened, at);
        updateDirty();
        old?.destroy();
    },
    // For the tests: what the interface asked words for and had none.
    missingTexts: () => [...missing],
};
for (const file of FEATURES) (await import(file)).install(api);

// Keys, wheel and messages.
addEventListener("keydown", (e) => {
    if (cardOpen() || popupOpen() || arranging()) {
        // The engine's own find, print and save stay away while a card or the grid of pages is up.
        if ((e.ctrlKey || e.metaKey) && /^[fpsgk0=+-]$/i.test(e.key)) e.preventDefault();
        return;
    }
    if (e.key === "Escape" && find.isOpen()) { e.preventDefault(); find.close(); return; }
    keydown(e);
});
addEventListener("wheel", (e) => {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    if (cardOpen() || !container.contains(e.target)) return;
    const delta = e.deltaMode === 1 ? e.deltaY * 30 : e.deltaY;
    view.zoomBy(Math.exp(-Math.max(-60, Math.min(60, delta)) / 300), [e.clientX, e.clientY]);
}, {passive: false});

// One page at a time: scrolling past an end turns the page.
let pushed = 0, turned = 0;
container.addEventListener("wheel", (e) => {
    if (state.layout !== "single" || e.ctrlKey || !doc) return;
    const atEnd = e.deltaY > 0 ? container.scrollTop + container.clientHeight >= container.scrollHeight - 2 : container.scrollTop <= 1;
    if (!atEnd || performance.now() - turned < 350) { pushed = 0; return; }
    pushed += e.deltaY;
    if (Math.abs(pushed) < 80) return;
    const by = Math.sign(pushed), before = viewer.currentPageNumber;
    pushed = 0;
    turned = performance.now();
    view.step(by);
    if (by < 0 && viewer.currentPageNumber !== before) container.scrollTop = container.scrollHeight;
}, {passive: true});

container.addEventListener("scroll", () => tellPlace(), {passive: true});
for (const event of ["pagechanging", "uizoom", "uilayout", "uipaper"]) eventBus.on(event, () => { tellPlace(); commands.changed(); });

// While pages are arranged, the document under the grid is left alone.
const arranging = () => root.classList.contains("arranging");
host.listen({
    find: (m) => { if (doc && !cardOpen() && !arranging()) find.show(m.query); },
    print: () => { if (!arranging()) commands.run("print"); },
    save: () => { if (!arranging()) commands.run("save"); },
    zoom: (m) => commands.run(m.by > 0 ? "zoom.in" : m.by < 0 ? "zoom.out" : "zoom.auto"),
    theme: (m) => setTheme(m.theme, m.accent),
});

// Opening.
async function show(next, place) {
    doc = next;
    told = false;
    find.close();
    await view.setDocument(next);
    if (next !== doc) return;
    view.setLayout(state.layout);
    view.applyZoom();
    view.goTo(place?.page || 1, Number.isFinite(place?.top) ? Math.max(-1, Math.min(1, place.top)) : 0);
    side.setDocument(next);
    for (const fn of listeners) fn(next);
    commands.changed();
    told = true;
    next.getPageLabels().then((labels) => { if (next !== doc || !labels) return;
        // Labels that only count the pages are no labels.
        if (labels.every((label, i) => label === String(i + 1))) return;
        viewer.setPageLabels(labels);
        eventBus.dispatch("pagelabels", {});
    });
}

// Ours could not open it: the engine's viewer is asked to.
function fail(message) {
    host.send("engine");
    errorCard(message, [
        [t("try_again"), () => location.reload(), !host.hasHost()],
        ...(host.hasHost() ? [[t("cmd_engine"), () => host.send("engine"), true]] : []),
    ]);
}

async function open() {
    const progress = progressCard(t("opening"));
    progress(null);
    let cancelled = false;
    try {
        await startWorker();
        loading = pdfjs.getDocument({...documentOptions(), url: setup.file});
        loading.onProgress = ({loaded, total}) => {
            if (!cardOpen() || !total) return;
            progress(Math.min(1, loaded / total));
        };
        loading.onPassword = (give, reason) => {
            passwordCard(reason === pdfjs.PasswordResponses.INCORRECT_PASSWORD, {
                enter: (given) => { password = given; progressCard(t("opening"))(null); give(given); },
                cancel: () => {
                    cancelled = true;
                    loading.destroy();
                    errorCard(t("password_cancelled"), [
                        ...(host.hasHost() ? [[t("cmd_engine"), () => host.send("engine")]] : []),
                        [t("try_again"), () => location.reload(), true],
                    ]);
                },
            });
        };
        const next = await loading.promise;
        // A form made only of XFA shows as an empty notice here: the engine's viewer does better.
        if (next.isPureXfa) return fail(t("error_xfa"));
        eventBus.on("pagerendered", () => {
            closeCard(false);
            container.focus({preventScroll: true});
            host.send("ready", {pages: next.numPages});
            root.classList.add("ready");
        }, {once: true});
        await show(next, was);
    } catch (e) {
        if (cancelled) return;
        console.warn("open", e.name, e.message);
        fail(t(e.name === "InvalidPDFException" ? "error_invalid" : e.name === "ResponseException" ? "error_fetch" : "error_open"));
    }
}
open();
