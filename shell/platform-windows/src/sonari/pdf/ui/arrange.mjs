// Arrange pages: a grid over the view to choose, drag, turn, delete, take out and add pages.
// Nothing changes until "Done"; then pdf.js's own page merging makes the new file.
import {pdfjs, documentOptions} from "./lib.mjs";
import {h, t, download, safeName} from "./dom.mjs";
import {icon} from "./icons.mjs";
import {card, closeCard, progressCard, passwordCard} from "./cards.mjs";

// The box a thumbnail fits in, and how many pictures are kept.
const BOX = [140, 164], KEEP = 90;

// A one page PDF of nothing: something to ask pdf.js to merge from, so that the document on
// screen and what is kept of its marks are left alone.
function emptyPdf() {
    const objects = ["<</Type/Catalog/Pages 2 0 R>>", "<</Type/Pages/Kids[3 0 R]/Count 1>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 10 10]>>"];
    let text = "%PDF-1.7\n";
    const at = objects.map((body, i) => { const start = text.length; text += `${i + 1} 0 obj\n${body}\nendobj\n`; return start; });
    const xref = text.length;
    text += `xref\n0 4\n0000000000 65535 f \n${at.map((n) => `${String(n).padStart(10, "0")} 00000 n \n`).join("")}trailer\n<</Size 4/Root 1 0 R>>\nstartxref\n${xref}\n%%EOF\n`;
    return new TextEncoder().encode(text);
}
let helper = null;
const merger = () => (helper ||= pdfjs.getDocument({...documentOptions(), data: emptyPdf()}).promise);

export function install(api) {
    const {commands, view} = api;
    const root = document.documentElement;
    // The grid that is open, and whether one is on its way.
    let open = null, busy = false;

    async function start() {
        const doc = api.doc();
        if (!doc || busy) return;
        busy = true;
        commands.run("markup.close");
        api.commit();
        try {
            open = await panel(doc);
        } catch (e) {
            busy = false;
            console.warn("arrange", e.message);
        }
    }

    async function panel(doc) {
        // Where pages come from: the file on screen, and each file added.
        const main = {doc, pages: [], password: api.password(), main: true};
        const sizeOf = async (source, index) => {
            const page = await source.doc.getPage(index + 1);
            const box = page.getViewport({scale: 1});
            return {width: box.width, height: box.height, rotate: page.rotate};
        };
        let serial = 0;
        // An item is a page as it will be: from where, which, turned by how much. Items are
        // never changed, so the history can share them.
        const itemsOf = async (source) => {
            const sizes = await Promise.all(Array.from({length: source.doc.numPages}, (_, i) => sizeOf(source, i)));
            return sizes.map((size, index) => ({key: ++serial, source, index, turn: 0, size}));
        };
        const original = await itemsOf(main);
        let items = original, past = [], future = [], chosen = new Set(), anchor = null, focused = original[0].key;
        const tiles = new Map(), drawn = new Map(), wanted = new Set();
        let drawing = false, closed = false, dragging = false;

        const tool = (name, iconName, label, run) => h("button", {class: "tool", "data-arrange": name, title: t(label), "aria-label": t(label), onclick: run}, icon(iconName));
        const buttons = {
            left: tool("left", "turnLeft", "cmd_turn_left", () => turn(-90)),
            right: tool("right", "turnRight", "cmd_turn_right", () => turn(90)),
            delete: tool("delete", "trash", "arrange_delete", () => remove()),
            extract: tool("extract", "extract", "arrange_extract", () => extract()),
            blank: tool("blank", "blank", "arrange_blank", () => insertBlank()),
            add: tool("add", "addfile", "arrange_add", () => picker.click()),
            undo: tool("undo", "undo", "undo", () => undo()),
            redo: tool("redo", "redo", "redo", () => redo()),
        };
        const picker = h("input", {type: "file", accept: "application/pdf,.pdf", multiple: true, hidden: true, "data-arrange": "file"});
        const count = h("span", {class: "arrange-count", role: "status"});
        const grid = h("div", {class: "grid", role: "listbox", "aria-multiselectable": "true", "aria-label": t("arrange_grid")});
        const cancel = h("button", {class: "button", "data-arrange": "cancel", text: t("cancel"), onclick: () => close()});
        const done = h("button", {class: "button primary", "data-arrange": "done", text: t("arrange_done"), onclick: () => finish()});
        const el = h("div", {class: "arrange", tabindex: "-1", role: "dialog", "aria-modal": "true", "aria-label": t("arrange")},
            h("div", {class: "arrange-bar glass", role: "toolbar", "aria-label": t("arrange")}, h("h2", {text: t("arrange")}), count,
                h("div", {class: "arrange-tools"}, buttons.left, buttons.right, buttons.delete, buttons.extract, h("hr"), buttons.blank, buttons.add, h("hr"), buttons.undo, buttons.redo),
                h("div", {class: "arrange-end"}, cancel, done)),
            grid, picker);
        const behind = [...document.body.children].filter((x) => !x.inert);
        for (const x of behind) x.inert = true;
        document.body.append(el);
        root.classList.add("arranging");

        const at = (key) => items.findIndex((i) => i.key === key);
        const picked = () => items.filter((i) => chosen.has(i.key));
        const turned = (item) => (item.size.rotate + item.turn) % 360;
        // The page's size as it will be shown, in points.
        const shape = (item) => item.turn % 180 ? [item.size.height, item.size.width] : [item.size.width, item.size.height];

        function tile(item) {
            let tile = tiles.get(item.key);
            if (!tile) {
                const paper = h("span", {class: "tile-paper"});
                const el = h("div", {class: "tile" + (item.source.main ? "" : " added"), role: "option", tabindex: "-1", draggable: "true", "data-key": item.key}, h("span", {class: "tile-room"}, paper), h("span", {class: "tile-number", "aria-hidden": "true"}));
                tile = {el, paper, turn: null};
                tiles.set(item.key, tile);
                watcher.observe(el);
            }
            const [width, height] = shape(item), scale = Math.min(BOX[0] / width, BOX[1] / height);
            tile.paper.style.width = `${Math.round(width * scale)}px`;
            tile.paper.style.height = `${Math.round(height * scale)}px`;
            if (tile.turn !== null && tile.turn !== item.turn) {
                forget(item.key);
                watcher.unobserve(tile.el);
                watcher.observe(tile.el);
            }
            tile.turn = item.turn;
            return tile;
        }

        function render() {
            const elements = items.map((item, n) => {
                const {el} = tile(item);
                const name = item.blank ? `${t("page_n", n + 1)}, ${t("arrange_blank_page")}` : item.source.main ? t("page_n", n + 1) : `${t("page_n", n + 1)}, ${t("arrange_from", item.source.name)}`;
                el.setAttribute("aria-label", name);
                el.title = item.source.main || item.blank ? "" : t("arrange_from", item.source.name);
                el.setAttribute("aria-selected", String(chosen.has(item.key)));
                el.tabIndex = item.key === focused ? 0 : -1;
                el.lastChild.textContent = n + 1;
                return el;
            });
            // Only what moved is touched, so that focus and scrolling stay.
            elements.forEach((element, n) => { if (grid.children[n] !== element) grid.insertBefore(element, grid.children[n] || null); });
            while (grid.children.length > elements.length) grid.lastChild.remove();
            count.textContent = chosen.size ? t("arrange_chosen", chosen.size) : t("arrange_count", items.length);
            const some = chosen.size > 0;
            buttons.left.disabled = buttons.right.disabled = buttons.extract.disabled = !some;
            // All the pages are never taken away.
            buttons.delete.disabled = !some || chosen.size >= items.length;
            buttons.undo.disabled = !past.length;
            buttons.redo.disabled = !future.length;
        }

        const focus = (key) => {
            focused = key;
            render();
            const el = tiles.get(key)?.el;
            el?.focus({preventScroll: true});
            el?.scrollIntoView({block: "nearest"});
        };

        function change(next, choose = chosen, to = focused) {
            past.push({items, chosen});
            future = [];
            items = next;
            chosen = choose;
            const had = el.contains(document.activeElement);
            focused = at(to) >= 0 ? to : items[0].key;
            if (had && document.activeElement.closest(".tile")) focus(focused);
            else {
                render();
                if (!el.contains(document.activeElement) || document.activeElement.disabled) focus(focused);
            }
        }
        function step(from, to) {
            if (!from.length) return;
            to.push({items, chosen});
            ({items, chosen} = from.pop());
            if (at(focused) < 0) focused = items[0].key;
            render();
            if (!el.contains(document.activeElement) || document.activeElement.disabled || document.activeElement === document.body) focus(focused);
        }
        const undo = () => step(past, future);
        const redo = () => step(future, past);

        function turn(by) {
            if (!chosen.size) return;
            change(items.map((i) => chosen.has(i.key) ? {...i, turn: (i.turn + by + 360) % 360} : i));
        }
        function remove() {
            if (!chosen.size || chosen.size >= items.length) return;
            const first = items.findIndex((i) => chosen.has(i.key));
            const next = items.filter((i) => !chosen.has(i.key));
            change(next, new Set(), next[Math.min(first, next.length - 1)].key);
        }
        // `before` is the place in the list as it is now.
        function move(before) {
            const moving = picked();
            const rest = items.filter((i) => !chosen.has(i.key));
            const to = items.slice(0, before).filter((i) => !chosen.has(i.key)).length;
            const next = [...rest.slice(0, to), ...moving, ...rest.slice(to)];
            if (next.some((item, n) => item !== items[n])) change(next);
        }
        // New pages go after the last chosen one, or at the end.
        const insertAt = () => chosen.size ? Math.max(...picked().map((i) => at(i.key))) + 1 : items.length;
        function insert(more) {
            const to = insertAt();
            change([...items.slice(0, to), ...more, ...items.slice(to)], new Set(more.map((i) => i.key)), more[0].key);
            focus(more[0].key);
        }
        function insertBlank() {
            // pdf.js makes such a page in the size most pages have.
            const sizes = new Map();
            for (const item of items.filter((i) => !i.blank)) {
                const [width, height] = shape(item), name = `${width}x${height}`;
                sizes.set(name, {width, height, count: (sizes.get(name)?.count || 0) + 1});
            }
            const {width, height} = [...sizes.values()].sort((a, b) => b.count - a.count || b.width * b.height - a.width * a.height)[0] || {width: 612, height: 792};
            insert([{key: ++serial, blank: true, source: main, index: -1, turn: 0, size: {width, height, rotate: 0}}]);
        }

        async function addFiles(files) {
            const more = [];
            for (const file of files) {
                try {
                    const source = {name: file.name, bytes: new Uint8Array(await file.arrayBuffer())};
                    const loading = pdfjs.getDocument({...documentOptions(), data: source.bytes.slice()});
                    let given = false;
                    loading.onPassword = (give, reason) => passwordCard(reason === pdfjs.PasswordResponses.INCORRECT_PASSWORD, {
                        enter: (password) => { source.password = password; give(password); },
                        cancel: () => { given = true; loading.destroy(); },
                    });
                    try {
                        source.doc = await loading.promise;
                    } catch (e) {
                        if (given) continue;
                        throw e;
                    }
                    if (closed) return source.doc.loadingTask.destroy();
                    added.push(source);
                    more.push(...await itemsOf(source));
                } catch (e) {
                    console.warn("add", e.message);
                    notice(t("arrange_add_failed"));
                }
            }
            if (!more.length || closed) return;
            insert(more);
            if (api.password() !== undefined) notice(t("arrange_protection"));
        }
        const added = [];
        picker.addEventListener("change", () => { const files = [...picker.files]; picker.value = ""; addFiles(files); });

        const notice = (text) => card("notice", t("arrange"), h("div", {}, h("p", {class: "note", text}),
            h("div", {class: "buttons"}, h("button", {class: "button primary", text: t("close"), autofocus: true, onclick: () => closeCard()}))), {cancel: () => {}});

        // The new file: every source's pages with the places they go to.
        async function build(list) {
            const lists = new Map(), blanks = [], turns = [];
            list.forEach((item, to) => {
                turns[to] = item.turn;
                if (item.blank) return blanks.push(to);
                if (!lists.has(item.source)) lists.set(item.source, []);
                lists.get(item.source).push([item.index, to]);
            });
            const pages = [];
            for (const [source, found] of lists) {
                // pdf.js takes a source's pages in their own order, each with where it goes.
                found.sort((a, b) => a[0] - b[0]);
                pages.push({document: source.main ? await api.bytes() : source.bytes, password: source.password, includePages: found.map((p) => p[0]), pageIndices: found.map((p) => p[1])});
            }
            for (const to of blanks) pages.push({image: await createImageBitmap(new ImageData(new Uint8ClampedArray([255, 255, 255, 255]), 1, 1)), pageIndices: [to]});
            pages[0].turns = turns;
            const out = await (await merger()).extractPages(pages);
            if (!out) throw new Error("nothing came back");
            return out;
        }
        async function make(list, then) {
            progressCard(t("arrange_working"))(null);
            try {
                const out = await build(list);
                closeCard();
                await then(out);
            } catch (e) {
                console.warn("arrange", e.message);
                closeCard();
                notice(t("arrange_failed"));
            }
        }
        function extract() {
            if (!chosen.size) return;
            const name = api.name.replace(/\.pdf$/i, "");
            make(picked(), (out) => download(out, safeName(t("arrange_pages_name", name)), "application/pdf"));
        }
        const changed = () => items.length !== original.length || items.some((item, n) => item.key !== original[n].key || item.turn !== 0);
        function finish() {
            if (!changed()) return close();
            make(items, async (out) => {
                close();
                await api.replaceDocument(out);
                api.setDirty(true);
                view.container.focus({preventScroll: true});
            });
        }

        function close() {
            if (closed) return;
            closed = true;
            open = null;
            busy = false;
            watcher.disconnect();
            for (const key of [...drawn.keys()]) forget(key);
            el.remove();
            for (const x of behind) x.inert = false;
            root.classList.remove("arranging");
            for (const source of added) source.doc.loadingTask.destroy();
            (document.querySelector(".bar [data-command='arrange']") || view.container).focus();
        }
        function leave() {
            if (!changed()) return close();
            card("leave", t("arrange_drop_title"), h("div", {class: "buttons"},
                h("button", {class: "button", text: t("arrange_drop"), "data-arrange": "drop", onclick: () => { closeCard(); close(); }}),
                h("button", {class: "button primary", text: t("arrange_keep"), autofocus: true, onclick: () => closeCard()})), {cancel: () => {}});
        }

        // Pictures, only of the tiles near the view.
        function forget(key) {
            const canvas = drawn.get(key);
            if (!canvas) return;
            canvas.width = 0;
            canvas.remove();
            drawn.delete(key);
        }
        async function draw() {
            if (drawing) return;
            drawing = true;
            while (wanted.size && !closed) {
                const key = wanted.values().next().value;
                wanted.delete(key);
                const item = items.find((i) => i.key === key);
                if (!item || item.blank || drawn.has(key)) continue;
                try {
                    const source = item.source.doc, page = await source.getPage(item.index + 1);
                    const rotation = turned(item);
                    const size = page.getViewport({scale: 1, rotation});
                    const viewport = page.getViewport({scale: Math.min(BOX[0] / size.width, BOX[1] / size.height) * Math.min(2, devicePixelRatio), rotation});
                    const canvas = h("canvas", {width: Math.ceil(viewport.width), height: Math.ceil(viewport.height)});
                    // The print intent draws the marks and what was filled in.
                    await page.render({canvas, viewport, intent: "print", annotationMode: pdfjs.AnnotationMode.ENABLE_STORAGE, printAnnotationStorage: source.annotationStorage.print}).promise;
                    if (closed) break;
                    // Turned again while it was drawn: asked for again.
                    const now = items.find((i) => i.key === key);
                    if (!now || turned(now) !== rotation) { wanted.add(key); continue; }
                    tiles.get(key).paper.replaceChildren(canvas);
                    drawn.set(key, canvas);
                } catch (e) {
                    if (!closed) console.warn("thumbnail", e.message);
                }
                // Far pictures are dropped, so that a long file does not keep hundreds.
                const near = at(key);
                while (drawn.size > KEEP) {
                    const far = [...drawn.keys()].reduce((a, b) => Math.abs(at(b) - near) > Math.abs(at(a) - near) ? b : a);
                    forget(far);
                    watcher.unobserve(tiles.get(far).el);
                    watcher.observe(tiles.get(far).el);
                }
            }
            drawing = false;
        }
        const watcher = new IntersectionObserver((entries) => {
            for (const entry of entries) {
                const key = Number(entry.target.dataset.key);
                if (entry.isIntersecting) wanted.add(key); else wanted.delete(key);
            }
            draw();
        }, {root: grid, rootMargin: "300px 0px"});

        // Choosing.
        function select(key, {toggle, range}) {
            if (range && at(anchor) >= 0) {
                const [a, b] = [at(anchor), at(key)].sort((x, y) => x - y);
                chosen = new Set([...(toggle ? chosen : []), ...items.slice(a, b + 1).map((i) => i.key)]);
            } else if (toggle) {
                chosen = new Set(chosen);
                if (!chosen.delete(key)) chosen.add(key);
                anchor = key;
            } else {
                chosen = new Set([key]);
                anchor = key;
            }
            focus(key);
        }
        const keyOf = (target) => Number(target.closest?.(".tile")?.dataset.key) || 0;
        grid.addEventListener("click", (e) => {
            const key = keyOf(e.target);
            if (key) return select(key, {toggle: e.ctrlKey || e.metaKey, range: e.shiftKey});
            chosen = new Set();
            render();
        });
        const columns = () => getComputedStyle(grid).gridTemplateColumns.split(" ").length;
        grid.addEventListener("keydown", (e) => {
            const i = at(focused);
            const by = {ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns(), ArrowDown: columns(), Home: -Infinity, End: Infinity}[e.key];
            if (by !== undefined) {
                e.preventDefault();
                const to = items[Math.max(0, Math.min(items.length - 1, i + by))].key;
                if (e.altKey) {
                    // Alt and an arrow carries the chosen pages along.
                    if (!chosen.has(focused)) chosen = new Set([focused]);
                    const places = picked().map((x) => at(x.key));
                    move(by < 0 ? Math.max(0, Math.min(...places) + by) : Math.min(items.length, Math.max(...places) + 1 + by));
                    focus(focused);
                } else if (e.shiftKey) {
                    anchor = at(anchor) >= 0 && chosen.size ? anchor : focused;
                    select(to, {range: true});
                } else focus(to);
            } else if (e.key === " " || e.key === "Enter") {
                e.preventDefault();
                select(focused, {toggle: true});
            }
        });

        // Dragging: the chosen pages go where the line shows.
        let target = null;
        const unmark = () => { grid.querySelector(".drop-before, .drop-after")?.classList.remove("drop-before", "drop-after"); target = null; };
        grid.addEventListener("dragstart", (e) => {
            const key = keyOf(e.target);
            if (!key) return;
            dragging = true;
            if (!chosen.has(key)) select(key, {});
            e.dataTransfer.effectAllowed = "move";
            e.dataTransfer.setData("text/plain", "");
            for (const k of chosen) tiles.get(k).el.classList.add("dragged");
        });
        grid.addEventListener("dragover", (e) => {
            if (!dragging) return;
            e.preventDefault();
            const over = e.target.closest(".tile");
            if (!over) return;
            const box = over.getBoundingClientRect(), after = e.clientX > box.left + box.width / 2;
            unmark();
            over.classList.add(after ? "drop-after" : "drop-before");
            target = at(Number(over.dataset.key)) + (after ? 1 : 0);
        });
        grid.addEventListener("drop", (e) => {
            e.preventDefault();
            if (dragging && target !== null) move(target);
        });
        grid.addEventListener("dragend", () => {
            dragging = false;
            unmark();
            for (const {el} of tiles.values()) el.classList.remove("dragged");
        });
        // A file dropped on the grid is added.
        el.addEventListener("dragover", (e) => { if (e.dataTransfer.types.includes("Files")) e.preventDefault(); });
        el.addEventListener("drop", (e) => {
            if (!e.dataTransfer.files.length) return;
            e.preventDefault();
            addFiles([...e.dataTransfer.files]);
        });

        // The keys are the grid's own while it is open.
        el.addEventListener("keydown", (e) => {
            e.stopPropagation();
            const mod = e.ctrlKey || e.metaKey, key = e.key.toLowerCase();
            if (mod && ["a", "z", "y", "s", "p", "f", "g", "k", "d", "o"].includes(key)) {
                e.preventDefault();
                if (key === "a") { chosen = new Set(items.map((i) => i.key)); render(); }
                if (key === "z") e.shiftKey ? redo() : undo();
                if (key === "y") redo();
            } else if (e.key === "Delete" || e.key === "Backspace") {
                e.preventDefault();
                remove();
            } else if (!mod && key === "r") {
                turn(e.shiftKey ? -90 : 90);
            } else if (e.key === "Escape") {
                e.preventDefault();
                // Focus goes to a page: the button that had it may be off now, and Escape would be lost.
                if (chosen.size) { chosen = new Set(); focus(focused); } else leave();
            }
        });

        render();
        focus(focused);
        // pdf.js's merging leaves layers behind, so what is hidden would show.
        const layers = await doc.getOptionalContentConfig();
        if (!closed && [...layers || []].length) notice(t("arrange_layers"));
        return {changed};
    }

    addEventListener("beforeunload", (e) => { if (open?.changed()) { e.preventDefault(); e.returnValue = ""; } });
    commands.add({id: "arrange", title: "arrange", icon: "arrange", keys: ["A"], in: ["bar", "menu", "palette"], group: "edit", order: 30, enabled: () => !!api.doc(), run: start});
}
