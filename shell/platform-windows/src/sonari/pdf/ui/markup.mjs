// Mark up: pdf.js's own editors, so that what is made is saved into the PDF, with a rail of
// tools of ours. A note of its own (a sticky note) is left out: pdf.js has no editor for one.
import {pdfjs} from "./lib.mjs";
import {h, t} from "./dom.mjs";
import {icon} from "./icons.mjs";
import {card, closeCard, cardOpen} from "./cards.mjs";
import {popupOpen} from "./popup.mjs";

const {AnnotationEditorType: MODE, AnnotationEditorParamsType: PARAM} = pdfjs;
// "Select" is the picture editor's mode: there, a click on the page makes nothing.
const TOOLS = {select: MODE.STAMP, highlight: MODE.HIGHLIGHT, draw: MODE.INK, text: MODE.FREETEXT, signature: MODE.SIGNATURE, picture: MODE.STAMP};
const MARKERS = [["yellow", "#fff066"], ["green", "#53ffbc"], ["blue", "#80ebff"], ["pink", "#ffcbe6"], ["red", "#ff4f5f"]];
const PENS = [["black", "#111111"], ["red", "#d93025"], ["blue", "#1a73e8"], ["green", "#188038"], ["teal", "#0f8f9c"], ["white", "#ffffff"]];
// What each tool can be told, and pdf.js's name for it.
const OPTIONS = {
    highlight: {color: [PARAM.HIGHLIGHT_COLOR, MARKERS], width: [PARAM.HIGHLIGHT_THICKNESS, "edit_thickness", 8, 24, 1]},
    draw: {color: [PARAM.INK_COLOR, PENS], width: [PARAM.INK_THICKNESS, "edit_width", 1, 20, 1], opacity: [PARAM.INK_OPACITY, "edit_opacity", 0.1, 1, 0.05]},
    text: {color: [PARAM.FREETEXT_COLOR, PENS], width: [PARAM.FREETEXT_SIZE, "edit_size", 6, 72, 1]},
};
const DEFAULTS = {highlight: {color: "#fff066", width: 12}, draw: {color: "#d93025", width: 3, opacity: 1}, text: {color: "#111111", width: 14}};

export function install(api) {
    const {commands, view} = api;
    const {viewer, eventBus, container} = view;
    const root = document.documentElement;
    const settings = structuredClone(DEFAULTS);
    let ui = null, tool = null, selected = false;

    const allowed = () => !!api.doc() && viewer.annotationEditorMode !== MODE.DISABLE;

    const rail = h("div", {class: "rail glass", role: "toolbar", "aria-orientation": "vertical", "aria-label": t("markup"), hidden: true});
    const options = h("div", {class: "tool-options glass", role: "group", hidden: true});
    const button = (name, iconName, label, run, extra = {}) => h("button", {class: "tool", "data-tool": name, title: label, "aria-label": label, onclick: run, ...extra}, icon(iconName));
    const tools = Object.keys(TOOLS).map((name) => button(name, name, t(`edit_tool_${name}`), () => choose(name), {"aria-pressed": "false"}));
    const undo = button("undo", "undo", t("undo"), () => act("undo"), {disabled: true});
    const redo = button("redo", "redo", t("redo"), () => act("redo"), {disabled: true});
    rail.append(...tools, h("hr"), undo, redo, h("hr"), button("close", "close", t("edit_done"), () => choose(null)));
    // The text one has selected stays selected, so that "highlight" can take it.
    for (const el of [rail, options]) el.addEventListener("mousedown", (e) => { if (!e.target.closest("input")) e.preventDefault(); });
    rail.addEventListener("keydown", (e) => {
        const list = [...rail.querySelectorAll("button:not(:disabled)")], i = list.indexOf(document.activeElement);
        const to = {ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: list.length - 1}[e.key];
        if (to === undefined) return;
        e.preventDefault();
        e.stopPropagation();
        list.at(to % list.length).focus();
    });
    container.after(rail, options);

    function send(type, value) { eventBus.dispatch("switchannotationeditorparams", {source: api, type, value}); }
    function apply() {
        const wanted = OPTIONS[tool];
        if (!wanted || selected) return;
        for (const [name, [type]] of Object.entries(wanted)) send(type, settings[tool][name]);
    }
    function showOptions() {
        const wanted = OPTIONS[tool];
        options.hidden = !wanted;
        if (!wanted) return options.replaceChildren();
        const now = settings[tool], mine = tool;
        options.setAttribute("aria-label", t(`edit_tool_${tool}`));
        const [colorType, colors] = wanted.color;
        const swatches = h("div", {class: "swatches", role: "radiogroup", "aria-label": t("edit_color")}, colors.map(([name, value]) => {
            const el = h("button", {class: "swatch", role: "radio", "data-color": value, title: t(`color_${name}`), "aria-label": t(`color_${name}`), "aria-checked": String(now.color === value), tabindex: now.color === value ? "0" : "-1", onclick: () => {
                now.color = value;
                for (const other of swatches.children) { other.setAttribute("aria-checked", String(other === el)); other.tabIndex = other === el ? 0 : -1; }
                send(colorType, value);
            }});
            el.style.setProperty("--swatch", value);
            return el;
        }));
        swatches.addEventListener("keydown", (e) => {
            const by = {ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1}[e.key];
            if (!by) return;
            e.preventDefault();
            e.stopPropagation();
            const list = [...swatches.children], next = list.at((list.indexOf(document.activeElement) + by) % list.length);
            next.focus();
            next.click();
        });
        const sliders = ["width", "opacity"].filter((key) => wanted[key]).map((key) => {
            const [type, label, min, max, step] = wanted[key];
            const out = h("output", {});
            const say = () => { out.textContent = key === "opacity" ? `${Math.round(now[key] * 100)}%` : String(now[key]); };
            const input = h("input", {type: "range", min, max, step, "data-option": key, "aria-label": t(label)});
            input.value = now[key];
            input.addEventListener("input", () => { if (mine !== tool) return; now[key] = Number(input.value); say(); send(type, now[key]); });
            say();
            return h("label", {class: "slide"}, h("span", {text: t(label)}), out, input);
        });
        options.replaceChildren(swatches, ...sliders);
        const at = rail.querySelector(`[data-tool="${tool}"]`).offsetTop + rail.offsetTop;
        options.style.top = `${Math.max(62, Math.min(at, innerHeight - options.offsetHeight - 8))}px`;
    }

    // pdf.js changes its mode in its own time.
    async function toMode(mode) {
        if (viewer.annotationEditorMode === mode) return;
        const done = new Promise((resolve) => eventBus.on("annotationeditormodechanged", resolve, {once: true}));
        viewer.annotationEditorMode = {mode};
        await done;
    }

    function show(name) {
        tool = name;
        rail.hidden = !name;
        root.classList.toggle("marking", !!name);
        for (const b of tools) b.setAttribute("aria-pressed", String(b.dataset.tool === name));
        document.querySelector(".bar [data-command='markup']")?.setAttribute("aria-pressed", String(!!name));
        showOptions();
    }

    async function choose(name) {
        if (!allowed()) return;
        if (name === "signature") return sign();
        // The chosen tool again puts its colours away, or brings them back.
        if (name && name === tool && OPTIONS[name]) return void (options.hidden = !options.hidden);
        const had = name === "highlight" && !document.getSelection().isCollapsed;
        show(name);
        await toMode(name ? TOOLS[name] : MODE.NONE);
        if (tool !== name || !name) return;
        apply();
        if (had) eventBus.dispatch("editingaction", {source: api, name: "highlightSelection"});
        if (name === "picture") await create();
    }

    // A new editor in the middle of the page one is on.
    async function create(value) {
        const page = viewer.currentPageNumber;
        await ui.waitForEditorsRendered(page);
        send(PARAM.CREATE, value);
    }

    function act(name) {
        if (!ui) return;
        ui[name]();
    }

    // Drawn here, placed on the page, and kept nowhere else.
    function sign() {
        const lines = [];
        const pad = h("canvas", {class: "sign-pad", width: 672, height: 300, role: "img", "aria-label": t("edit_signature_here")});
        const g = pad.getContext("2d");
        const pen = () => { g.lineWidth = 4; g.lineCap = g.lineJoin = "round"; g.strokeStyle = "#111"; };
        const at = (e) => {
            const box = pad.getBoundingClientRect();
            return [(e.clientX - box.left) * pad.width / box.width, (e.clientY - box.top) * pad.height / box.height];
        };
        let line = null;
        pad.addEventListener("pointerdown", (e) => {
            if (e.button !== 0) return;
            pad.setPointerCapture(e.pointerId);
            line = at(e);
            lines.push(line);
            add.disabled = false;
        });
        pad.addEventListener("pointermove", (e) => {
            if (!line) return;
            const [x, y] = at(e);
            pen();
            g.beginPath();
            g.moveTo(line.at(-2), line.at(-1));
            g.lineTo(x, y);
            g.stroke();
            line.push(x, y);
        });
        for (const type of ["pointerup", "pointercancel"]) pad.addEventListener(type, () => { line = null; });
        const add = h("button", {class: "button primary", text: t("edit_add"), disabled: true, "data-sign": "add", onclick: () => place()});
        const body = h("div", {}, h("p", {class: "note", text: t("edit_signature_here")}), pad, h("div", {class: "buttons"},
            h("button", {class: "button", text: t("edit_clear"), "data-sign": "clear", onclick: () => { lines.length = 0; g.clearRect(0, 0, pad.width, pad.height); add.disabled = true; }}),
            h("button", {class: "button", text: t("cancel"), onclick: () => closeCard()}), add));
        async function place() {
            // A dot alone is two equal points.
            const curves = lines.map((points) => ({points: points.length > 2 ? points : [...points, ...points]}));
            closeCard();
            show("signature");
            await toMode(MODE.SIGNATURE);
            if (tool !== "signature") return;
            const data = {lines: {curves, thickness: 2, width: pad.width, height: pad.height}, mustSmooth: false, areContours: false, description: "", heightInPage: 60};
            await create({signatureData: data});
            // Placed: now it is moved and sized.
            await choose("select");
        }
        card("signature", t("edit_tool_signature"), body, {cancel: () => {}});
    }

    commands.add({id: "markup", title: "markup", icon: "markup", keys: ["M"], in: ["bar", "menu", "palette"], group: "edit", order: 20, enabled: allowed, pressed: () => !!tool, run: () => choose(tool ? null : "select")});
    commands.add({id: "markup.close", title: "edit_done", icon: "close", in: [], enabled: () => !!tool, run: () => choose(null)});

    // Keyboard shortcuts call pdf.js's prototype directly. Hook the commands themselves:
    // post runs after either undo or redo, including when pdf.js merges commands.
    eventBus.on("annotationeditoruimanager", ({uiManager}) => {
        ui = uiManager;
        const addCommands = ui.addCommands.bind(ui);
        const clean = ui.cleanUndoStack.bind(ui);
        // Until the drawing is committed its strokes aren't in annotation storage.
        let strokes = 0;
        ui.cleanUndoStack = (type) => {
            clean(type);
            if (type === PARAM.DRAW_STEP) strokes = 0;
        };
        ui.addCommands = (command) => {
            const {cmd, undo, post, type} = command;
            const step = type === PARAM.DRAW_STEP;
            if (step) strokes++;
            addCommands({
                ...command,
                ...(step && {
                    cmd() { cmd(); strokes++; },
                    undo() { undo(); strokes--; },
                }),
                post() {
                    post?.();
                    if (ui === uiManager) api.setDirty(strokes !== 0);
                },
            });
            if (ui === uiManager) api.setDirty(true);
        };
    });
    eventBus.on("editingstateschanged", ({details}) => {
        const was = selected;
        selected = !!details.hasSelectedEditor;
        undo.disabled = !details.hasSomethingToUndo;
        redo.disabled = !details.hasSomethingToRedo;
        if (was && !selected) apply();
    });
    api.onDocument(() => {
        selected = false;
        undo.disabled = redo.disabled = true;
        show(null);
    });
    api.onCommit(() => ui?.endCurrentEditing());

    addEventListener("keydown", (e) => {
        if (!tool || cardOpen() || popupOpen() || root.classList.contains("arranging")) return;
        const typing = e.target.closest?.("input:not([type=range]), textarea, [contenteditable=true]");
        // Escape first ends typing or a selection (pdf.js), then leaves the tool.
        if (e.key !== "Escape" || typing || selected || root.querySelector(".find:not([hidden])")) return;
        e.preventDefault();
        choose(tool === "select" ? null : "select").then(() => container.focus({preventScroll: true}));
    }, true);
}
