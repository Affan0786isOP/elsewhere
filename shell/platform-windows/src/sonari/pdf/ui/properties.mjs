// What the file says of itself.
import {pdfjs} from "./lib.mjs";
import {t, sizeText} from "./dom.mjs";
import {listCard} from "./cards.mjs";

export async function properties(view, name) {
    const doc = view.viewer.pdfDocument;
    if (!doc) return;
    const [{info, contentLength}, page, download] = await Promise.all([doc.getMetadata(), doc.getPage(view.viewer.currentPageNumber), doc.getDownloadInfo()]);
    const lang = document.documentElement.lang;
    const date = (value) => {
        const d = value && pdfjs.PDFDateString.toDateObject(value);
        return d ? d.toLocaleString(lang, {dateStyle: "long", timeStyle: "short"}) : "";
    };
    const {width, height} = page.getViewport({scale: 1});
    const mm = (points) => (points / 72 * 25.4).toLocaleString(lang, {maximumFractionDigits: 0});
    const rows = [
        ["prop_file", name], ["prop_title", info.Title], ["prop_author", info.Author], ["prop_subject", info.Subject], ["prop_keywords", info.Keywords],
        ["prop_created", date(info.CreationDate)], ["prop_modified", date(info.ModDate)], ["prop_creator", info.Creator], ["prop_producer", info.Producer],
        ["prop_version", info.PDFFormatVersion], ["prop_pages", String(doc.numPages)],
        ["prop_page_size", t("prop_mm").replace("{w}", () => mm(width)).replace("{h}", () => mm(height))],
        ["prop_size", download.length || contentLength ? sizeText(download.length || contentLength) : ""],
    ];
    listCard("properties", t("cmd_properties"), rows.filter(([, v]) => typeof v === "string" && v).map(([k, v]) => [t(k), v]));
}
