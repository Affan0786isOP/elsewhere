// Every command, once: the bar, the ⋮ menu, Ctrl+K and the keys all read this list.
//
// A command: {id, title (a text key), icon, group, keys: ["Mod+P"], run(),
//             enabled(), checked(), in: ["bar", "menu", "palette"], order}
// "Mod" is Ctrl (Cmd on a Mac). A command without `in` is only in Ctrl+K.
import {t} from "./dom.mjs";

const all = new Map(), watchers = new Set();

export const commands = {
    add(command) { all.set(command.id, {in: ["palette"], order: 100, ...command}); this.changed(); },
    get: (id) => all.get(id),
    // The bar is in the order of `order`; other lists in the order the commands were added.
    list(where) {
        const found = [...all.values()].filter((c) => c.in.includes(where));
        return where === "bar" ? found.sort((a, b) => a.order - b.order) : found;
    },
    enabled: (c) => c.enabled ? !!c.enabled() : true,
    run(id) { const c = all.get(id); if (c && this.enabled(c)) c.run(); },
    watch(fn) { watchers.add(fn); },
    changed() { for (const fn of watchers) fn(); },
    title: (c) => t(c.title, c.n),
};

export const keyText = (keys) => keys?.[0]?.replace("Mod", "Ctrl").replace("Plus", "+").replace("Minus", "−");

function pressed(event) {
    let key = event.key;
    if (key === "+" || key === "=") key = "Plus";
    else if (key === "-" || key === "_") key = "Minus";
    else if (key.length === 1) key = key.toUpperCase();
    const mod = event.ctrlKey || event.metaKey;
    return (mod ? "Mod+" : "") + (event.altKey ? "Alt+" : "") + (event.shiftKey && key !== "Plus" ? "Shift+" : "") + key;
}

// Keys without Ctrl belong to whatever is being typed in.
export function keydown(event) {
    if (event.defaultPrevented || event.isComposing) return;
    const name = pressed(event);
    const typing = event.target.closest?.("input, textarea, select, [contenteditable=true]");
    for (const c of all.values()) {
        if (!c.keys?.includes(name) || (typing && !name.startsWith("Mod+") && !/^F\d/.test(name))) continue;
        if (!commands.enabled(c) || (c.when && !c.when(event))) continue;
        event.preventDefault();
        c.run();
        return;
    }
}
