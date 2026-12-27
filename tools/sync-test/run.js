// Tries the sync extension in a real Chromium against Elsewhere's own side of it.
//   cargo build -p shell-core --example sync_serve && node tools/sync-test/run.js
const { chromium } = require("playwright");
const { spawn } = require("node:child_process");
const fs = require("node:fs"), os = require("node:os"), path = require("node:path");
const assert = require("node:assert/strict");

const repo = path.join(__dirname, "../..");
const target = process.env.CARGO_TARGET_DIR ?? path.join(repo, "target");
const TOKEN = "try-me";

(async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "sync-test-"));
  const ext = path.join(dir, "ext"), file = path.join(dir, "library.json");
  fs.cpSync(path.join(repo, "shell/platform-windows/src/sonari/companion"), ext, { recursive: true });
  fs.writeFileSync(path.join(ext, "config.js"), `export const PORT = 47615;\nexport const TOKEN = "${TOKEN}";\nexport const COMPANION = 1;\n`);
  const page = (title, url) => ({ title, url });
  const write = (favorites) => fs.writeFileSync(file, JSON.stringify({ favorites }));
  const read = () => JSON.parse(fs.readFileSync(file, "utf8"));
  const flat = (items, at = "") => items.flatMap((b) => (b.items ? flat(b.items, `${at}${b.title}/`) : `${at}${b.title}=${b.url}`)).sort();
  write([page("No slash", "https://noslash.example"), { title: "Dev", url: "", items: [page("Ünï", "https://uni.example/ü b")] }]);
  const server = spawn(path.join(target, "debug/examples/sync_serve"), [TOKEN, file], { stdio: ["ignore", "pipe", "inherit"] });
  let browser;
  try {
    await new Promise((ready) => server.stdout.once("data", ready));
    browser = await chromium.launchPersistentContext(path.join(dir, "profile"), { channel: "chromium", args: [`--disable-extensions-except=${ext}`, `--load-extension=${ext}`] });
    const worker = browser.serviceWorkers()[0] ?? (await browser.waitForEvent("serviceworker"));
    const id = new URL(worker.url()).host;
    const popup = await browser.newPage();
    await popup.goto(`chrome-extension://${id}/popup.html`);
    const sync = async () => {
      await popup.evaluate(() => chrome.runtime.sendMessage("sync"));
      const { trouble } = await popup.evaluate(() => chrome.storage.local.get("trouble"));
      assert.equal(trouble, "");
    };
    const there = () => popup.evaluate(async () => {
      const walk = (items, at) => (items ?? []).flatMap((b) => (b.url ? `${at}${b.title}=${b.url}` : walk(b.children, `${at}${b.title}/`)));
      const [tree] = await chrome.bookmarks.getTree();
      return [...walk(tree.children[0].children, ""), ...walk(tree.children[1].children, "Other bookmarks/")].sort();
    });
    const step = (what) => console.log("ok", what);

    await sync();
    assert.equal((await there()).length, 2);
    step("favorites of Elsewhere come to the browser");
    const before = fs.readFileSync(file, "utf8");
    await sync();
    assert.deepEqual(flat(read().favorites), flat(JSON.parse(before).favorites));
    step("an address the browser writes its own way stays one page");

    await popup.evaluate(async () => {
      const [tree] = await chrome.bookmarks.getTree();
      const folder = await chrome.bookmarks.create({ parentId: "1", title: "News" });
      await chrome.bookmarks.create({ parentId: folder.id, title: "HN", url: "https://news.example/" });
      await chrome.bookmarks.create({ parentId: "2", title: "Loose", url: "https://loose.example/" });
      await chrome.bookmarks.create({ parentId: "1", title: "Settings", url: "chrome://settings/" });
      await chrome.history.addUrl({ url: "https://seen.example/" });
    });
    await sync();
    assert.deepEqual(flat(read().favorites).slice(0, 4), ["Dev/Ünï=https://uni.example/ü b", "News/HN=https://news.example/", "No slash=https://noslash.example", "Other bookmarks/Loose=https://loose.example/"]);
    assert.ok(read().history.some((v) => v.url === "https://seen.example/"));
    step("bookmarks, folders and history of the browser come to Elsewhere");

    const library = read();
    library.favorites = library.favorites.filter((b) => b.title !== "News" && b.title !== "No slash");
    library.favorites.push(page("New", "https://new.example/"));
    fs.writeFileSync(file, JSON.stringify(library));
    await popup.evaluate(async () => {
      const [found] = await chrome.bookmarks.search({ title: "Loose" });
      await chrome.bookmarks.update(found.id, { title: "Renamed" });
    });
    await sync();
    await sync();
    assert.deepEqual(flat(read().favorites), ["Dev/Ünï=https://uni.example/ü b", "New=https://new.example/", "Other bookmarks/Renamed=https://loose.example/"]);
    assert.deepEqual((await there()).map((b) => b.split("=")[0]), ["Dev/Ünï", "New", "Other bookmarks/Renamed", "Settings"]);
    step("what is removed and renamed on either side is on the other");

    await popup.evaluate(async () => { for (const b of await chrome.bookmarks.search({ title: "New" })) await chrome.bookmarks.remove(b.id); });
    await new Promise((r) => setTimeout(r, 4000));
    assert.equal(flat(read().favorites).length, 2);
    step("a change in the browser syncs by itself");

    const time = await popup.evaluate(async () => {
      for (let n = 0; n < 2000; n++) await chrome.bookmarks.create({ parentId: "1", title: `P${n}`, url: `https://many.example/${n}` });
      const from = performance.now();
      await chrome.runtime.sendMessage("sync");
      return performance.now() - from;
    });
    assert.equal(flat(read().favorites).length, 2002);
    step(`2000 bookmarks sync in ${Math.round(time)} ms`);
    const evil = await browser.newPage();
    await evil.goto("about:blank");
    assert.equal(await evil.evaluate((t) => fetch("http://127.0.0.1:47615/sync", { method: "POST", headers: { "X-Elsewhere-Token": t }, body: "{}" }).then((r) => r.status, () => "blocked"), TOKEN), "blocked");
    step("a web page gets nothing");
  } finally {
    await browser?.close();
    server.kill();
    fs.rmSync(dir, { recursive: true, force: true });
  }
})().catch((error) => { console.error(error); process.exit(1); });
