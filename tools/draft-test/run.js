// What `drafts.js` tells as a page goes to the back, in a real Chromium: node tools/draft-test/run.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const SCRIPT = fs.readFileSync(path.join(__dirname, '../../shell/platform-windows/src/sonari/drafts.js'), 'utf8');
const PAGE = `<!doctype html><input id=line><input id=search type=search><input id=box role=combobox><input id=secret type=password>
<textarea id=area></textarea><div id=rich contenteditable></div>
<form id=form onsubmit="return false"><input id=inform><textarea id=formarea></textarea><button id=go>Go</button></form><div id=host></div>
<script>host.attachShadow({mode:'open'}).innerHTML='<textarea id=deep></textarea>'</script>`;

// What is done, and whether something unsent is there after it.
const CASES = {
  'nothing typed': [async () => {}, false],
  'a line': [(p) => p.type('#line', 'hello'), true],
  'a text': [(p) => p.type('#area', 'hello'), true],
  'an editor': [(p) => p.type('#rich', 'hello'), true],
  'a text in a shadow tree': [(p) => p.type('#deep', 'hello'), true],
  'only spaces': [(p) => p.type('#area', '   '), false],
  'a search': [(p) => p.type('#search', 'hello'), false],
  'a search in a box': [(p) => p.type('#box', 'hello'), false],
  'a password': [(p) => p.type('#secret', 'hello'), false],
  'written by the page': [(p) => p.evaluate(() => { area.value = 'x'; area.dispatchEvent(new Event('input', { bubbles: true })); }), false],
  'taken back': [async (p) => { await p.type('#area', 'hi'); await p.fill('#area', ''); }, false],
  'a line sent with Enter': [async (p) => { await p.type('#line', 'hi'); await p.press('#line', 'Enter'); }, false],
  'a text with Enter in it': [async (p) => { await p.type('#area', 'hi'); await p.press('#area', 'Enter'); }, true],
  'a form sent': [async (p) => { await p.type('#formarea', 'hi'); await p.click('#go'); }, false],
  'another form sent': [async (p) => { await p.type('#area', 'hi'); await p.type('#inform', 'hi'); await p.click('#go'); }, true],
  'typed again after it was sent': [async (p) => { await p.type('#line', 'hi'); await p.press('#line', 'Enter'); await p.type('#line', 'more'); }, true],
  'gone from the page': [async (p) => { await p.type('#area', 'hi'); await p.evaluate(() => area.remove()); }, false],
};

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext();
  // Stands in for WebView2, and for its hiding the page.
  await context.addInitScript(`window.told = []; (window.chrome ||= {}).webview = { postMessage(m) { window.told.push(m); } };
    window.leave = () => { Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
      document.dispatchEvent(new Event('visibilitychange', { bubbles: true })); return window.told; };`);
  await context.addInitScript(SCRIPT);
  let failed = 0;
  await Promise.all(Object.entries(CASES).map(async ([name, [act, on]]) => {
    const page = await context.newPage();
    await page.route('http://draft.test/', (route) => route.fulfill({ contentType: 'text/html', body: PAGE }));
    await page.goto('http://draft.test/');
    await act(page);
    const told = JSON.stringify(await page.evaluate(() => window.leave()));
    const right = told === JSON.stringify([{ sonari: 'draft', on }]);
    failed += !right;
    console.log(`${right ? 'ok  ' : 'FAIL'} ${name}${right ? '' : `: ${told}`}`);
  }));
  await browser.close();
  process.exit(failed ? 1 : 0);
})();
