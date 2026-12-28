// Line icons on a 20x20 grid, drawn by us.
const PATHS = {
    side: "M3 4.5h14v11H3z M8 4.5v11",
    search: "M9 3.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z M13 13l4 4",
    more: "M10 4.6v.1 M10 10v.1 M10 15.4v.1",
    minus: "M4.5 10h11",
    plus: "M4.5 10h11 M10 4.5v11",
    up: "M5 12.5l5-5 5 5",
    down: "M5 7.5l5 5 5-5",
    right: "M7.5 5l5 5-5 5",
    left: "M12.5 5l-5 5 5 5",
    close: "M5 5l10 10 M15 5L5 15",
    check: "M4.5 10.5l3.5 3.5 7.5-8",
    pages: "M5 3h7l3 3v11H5z M12 3v3h3",
    outline: "M7.5 5h9 M7.5 10h9 M7.5 15h9 M3.6 5h.1 M3.6 10h.1 M3.6 15h.1",
    comments: "M3.5 4.5h13v9h-7l-3.5 3v-3H3.5z",
    attachments: "M14.5 9l-5 5a3 3 0 0 1-4.3-4.3l6-6a2 2 0 0 1 2.9 2.9l-5.9 5.9a1 1 0 0 1-1.4-1.4l5-5",
    layers: "M10 3.5l7 3.5-7 3.5-7-3.5z M3 10.5l7 3.5 7-3.5 M3 14l7 3.5 7-3.5",
    print: "M6 7V3h8v4 M6 14H3.5V7.5h13V14H14 M6 11.5h8V17H6z",
    save: "M10 3v9 M6.5 8.5L10 12l3.5-3.5 M4 16.5h12",
    info: "M10 3a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M10 9v5 M10 6.4v.1",
    scroll: "M5.5 2.5h9v6h-9z M5.5 11.5h9v6h-9z",
    single: "M5.5 3h9v14h-9z",
    two: "M2.5 4.5H9v11H2.5z M11 4.5h6.5v11H11z",
    turnRight: "M15.5 8A6 6 0 1 0 16 11 M16 3.5V8h-4.5",
    turnLeft: "M4.5 8A6 6 0 1 1 4 11 M4 3.5V8h4.5",
    engine: "M11.5 4H16v4.5 M16 4l-6.5 6.5 M14 11.5V16H4V6h4.5",
    paper_plain: "M10 3a7 7 0 1 0 0 14 7 7 0 0 0 0-14z",
    paper_sepia: "M10 3a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M10 3v14 M10 6h4.5 M10 9.5h6.5 M10 13h5.5",
    paper_night: "M16 12.5A6.8 6.8 0 0 1 7.5 4a6.8 6.8 0 1 0 8.5 8.5z",
    width: "M3 4v12 M17 4v12 M6 10h8 M8.5 7.5L6 10l2.5 2.5 M11.5 7.5L14 10l-2.5 2.5",
    fit: "M3 7V3h4 M13 3h4v4 M17 13v4h-4 M7 17H3v-4",
    first: "M5 5v10 M15 5l-6 5 6 5",
    last: "M15 5v10 M5 5l6 5-6 5",
    command: "M4 6l4 4-4 4 M10 15h6",
    lock: "M5 9h10v8H5z M7 9V6.5a3 3 0 0 1 6 0V9",
    warning: "M10 3l7.5 13.5h-15z M10 8v4 M10 14.4v.1",
    note: "M4 3.5h12v9l-4 4H4z M12 16.5v-4h4",
    markup: "M13 3.5l3.5 3.5-9 9-4.5 1 1-4.5z M11 5.5l3.5 3.5",
    arrange: "M3.5 3.5h5v5h-5z M11.5 3.5h5v5h-5z M3.5 11.5h5v5h-5z M11.5 11.5h5v5h-5z",
    select: "M5.5 3l10 7.5-4.6.6 2.6 4.9-2.2 1.1-2.6-4.9-3.2 3.3z",
    highlight: "M12.5 3.5l4 4-6.5 6.5H6v-4z M6 14l-2 2 M3 17.5h14",
    draw: "M3 14.5c2.5-6 5-9 6.5-7.5s-2 7 0 8 3.500-4 5-4 .5 3 2.500 2.500",
    text: "M4.5 6V4h11v2 M10 4v12 M7.5 16h5",
    signature: "M3 13c3-2 5-9 3-9.500s-2 9 .5 9.500 3-4 4.500-4-.5 4 1.500 4 2-2 4.500-2 M3 16.500h14",
    picture: "M3.500 4h13v12h-13z M3.500 13.500l4-4 3.500 3.500 2-2 3.500 3.500 M13 7.500v.1",
    undo: "M7 4L3.500 7.500 7 11 M3.500 7.500H12a4.500 4.500 0 0 1 0 9H8",
    redo: "M13 4l3.500 3.500L13 11 M16.500 7.500H8a4.500 4.500 0 0 0 0 9h4",
    trash: "M4 6h12 M8 6V3.500h4V6 M5.500 6l.8 11h7.400l.8-11",
    extract: "M9 3H4v14h12v-5 M12 3h5v5 M17 3l-7 7",
    blank: "M5 3h7l3 3v11H5z M10 8.500v5 M7.500 11h5",
    addfile: "M11 17H5V3h7l3 3v4 M12 3v3h3 M14.500 12v6 M11.500 15h6",
};

export function icon(name) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 20 20");
    svg.setAttribute("class", "icon");
    svg.setAttribute("aria-hidden", "true");
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", PATHS[name] || "");
    svg.append(path);
    return svg;
}
