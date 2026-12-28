// The outline as a tree, with a filter.
import {h, t, outsideUrl} from "./dom.mjs";
import {icon} from "./icons.mjs";

export function outlinePanel(view) {
    let items = null;
    const plain = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase();

    function node(item, depth) {
        const title = String(item.title || "").replace(/[\u0000-\u001f]/g, " ").trim() || t("outline_untitled");
        const url = !item.dest && outsideUrl(item.url);
        const link = url
            ? h("a", {class: "entry", href: url, target: "_blank", rel: "noopener noreferrer", text: title})
            : h("button", {class: "entry", text: title, onclick: () => { if (item.dest) view.links.goToDestination(item.dest); }});
        link.classList.toggle("bold", !!item.bold);
        link.classList.toggle("italic", !!item.italic);
        const children = item.items?.length && depth < 30 ? h("ul", {role: "group"}, item.items.map((c) => node(c, depth + 1))) : null;
        // A negative count asks for the entry to be closed.
        const open = !!children && !(item.count < 0);
        const twist = children
            ? h("button", {class: "twist", "aria-expanded": String(open), "aria-label": t("outline_toggle"), onclick: (e) => {
                const now = e.currentTarget.getAttribute("aria-expanded") !== "true";
                e.currentTarget.setAttribute("aria-expanded", String(now));
                children.hidden = !now;
            }}, icon("right"))
            : h("span", {class: "twist"});
        if (children) children.hidden = !open;
        const li = h("li", {}, h("div", {class: "row"}, twist, link), children);
        li.words = plain(title);
        return li;
    }

    function filter(tree, words) {
        let any = false;
        for (const li of tree.children) {
            const own = words.every((w) => li.words.includes(w));
            const ul = li.querySelector(":scope > ul");
            const below = ul ? filter(ul, own ? [] : words) : false;
            li.hidden = !(own || below);
            if (ul) {
                const twist = li.querySelector(":scope > .row > .twist");
                ul.hidden = words.length ? !below : twist.getAttribute("aria-expanded") !== "true";
            }
            any ||= !li.hidden;
        }
        return any;
    }

    return {
        id: "outline", title: "panel_outline", icon: "outline",
        async has(doc) { items = await doc.getOutline(); return !!items?.length; },
        build(body) {
            const tree = h("ul", {class: "tree"}, items.map((i) => node(i, 0)));
            const none = h("p", {class: "empty", text: t("outline_none"), hidden: true});
            const input = h("input", {type: "search", class: "field", placeholder: t("outline_filter"), "aria-label": t("outline_filter"), oninput: (e) => { none.hidden = filter(tree, plain(e.target.value).split(/\s+/).filter(Boolean)); }});
            body.append(h("div", {class: "filter"}, input), tree, none);
        },
    };
}
