// The cards in the middle: progress, password, error, properties, printing.
import {h, t} from "./dom.mjs";
import {icon} from "./icons.mjs";

let shown = null;

export function closeCard(refocus = true) {
    if (!shown) return;
    const {veil, back, cancel} = shown;
    shown = null;
    veil.remove();
    if (refocus) back?.focus?.();
    return cancel;
}
export const cardOpen = () => !!shown;

// `cancel` runs on Escape; a card without it stays until the program takes it away.
export function card(name, title, body, {cancel, glyph, alert} = {}) {
    closeCard(false);
    const back = document.activeElement;
    const heading = h("h2", {id: "card-title", text: title});
    const box = h("div", {class: `card glass card-${name}`, role: alert ? "alertdialog" : "dialog", "aria-modal": cancel ? "true" : undefined, "aria-labelledby": "card-title", tabindex: "-1"},
        glyph ? h("div", {class: "glyph"}, icon(glyph)) : null, heading, body);
    const veil = h("div", {class: "veil" + (cancel ? " dims" : "")}, box);
    veil.addEventListener("keydown", (e) => {
        if (e.key === "Escape" && cancel) { e.preventDefault(); e.stopPropagation(); closeCard(); cancel(); }
        if (e.key !== "Tab") return;
        const stops = [...box.querySelectorAll("button, input, a[href]")].filter((x) => !x.disabled);
        if (!stops.length) return;
        const first = stops[0], last = stops.at(-1);
        if (e.shiftKey && (document.activeElement === first || document.activeElement === box)) { e.preventDefault(); last.focus(); }
        else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
    });
    document.body.append(veil);
    shown = {veil, back, cancel};
    (box.querySelector("[autofocus]") || box).focus();
    return box;
}

export function progressCard(title, {cancel} = {}) {
    const bar = h("div", {class: "fill"});
    const track = h("div", {class: "track", role: "progressbar", "aria-label": title, "aria-valuemin": "0", "aria-valuemax": "100"}, bar);
    const note = h("p", {class: "note"});
    const stop = cancel ? h("div", {class: "buttons"}, h("button", {class: "button", text: t("cancel"), onclick: () => { closeCard(); cancel(); }})) : null;
    card("progress", title, h("div", {}, track, note, stop), {cancel});
    return (part, text = "") => {
        // An unknown total moves without saying how far it is.
        track.classList.toggle("unknown", part === null);
        if (part !== null) {
            bar.style.transform = `scaleX(${part})`;
            track.setAttribute("aria-valuenow", Math.round(part * 100));
        }
        note.textContent = text;
    };
}

export function passwordCard(wrong, {enter, cancel}) {
    const input = h("input", {type: "password", class: "field", autocomplete: "off", "aria-label": t("password_label"), placeholder: t("password_label"), autofocus: true, "aria-invalid": wrong ? "true" : undefined});
    const form = h("div", {},
        h("p", {class: "note", text: t("password_why")}), input,
        wrong ? h("p", {class: "error", role: "alert", text: t("password_wrong")}) : null,
        h("div", {class: "buttons"},
            h("button", {class: "button", text: t("cancel"), onclick: () => { closeCard(); cancel(); }}),
            h("button", {class: "button primary", text: t("open"), onclick: () => give()})));
    const give = () => { if (input.value) { closeCard(); enter(input.value); } else input.focus(); };
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); give(); } });
    card("password", t("password_title"), form, {cancel, glyph: "lock"});
    input.focus();
}

export function errorCard(message, buttons) {
    card("error", t("error_title"), h("div", {},
        h("p", {class: "note", text: message}),
        h("div", {class: "buttons"}, buttons.map(([text, run, primary]) => h("button", {class: "button" + (primary ? " primary" : ""), text, onclick: run})))),
    {glyph: "warning", alert: true});
}

export function listCard(name, title, rows) {
    const list = h("dl", {}, rows.flatMap(([key, value]) => [h("dt", {text: key}), h("dd", {text: value})]));
    card(name, title, h("div", {}, list, h("div", {class: "buttons"}, h("button", {class: "button primary", text: t("close"), autofocus: true, onclick: () => closeCard()}))), {cancel: () => {}});
}
