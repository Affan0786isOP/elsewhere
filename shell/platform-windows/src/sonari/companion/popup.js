const $ = (id) => document.getElementById(id);

async function show() {
  const { at, trouble } = await chrome.storage.local.get({ at: 0, trouble: "" });
  $("how").textContent = trouble
    ? "Elsewhere did not answer. Open it and check that sync is on in its Settings."
    : at ? `Last synced at ${new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}.` : "Not synced yet.";
}

$("sync").onclick = async () => {
  $("sync").disabled = true;
  await chrome.runtime.sendMessage("sync");
  $("sync").disabled = false;
  show();
};
$("open").onclick = async () => {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (tab?.url && (await chrome.runtime.sendMessage({ open: tab.url }))) window.close();
  else show();
};
show();
