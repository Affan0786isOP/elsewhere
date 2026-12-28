// One floating list at a time: the ⋮ menu and the zoom's choices.
import {h} from "./dom.mjs";
import {icon} from "./icons.mjs";
import {commands, keyText} from "./commands.mjs";

let open = null;

export function closePopup(refocus = true) {
    if (!open) return;
    const {el, anchor, stop} = open;
    open = null;
    stop.abort();
    const had = el.contains(document.activeElement);
    el.remove();
    anchor.setAttribute("aria-expanded", "false");
    if (refocus && had) anchor.focus();
}
export const popupOpen = () => !!open;

// `groups` is a list of {title?, ids}: ids of commands.
export function popup(anchor, groups, name) {
    if (open?.anchor === anchor) return closePopup();
    closePopup(false);
    const el = h("div", {class: "popup glass", role: "menu", "aria-label": name});
    for (const group of groups) {
        const part = h("div", {class: "popup-group", role: "group", "aria-label": group.title});
        if (group.title) part.append(h("div", {class: "popup-title", "aria-hidden": "true", text: group.title}));
        for (const id of group.ids) {
            const c = commands.get(id);
            if (!c) continue;
            const checked = c.checked?.();
            part.append(h("button", {
                class: "item", role: c.checked ? "menuitemradio" : "menuitem", tabindex: "-1", "data-command": id,
                "aria-checked": c.checked ? String(!!checked) : undefined, disabled: !commands.enabled(c),
                onclick: () => { closePopup(); c.run(); },
            }, icon(c.icon), h("span", {class: "label", text: commands.title(c)}),
            checked ? h("span", {class: "tick"}, icon("check")) : c.keys ? h("kbd", {text: keyText(c.keys)}) : null));
        }
        el.append(part);
    }
    document.body.append(el);
    const at = anchor.getBoundingClientRect();
    el.style.top = `${at.bottom + 8}px`;
    el.style.left = `${Math.max(8, Math.min(innerWidth - el.offsetWidth - 8, at.right - el.offsetWidth))}px`;
    el.style.maxHeight = `${innerHeight - at.bottom - 16}px`;
    anchor.setAttribute("aria-expanded", "true");
    const stop = new AbortController();
    open = {el, anchor, stop};
    const items = () => [...el.querySelectorAll("button:not(:disabled)")];
    addEventListener("pointerdown", (e) => { if (!el.contains(e.target) && !anchor.contains(e.target)) closePopup(false); }, {signal: stop.signal, capture: true});
    addEventListener("resize", () => closePopup(), {signal: stop.signal});
    el.addEventListener("keydown", (e) => {
        const list = items(), i = list.indexOf(document.activeElement);
        const to = {ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: list.length - 1}[e.key];
        if (to !== undefined) { e.preventDefault(); list.at(to % list.length).focus(); }
        else if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); e.stopPropagation(); closePopup(); }
    });
    (items().find((b) => b.getAttribute("aria-checked") === "true") || items()[0])?.focus();
}
