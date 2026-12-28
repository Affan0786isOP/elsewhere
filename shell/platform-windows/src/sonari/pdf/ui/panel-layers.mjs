// Layers (optional content), shown and hidden.
import {h, t} from "./dom.mjs";

export function layersPanel(view) {
    let config = null;
    const {viewer} = view;

    function toggle(id, input) {
        config.setVisibility(id, input.checked);
        viewer.optionalContentConfigPromise = Promise.resolve(config);
    }
    // The order is ids and {name, order} groups, nested.
    function branch(order, depth) {
        const items = [];
        for (const entry of order) {
            if (depth > 20) break;
            if (typeof entry === "object") {
                items.push(h("li", {}, entry.name ? h("h3", {text: entry.name}) : null, h("ul", {}, branch(entry.order, depth + 1))));
                continue;
            }
            const group = config.getGroup(entry);
            if (!group) continue;
            const input = h("input", {type: "checkbox", "data-layer": entry});
            input.checked = group.visible;
            input.addEventListener("change", () => toggle(entry, input));
            items.push(h("li", {}, h("label", {class: "layer"}, input, h("span", {text: group.name || t("layer_unnamed")}))));
        }
        return items;
    }

    return {
        id: "layers", title: "panel_layers", icon: "layers",
        async has(doc) {
            // The viewer's own configuration, so that what is ticked here is what it draws.
            await viewer.firstPagePromise;
            config = await viewer.optionalContentConfigPromise;
            return !!config?.getOrder()?.length;
        },
        build(body) { body.append(h("ul", {class: "layers"}, branch(config.getOrder(), 0))); },
    };
}
