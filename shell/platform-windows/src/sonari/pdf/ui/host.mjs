// The messages between page and host. Without `chrome.webview` nothing is sent.
const webview = () => window.chrome?.webview;
export const hasHost = () => !!webview();

export function send(what, more = {}) {
    webview()?.postMessage({sonari: "pdf", do: what, ...more});
}

export function listen(handlers) {
    webview()?.addEventListener("message", ({data}) => {
        if (data?.sonari === "pdf" && Object.hasOwn(handlers, data.do)) handlers[data.do](data);
    });
}

// `place`, at most once a second, and only when it says something new.
export function placeSender(read) {
    let timer = 0, last = 0, said = "";
    const tell = () => {
        timer = 0;
        const place = read();
        if (!place) return;
        const text = JSON.stringify(place);
        if (text === said) return;
        said = text;
        last = performance.now();
        send("place", {place});
    };
    return () => { timer ||= setTimeout(tell, Math.max(150, 1000 - (performance.now() - last))); };
}
