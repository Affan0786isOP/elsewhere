// Keeps this browser's bookmarks the same as Elsewhere's. Elsewhere decides (shell-core's sync.rs);
// this sends what is here and does what it is told. docs/SYNC.md tells the whole of it.
import { PORT, TOKEN, COMPANION } from "./config.js";

const EVERY_MINUTES = 1;
const FIRST_HISTORY_DAYS = 90;
// The roots by what they are here, and the folder each is in Elsewhere: the bar has none.
const ROOTS = { "bookmarks-bar": null, other: "Other bookmarks", mobile: "Mobile bookmarks" };
const BY_ID = { 1: "bookmarks-bar", 2: "other", 3: "mobile" };

async function ask(to, body) {
  const said = await fetch(`http://127.0.0.1:${PORT}${to}`, {
    method: "POST",
    headers: { "X-Elsewhere-Token": TOKEN },
    body: JSON.stringify(body),
  });
  if (!said.ok) throw new Error(`Elsewhere said ${said.status}`);
  return said.json();
}

function browserName() {
  const brands = (navigator.userAgentData?.brands ?? []).map((b) => b.brand);
  const own = brands.find((b) => !/not.?a.?brand|^chromium$|^google chrome$/i.test(b.replace(/[^\w ]/g, "")));
  return own ?? (brands.includes("Google Chrome") ? "Chrome" : "Chromium");
}

const keyOf = (path, url) => JSON.stringify([path, url]);

// Every page with where it is, and the nodes of each: folders of one name are one.
async function readBookmarks(alias) {
  const [tree] = await chrome.bookmarks.getTree();
  const favorites = [];
  const nodes = new Map();
  const roots = {};
  const walk = (items, path) => {
    for (const item of items ?? []) {
      if (item.unmodifiable) continue;
      if (!item.url) {
        walk(item.children, [...path, item.title]);
        continue;
      }
      // This browser may write an address its own way: Elsewhere hears its own.
      const url = alias[item.url] ?? item.url;
      const key = keyOf(path, url);
      if (nodes.has(key)) nodes.get(key).push(item);
      else {
        nodes.set(key, [item]);
        favorites.push({ path, url, title: item.title });
      }
    }
  };
  for (const root of tree.children) {
    const kind = root.folderType ?? BY_ID[root.id];
    if (!(kind in ROOTS)) continue;
    roots[kind] ??= root.id;
    walk(root.children, ROOTS[kind] ? [ROOTS[kind]] : []);
  }
  return { favorites, nodes, roots };
}

async function folderAt(path, roots) {
  const kind = path[0] === ROOTS.other ? "other" : path[0] === ROOTS.mobile ? "mobile" : null;
  let at = (kind && roots[kind]) || roots["bookmarks-bar"];
  for (const title of kind && roots[kind] ? path.slice(1) : path) {
    const inside = await chrome.bookmarks.getChildren(at);
    at = (inside.find((b) => !b.url && b.title === title) ?? (await chrome.bookmarks.create({ parentId: at, title }))).id;
  }
  return at;
}

async function removeEmpty(id, roots) {
  while (id && !Object.values(roots).includes(id)) {
    const [folder] = await chrome.bookmarks.get(id);
    if ((await chrome.bookmarks.getChildren(id)).length) return;
    await chrome.bookmarks.remove(id);
    id = folder.parentId;
  }
}

// Does what Elsewhere said. How many of them could be done.
async function apply(changes, here, alias, refused) {
  let done = 0;
  for (const change of changes) {
    const key = keyOf(change.path, change.url);
    try {
      if (change.do === "add") {
        if (refused[key]) continue;
        const made = await chrome.bookmarks.create({ parentId: await folderAt(change.path, here.roots), title: change.title, url: change.url });
        if (made.url !== change.url) alias[made.url] = change.url;
      } else {
        for (const node of here.nodes.get(key) ?? []) {
          if (change.do === "rename") await chrome.bookmarks.update(node.id, { title: change.title });
          else {
            await chrome.bookmarks.remove(node.id);
            await removeEmpty(node.parentId, here.roots);
          }
        }
      }
      done++;
    } catch (error) {
      console.warn("Elsewhere Sync:", change, error);
      if (change.do === "add") refused[key] = true;
    }
  }
  return done;
}

async function readHistory(since) {
  const startTime = since || Date.now() - FIRST_HISTORY_DAYS * 86400e3;
  const seen = await chrome.history.search({ text: "", startTime, maxResults: 5000 });
  return seen.map((v) => ({ url: v.url, title: v.title ?? "", last: v.lastVisitTime ?? 0, count: v.visitCount ?? 1, typed: v.typedCount ?? 0 }));
}

async function sync() {
  const kept = await chrome.storage.local.get({ id: "", name: "", since: 0, mark: "", sent: "", alias: {}, refused: {} });
  if (!kept.id) await chrome.storage.local.set({ id: (kept.id = crypto.randomUUID()) });
  const began = Date.now();
  let history = await readHistory(kept.since);
  // Again until both are the same: what was added counts once it was shown.
  for (let round = 0; round < 5; round++) {
    const here = await readBookmarks(kept.alias);
    const sent = JSON.stringify(here.favorites);
    if (!history.length && sent === kept.sent) {
      const { mark } = await ask("/mark", {});
      if (mark === kept.mark) break;
    }
    const answer = await ask("/sync", { id: kept.id, name: kept.name || browserName(), favorites: here.favorites, history });
    history = [];
    const done = await apply(answer.changes, here, kept.alias, kept.refused);
    await chrome.storage.local.set({ since: began, mark: answer.mark, sent, alias: kept.alias, refused: kept.refused });
    kept.mark = answer.mark;
    kept.sent = sent;
    // Elsewhere has a newer extension, and wrote it over this one's files.
    if (answer.companion > COMPANION) return chrome.runtime.reload();
    if (!done) break;
  }
}

let running = null;
export function syncNow() {
  running ??= sync()
    .then(() => chrome.storage.local.set({ at: Date.now(), trouble: "" }))
    .catch((error) => chrome.storage.local.set({ trouble: String(error.message ?? error) }))
    .finally(() => (running = null));
  return running;
}

let soon;
const syncSoon = () => {
  clearTimeout(soon);
  soon = setTimeout(syncNow, 1500);
};
for (const event of ["onCreated", "onRemoved", "onChanged", "onMoved"]) chrome.bookmarks[event].addListener(syncSoon);
chrome.runtime.onStartup.addListener(syncNow);
chrome.runtime.onInstalled.addListener(syncNow);
chrome.alarms.onAlarm.addListener(syncNow);
chrome.alarms.get("sync").then((alarm) => alarm ?? chrome.alarms.create("sync", { periodInMinutes: EVERY_MINUTES }));
chrome.runtime.onMessage.addListener((message, _sender, answer) => {
  if (message === "sync") syncNow().then(() => answer(true));
  else if (message.open) ask("/open", { url: message.open }).then(() => answer(true), () => answer(false));
  return true;
});
