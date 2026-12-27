const RUSTIDM_API = "http://127.0.0.1:45678";
const handledIds = new Set();

async function getSettings() {
  return chrome.storage.local.get({ enabled: true, minSizeBytes: 0 });
}

async function recordStatus(lastEvent, lastError = null) {
  await chrome.storage.local.set({
    lastEvent,
    lastError,
    lastTime: new Date().toLocaleTimeString()
  });
}

function isHttpUrl(url) {
  if (!url) return false;
  const lower = url.toLowerCase();
  return lower.startsWith("http://") || lower.startsWith("https://");
}

function isSupportedLink(url) {
  if (!url) return false;
  const lower = url.toLowerCase();
  return (
    lower.startsWith("http://") ||
    lower.startsWith("https://") ||
    lower.startsWith("magnet:")
  );
}

function extractFilename(raw) {
  if (!raw) return null;
  const parts = raw.split(/[/\\]/);
  const last = (parts[parts.length - 1] || "").trim();
  return last || null;
}

async function fetchWithTimeout(url, options = {}, timeoutMs = 2500) {
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), timeoutMs);
  try {
    return await fetch(url, { ...options, signal: ctrl.signal });
  } finally {
    clearTimeout(timer);
  }
}

async function sendToRustIdm(url, filename = null, threads = 8) {
  const healthResp = await fetchWithTimeout(`${RUSTIDM_API}/health`);
  if (!healthResp.ok) {
    throw new Error(`Health check failed (HTTP ${healthResp.status})`);
  }
  const health = await healthResp.json();
  if (!health.enabled) {
    return { ok: false, reason: "Auto-capture is paused in RustIDM Pro" };
  }

  const addResp = await fetchWithTimeout(`${RUSTIDM_API}/add`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ url, filename, threads })
  }, 4000);

  if (!addResp.ok) {
    const errBody = await addResp.text().catch(() => "");
    throw new Error(`Add failed (HTTP ${addResp.status}): ${errBody}`);
  }
  return { ok: true };
}

async function safePause(id) {
  try {
    await chrome.downloads.pause(id);
  } catch {
    // Download may already be paused/finished
  }
}

async function safeResume(id) {
  try {
    await chrome.downloads.resume(id);
  } catch {
    // Download may not be resumable
  }
}

async function interceptDownload(downloadItem, source) {
  if (!downloadItem || handledIds.has(downloadItem.id)) return;

  // CRITICAL: Only intercept brand-new, actively in-progress downloads!
  // Chrome/Edge can fire onDeterminingFilename for old completed/cancelled items
  // when reloading the extension or restarting the browser.
  if (downloadItem.state && downloadItem.state !== "in_progress") return;
  if (downloadItem.startTime) {
    const startedMs = Date.parse(downloadItem.startTime);
    if (!Number.isNaN(startedMs) && Date.now() - startedMs > 60_000) {
      return;
    }
  }

  const settings = await getSettings();
  if (!settings.enabled) return;

  const url = downloadItem.finalUrl || downloadItem.url;
  if (!isHttpUrl(url)) return;

  // Ignore tiny files if user configured a minimum size
  if (settings.minSizeBytes > 0 && downloadItem.totalBytes > 0 && downloadItem.totalBytes < settings.minSizeBytes) {
    return;
  }

  handledIds.add(downloadItem.id);
  // Prevent unbounded set growth
  if (handledIds.size > 500) {
    const first = handledIds.values().next().value;
    handledIds.delete(first);
  }

  // Pause browser download immediately so small files don't finish before handoff
  await safePause(downloadItem.id);

  const filename = extractFilename(downloadItem.filename);
  try {
    const res = await sendToRustIdm(url, filename, 8);
    if (res.ok) {
      await chrome.downloads.cancel(downloadItem.id).catch(() => {});
      await chrome.downloads.erase({ id: downloadItem.id }).catch(() => {});
      await recordStatus(`Captured (${source}): ${filename || url}`, null);
    } else {
      await safeResume(downloadItem.id);
      await recordStatus(`Skipped: ${res.reason}`, null);
    }
  } catch (err) {
    // Fall back safely to browser download if RustIDM is unreachable or errors
    await safeResume(downloadItem.id);
    const msg = err && err.message ? err.message : String(err);
    console.warn("RustIDM handoff failed, resuming in browser:", msg);
    await recordStatus(`Fallback to browser (${source})`, msg);
  }
}

// Primary hook: fires once headers/finalUrl/filename are determined
chrome.downloads.onDeterminingFilename.addListener((downloadItem, suggest) => {
  // Always call suggest() synchronously to avoid stalling Chrome's download pipeline
  suggest();
  interceptDownload(downloadItem, "onDeterminingFilename");
});

// Secondary hook: catch downloads immediately if onCreated already has an HTTP(S) URL
chrome.downloads.onCreated.addListener((downloadItem) => {
  if (downloadItem && isHttpUrl(downloadItem.finalUrl || downloadItem.url)) {
    // If filename is already known or it's not a redirect stub, intercept right away;
    // otherwise let onDeterminingFilename handle it with the resolved finalUrl & filename.
    if (downloadItem.filename) {
      interceptDownload(downloadItem, "onCreated");
    }
  }
});

// Context menu: right-click any HTTP, HTTPS, magnet, or .torrent link
function setupContextMenu() {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "rustidm-download-link",
      title: "Download with RustIDM Pro",
      contexts: ["link"]
    });
  });
}

chrome.runtime.onInstalled.addListener(setupContextMenu);
chrome.runtime.onStartup.addListener(setupContextMenu);

chrome.contextMenus.onClicked.addListener(async (info) => {
  if (info.menuItemId !== "rustidm-download-link") return;
  const url = info.linkUrl;
  if (!isSupportedLink(url)) return;
  try {
    const res = await sendToRustIdm(url, null, 8);
    if (res.ok) {
      await recordStatus(`Sent link: ${url}`, null);
    } else {
      await recordStatus(`Skipped link: ${res.reason}`, null);
    }
  } catch (err) {
    const msg = err && err.message ? err.message : String(err);
    await recordStatus("Context menu failed", msg);
  }
});

// Allow popup to send a manual URL/magnet directly
chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg && msg.type === "send_url") {
    sendToRustIdm(msg.url, msg.filename || null, 8)
      .then((res) => {
        if (res.ok) {
          recordStatus(`Manual add: ${msg.url}`, null);
        }
        sendResponse(res);
      })
      .catch((err) => {
        const m = err && err.message ? err.message : String(err);
        recordStatus("Manual add failed", m);
        sendResponse({ ok: false, reason: m });
      });
    return true; // async response
  }
});
