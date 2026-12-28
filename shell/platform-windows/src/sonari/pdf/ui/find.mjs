// Find: a pill on the right, searching as one types.
import {h, t} from "./dom.mjs";
import {icon} from "./icons.mjs";

const NOT_FOUND = 1, PENDING = 3;

export function createFind(view) {
    const {eventBus, container} = view;
    let open = false, caseSensitive = false, entireWord = false, highlightAll = true;
    const input = h("input", {type: "text", class: "find-input", "aria-label": t("find"), placeholder: t("find"), autocomplete: "off", spellcheck: "false"});
    const count = h("span", {class: "count", role: "status", "aria-live": "polite"});
    const ask = (type, previous = false) => eventBus.dispatch("find", {source: null, type, query: input.value, caseSensitive, entireWord, highlightAll, findPrevious: previous, matchDiacritics: false});
    const small = (name, text, run) => h("button", {class: "tool small", "data-command": `find.${name}`, title: t(text), "aria-label": t(text), onclick: run}, icon(name === "prev" ? "up" : name === "next" ? "down" : "close"));
    const option = (name, label, text, on, set) => {
        const b = h("button", {class: "chip", "data-command": `find.${name}`, title: t(text), "aria-label": t(text), "aria-pressed": String(on), text: t(label)});
        b.addEventListener("click", () => {
            const now = b.getAttribute("aria-pressed") !== "true";
            b.setAttribute("aria-pressed", String(now));
            set(now);
        });
        return b;
    };
    const pill = h("div", {class: "find glass", role: "search", hidden: true},
        h("div", {class: "find-row"}, icon("search"), input, count,
            small("prev", "find_prev", () => next(true)), small("next", "find_next", () => next(false)), small("close", "close", () => close())),
        h("div", {class: "find-options"},
            option("case", "find_case_short", "find_case", false, (v) => { caseSensitive = v; ask("casesensitivitychange"); }),
            option("word", "find_word_short", "find_word", false, (v) => { entireWord = v; ask("entirewordchange"); }),
            option("all", "find_all_short", "find_all", true, (v) => { highlightAll = v; ask("highlightallchange"); })));
    document.body.append(pill);

    const tell = ({current = 0, total = 0}, state) => {
        const none = !!input.value && state === NOT_FOUND;
        pill.classList.toggle("none", none);
        count.textContent = !input.value ? "" : total ? t("find_count", current).replace("{total}", () => total) : none ? t("find_none") : "";
    };
    eventBus.on("updatefindmatchescount", ({matchesCount}) => tell(matchesCount));
    eventBus.on("updatefindcontrolstate", ({state, matchesCount}) => { if (state !== PENDING) tell(matchesCount, state); });

    input.addEventListener("input", () => { if (!input.value) count.textContent = ""; pill.classList.remove("none"); ask(""); });
    pill.addEventListener("keydown", (e) => {
        if (e.key === "Escape") { e.preventDefault(); close(); }
        else if (e.key === "Enter" && e.target === input) { e.preventDefault(); next(e.shiftKey); }
    });

    function show(query) {
        const was = open;
        open = true;
        pill.hidden = false;
        if (typeof query === "string" && query) input.value = query;
        input.focus();
        input.select();
        if (!was && input.value) ask("");
    }
    function next(previous) {
        if (!open) return show();
        if (input.value) ask("again", previous);
    }
    function close() {
        if (!open) return;
        open = false;
        pill.hidden = true;
        eventBus.dispatch("findbarclose", {source: null});
        container.focus();
    }
    return {show, next, close, isOpen: () => open};
}
