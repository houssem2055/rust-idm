const toggle = document.getElementById("toggle");
const statusEl = document.getElementById("status");

chrome.storage.local.get({ enabled: true }, (res) => {
  toggle.checked = res.enabled;
});

toggle.addEventListener("change", () => {
  chrome.storage.local.set({ enabled: toggle.checked });
});

fetch("http://127.0.0.1:45678/health")
  .then((r) => r.json())
  .then((data) => {
    if (data.status === "ok") {
      statusEl.textContent = data.enabled
        ? "● Connected to RustIDM (Active)"
        : "● Connected (Auto-Capture Paused)";
      statusEl.className = data.enabled ? "status ok" : "status off";
    }
  })
  .catch(() => {
    statusEl.textContent = "○ RustIDM is not running";
    statusEl.className = "status off";
  });
