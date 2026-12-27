const RUSTIDM_API = "http://127.0.0.1:45678";
const toggle = document.getElementById("toggle");
const minSize = document.getElementById("minSize");
const statusEl = document.getElementById("status");
const dlListEl = document.getElementById("dlList");
const lastBox = document.getElementById("lastBox");
const errBox = document.getElementById("errBox");
const manualUrl = document.getElementById("manualUrl");
const sendBtn = document.getElementById("sendBtn");
const tabBtn = document.getElementById("tabBtn");
const recheckBtn = document.getElementById("recheckBtn");

function esc(s) {
  return String(s || "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"
  }[c]));
}

function statusKey(s) {
  if (typeof s === "string") return s;
  if (s && typeof s === "object" && "Error" in s) return "Error";
  return "Unknown";
}

function calcPct(it) {
  const st = statusKey(it.status);
  if (st === "Completed") return 100;
  const dl = it.kind === "Torrent"
    ? (it.downloaded_override || 0)
    : (it.segments || []).reduce((a, seg) => a + (seg.downloaded || 0), 0);
  const tot = it.total_size || 0;
  return tot > 0 ? Math.min(100, (dl / tot) * 100) : 0;
}

function renderLast() {
  chrome.storage.local.get({ lastEvent: "", lastError: "", lastTime: "" }, (res) => {
    lastBox.textContent = res.lastEvent
      ? `[${res.lastTime}] ${res.lastEvent}`
      : "Ready to capture downloads.";
    errBox.textContent = res.lastError ? `Last error: ${res.lastError}` : "";
  });
}

async function controlItem(endpoint, id) {
  try {
    await fetch(`${RUSTIDM_API}${endpoint}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id })
    });
    loadList();
  } catch {
    errBox.textContent = "Failed to reach RustIDM Pro.";
  }
}

async function loadList() {
  try {
    const resp = await fetch(`${RUSTIDM_API}/list`);
    if (!resp.ok) return;
    const items = await resp.json();
    const top = items.slice(0, 5);
    if (!top.length) {
      dlListEl.innerHTML = `<div style="font-size:11px;color:#64748b;">No downloads yet.</div>`;
      return;
    }
    dlListEl.innerHTML = top.map((it) => {
      const st = statusKey(it.status);
      const pct = calcPct(it);
      const isDl = st === "Downloading";
      const isDone = st === "Completed";
      const actBtn = isDl
        ? `<button class="mini-btn" data-act="/pause" data-id="${esc(it.id)}">Pause</button>`
        : (st === "Paused" || st === "Error")
          ? `<button class="mini-btn" data-act="/resume" data-id="${esc(it.id)}">Resume</button>`
          : `<span style="font-size:10px;color:#10b981;">${isDone ? "✓" : esc(st)}</span>`;
      return `
        <div class="dl-item">
          <div class="dl-top">
            <span class="dl-name" title="${esc(it.filename)}">${esc(it.filename)}</span>
            <span style="font-size:10px;color:#94a3b8;">${pct.toFixed(0)}%</span>
            ${actBtn}
          </div>
          <div class="dl-bar"><div class="dl-fill ${isDone ? "done" : ""}" style="width:${pct.toFixed(1)}%"></div></div>
        </div>`;
    }).join("");
    dlListEl.querySelectorAll("button[data-act]").forEach((btn) => {
      btn.addEventListener("click", () => controlItem(btn.dataset.act, btn.dataset.id));
    });
  } catch {
    dlListEl.innerHTML = `<div style="font-size:11px;color:#64748b;">Start RustIDM Pro to view downloads.</div>`;
  }
}

function isNewerVer(cur, latest) {
  if (!cur || !latest) return false;
  const a = String(cur).replace(/^v/i, "").split(".").map((n) => parseInt(n, 10) || 0);
  const b = String(latest).replace(/^v/i, "").split(".").map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < 3; i++) {
    if ((b[i] || 0) > (a[i] || 0)) return true;
    if ((b[i] || 0) < (a[i] || 0)) return false;
  }
  return false;
}

function checkHealth() {
  statusEl.textContent = "Checking RustIDM...";
  statusEl.className = "status";
  const updBanner = document.getElementById("updBanner");
  const updText = document.getElementById("updText");
  const myVer = (chrome.runtime.getManifest && chrome.runtime.getManifest().version) || "1.2.0";

  fetch(`${RUSTIDM_API}/health`)
    .then((r) => r.json())
    .then((data) => {
      if (data.status === "ok") {
        statusEl.textContent = data.enabled
          ? `● Connected to RustIDM (Active)`
          : "● Connected (Auto-Capture Paused)";
        statusEl.className = data.enabled ? "status ok" : "status off";

        if (updBanner && updText && data.ext_version && isNewerVer(myVer, data.ext_version)) {
          updText.textContent = `🚀 Extension v${data.ext_version} available (you have v${myVer})`;
          updBanner.style.display = "flex";
        } else if (updBanner) {
          updBanner.style.display = "none";
        }
      } else {
        statusEl.textContent = "○ Unexpected response from RustIDM";
        statusEl.className = "status off";
      }
    })
    .catch(() => {
      statusEl.textContent = "○ RustIDM Pro is not running (port 45678)";
      statusEl.className = "status off";
    });
  chrome.runtime.sendMessage({ type: "refresh_badge" }).catch(() => {});
}

function sendUrlToApp(url) {
  const lower = (url || "").toLowerCase();
  if (!lower.startsWith("http://") && !lower.startsWith("https://") && !lower.startsWith("magnet:")) {
    errBox.textContent = "Enter a valid http://, https://, or magnet: link.";
    return;
  }
  errBox.textContent = "";
  sendBtn.disabled = true;
  tabBtn.disabled = true;
  chrome.runtime.sendMessage({ type: "send_url", url }, (res) => {
    sendBtn.disabled = false;
    tabBtn.disabled = false;
    if (res && res.ok) {
      manualUrl.value = "";
      statusEl.textContent = "✓ Sent to RustIDM Pro!";
      statusEl.className = "status ok";
      loadList();
    } else {
      errBox.textContent = (res && res.reason) || "Failed to send URL.";
    }
    renderLast();
  });
}

chrome.storage.local.get({ enabled: true, minSizeMb: 0 }, (res) => {
  toggle.checked = res.enabled;
  minSize.value = String(res.minSizeMb || 0);
});

toggle.addEventListener("change", () => {
  chrome.storage.local.set({ enabled: toggle.checked });
});

minSize.addEventListener("change", () => {
  chrome.storage.local.set({ minSizeMb: Number(minSize.value) || 0 });
});

recheckBtn.addEventListener("click", () => {
  checkHealth();
  loadList();
  renderLast();
});

sendBtn.addEventListener("click", () => sendUrlToApp(manualUrl.value.trim()));

tabBtn.addEventListener("click", () => {
  chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
    const active = tabs && tabs[0];
    if (active && active.url) {
      sendUrlToApp(active.url);
    } else {
      errBox.textContent = "Could not read current tab URL.";
    }
  });
});

checkHealth();
loadList();
renderLast();
