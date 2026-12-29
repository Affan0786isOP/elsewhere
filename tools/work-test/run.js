// What `work.rs` finds going on in a page before it is paused, in a real Chromium: node tools/work-test/run.js
// The signs are read from the Rust code, and asked for as it asks.
const fs = require('fs');
const http = require('http');
const path = require('path');
const { chromium } = require('playwright');

const RUST = fs.readFileSync(path.join(__dirname, '../../shell/platform-windows/src/sonari/work.rs'), 'utf8');
const LIST = RUST.match(/const SIGNS[^=]*= \[([\s\S]*?)\n?\];/)[1];
const SIGNS = [...LIST.matchAll(/\("(\w+)", "([^"]+)"\)/g)].map(([, kind, goesOn]) => [kind, goesOn]);

const file = { name: 'a.bin', mimeType: 'application/octet-stream', buffer: Buffer.alloc(3_000_000, 1) };
const settled = (p) => p.waitForTimeout(300);
// What is done, and whether the page is at work after it. /slow takes what is sent and never answers.
const CASES = {
  'nothing': [async () => {}, false],
  'a page that asked and was answered': [(p) => p.evaluate(async () => { await (await fetch('/quick')).text(); }), false],
  'an XMLHttpRequest answered': [(p) => p.evaluate(() => new Promise((done) => { const x = window.kept = new XMLHttpRequest(); x.onload = done; x.open('GET', '/quick'); x.send(); })), false],
  'an XMLHttpRequest never sent': [(p) => p.evaluate(() => { window.kept = new XMLHttpRequest(); }), false],
  'an XMLHttpRequest going up': [(p) => p.evaluate(() => { const x = new XMLHttpRequest(); x.open('POST', '/slow'); x.send(new Uint8Array(3e6)); }), true],
  'a file going up with fetch': [async (p) => { await p.evaluate(() => { pick.onchange = async () => { const f = pick.files[0]; await fetch('/slow', { method: 'POST', body: f }); console.log(f.name); }; }); await p.setInputFiles('#pick', file); }, true],
  'a file from a picker that is not in the page': [async (p) => {
    const chooser = p.waitForEvent('filechooser');
    await p.evaluate(() => { const i = document.createElement('input'); i.type = 'file'; i.onchange = async () => { const f = i.files[0]; for (let n = 0; n < 9; n++) await fetch('/slow', { method: 'POST', body: f.slice(n * 9, n * 9 + 9) }); }; i.click(); });
    await (await chooser).setFiles(file);
  }, true],
  'a file sent and let go': [async (p) => { await p.evaluate(() => { pick.onchange = async () => { await (await fetch('/quick', { method: 'POST', body: pick.files[0] })).text(); pick.value = ''; }; }); await p.setInputFiles('#pick', file); }, false],
  'an answer still being written': [(p) => p.evaluate(() => { (async () => { const r = (await fetch('/drip')).body.getReader(); while (!(await r.read()).done); })(); }), true],
  'an answer read to its end': [(p) => p.evaluate(async () => { const r = (await fetch('/quick')).body.getReader(); while (!(await r.read()).done); }), false],
  'a call': [(p) => p.evaluate(async () => { const [a, b] = window.kept = [new RTCPeerConnection(), new RTCPeerConnection()]; a.onicecandidate = (e) => b.addIceCandidate(e.candidate); b.onicecandidate = (e) => a.addIceCandidate(e.candidate); a.createDataChannel('x'); await a.setLocalDescription(); await b.setRemoteDescription(a.localDescription); await b.setLocalDescription(); await a.setRemoteDescription(b.localDescription); }), true],
  'a call that ended': [(p) => p.evaluate(() => { window.kept = new RTCPeerConnection(); kept.createDataChannel('x'); kept.close(); }), false],
  'a microphone': [(p) => p.evaluate(async () => { window.kept = await navigator.mediaDevices.getUserMedia({ audio: true }); }), true],
};

async function works(page) {
  const cdp = await page.context().newCDPSession(page);
  for (const [kind, goesOn] of SIGNS) {
    const { result } = await cdp.send('Runtime.evaluate', { expression: `window.${kind}?.prototype` });
    if (!result.objectId) continue;
    const { objects } = await cdp.send('Runtime.queryObjects', { prototypeObjectId: result.objectId });
    const functionDeclaration = `function(){ return this.some(it => { try { return ${goesOn} } catch { return false } }) }`;
    const said = await cdp.send('Runtime.callFunctionOn', { objectId: objects.objectId, functionDeclaration, returnByValue: true });
    if (said.result.value === true) return kind;
  }
  return false;
}

(async () => {
  const server = http.createServer((req, res) => {
    if (req.url === '/slow') return req.resume();
    if (req.url === '/drip') { res.write('a'); return; }
    req.resume();
    req.on('end', () => { res.setHeader('content-type', 'text/html'); res.end('<!doctype html><input id=pick type=file>'); });
  }).listen(0, '127.0.0.1');
  await new Promise((r) => server.once('listening', r));
  const url = `http://127.0.0.1:${server.address().port}/`;
  const browser = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'] });
  let failed = SIGNS.length < 2;
  await Promise.all(Object.entries(CASES).map(async ([name, [act, on]]) => {
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.goto(url);
    await act(page);
    await settled(page);
    const said = await works(page);
    const right = !!said === on;
    failed ||= !right;
    console.log(`${right ? 'ok  ' : 'FAIL'} ${name}: ${said || 'nothing goes on'}`);
  }));
  await browser.close();
  server.closeAllConnections();
  server.close();
  process.exit(failed ? 1 : 0);
})();
