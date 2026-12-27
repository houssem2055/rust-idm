const RUSTIDM_API = "http://127.0.0.1:45678";
const handledIds = new Set();

async function getSettings() {
  return chrome.storage.local.get({ enabled: true, minSizeMb: 0 });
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

async function updateBadge(text, color) {
  try {
    await chrome.action.setBadgeText({ text });
    await chrome.action.setBadgeBackgroundColor({ color });
  } catch {
    // Ignore on browsers that don't support badge styling
  }
}

async function refreshBadge() {
  try {
    const settings = await getSettings();
    if (!settings.enabled) {
      await updateBadge("OFF", "#f59e0b");
      return;
    }
    const resp = await fetchWithTimeout(`${RUSTIDM_API}/health`, {}, 1500);
    if (!resp.ok) {
      await updateBadge("!", "#ef4444");
      return;
    }
    const health = await resp.json();
    if (!health.enabled) {
      await updateBadge("II", "#f59e0b");
      return;
    }
    await updateBadge("ON", "#10b981");
  } catch {
    await updateBadge("", "#64748b");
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

  const addResp = await fetchWithTimeout(
    `${RUSTIDM_API}/add`,
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url, filename, threads })
    },
    4000
  );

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

  // Only intercept brand-new, actively in-progress downloads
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

  const minBytes = (Number(settings.minSizeMb) || 0) * 1024 * 1024;
  if (minBytes > 0 && downloadItem.totalBytes > 0 && downloadItem.totalBytes < minBytes) {
    return;
  }

  handledIds.add(downloadItem.id);
  if (handledIds.size > 500) {
    const first = handledIds.values().next().value;
    handledIds.delete(first);
  }

  await safePause(downloadItem.id);

  const filename = extractFilename(downloadItem.filename);
  try {
    const res = await sendToRustIdm(url, filename, 8);
    if (res.ok) {
      await chrome.downloads.cancel(downloadItem.id).catch(() => {});
      await chrome.downloads.erase({ id: downloadItem.id }).catch(() => {});
      await recordStatus(`Captured (${source}): ${filename || url}`, null);
      await updateBadge("✓", "#3b82f6");
      setTimeout(refreshBadge, 2000);
    } else {
      await safeResume(downloadItem.id);
      await recordStatus(`Skipped: ${res.reason}`, null);
    }
  } catch (err) {
    await safeResume(downloadItem.id);
    const msg = err && err.message ? err.message : String(err);
    console.warn("RustIDM handoff failed, resuming in browser:", msg);
    await recordStatus(`Fallback to browser (${source})`, msg);
  }
}

// Chrome/Edge/Opera/Brave use onDeterminingFilename; Firefox falls back cleanly to onCreated
const hasDetermining = Boolean(
  chrome.downloads && chrome.downloads.onDeterminingFilename
);
if (hasDetermining) {
  chrome.downloads.onDeterminingFilename.addListener((downloadItem, suggest) => {
    suggest();
    interceptDownload(downloadItem, "onDeterminingFilename");
  });
}

chrome.downloads.onCreated.addListener((downloadItem) => {
  if (downloadItem && isHttpUrl(downloadItem.finalUrl || downloadItem.url)) {
    if (!hasDetermining || downloadItem.filename) {
      interceptDownload(downloadItem, "onCreated");
    }
  }
});

// Context menus: download link OR download current page video/media
function setupContextMenu() {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "rustidm-download-link",
      title: "Download with RustIDM Pro",
      contexts: ["link"]
    });
    chrome.contextMenus.create({
      id: "rustidm-download-page",
      title: "Send Page Video / Media to RustIDM Pro",
      contexts: ["page", "video", "audio"]
    });
  });
}

chrome.runtime.onInstalled.addListener(() => {
  setupContextMenu();
  refreshBadge();
});
chrome.runtime.onStartup.addListener(() => {
  setupContextMenu();
  refreshBadge();
});
chrome.storage.onChanged.addListener(() => {
  refreshBadge();
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  let url = null;
  if (info.menuItemId === "rustidm-download-link") {
    url = info.linkUrl;
  } else if (info.menuItemId === "rustidm-download-page") {
    url = info.srcUrl || info.pageUrl || (tab && tab.url);
  }
  if (!isSupportedLink(url)) return;

  try {
    const res = await sendToRustIdm(url, null, 8);
    if (res.ok) {
      await recordStatus(`Sent: ${url}`, null);
      await updateBadge("✓", "#3b82f6");
      setTimeout(refreshBadge, 2000);
    } else {
      await recordStatus(`Skipped: ${res.reason}`, null);
    }
  } catch (err) {
    const msg = err && err.message ? err.message : String(err);
    await recordStatus("Send failed", msg);
  }
});

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (!msg) return;
  if (msg.type === "send_url") {
    sendToRustIdm(msg.url, msg.filename || null, 8)
      .then((res) => {
        if (res.ok) {
          recordStatus(`Sent: ${msg.url}`, null);
          updateBadge("✓", "#3b82f6");
          setTimeout(refreshBadge, 2000);
        }
        sendResponse(res);
      })
      .catch((err) => {
        const m = err && err.message ? err.message : String(err);
        recordStatus("Send failed", m);
        sendResponse({ ok: false, reason: m });
      });
    return true;
  }
  if (msg.type === "refresh_badge") {
    refreshBadge().then(() => sendResponse({ ok: true }));
    return true;
  }
});
