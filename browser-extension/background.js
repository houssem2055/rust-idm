const RUSTIDM_API = "http://127.0.0.1:45678";

async function isInterceptEnabled() {
  const res = await chrome.storage.local.get({ enabled: true });
  return res.enabled;
}

chrome.downloads.onCreated.addListener(async (downloadItem) => {
  try {
    const enabled = await isInterceptEnabled();
    if (!enabled) return;

    const url = downloadItem.finalUrl || downloadItem.url;
    if (!url || (!url.startsWith("http://") && !url.startsWith("https://"))) {
      return;
    }

    // Check if RustIDM is running and auto-capture is active
    const healthResp = await fetch(`${RUSTIDM_API}/health`);
    if (!healthResp.ok) return;
    const health = await healthResp.json();
    if (!health.enabled) return;

    // Extract filename if available
    let filename = null;
    if (downloadItem.filename) {
      const parts = downloadItem.filename.split(/[/\\]/);
      filename = parts[parts.length - 1] || null;
    }

    // Cancel browser's own download and hand off to RustIDM
    await chrome.downloads.cancel(downloadItem.id);
    await chrome.downloads.erase({ id: downloadItem.id });

    await fetch(`${RUSTIDM_API}/add`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url, filename, threads: 8 })
    });
  } catch (err) {
    // If RustIDM is not running, let the browser download normally
    console.debug("RustIDM not reachable, falling back to browser:", err);
  }
});
