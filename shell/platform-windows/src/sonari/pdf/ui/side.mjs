// The side panel: a tab for each thing the file has. A panel is
// {id, title (text key), icon, has(doc) -> false or a promise, build(body, doc), shown(), update()}.
import {h, t} from "./dom.mjs";
import {icon} from "./icons.mjs";

export function createSide(state, {onChange}) {
    const tabs = h("div", {class: "tabs", role: "tablist", "aria-label": t("side_panel")});
    const heading = h("h2", {});
    const bodies = h("div", {class: "bodies"});
    const el = h("aside", {class: "side glass", id: "side", "aria-label": t("side_panel")}, tabs,
        h("div", {class: "side-head"}, heading, h("button", {class: "tool small", "data-command": "side.close", "aria-label": t("close"), title: t("close"), onclick: () => show("")}, icon("close"))), bodies);
    el.inert = true;
    document.querySelector(".pages").before(el);
    const panels = [];
    let doc = null, generation = 0;

    const present = () => panels.filter((p) => p.ready);
    function addTab(panel) {
        panel.ready = true;
        panel.tab = h("button", {class: "tab", role: "tab", id: `tab-${panel.id}`, "aria-controls": `panel-${panel.id}`, "aria-selected": "false", tabindex: "-1", title: t(panel.title), "aria-label": t(panel.title), "data-panel": panel.id, onclick: () => show(panel.id)}, icon(panel.icon));
        panel.body = h("div", {class: `body body-${panel.id}`, role: "tabpanel", id: `panel-${panel.id}`, "aria-labelledby": `tab-${panel.id}`, hidden: true});
        // Kept in the order the panels were registered, whenever each is found.
        const after = panels.slice(panels.indexOf(panel) + 1).find((p) => p.ready);
        tabs.insertBefore(panel.tab, after?.tab || null);
        bodies.append(panel.body);
        if (state.side === panel.id) show(panel.id);
        onChange();
    }
    tabs.addEventListener("keydown", (e) => {
        const list = present(), i = list.findIndex((p) => p.tab === document.activeElement);
        const to = {ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: list.length - 1}[e.key];
        if (to === undefined || i < 0) return;
        e.preventDefault();
        const next = list.at(to % list.length);
        show(next.id);
        next.tab.focus();
    });
    el.addEventListener("keydown", (e) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        show("");
        document.querySelector(".bar [data-command='side']")?.focus();
    });

    function show(id) {
        const panel = present().find((p) => p.id === id);
        // A panel asked for before the file is known to have it is opened when it is found.
        state.side = id && (panel || panels.some((p) => p.id === id)) ? id : "";
        document.documentElement.classList.toggle("has-side", !!panel);
        el.inert = !panel;
        for (const p of present()) {
            const on = p === panel;
            p.tab.setAttribute("aria-selected", String(on));
            p.tab.tabIndex = on ? 0 : -1;
            p.body.hidden = !on;
        }
        if (panel) {
            heading.textContent = t(panel.title);
            if (!panel.built) { panel.built = true; panel.build(panel.body, doc); }
            panel.shown?.();
        }
        onChange();
    }

    return {
        el, show,
        add(panel) { panels.push(panel); },
        toggle() { show(el.inert ? (present().find((p) => p.id === state.side)?.id || "pages") : ""); },
        isOpen: () => !el.inert,
        has: (id) => present().some((p) => p.id === id),
        setDocument(next) {
            doc = next;
            const mine = ++generation;
            for (const p of panels) { p.destroy?.(); p.tab?.remove(); p.body?.remove(); p.ready = p.built = false; }
            for (const p of panels) {
                const add = () => { if (mine === generation && !p.ready) addTab(p); };
                Promise.resolve(p.has(next, add)).then((yes) => { if (yes) add(); }, (e) => console.warn(p.id, e.message));
            }
        },
    };
}
