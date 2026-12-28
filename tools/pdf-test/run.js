// The PDF viewer's page against the made files, with serve.js in the host's place.
//
//     node run.js [where to put screenshots]
//
// Needs `ui.zip` packed (pdf/pack.mjs) and Playwright. Exits 1 if anything fails: a check, an
// error in the console, or a breach of the page's policy. The checks run in three parts at the
// same time, each with its own server and browser (PARTS=1 for one after another, ONLY=words
// for some of them).
"use strict";
const fs = require("fs"), path = require("path"), assert = require("assert/strict");
const {chromium} = require("playwright");
const {start, page: shell, POLICY, HOST} = require("./serve.js");

const shots = path.resolve(process.argv[2] || path.join(__dirname, "shots"));
fs.mkdirSync(shots, {recursive: true});
const only = process.env.ONLY;
const tests = [];
const test = (name, run) => tests.push({name, run});
let server, browser;

// A tab with a file open. `host` stands in for chrome.webview and keeps what was sent.
async function open(name, {size = [1280, 800], wait = "ready", options = {}, reduced} = {}) {
    server.set(name, options);
    const context = await browser.newContext({viewport: {width: size[0], height: size[1]}, acceptDownloads: true, reducedMotion: reduced ? "reduce" : "no-preference"});
    await server.route(context);
    await context.route("https://example.com/**", (r) => r.fulfill({body: "outside"}));
    const page = await context.newPage();
    const errors = [], requests = [];
    page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
    page.on("pageerror", (e) => errors.push(e.stack || e.message));
    page.on("dialog", (d) => { errors.push("dialog: " + d.message()); d.dismiss().catch(() => {}); });
    context.on("request", (r) => requests.push(r.url()));
    await page.addInitScript(() => {
        window.__sent = [];
        window.__breaches = [];
        const listeners = [];
        window.chrome = window.chrome || {};
        window.chrome.webview = {postMessage: (m) => window.__sent.push({...m, at: performance.now()}), addEventListener: (_, fn) => listeners.push(fn)};
        window.__post = (data) => listeners.forEach((fn) => fn({data: {sonari: "pdf", ...data}}));
        document.addEventListener("securitypolicyviolation", (e) => window.__breaches.push(`${e.violatedDirective} ${e.blockedURI}`));
    });
    await page.goto(server.url(name));
    if (wait === "ready") await page.waitForSelector("html.ready", {timeout: 20000});
    else if (wait) await page.waitForSelector(wait, {timeout: 20000});
    page.errors = errors;
    page.requests = requests;
    page.done = async ({allow = []} = {}) => {
        const breaches = await page.evaluate(() => window.__breaches).catch(() => []);
        const missing = await page.evaluate(async (host) => (await import(`${host}/ui/viewer.mjs`)).api.missingTexts(), HOST);
        assert.deepEqual(errors.filter((e) => !allow.some((a) => e.includes(a))), [], "errors in the console");
        assert.deepEqual(breaches, [], "the policy was breached");
        assert.deepEqual(missing, [], "texts that are not in en.json");
        const outside = requests.filter((u) => !/^(http:\/\/127\.0\.0\.1|https:\/\/pdf\.elsewhere\.invalid|https:\/\/example\.com|blob:|data:)/.test(u));
        assert.deepEqual(outside, [], "something was asked of the network");
        await context.close();
    };
    return page;
}
const shot = async (page, name) => { await page.waitForTimeout(500); await page.screenshot({path: path.join(shots, name + ".png")}); };
const sent = (page, what) => page.evaluate((w) => window.__sent.filter((m) => m.do === w), what);
// The viewer's own module, so the same instance as the page's.
const view = (page) => page.evaluate(async (host) => {
    const {api} = await import(`${host}/ui/viewer.mjs`);
    const {viewer, container} = api.view;
    return {page: viewer.currentPageNumber, pages: viewer.pagesCount, scale: viewer.currentScale, rotation: viewer.pagesRotation, state: {...api.state}, place: api.view.place(),
        width: container.clientWidth, height: container.clientHeight, top: container.scrollTop, scripting: viewer.enableScripting};
}, HOST);
const key = (page, k) => page.keyboard.press(k);
const until = async (read, wanted, what, ms = 8000) => {
    const end = Date.now() + ms;
    let got;
    do { got = await read(); if (got === wanted) return; await new Promise((r) => setTimeout(r, 60)); } while (Date.now() < end);
    assert.equal(got, wanted, what);
};
// Waits for a page's picture, and says how many of its points are not white.
async function ink(page, number = 1) {
    await page.waitForSelector(`.page[data-page-number="${number}"] .canvasWrapper canvas`);
    await page.waitForFunction((n) => !document.querySelector(`.page[data-page-number="${n}"]`).classList.contains("loading"), number);
    await page.waitForTimeout(150);
    return page.evaluate((n) => {
        const canvas = document.querySelector(`.page[data-page-number="${n}"] .canvasWrapper canvas`);
        const copy = document.createElement("canvas");
        copy.width = canvas.width; copy.height = canvas.height;
        const g = copy.getContext("2d", {willReadFrequently: true});
        g.drawImage(canvas, 0, 0);
        const d = g.getImageData(0, 0, copy.width, copy.height).data;
        let dark = 0, red = 0;
        for (let i = 0; i < d.length; i += 4) {
            if (d[i] + d[i + 1] + d[i + 2] < 700) dark++;
            if (d[i] > 180 && d[i + 1] < 90 && d[i + 2] < 90) red++;
        }
        return {dark, red};
    }, number);
}
const download = async (page, act) => {
    const [d] = await Promise.all([page.waitForEvent("download"), act()]);
    return {name: d.suggestedFilename(), bytes: fs.readFileSync(await d.path())};
};
const inkAll = (page) => page.locator(".textLayer").allTextContents().then((t) => t.join(" "));

test("opens, says it is ready, text can be selected", async () => {
    const page = await open("plain.pdf");
    assert.ok((await ink(page)).dark > 500, "the page is drawn");
    const ready = await sent(page, "ready");
    assert.equal(ready.length, 1);
    assert.equal(ready[0].pages, 3);
    assert.equal(ready[0].sonari, "pdf");
    await page.waitForSelector(".textLayer span");
    const span = page.locator(".textLayer span", {hasText: "evening sky"}).first();
    const box = await span.boundingBox();
    await page.mouse.move(box.x + 1, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width - 1, box.y + box.height / 2, {steps: 8});
    await page.mouse.up();
    assert.match(await page.evaluate(() => String(getSelection())), /evening sk/);
    assert.equal((await view(page)).scripting, false, "scripts in PDFs stay off");
    assert.equal(await page.locator(".dot.on").count(), 0);
    assert.equal((await sent(page, "dirty")).length, 0);
    await page.evaluate(() => getSelection().removeAllRanges());
    await shot(page, "01-reading-dark");
    await page.done();
});

test("a slow file shows progress", async () => {
    const page = await open("plain.pdf", {options: {delay: 1500}, wait: ".card-progress"});
    assert.equal(await page.locator("[role=progressbar]").count(), 1);
    await shot(page, "02-opening");
    await page.waitForSelector("html.ready");
    assert.equal(await page.locator(".card").count(), 0);
    await page.done();
});

test("a file: page reads through its token", async () => {
    const page = await open("long.pdf", {options: {asFile: true}});
    assert.ok(page.requests.some((u) => u.startsWith(`${HOST}/file/`)));
    assert.equal((await view(page)).pages, 600);
    await page.done();
});

// Taken over as the program does it, with DevTools: the page has no origin there.
test("a PDF on the disk, at its own file: address", async () => {
    const file = path.join(__dirname, "files/outline.pdf"), body = fs.readFileSync(file);
    const context = await browser.newContext({viewport: {width: 1280, height: 800}, acceptDownloads: true});
    await server.route(context);
    const cors = {"Access-Control-Allow-Origin": "*"};
    await context.route(`${HOST}/file/**`, (r) => r.fulfill({status: 200, headers: {...cors, "Content-Type": "application/pdf"}, body}));
    const page = await context.newPage(), errors = [];
    page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
    page.on("pageerror", (e) => errors.push(e.message));
    const devtools = await context.newCDPSession(page);
    await devtools.send("Fetch.enable", {patterns: [{urlPattern: "file:*", resourceType: "Document", requestStage: "Response"}]});
    const texts = JSON.parse(fs.readFileSync(path.join(__dirname, "../../shell/shell-core/src/i18n/pdf/en.json"), "utf8"));
    devtools.on("Fetch.requestPaused", (e) => devtools.send("Fetch.fulfillRequest", {
        requestId: e.requestId, responseCode: 200,
        responseHeaders: [{name: "content-type", value: "text/html; charset=utf-8"}, {name: "content-security-policy", value: POLICY}],
        body: Buffer.from(shell({file: `${HOST}/file/1`, name: "outline.pdf", lang: "en", texts, theme: "dark", accent: "#2BB3C0", place: null})).toString("base64"),
    }));
    await page.goto("file://" + file);
    await page.waitForSelector("html.ready", {timeout: 20000});
    assert.equal(await page.evaluate(() => origin), "null");
    assert.equal((await view(page)).pages, 12);
    const [copy] = await Promise.all([page.waitForEvent("download"), page.keyboard.press("Control+s")]);
    assert.equal(copy.suggestedFilename(), "outline.pdf");
    await page.keyboard.press("m");
    await page.waitForTimeout(500);
    assert.deepEqual(errors, []);
    await context.close();
});

test("password: asked, refused when wrong, opened when right", async () => {
    const page = await open("locked.pdf", {wait: ".card-password"});
    await shot(page, "03-password");
    await page.fill(".card-password input", "nope");
    await key(page, "Enter");
    await page.waitForSelector(".card-password .error");
    await page.fill(".card-password input", "open");
    await page.click(".card-password .primary");
    await page.waitForSelector("html.ready");
    await page.waitForSelector(".textLayer span");
    assert.match(await inkAll(page), /Locked test document/);
    assert.equal((await sent(page, "engine")).length, 0);
    await page.done();
});

test("password: given up", async () => {
    const page = await open("locked.pdf", {wait: ".card-password"});
    await key(page, "Escape");
    await page.waitForSelector(".card-error");
    assert.equal((await sent(page, "engine")).length, 0, "a password not given is not a failure of ours");
    await page.click(".card-error button:has-text('engine')");
    assert.equal((await sent(page, "engine")).length, 1);
    await page.done();
});

test("a file that is no PDF: error card and the engine is asked", async () => {
    const page = await open("notpdf.pdf", {wait: ".card-error"});
    assert.equal((await sent(page, "engine")).length, 1);
    assert.ok(await page.locator(".bar").isHidden(), "no bar without a document");
    await shot(page, "04-error");
    await page.done();
});

test("a cut file is repaired or handed on", async () => {
    const page = await open("broken.pdf", {wait: "html.ready, .card-error"});
    if (await page.locator(".card-error").count()) assert.equal((await sent(page, "engine")).length, 1);
    else assert.equal((await view(page)).pages, 2);
    await page.done();
});

test("layouts: scrolling, one page, two pages", async () => {
    const page = await open("outline.pdf");
    const boxes = () => page.locator(".page").evaluateAll((all) => all.slice(0, 3).map((p) => p.getBoundingClientRect().toJSON()));
    let b = await boxes();
    assert.ok(b[1].y > b[0].bottom, "one under the other");
    await page.click("[data-command=menu]");
    await page.click(".popup [data-command='layout.two']");
    await page.waitForTimeout(300);
    b = await boxes();
    assert.ok(Math.abs(b[1].y - b[0].y) < 2 && b[1].x > b[0].right - 1, "side by side");
    assert.equal((await view(page)).state.layout, "two");
    await ink(page, 2);
    await shot(page, "05-two-pages");
    await page.click("[data-command=menu]");
    await page.click(".popup [data-command='layout.single']");
    await page.waitForTimeout(300);
    assert.equal(await page.locator(".page").count(), 1);
    await page.locator(".pages").focus();
    await key(page, "ArrowRight");
    await key(page, "ArrowRight");
    assert.equal((await view(page)).page, 3);
    await key(page, "End");
    assert.equal((await view(page)).page, 12);
    // The wheel past the end of a page turns it.
    await key(page, "Home");
    await page.mouse.move(640, 500);
    for (let i = 0; i < 40 && (await view(page)).page === 1; i++) { await page.mouse.wheel(0, 120); await page.waitForTimeout(60); }
    assert.equal((await view(page)).page, 2);
    await page.mouse.move(640, 20);
    await page.waitForSelector(".bar:not(.away)");
    await page.click("[data-command=menu]");
    await page.click(".popup [data-command='layout.scroll']");
    await page.waitForTimeout(300);
    assert.ok(await page.locator(".page").count() === 12);
    assert.equal((await view(page)).page, 2, "the page is kept across layouts");
    await page.done();
});

test("zoom: keys, fits, the wheel around the pointer", async () => {
    const page = await open("plain.pdf");
    const start = (await view(page)).scale;
    await key(page, "Control+Equal");
    assert.ok((await view(page)).scale > start);
    await key(page, "Control+Minus");
    await key(page, "Control+Minus");
    assert.ok((await view(page)).scale < start);
    await key(page, "Control+Digit0");
    assert.equal((await view(page)).state.zoom, "auto");
    const rect = () => page.locator(".page").first().evaluate((p) => p.getBoundingClientRect().toJSON());
    await page.click("[data-command='zoom.menu']");
    await page.click(".popup [data-command='zoom.width']");
    let r = await rect(), v = await view(page);
    assert.ok(Math.abs(r.width - (v.width - 40)) < 4, `fit width: ${r.width} in ${v.width}`);
    await page.click("[data-command='zoom.menu']");
    await page.click(".popup [data-command='zoom.fit']");
    r = await rect(); v = await view(page);
    assert.ok(r.height <= v.height - 60 && r.height > v.height - 90, `fit page: ${r.height} in ${v.height}`);
    assert.ok(r.y >= 52, `the whole page is below the bar: ${r.y} ${JSON.stringify(v)}`);
    await page.click("[data-command='zoom.menu']");
    await page.click(".popup [data-command='zoom.200']");
    assert.equal(await page.locator("[data-command='zoom.menu']").textContent(), "200%");
    // Ctrl and the wheel: what is under the pointer stays under it.
    await page.evaluate(() => { const c = document.querySelector(".pages"); c.scrollTop = 300; c.scrollLeft = 100; });
    await page.waitForTimeout(200);
    const at = [700, 400];
    const part = () => page.evaluate(([x, y]) => { const b = document.querySelector(".page").getBoundingClientRect(); return [(x - b.x) / b.width, (y - b.y) / b.height]; }, at);
    const before = await part(), scale = (await view(page)).scale;
    await page.mouse.move(...at);
    await page.keyboard.down("Control");
    for (let i = 0; i < 6; i++) await page.mouse.wheel(0, -40);
    await page.keyboard.up("Control");
    await page.waitForTimeout(600);
    const after = await part();
    assert.ok((await view(page)).scale > scale * 1.3);
    assert.ok(Math.abs(after[0] - before[0]) < 0.02 && Math.abs(after[1] - before[1]) < 0.02, `moved from ${before} to ${after}`);
    assert.equal(await page.evaluate(() => devicePixelRatio), 1, "the page itself is not zoomed");
    await page.done();
});

test("find as one types, with a count", async () => {
    const page = await open("plain.pdf");
    await key(page, "Control+f");
    await page.waitForSelector(".find:not([hidden])");
    await page.keyboard.type("comet", {delay: 30});
    await page.click("[data-command='find.word']");
    const count = () => page.locator(".count").textContent();
    await until(count, "1 of 7", "seven whole words");
    await page.locator(".find-input").focus();
    await key(page, "Enter");
    await until(count, "2 of 7");
    await key(page, "Shift+Enter");
    await until(count, "1 of 7");
    await page.waitForSelector(".textLayer .highlight.selected");
    assert.ok(await page.locator(".textLayer .highlight").count() > 1, "all marked");
    await shot(page, "06-find");
    await page.fill(".find-input", "zzzz");
    await until(count, "No matches");
    await page.fill(".find-input", "Comet");
    await page.click("[data-command='find.case']");
    await until(async () => /^No matches$|of [1-6]$/.test(await count()), true, "fewer when case counts");
    await page.locator(".find-input").focus();
    await key(page, "Escape");
    assert.ok(await page.locator(".find").isHidden());
    await until(() => page.locator(".textLayer .highlight").count(), 0, "marks go away");
    await page.done();
});

test("links: inside, outside, and refused", async () => {
    const page = await open("outline.pdf");
    await page.fill(".page-input", "i");
    await key(page, "Enter");
    await page.waitForSelector(".page[data-page-number='2'] .linkAnnotation a[href^='https']");
    const out = await page.locator(".page[data-page-number='2'] a[href^='https']").evaluate((a) => ({href: a.href, rel: a.rel, target: a.target}));
    assert.deepEqual(out, {href: "https://example.com/", rel: "noopener noreferrer", target: "_blank"});
    const [tab] = await Promise.all([page.context().waitForEvent("page"), page.click(".page[data-page-number='2'] a[href^='https']")]);
    assert.equal(await tab.evaluate(() => window.opener), null);
    await tab.close();
    await page.fill(".page-input", "ii");
    await key(page, "Enter");
    await page.waitForSelector(".page[data-page-number='3'] .annotationLayer", {state: "attached"});
    await page.waitForTimeout(400);
    const hrefs = await page.locator(".page[data-page-number='3'] a").evaluateAll((all) => all.map((a) => a.getAttribute("href")));
    assert.ok(hrefs.every((h) => h === null || h.startsWith("#") || h === ""), `refused: ${hrefs}`);
    // The box shows the page's own label, and an inner link goes where it says.
    assert.equal(await page.locator(".page-input").inputValue(), "ii");
    assert.equal(await page.locator(".page-of").textContent(), "(3 / 12)");
    await page.fill(".page-input", "9");
    await key(page, "Enter");
    await page.locator(".page[data-page-number='12'] a[href^='#']").last().click();
    await until(async () => (await view(page)).page, 2);
    // The way back: by its button, by its key, or closed.
    const follow = async () => {
        await page.locator(".page[data-page-number='12'] a[href^='#']").last().click();
        await until(async () => (await view(page)).page, 2);
    };
    await page.waitForSelector(".back:not([hidden])");
    assert.match(await page.locator(".back").textContent(), /Back to page 9/);
    await shot(page, "05b-way-back");
    await page.click(".back-go");
    await until(async () => (await view(page)).page, 12);
    assert.ok(await page.locator(".back").isHidden());
    await follow();
    await key(page, "b");
    await until(async () => (await view(page)).page, 12);
    assert.ok(await page.locator(".back").isHidden());
    await follow();
    await page.click(".back .tool");
    assert.ok(await page.locator(".back").isHidden());
    await key(page, "b");
    assert.equal((await view(page)).page, 2);
    await page.done();
});

test("side panel: only what the file has; thumbnails", async () => {
    const page = await open("plain.pdf");
    await page.click("[data-command=side]");
    await page.waitForSelector(".thumb canvas");
    await page.waitForTimeout(500);
    assert.deepEqual(await page.locator(".tab").evaluateAll((t) => t.map((x) => x.dataset.panel)), ["pages"]);
    await page.locator(".thumb").nth(2).click();
    assert.equal((await view(page)).page, 3);
    await page.waitForSelector(".thumb[data-page='3'][aria-current=page]");
    await key(page, "ArrowUp");
    assert.equal((await view(page)).page, 2);
    await shot(page, "07-thumbnails");
    await key(page, "Escape");
    assert.equal((await view(page)).state.side, "");
    await page.done();
});

test("outline: tree, filter, jumping", async () => {
    const page = await open("outline.pdf");
    await page.click("[data-command=side]");
    await page.click(".tab[data-panel=outline]");
    assert.equal(await page.locator(".entry:visible").count(), 11);
    await page.click(".row:has-text('Part A') >> .twist >> nth=0");
    assert.equal(await page.locator(".entry:visible").count(), 6);
    await page.fill(".filter input", "b.1");
    assert.deepEqual(await page.locator(".entry:visible").allTextContents(), ["Part B", "Section B.1", "Item B.1.a"]);
    await page.fill(".filter input", "");
    await page.click(".entry:has-text('Item B.2.a')");
    await until(async () => (await view(page)).page > 5, true);
    await shot(page, "08-outline");
    await page.done();
});

test("comments with their replies", async () => {
    const page = await open("comments.pdf");
    await page.waitForSelector("[data-command=side]");
    await page.click("[data-command=side]");
    await page.click(".tab[data-panel=comments]");
    assert.equal(await page.locator(".comment").count(), 5);
    assert.equal(await page.locator(".comment .reply").count(), 1);
    assert.equal(await page.locator(".amount").textContent(), "Comments: 6");
    assert.match(await page.locator(".comments").textContent(), /Check this line: is the wording right\?/);
    await page.locator(".comment").first().click();
    await shot(page, "09-comments");
    await page.done();
});

test("attachments are saved, never opened", async () => {
    const page = await open("attached.pdf");
    await page.click("[data-command=side]");
    await page.click(".tab[data-panel=attachments]");
    assert.equal(await page.locator(".file").count(), 2);
    const file = await download(page, () => page.click(".file:has-text('data.csv')"));
    assert.equal(file.name, "data.csv");
    assert.equal(file.bytes.toString().trim().split("\n").length >= 3, true);
    await shot(page, "10-attachments");
    await page.done();
});

test("layers are shown and hidden", async () => {
    const page = await open("layers.pdf");
    const before = await ink(page);
    assert.equal(before.red, 0);
    await page.click("[data-command=side]");
    await page.click(".tab[data-panel=layers]");
    await page.getByLabel("Layer off by default").check();
    await until(async () => (await ink(page)).red > 50, true, "the hidden layer is drawn");
    await shot(page, "11-layers");
    await page.getByLabel("Layer off by default").uncheck();
    await until(async () => (await ink(page)).red, 0);
    await page.done();
});

test("a PDF's strings are only text", async () => {
    const evil = '<img src=x onerror=alert(1)> & "quotes"';
    const page = await open("title.pdf", {options: {shown: '<b onclick=x>"n".pdf'}});
    assert.equal(await page.locator(".bar .name").textContent(), '<b onclick=x>"n".pdf');
    await page.click("[data-command=side]");
    await page.click(".tab[data-panel=outline]");
    assert.equal(await page.locator(".entry").textContent(), evil);
    await page.click(".tab[data-panel=comments]");
    assert.match(await page.locator(".comments").textContent(), /onerror=alert/);
    await key(page, "Control+d");
    await page.waitForSelector(".card-properties");
    assert.match(await page.locator(".card-properties").textContent(), /<img src=x/);
    assert.equal(await page.locator("img[src=x], .bar b").count(), 0);
    await page.done();
});

test("paper: plain, sepia, night", async () => {
    const page = await open("picture.pdf");
    assert.ok((await ink(page)).dark > 1000);
    const filter = () => page.locator(".canvasWrapper").first().evaluate((e) => getComputedStyle(e).filter);
    assert.equal(await filter(), "none");
    for (const [paper, has] of [["sepia", "sepia"], ["night", "invert"]]) {
        await page.click("[data-command=menu]");
        if (paper === "sepia") await shot(page, "12-menu");
        await page.click(`.popup [data-command='paper.${paper}']`);
        assert.match(await filter(), new RegExp(has));
    }
    await shot(page, "13-night-paper");
    await page.done();
});

test("turning, and pages of many sizes", async () => {
    const page = await open("mixed.pdf");
    const ratio = () => page.locator(".page").first().evaluate((p) => p.clientWidth / p.clientHeight);
    assert.ok(await ratio() < 1);
    await key(page, "Control+Shift+R");
    await until(async () => await ratio() > 1, true);
    assert.equal((await view(page)).rotation, 90);
    await page.click("[data-command=menu]");
    await page.click(".popup [data-command='turn.left']");
    await until(async () => await ratio() < 1, true);
    await page.done();
});

test("properties", async () => {
    const page = await open("mixed.pdf");
    await key(page, "Control+d");
    await page.waitForSelector(".card-properties");
    const text = await page.locator(".card-properties").textContent();
    assert.match(text, /mixed\.pdf/);
    assert.match(text, /210 × 297 mm/);
    assert.match(text, /Pages5/);
    await shot(page, "14-properties");
    await key(page, "Escape");
    assert.equal(await page.locator(".card").count(), 0);
    await page.done();
});

test("printing draws every page", async () => {
    const page = await open("mixed.pdf");
    await page.evaluate(() => { window.print = () => { window.__printed = [...document.querySelectorAll("#print-area img")].map((i) => [i.naturalWidth, i.naturalHeight]); }; });
    await key(page, "Control+p");
    await page.waitForFunction(() => window.__printed, null, {timeout: 20000});
    const pages = await page.evaluate(() => window.__printed);
    assert.equal(pages.length, 5);
    assert.ok(pages[0][0] > 1100 && pages[2][0] > pages[2][1], "150 dpi, landscape kept");
    const pdf = await page.pdf({preferCSSPageSize: true});
    assert.equal((pdf.toString("latin1").match(/\/Type\s*\/Page\b/g) || []).length, 5, "five sheets");
    await page.evaluate(() => dispatchEvent(new Event("afterprint")));
    assert.equal(await page.locator("#print-area").count(), 0);
    await page.done();
});

test("forms: filled in, marked as not saved, saved as a copy", async () => {
    const page = await open("form.pdf");
    const name = page.locator(".textWidgetAnnotation input").first();
    await name.waitFor();
    assert.equal(await name.inputValue(), "Test Person");
    assert.equal(await page.locator(".dot.on").count(), 0, "opening changes nothing");
    const same = await download(page, () => key(page, "Control+s"));
    assert.ok(same.bytes.equals(fs.readFileSync(path.join(__dirname, "files/form.pdf"))), "unchanged: the same bytes");
    await name.fill("Somebody Else");
    await page.locator(".buttonWidgetAnnotation.checkBox input").nth(1).check();
    await page.locator(".choiceWidgetAnnotation select").first().selectOption("Japan");
    await page.waitForSelector(".dot.on");
    assert.equal((await sent(page, "dirty")).at(-1).on, true);
    // Leaving asks first.
    const stays = await page.evaluate(() => !window.dispatchEvent(new Event("beforeunload", {cancelable: true})));
    assert.ok(stays);
    await shot(page, "15-form-changed");
    const copy = await download(page, () => key(page, "Control+s"));
    assert.equal(copy.name, "form.pdf");
    assert.ok(copy.bytes.length > same.bytes.length);
    await until(() => page.locator(".dot.on").count(), 0);
    assert.equal((await sent(page, "dirty")).at(-1).on, false);
    await name.fill("Once more");
    await page.waitForSelector(".dot.on");
    await page.done();
    server.set("saved.pdf", {});
    const again = await open("saved.pdf", {options: {bytes: copy.bytes}});
    await again.locator(".textWidgetAnnotation input").first().waitFor();
    assert.equal(await again.locator(".textWidgetAnnotation input").first().inputValue(), "Somebody Else");
    assert.ok(await again.locator(".buttonWidgetAnnotation.checkBox input").nth(1).isChecked());
    assert.equal(await again.locator(".choiceWidgetAnnotation select").first().inputValue(), "Japan");
    await again.done();
});

test("a module can replace the document", async () => {
    const page = await open("plain.pdf");
    await page.evaluate(async (host) => {
        const {api} = await import(`${host}/ui/viewer.mjs`);
        await api.replaceDocument(await api.doc().extractPages([{document: null, includePages: [0, 1]}]));
    }, HOST);
    await until(async () => (await view(page)).pages, 2);
    await page.waitForSelector(".dot.on");
    const copy = await download(page, () => key(page, "Control+s"));
    assert.ok(copy.bytes.subarray(0, 5).toString() === "%PDF-");
    await until(() => page.locator(".dot.on").count(), 0);
    await page.done();
});

// A small red picture, made here.
function redPng(size = 40) {
    const zlib = require("zlib");
    const chunk = (type, data) => {
        const body = Buffer.concat([Buffer.from(type), data]), out = Buffer.alloc(body.length + 8);
        out.writeUInt32BE(data.length, 0); body.copy(out, 4); out.writeUInt32BE(zlib.crc32(body), body.length + 4);
        return out;
    };
    const head = Buffer.alloc(13);
    head.writeUInt32BE(size, 0); head.writeUInt32BE(size, 4); head[8] = 8; head[9] = 2;
    const row = Buffer.concat([Buffer.from([0]), Buffer.from(Array.from({length: size}, () => [220, 30, 30]).flat())]);
    return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(Buffer.concat(Array(size).fill(row)))), chunk("IEND", Buffer.alloc(0))]);
}
// What a file holds, read by opening it in the viewer again: its pages' marks, sizes and turns.
async function reopened(bytes, options = {}) {
    const page = await open("saved.pdf", {options: {...options, bytes}});
    const found = await page.evaluate(async (host) => {
        const {api} = await import(`${host}/ui/viewer.mjs`);
        const doc = api.doc(), pages = [];
        for (let n = 1; n <= doc.numPages; n++) {
            const p = await doc.getPage(n);
            const marks = (await p.getAnnotations()).filter((a) => !["Popup", "Link"].includes(a.subtype));
            pages.push({
                text: (await p.getTextContent()).items.map((i) => i.str).join(" ").trim(),
                rotate: p.rotate, size: p.view.slice(2).map(Math.round),
                marks: marks.map((a) => a.subtype).sort(),
                fields: Object.fromEntries(marks.filter((a) => a.subtype === "Widget").map((a) => [a.fieldName, a.fieldValue])),
                words: marks.map((a) => (a.textContent || []).join(" ")).join(""),
            });
        }
        return pages;
    }, HOST);
    await page.done();
    return found;
}
const mode = (page, tool) => page.waitForSelector(`.rail [data-tool=${tool}][aria-pressed=true]`);
const tool = async (page, name) => {
    await page.click(`.rail [data-tool=${name}]`);
    await mode(page, name);
    await page.waitForSelector(".annotationEditorLayer", {state: "attached"});
    await page.waitForTimeout(350);
};
const pageBox = (page, n = 1) => page.locator(`.page[data-page-number="${n}"]`).boundingBox();
const drag = async (page, from, to) => {
    await page.mouse.move(...from);
    await page.mouse.down();
    await page.mouse.move(...to, {steps: 12});
    await page.mouse.up();
};
const editors = (page, kind) => page.locator(`.annotationEditorLayer .${kind}Editor`).count();

async function markEverything(page) {
    await ink(page);
    await key(page, "m");
    await mode(page, "select");
    await tool(page, "highlight");
    const line = await page.locator(".textLayer span", {hasText: "evening sky"}).first().boundingBox();
    await drag(page, [line.x + 2, line.y + line.height / 2], [line.x + line.width - 2, line.y + line.height / 2]);
    await until(() => page.locator(".canvasWrapper svg.highlight").count(), 1, "highlighted");
    const box = await pageBox(page);
    await tool(page, "draw");
    await drag(page, [box.x + 120, box.y + 300], [box.x + 320, box.y + 360]);
    await tool(page, "text");
    await page.mouse.click(box.x + 150, box.y + 420);
    await page.waitForSelector(".freeTextEditor [contenteditable=true]");
    await page.keyboard.type("Seen by hand");
    await key(page, "Escape");
    const chooser = page.waitForEvent("filechooser");
    await tool(page, "picture");
    await (await chooser).setFiles({name: "red.png", mimeType: "image/png", buffer: redPng()});
    await until(() => editors(page, "stamp"), 1, "the picture is placed");
    await page.click(".rail [data-tool=signature]");
    const pad = await page.locator(".sign-pad").boundingBox();
    await drag(page, [pad.x + 30, pad.y + 100], [pad.x + 140, pad.y + 40]);
    await drag(page, [pad.x + 140, pad.y + 40], [pad.x + 300, pad.y + 110]);
    await shot(page, "26-signature");
    await page.click("[data-sign=add]");
    await mode(page, "select");
    await until(() => editors(page, "signature"), 1, "the signature is placed");
}

test("mark up: every tool, saved into the file and read back", async () => {
    const page = await open("plain.pdf");
    assert.ok(await page.locator(".rail").isHidden());
    await markEverything(page);
    await page.waitForSelector(".dot.on");
    assert.equal((await sent(page, "dirty")).at(-1).on, true);
    await tool(page, "draw");
    await shot(page, "27-markup-dark");
    const copy = await download(page, () => key(page, "Control+s"));
    await until(() => page.locator(".dot.on").count(), 0, "saved");
    await page.done();
    const pages = await reopened(copy.bytes);
    assert.equal(pages.length, 3);
    assert.deepEqual(pages[0].marks, ["FreeText", "Highlight", "Ink", "Stamp", "Stamp"]);
    assert.match(pages[0].words, /Seen by hand/);
    assert.deepEqual([pages[1].marks, pages[2].marks], [[], []]);
});

async function stroke(page, y = 250) {
    await tool(page, "draw");
    const box = await pageBox(page);
    await drag(page, [box.x + 100, box.y + y], [box.x + 300, box.y + y + 50]);
    await tool(page, "select");
}

test("mark history: dirty follows the saved marks", async () => {
    const page = await open("plain.pdf");
    await ink(page);
    await key(page, "m");
    const dirty = async (on) => {
        await until(() => page.locator(".dot.on").count(), Number(on), "dirty dot");
        assert.equal((await sent(page, "dirty")).at(-1).on, on);
    };
    await stroke(page);
    await dirty(true);
    await key(page, "Control+z");
    await dirty(false);
    const clean = await download(page, () => key(page, "Control+s"));
    assert.deepEqual((await reopened(clean.bytes))[0].marks, []);
    await key(page, "Control+y");
    await dirty(true);
    await download(page, () => key(page, "Control+s"));
    await dirty(false);
    await page.click(".rail [data-tool=undo]");
    await dirty(true);
    await page.click(".rail [data-tool=redo]");
    await dirty(false);
    await key(page, "Control+z");
    await stroke(page, 330);
    await dirty(true);

    // Hold the result while undo changes the document back to an empty page.
    await page.evaluate(async (host) => {
        const {api} = await import(`${host}/ui/viewer.mjs`);
        const doc = api.doc(), save = doc.saveDocument.bind(doc);
        const gate = Promise.withResolvers();
        doc.saveDocument = () => Promise.all([save(), gate.promise]).then(([bytes]) => bytes);
        window.finishSave = gate.resolve;
        api.save();
    }, HOST);
    await key(page, "Control+z");
    await until(() => editors(page, "ink"), 0, "undone during save");
    await download(page, () => page.evaluate(() => window.finishSave()));
    await dirty(true);
    await key(page, "Control+y");
    await dirty(false);
    await page.done();
});

test("mark history: thumbnail gains and loses ink", async () => {
    const page = await open("plain.pdf");
    await ink(page);
    await page.click("[data-command=side]");
    const thumbnail = page.locator(".thumb[data-page='1'] canvas");
    const pixels = () => thumbnail.evaluate(canvas => canvas.toDataURL());
    await thumbnail.waitFor();
    const original = await pixels();
    await key(page, "m");
    await stroke(page);
    await until(async () => (await pixels()) !== original, true, "thumbnail with ink");
    await key(page, "Control+z");
    await until(async () => (await pixels()) === original, true, "thumbnail without ink");
    await page.done();
});


test("mark up: colour, width, undo, redo, delete, copy, paste, Escape", async () => {
    const page = await open("plain.pdf", {options: {theme: "light"}});
    await ink(page);
    await page.click("[data-command=markup]");
    await tool(page, "draw");
    await page.click(".tool-options .swatch[data-color='#1a73e8']");
    await page.locator(".tool-options [data-option=width]").fill("8");
    await page.locator(".tool-options [data-option=opacity]").fill("0.5");
    const box = await pageBox(page);
    await drag(page, [box.x + 100, box.y + 250], [box.x + 300, box.y + 300]);
    await shot(page, "28-markup-light");
    // Escape ends the stroke and leaves the tool.
    await key(page, "Escape");
    if ((await page.locator(".rail [aria-pressed=true]").getAttribute("data-tool")) !== "select") await key(page, "Escape");
    await mode(page, "select");
    await until(() => editors(page, "ink"), 1);
    await key(page, "Control+z");
    await until(() => editors(page, "ink"), 0, "undone");
    await key(page, "Control+y");
    await until(() => editors(page, "ink"), 1, "redone");
    await page.click(".inkEditor");
    await page.waitForSelector(".inkEditor.selectedEditor");
    await key(page, "Control+c");
    await key(page, "Control+v");
    await until(() => editors(page, "ink"), 2, "pasted");
    await key(page, "Delete");
    await until(() => editors(page, "ink"), 1, "deleted");
    await page.click(".rail [data-tool=undo]");
    await until(() => editors(page, "ink"), 2);
    await page.click(".rail [data-tool=redo]");
    await until(() => editors(page, "ink"), 1);
    const copy = await download(page, () => key(page, "Control+s"));
    await key(page, "Escape");
    await until(() => page.locator(".rail").isHidden(), true, "Escape closes the rail");
    // Text that is selected is highlighted by choosing the tool; text still being typed is saved.
    const line = await page.locator(".textLayer span", {hasText: "evening sky"}).first().boundingBox();
    await drag(page, [line.x + 2, line.y + line.height / 2], [line.x + line.width - 2, line.y + line.height / 2]);
    await page.click("[data-command=markup]");
    await tool(page, "highlight");
    await until(() => page.locator(".canvasWrapper svg.highlight").count(), 1, "the selection is highlighted");
    await tool(page, "text");
    await page.mouse.click(box.x + 100, box.y + 450);
    await page.waitForSelector(".freeTextEditor [contenteditable=true]");
    await page.keyboard.type("Not finished");
    const typed = await download(page, () => key(page, "Control+s"));
    await page.done();
    const again = await open("saved.pdf", {options: {bytes: copy.bytes}});
    const marks = await again.evaluate(async (host) => {
        const {api} = await import(`${host}/ui/viewer.mjs`);
        return (await (await api.doc().getPage(1)).getAnnotations()).map((a) => ({subtype: a.subtype, color: [...a.color], width: a.borderStyle.width}));
    }, HOST);
    assert.deepEqual(marks, [{subtype: "Ink", color: [26, 115, 232], width: 8}]);
    await again.done();
    const [first] = await reopened(typed.bytes);
    assert.deepEqual(first.marks, ["FreeText", "Highlight", "Ink"]);
    assert.match(first.words, /Not finished/);
});

const arrange = async (page) => {
    await page.click("[data-command=arrange]");
    await page.waitForSelector(".arrange .tile canvas");
};
const press = (page, what) => page.click(`.arrange [data-arrange=${what}]`);
const tile = (page, n) => page.locator(".grid .tile").nth(n - 1);
const tiles = (page) => page.locator(".grid .tile").count();
// Each tile's place in the file as it was (its key), in the order shown.
const order = (page) => page.locator(".grid .tile").evaluateAll((all) => all.map((t) => Number(t.dataset.key)));
const finish = async (page) => {
    page.on("console", (m) => { if (m.type() === "warning") console.log("      " + m.text()); });
    await press(page, "done");
    await page.waitForSelector(".arrange", {state: "detached"});
    await page.waitForSelector(".card", {state: "detached"});
};
const from = (first, last) => Array.from({length: last - first + 1}, (_, i) => first + i);

test("arrange: drag, turn, delete, blank page, another file; saved and read back", async () => {
    const page = await open("mixed.pdf");
    const before = await reopened(fs.readFileSync(path.join(__dirname, "files/mixed.pdf")));
    await key(page, "a");
    await page.waitForSelector(".arrange .tile canvas");
    await key(page, "a");
    assert.equal(await page.locator(".arrange").count(), 1);
    assert.equal(await tiles(page), 5);
    // The third page is dragged before the first.
    await tile(page, 3).dragTo(tile(page, 1), {targetPosition: {x: 10, y: 60}});
    assert.deepEqual(await order(page), [3, 1, 2, 4, 5]);
    await tile(page, 2).click();
    await press(page, "right");
    await tile(page, 4).click();
    await press(page, "delete");
    assert.deepEqual(await order(page), [3, 1, 2, 5]);
    await tile(page, 1).click();
    await press(page, "blank");
    assert.equal(await tiles(page), 5);
    await tile(page, 5).click();
    await page.locator("[data-arrange=file]").setInputFiles(path.join(__dirname, "files/plain.pdf"));
    await until(() => tiles(page), 8, "three pages added");
    await until(() => page.locator(".tile.added canvas").count(), 3);
    await tile(page, 7).click();
    await press(page, "left");
    await page.waitForTimeout(300);
    await shot(page, "29-arrange-dark");
    await finish(page);
    await until(async () => (await view(page)).pages, 8);
    await page.waitForSelector(".dot.on");
    const copy = await download(page, () => key(page, "Control+s"));
    await until(() => page.locator(".dot.on").count(), 0);
    await page.done();
    const after = await reopened(copy.bytes);
    assert.equal(after.length, 8);
    const [a4, letter, wide, a5, turned] = before;
    assert.deepEqual(after.slice(0, 5).map((p) => p.text), [wide.text, "", a4.text, letter.text, turned.text]);
    assert.deepEqual(after.slice(0, 5).map((p) => p.rotate), [wide.rotate, 0, (a4.rotate + 90) % 360, letter.rotate, turned.rotate]);
    assert.deepEqual(after[0].size, wide.size);
    assert.match(after[5].text, /Notes on the evening sky/);
    assert.match(after[6].text, /Notes on lenses/);
    assert.deepEqual(after.slice(5).map((p) => p.rotate), [0, 270, 0]);
    assert.ok(a5.text && !after.some((p) => p.text === a5.text), "the deleted page is gone");
});

test("arrange: by keyboard, undo and redo, Cancel, taking pages out", async () => {
    const page = await open("outline.pdf", {options: {theme: "light"}});
    await arrange(page);
    await tile(page, 1).click();
    await tile(page, 3).click({modifiers: ["Shift"]});
    assert.equal(await page.locator(".tile[aria-selected=true]").count(), 3);
    await tile(page, 2).click({modifiers: ["Control"]});
    assert.equal(await page.locator(".tile[aria-selected=true]").count(), 2);
    await key(page, "Control+a");
    assert.equal(await page.locator(".tile[aria-selected=true]").count(), 12);
    assert.ok(await page.locator("[data-arrange=delete]").isDisabled(), "never all pages");
    await key(page, "Delete");
    assert.equal(await tiles(page), 12);
    // Alt and an arrow moves; Delete deletes.
    await tile(page, 1).click();
    await key(page, "Alt+ArrowRight");
    await key(page, "Alt+ArrowRight");
    assert.deepEqual(await order(page), [2, 3, 1, ...from(4, 12)]);
    await key(page, "Alt+ArrowLeft");
    assert.deepEqual(await order(page), [2, 1, ...from(3, 12)]);
    await key(page, "ArrowRight");
    await key(page, "Space");
    await key(page, "Delete");
    assert.deepEqual(await order(page), [2, ...from(4, 12)], "the carried page and the one added with Space");
    await shot(page, "30-arrange-light");
    await key(page, "Control+z");
    await key(page, "Control+z");
    await press(page, "undo");
    await press(page, "undo");
    assert.deepEqual(await order(page), from(1, 12));
    assert.ok(await page.locator("[data-arrange=undo]").isDisabled());
    await key(page, "Control+y");
    assert.deepEqual(await order(page), [2, 1, ...from(3, 12)]);
    // Pages taken out into a file of their own; the grid stays.
    await tile(page, 2).click();
    await tile(page, 5).click({modifiers: ["Control"]});
    const out = await download(page, () => press(page, "extract"));
    assert.equal(out.name, "outline pages.pdf");
    await page.waitForSelector(".card", {state: "detached"});
    await press(page, "cancel");
    await page.waitForSelector(".arrange", {state: "detached"});
    assert.equal((await view(page)).pages, 12);
    assert.equal(await page.locator(".dot.on").count(), 0);
    assert.equal((await sent(page, "dirty")).length, 0);
    const same = await download(page, () => key(page, "Control+s"));
    assert.ok(same.bytes.equals(fs.readFileSync(path.join(__dirname, "files/outline.pdf"))), "Cancel changed nothing");
    // Escape with changes asks first.
    await arrange(page);
    await tile(page, 1).click();
    await press(page, "right");
    await key(page, "Escape");
    await page.waitForTimeout(300); // a person's pause: long enough for a lost focus to show
    await key(page, "Escape");
    await page.click("[data-arrange=drop]");
    await page.waitForSelector(".arrange", {state: "detached"});
    await page.done();
    const all = await reopened(fs.readFileSync(path.join(__dirname, "files/outline.pdf")));
    assert.deepEqual((await reopened(out.bytes)).map((p) => p.text), [all[0].text, all[4].text]);
});

test("arrange: marks and filled in fields are kept", async () => {
    const page = await open("form.pdf");
    const name = page.locator(".textWidgetAnnotation input").first();
    await name.fill("Somebody Else");
    await ink(page);
    await page.locator(".pages").focus();
    await key(page, "m");
    await tool(page, "draw");
    const box = await pageBox(page);
    await drag(page, [box.x + 60, box.y + 500], [box.x + 260, box.y + 560]);
    // Arranged while still in the tool, with the stroke not yet ended.
    await arrange(page);
    assert.ok(await page.locator(".rail").isHidden());
    await page.locator("[data-arrange=file]").setInputFiles(path.join(__dirname, "files/comments.pdf"));
    await until(() => tiles(page), 2);
    await tile(page, 2).click();
    await key(page, "Alt+ArrowLeft");
    await tile(page, 2).click();
    await key(page, "r");
    await finish(page);
    await until(async () => (await view(page)).pages, 2);
    // And marked again on the new file, then arranged again.
    await ink(page);
    await key(page, "m");
    await tool(page, "draw");
    const first = await pageBox(page);
    await drag(page, [first.x + 80, first.y + 300], [first.x + 200, first.y + 340]);
    await arrange(page);
    await tile(page, 2).click();
    await key(page, "Alt+ArrowLeft");
    await finish(page);
    const copy = await download(page, () => key(page, "Control+s"));
    await page.done();
    const [form, comments] = await reopened(copy.bytes);
    assert.equal(form.rotate, 90);
    assert.equal(form.fields.full_name, "Somebody Else");
    assert.equal(form.marks.filter((m) => m === "Ink").length, 1);
    assert.equal(comments.marks.filter((m) => m === "Ink").length, 2, "the file's own and the new one");
    assert.ok(comments.marks.includes("Highlight") && comments.marks.includes("Text"));
});

test("arrange: a file with layers is warned of", async () => {
    const page = await open("layers.pdf");
    await page.click("[data-command=arrange]");
    await page.waitForSelector(".card-notice");
    assert.match(await page.locator(".card-notice").textContent(), /layers/);
    await key(page, "Escape");
    await press(page, "cancel");
    await page.done();
});

test("arrange: a protected file stays protected", async () => {
    const page = await open("locked.pdf", {wait: ".card-password"});
    await page.fill(".card-password input", "open");
    await key(page, "Enter");
    await page.waitForSelector("html.ready");
    await arrange(page);
    await tile(page, 1).click();
    await press(page, "right");
    await press(page, "blank");
    await finish(page);
    await until(async () => (await view(page)).pages, 2);
    const copy = await download(page, () => key(page, "Control+s"));
    await page.done();
    const again = await open("saved.pdf", {options: {bytes: copy.bytes}, wait: ".card-password"});
    await again.fill(".card-password input", "open");
    await key(again, "Enter");
    await again.waitForSelector("html.ready");
    await again.waitForSelector(".textLayer span", {state: "attached"});
    assert.match(await inkAll(again), /Locked test document/);
    assert.equal((await view(again)).pages, 2);
    await again.done();
});

test("arrange: 600 pages, only those near are drawn; 700 wide", async () => {
    const page = await open("long.pdf", {size: [700, 800]});
    await arrange(page);
    assert.equal(await tiles(page), 600);
    await page.waitForTimeout(800);
    assert.ok(await page.locator(".tile canvas").count() <= 40);
    await shot(page, "31-arrange-narrow");
    const worst = await page.evaluate(async () => {
        const grid = document.querySelector(".grid"), gaps = [];
        let last = performance.now();
        for (let i = 0; i < 100; i++) {
            grid.scrollTop += 700;
            await new Promise(requestAnimationFrame);
            gaps.push(performance.now() - last);
            last = performance.now();
        }
        return gaps.sort((a, b) => a - b)[50];
    });
    assert.ok(worst < 60, `scrolls smoothly: ${worst}`);
    await tile(page, 1).click();
    await key(page, "End");
    await page.waitForSelector(".tile:last-child canvas");
    assert.ok(await page.locator(".tile canvas").count() <= 90);
    await press(page, "cancel");
    await page.click("[data-command=markup]");
    await tool(page, "draw");
    await shot(page, "32-markup-narrow");
    await page.done();
});

test("the place is told, at most once a second, and restored", async () => {
    let page = await open("outline.pdf");
    await page.mouse.move(640, 500);
    for (let i = 0; i < 25; i++) { await page.mouse.wheel(0, 250); await page.waitForTimeout(100); }
    await page.waitForTimeout(1300);
    const places = await sent(page, "place");
    assert.ok(places.length >= 2, "told while scrolling");
    for (let i = 1; i < places.length; i++) assert.ok(places[i].at - places[i - 1].at >= 990, `too often: ${places[i].at - places[i - 1].at}`);
    const place = places.at(-1).place;
    assert.deepEqual(Object.keys(place).sort(), ["layout", "page", "paper", "side", "top", "zoom"]);
    assert.ok(place.page > 3);
    const top = (await view(page)).top;
    await page.done();
    page = await open("outline.pdf", {options: {place}});
    await page.waitForTimeout(500);
    let v = await view(page);
    assert.equal(v.place.page, place.page);
    assert.ok(Math.abs(v.top - top) < 6, `back where it was: ${v.top} and ${top}`);
    await page.done();
    page = await open("outline.pdf", {options: {place: {page: 5, top: 0, zoom: 1.5, layout: "two", side: "outline", paper: "sepia"}}});
    await page.waitForSelector(".has-side .tab[data-panel=outline][aria-selected=true]");
    await page.waitForTimeout(400);
    v = await view(page);
    assert.deepEqual([v.page, v.scale, v.state.layout, v.state.side, v.state.paper], [5, 1.5, "two", "outline", "sepia"]);
    await page.done();
    // Nonsense in a place is not followed.
    page = await open("plain.pdf", {options: {place: {page: 999, top: 7, zoom: -3, layout: "x", side: "nope", paper: "y"}}});
    v = await view(page);
    assert.deepEqual([v.page, v.state.zoom, v.state.layout, v.state.paper], [3, "auto", "scroll", "plain"]);
    await page.done();
});

test("messages from the host; theme", async () => {
    const page = await open("plain.pdf", {options: {theme: "light", accent: "#8855cc"}});
    const look = () => page.evaluate(() => [document.documentElement.dataset.theme, getComputedStyle(document.documentElement).getPropertyValue("--accent").trim(), getComputedStyle(document.body).backgroundColor]);
    assert.deepEqual(await look(), ["light", "#8855cc", "rgb(233, 237, 240)"]);
    await shot(page, "16-reading-light");
    await page.evaluate(() => window.__post({do: "theme", theme: "dark", accent: "#2BB3C0"}));
    assert.deepEqual(await look(), ["dark", "#2BB3C0", "rgb(20, 23, 26)"]);
    const scale = (await view(page)).scale;
    await page.evaluate(() => window.__post({do: "zoom", by: 1}));
    assert.ok((await view(page)).scale > scale);
    await page.evaluate(() => window.__post({do: "zoom", by: -1}));
    await page.evaluate(() => window.__post({do: "zoom", by: 0}));
    assert.equal((await view(page)).state.zoom, "auto");
    await page.evaluate(() => window.__post({do: "find"}));
    await page.waitForSelector(".find:not([hidden])");
    const file = await download(page, () => page.evaluate(() => window.__post({do: "save"})));
    assert.equal(file.name, "plain.pdf");
    await page.evaluate(() => { window.print = () => { window.__printed = true; }; window.__post({do: "print"}); });
    await page.waitForFunction(() => window.__printed);
    await page.done();
});

test("Ctrl+K and the menu, by keyboard", async () => {
    const page = await open("plain.pdf");
    await key(page, "Control+k");
    await page.waitForSelector(".card-palette");
    await shot(page, "17-palette");
    await page.keyboard.type("night");
    await key(page, "Enter");
    assert.equal((await view(page)).state.paper, "night");
    await key(page, "Control+k");
    await page.keyboard.type("qqqq");
    assert.equal(await page.locator(".results [role=option]").count(), 0);
    await key(page, "Escape");
    assert.equal(await page.locator(".card").count(), 0);
    await page.locator("[data-command=menu]").focus();
    await key(page, "Enter");
    await page.waitForSelector(".popup");
    await key(page, "ArrowDown");
    assert.ok(await page.evaluate(() => !!document.activeElement.closest(".popup")));
    await key(page, "Escape");
    assert.equal(await page.evaluate(() => document.activeElement.dataset.command), "menu", "focus comes back");
    await page.click("[data-command=menu]");
    await page.click(".popup [data-command=engine]");
    assert.equal((await sent(page, "engine")).length, 1);
    // Every control has a name, and Tab reaches the bar.
    const unnamed = await page.evaluate(() => [...document.querySelectorAll("button, input, a[href], [role=tab]")].filter((e) => !(e.getAttribute("aria-label") || e.textContent.trim() || e.closest("label"))).map((e) => e.outerHTML.slice(0, 80)));
    assert.deepEqual(unnamed, []);
    await page.evaluate(() => { document.body.tabIndex = -1; document.body.focus(); });
    await key(page, "Tab");
    assert.equal(await page.evaluate(() => document.activeElement.dataset.command), "side");
    assert.notEqual(await page.evaluate(() => getComputedStyle(document.activeElement).outlineStyle), "none", "focus shows");
    await page.done();
});

test("the bar goes away reading down and comes back", async () => {
    const page = await open("outline.pdf");
    await page.mouse.move(640, 500);
    for (let i = 0; i < 8; i++) { await page.mouse.wheel(0, 200); await page.waitForTimeout(60); }
    await page.waitForSelector(".bar.away");
    await page.mouse.wheel(0, -200);
    await page.waitForSelector(".bar:not(.away)");
    for (let i = 0; i < 4; i++) { await page.mouse.wheel(0, 200); await page.waitForTimeout(60); }
    await page.waitForSelector(".bar.away");
    await page.mouse.move(640, 10);
    await page.waitForSelector(".bar:not(.away)");
    await page.done();
});

test("600 pages: drawn as they come into view", async () => {
    const page = await open("long.pdf");
    const canvases = () => page.locator(".pages canvas").count();
    assert.ok(await canvases() <= 6);
    await page.click("[data-command=side]");
    await page.waitForSelector(".thumb canvas");
    // Frames while scrolling a long way, a screen at a time.
    const frames = await page.evaluate(async () => {
        const box = document.querySelector(".pages"), gaps = [];
        let last = performance.now();
        for (let i = 0; i < 180; i++) {
            box.scrollTop += 400;
            await new Promise(requestAnimationFrame);
            const now = performance.now();
            gaps.push(now - last);
            last = now;
        }
        gaps.sort((a, b) => a - b);
        return {median: gaps[90], p95: gaps[171], worst: gaps.at(-1)};
    });
    console.log(`      frames while scrolling: median ${frames.median.toFixed(1)} ms, 95% ${frames.p95.toFixed(1)} ms, worst ${frames.worst.toFixed(1)} ms`);
    assert.ok(frames.median < 50, "scrolls smoothly");
    await page.locator(".pages").focus();
    await key(page, "Control+End");
    assert.equal((await view(page)).page, 600);
    await ink(page, 600);
    await page.waitForSelector(".thumb[data-page='600'] canvas", {timeout: 10000});
    assert.ok(await canvases() <= 30, `canvases kept: ${await canvases()}`);
    assert.ok(await page.locator(".thumb canvas").count() <= 60);
    await shot(page, "18-long");
    await page.done();
});

test("scripts of many kinds, and no motion when asked for none", async () => {
    const page = await open("scripts.pdf", {reduced: true});
    assert.ok((await ink(page)).dark > 500);
    assert.equal(await page.locator(".side").evaluate((e) => getComputedStyle(e).transitionDuration), "0s");
    await shot(page, "19-writing-systems");
    await page.done();
});

test("700 wide", async () => {
    const page = await open("outline.pdf", {size: [700, 800]});
    const bar = await page.locator(".bar").evaluate((b) => [b.scrollWidth, b.clientWidth]);
    assert.ok(bar[0] <= bar[1], "nothing clipped in the bar");
    await ink(page);
    await shot(page, "20-narrow");
    await page.click("[data-command=side]");
    await page.click(".tab[data-panel=outline]");
    await shot(page, "21-narrow-side");
    await page.click("[data-command='side.close']");
    await key(page, "Control+f");
    await page.keyboard.type("page");
    await shot(page, "22-narrow-find");
    await page.done();
});

test("light: side panel, menu and cards", async () => {
    const page = await open("comments.pdf", {options: {theme: "light"}});
    await page.click("[data-command=side]");
    await page.click(".tab[data-panel=comments]");
    await ink(page);
    await shot(page, "23-light-comments");
    await page.click("[data-command=menu]");
    await shot(page, "24-light-menu");
    await page.done();
});

// Parts are processes of their own, so that they share no server's settings.
function inParts(count) {
    const {spawn} = require("child_process");
    const parts = Array.from({length: count}, (_, i) => new Promise((done) => {
        const child = spawn(process.execPath, [__filename, shots], {env: {...process.env, PART: `${i}/${count}`}});
        let out = "";
        for (const stream of [child.stdout, child.stderr]) stream.on("data", (d) => { out += d; });
        child.on("close", (code) => { process.stdout.write(out); done(code); });
    }));
    Promise.all(parts).then((codes) => {
        const failed = codes.some((code) => code !== 0);
        console.log(failed ? "failed" : "all passed", "| screenshots in", shots);
        process.exit(failed ? 1 : 0);
    });
}

async function run_all() {
    const [part, count] = (process.env.PART || "0/1").split("/").map(Number);
    server = await start();
    browser = await chromium.launch();
    let failed = 0;
    for (const [i, {name, run}] of tests.entries()) {
        if (only && !name.includes(only)) continue;
        if (i % count !== part) continue;
        try {
            await run();
            console.log("ok    " + name);
        } catch (e) {
            failed++;
            console.log("FAIL  " + name + "\n      " + String(e.stack || e).split("\n").slice(0, 14).join("\n      "));
            for (const c of browser.contexts()) await c.close();
        }
    }
    await browser.close();
    await server.close();
    if (count === 1) console.log(failed ? `${failed} failed` : "all passed", "| screenshots in", shots);
    process.exit(failed ? 1 : 0);
}

const parts = Number(process.env.PARTS) || 3;
if (!process.env.PART && !only && parts > 1) inParts(parts);
else run_all();
