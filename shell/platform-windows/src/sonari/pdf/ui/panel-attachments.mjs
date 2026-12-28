// Files carried inside the PDF. Saved, never opened.
import {h, t, download, safeName} from "./dom.mjs";
import {icon} from "./icons.mjs";

export function attachmentsPanel() {
    let files = null, doc = null;
    return {
        id: "attachments", title: "panel_attachments", icon: "attachments",
        async has(d) { doc = d; files = await d.getAttachments(); return !!files?.size; },
        build(body) {
            body.append(h("ul", {class: "files"}, [...files].map(([id, file]) => {
                const name = safeName(file.filename, t("attachment_unnamed"));
                return h("li", {}, h("button", {class: "file", "aria-label": `${t("save_file")}: ${name}`, onclick: async () => {
                    const content = await doc.getAttachmentContent(id);
                    if (content) download(content, name);
                }}, icon("attachments"), h("span", {class: "file-name"}, h("strong", {text: name}), file.description ? h("span", {text: file.description}) : null), icon("save")));
            })));
        },
    };
}
