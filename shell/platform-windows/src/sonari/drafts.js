// Whether something is written in the page that was not sent yet, told as the page goes to the back:
// Memory Saver takes no page that would lose it. Only that is told, never what is written. Only the
// top document takes part.
(() => {
  const view = window.chrome && window.chrome.webview;
  if (window.top !== window || !view) return;
  const send = view.postMessage.bind(view);

  // Where something was typed. Held weakly: what the page removes goes.
  let written = [];
  const LINES = new Set(['text', 'email', 'tel', 'url', 'number']);
  const target = (e) => (e.composedPath ? e.composedPath()[0] : e.target);
  const isLine = (el) => el instanceof HTMLInputElement;
  // A search is typed again in a moment, and a password is filled in.
  const counts = (el) =>
    isLine(el)
      ? LINES.has(el.type) && !/^(search|combo)box$/.test(el.getAttribute('role') || '')
      : el instanceof HTMLTextAreaElement || (el instanceof HTMLElement && el.isContentEditable);
  const holds = (el) => el.isConnected && !!(el.isContentEditable ? el.textContent : el.value || '').trim();
  const forget = (gone) => {
    written = written.filter((ref) => {
      const el = ref.deref();
      return el && el.isConnected && !gone(el);
    });
  };

  document.addEventListener('input', (e) => {
    const el = target(e);
    if (!e.isTrusted || !counts(el) || written.some((ref) => ref.deref() === el)) return;
    forget(() => false);
    written.push(new WeakRef(el));
  }, true);
  // Sent: a form, or a line with Enter.
  document.addEventListener('submit', (e) => {
    const form = target(e);
    if (e.isTrusted) forget((el) => el.form === form);
  }, true);
  document.addEventListener('keydown', (e) => {
    const el = target(e);
    if (e.isTrusted && e.key === 'Enter' && !e.isComposing && isLine(el)) forget((other) => other === el);
  }, true);
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState !== 'hidden') return;
    const on = written.some((ref) => {
      const el = ref.deref();
      return el && holds(el);
    });
    try {
      send({ sonari: 'draft', on });
    } catch (_) {}
  }, true);
})();
