// Ctrl+K: every command by name.
import {h, t} from "./dom.mjs";
import {icon} from "./icons.mjs";
import {commands, keyText} from "./commands.mjs";
import {card, closeCard} from "./cards.mjs";

// Accents and case do not count when looking for a command.
const plain = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase();

export function openPalette() {
    const list = h("div", {class: "results", role: "listbox", id: "palette-list", "aria-label": t("cmd_palette")});
    const input = h("input", {class: "field", type: "text", role: "combobox", autocomplete: "off", spellcheck: "false", "aria-expanded": "true", "aria-controls": "palette-list", "aria-autocomplete": "list", "aria-label": t("palette_hint"), placeholder: t("palette_hint"), autofocus: true});
    let rows = [], at = 0;
    const choose = (i) => {
        if (!rows.length) return input.removeAttribute("aria-activedescendant");
        at = (i + rows.length) % rows.length;
        rows.forEach((r, n) => r.el.setAttribute("aria-selected", String(n === at)));
        input.setAttribute("aria-activedescendant", rows[at].el.id);
        rows[at].el.scrollIntoView({block: "nearest"});
    };
    const run = (c) => { closeCard(); c.run(); };
    const fill = () => {
        const words = plain(input.value).split(/\s+/).filter(Boolean);
        rows = commands.list("palette")
            .filter((c) => commands.enabled(c) && words.every((w) => plain(commands.title(c)).includes(w)))
            .map((c, n) => ({c, el: h("div", {class: "item", role: "option", id: `palette-${n}`, "data-command": c.id, onclick: () => run(c), onpointermove: () => choose(n)},
                icon(c.icon), h("span", {class: "label", text: commands.title(c)}), c.checked?.() ? h("span", {class: "tick"}, icon("check")) : c.keys ? h("kbd", {text: keyText(c.keys)}) : null)}));
        list.replaceChildren(...rows.map((r) => r.el));
        if (!rows.length) list.append(h("p", {class: "empty", text: t("palette_none")}));
        choose(0);
    };
    input.addEventListener("input", fill);
    input.addEventListener("keydown", (e) => {
        if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); choose(at + (e.key === "ArrowDown" ? 1 : -1)); }
        else if (e.key === "Enter" && rows[at]) { e.preventDefault(); run(rows[at].c); }
        else if (e.key === "Tab") e.preventDefault();
    });
    card("palette", t("cmd_palette"), h("div", {}, input, list), {cancel: () => {}});
    fill();
    input.focus();
}
