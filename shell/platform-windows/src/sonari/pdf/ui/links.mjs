// Where links and downloads from inside a PDF may go.
import {PDFLinkService} from "./pdf_viewer.mjs";
import {download, outsideUrl} from "./dom.mjs";

export class Links extends PDFLinkService {
    // Outside links open a tab of their own that cannot reach back; other addresses do nothing.
    addLinkAttributes(link, url) {
        const safe = outsideUrl(url);
        if (!safe) { link.removeAttribute("href"); link.onclick = () => false; return; }
        link.href = safe;
        link.title = safe;
        link.target = "_blank";
        link.rel = "noopener noreferrer";
    }
}

// A file inside the PDF is only ever saved, never opened by the viewer.
export const downloads = {
    openOrDownloadData(data, name) { download(data, name); return false; },
    downloadData(data, name) { download(data, name); },
};
