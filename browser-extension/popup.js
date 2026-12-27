const RUSTIDM_API = "http://127.0.0.1:45678";
const toggle = document.getElementById("toggle");
const statusEl = document.getElementById("status");
const lastBox = document.getElementById("lastBox");
const errBox = document.getElementById("errBox");
const manualUrl = document.getElementById("manualUrl");
const sendBtn = document.getElementById("sendBtn");
const recheckBtn = document.getElementById("recheckBtn");

function renderLast() {
  chrome.storage.local.get({ lastEvent: "", lastError: "", lastTime: "" }, (res) => {
    if (res.lastEvent) {
      lastBox.textContent = `[${res.lastTime}] ${res.lastEvent}`;
    } else {
      lastBox.textContent = "No recent downloads intercepted yet.";
    }
    errBox.textContent = res.lastError ? `Last error: ${res.lastError}` : "";
  });
}

function checkHealth() {
  statusEl.textContent = "Checking RustIDM...";
  statusEl.className = "status";
  fetch(`${RUSTIDM_API}/health`)
    .then((r) => r.json())
    .then((data) => {
      if (data.status === "ok") {
        statusEl.textContent = data.enabled
          ? "● Connected to RustIDM (Active)"
          : "● Connected (Auto-Capture Paused)";
        statusEl.className = data.enabled ? "status ok" : "status off";
      } else {
        statusEl.textContent = "○ Unexpected response from RustIDM";
        statusEl.className = "status off";
      }
    })
    .catch(() => {
      statusEl.textContent = "○ RustIDM Pro is not running (port 45678)";
      statusEl.className = "status off";
    });
}

chrome.storage.local.get({ enabled: true }, (res) => {
  toggle.checked = res.enabled;
});

toggle.addEventListener("change", () => {
  chrome.storage.local.set({ enabled: toggle.checked });
});

recheckBtn.addEventListener("click", () => {
  checkHealth();
  renderLast();
});

sendBtn.addEventListener("click", () => {
  const url = manualUrl.value.trim();
  const lower = url.toLowerCase();
  if (
    !lower.startsWith("http://") &&
    !lower.startsWith("https://") &&
    !lower.startsWith("magnet:")
  ) {
    errBox.textContent = "Enter a valid http://, https://, or magnet: link.";
    return;
  }
  errBox.textContent = "";
  sendBtn.disabled = true;
  chrome.runtime.sendMessage({ type: "send_url", url }, (res) => {
    sendBtn.disabled = false;
    if (res && res.ok) {
      manualUrl.value = "";
      statusEl.textContent = "✓ Sent to RustIDM Pro!";
      statusEl.className = "status ok";
    } else {
      errBox.textContent = (res && res.reason) || "Failed to send URL.";
    }
    renderLast();
  });
});

checkHealth();
renderLast();
