// The bar on top: side panel and name, page and zoom in the middle, find and ⋮ at the end.
// It goes away while scrolling down to read, and comes back going up or near the top.
import {h, t} from "./dom.mjs";
import {icon} from "./icons.mjs";
import {commands, keyText} from "./commands.mjs";
import {popup, popupOpen} from "./popup.mjs";

export function createBar(view, state, {name, menuGroups, zoomGroups, busy}) {
    const {viewer, eventBus, container} = view;
    const tip = (c) => commands.title(c) + (c.keys ? ` (${keyText(c.keys)})` : "");
    const button = (id, extra = {}) => {
        const c = commands.get(id);
        return h("button", {class: "tool", "data-command": id, title: tip(c), "aria-label": commands.title(c), "aria-pressed": c.pressed ? String(c.pressed()) : undefined, onclick: () => commands.run(id), ...extra}, icon(c.icon));
    };

    const dot = h("span", {class: "dot", role: "status"});
    const title = h("span", {class: "name", text: name, title: name});
    const start = h("div", {class: "zone start"}, button("side", {"aria-expanded": "false"}), dot, title);

    const page = h("input", {class: "page-input", type: "text", inputmode: "numeric", "aria-label": t("page_number"), autocomplete: "off", spellcheck: "false"});
    const of = h("span", {class: "page-of"});
    const show = () => {
        // A file with labels of its own ("iv") shows them, and the count beside.
        const label = viewer.currentPageLabel, at = viewer.currentPageNumber;
        if (document.activeElement !== page) page.value = label ?? at;
        of.textContent = label === null ? `/ ${viewer.pagesCount}` : `(${at} / ${viewer.pagesCount})`;
        page.style.width = `${Math.min(8, Math.max(2, String(label ?? viewer.pagesCount).length)) + 1}ch`;
        for (const b of middle.querySelectorAll("[data-command='page.prev']")) b.disabled = viewer.currentPageNumber <= 1;
        for (const b of middle.querySelectorAll("[data-command='page.next']")) b.disabled = viewer.currentPageNumber >= viewer.pagesCount;
    };
    page.addEventListener("focus", () => page.select());
    page.addEventListener("blur", show);
    page.addEventListener("keydown", (e) => {
        if (e.key === "Escape") { page.blur(); container.focus(); return; }
        if (e.key !== "Enter") return;
        e.preventDefault();
        // A label first, then the number.
        const to = viewer.pageLabelToPageNumber(page.value) || Number.parseInt(page.value, 10);
        if (to >= 1 && to <= viewer.pagesCount) view.goTo(to);
        container.focus();
    });
    const amount = h("button", {class: "zoom-amount", "aria-haspopup": "menu", "aria-expanded": "false", "data-command": "zoom.menu", onclick: () => popup(amount, zoomGroups(), t("zoom"))});
    const zoomShow = () => {
        const percent = Math.round(viewer.currentScale * 100);
        amount.textContent = `${percent}%`;
        amount.setAttribute("aria-label", t("zoom_now", percent));
        amount.title = t("zoom");
    };
    const middle = h("div", {class: "zone middle"},
        h("div", {class: "group pager"}, button("page.prev"), h("label", {class: "page-box"}, page, of), button("page.next")),
        h("div", {class: "rule"}),
        h("div", {class: "group"}, button("zoom.out"), amount, button("zoom.in")));

    const end = h("div", {class: "zone end"});
    const more = h("button", {class: "tool", "data-command": "menu", title: t("menu"), "aria-label": t("menu"), "aria-haspopup": "menu", "aria-expanded": "false", onclick: () => popup(more, menuGroups(), t("menu"))}, icon("more"));
    const fillEnd = () => end.replaceChildren(...commands.list("bar").map((c) => button(c.id)), more);
    commands.watch(fillEnd);
    fillEnd();

    const bar = h("header", {class: "bar glass", role: "toolbar", "aria-label": t("toolbar")}, start, middle, end);
    document.body.prepend(bar);

    eventBus.on("pagechanging", show);
    eventBus.on("pagesinit", () => { show(); zoomShow(); });
    eventBus.on("pagelabels", show);
    eventBus.on("scalechanging", zoomShow);

    let hidden = false, last = 0, down = 0, hand = -1000;
    for (const type of ["wheel", "touchmove", "pointerdown", "keydown"]) container.addEventListener(type, (e) => { if (!e.ctrlKey) hand = performance.now(); }, {passive: true});
    const hide = (yes) => {
        if (yes === hidden) return;
        hidden = yes;
        bar.classList.toggle("away", yes);
    };
    container.addEventListener("scroll", () => {
        const at = container.scrollTop, by = at - last;
        last = at;
        // Only the reader's own scrolling hides it, never a jump or a change of zoom or layout.
        if (view.isJumping() || performance.now() - hand > 600) return;
        down = by > 0 ? down + by : 0;
        if (by < -4 || at < 80) hide(false);
        else if (down > 60 && !popupOpen() && !busy() && !bar.matches(":hover") && !bar.querySelector(":focus-visible, input:focus")) hide(true);
    }, {passive: true});
    addEventListener("pointermove", (e) => { if (e.clientY < 64) hide(false); }, {passive: true});
    bar.addEventListener("focusin", () => hide(false));

    return {
        el: bar,
        show: () => hide(false),
        focusPage() { hide(false); page.focus(); },
        dirty(on) {
            dot.classList.toggle("on", on);
            dot.setAttribute("aria-label", on ? t("unsaved") : "");
            dot.title = on ? t("unsaved") : "";
        },
    };
}
