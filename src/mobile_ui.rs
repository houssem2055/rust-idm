pub const MANIFEST_JSON: &str = r##"{
  "name": "RustIDM Pro Mobile",
  "short_name": "RustIDM",
  "description": "Control RustIDM Pro downloads & torrents from your phone",
  "start_url": "/",
  "display": "standalone",
  "background_color": "#0f111a",
  "theme_color": "#0f111a",
  "icons": [
    {
      "src": "/icon.svg",
      "sizes": "any",
      "type": "image/svg+xml",
      "purpose": "any maskable"
    }
  ]
}"##;

pub const ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <rect width="128" height="128" rx="28" fill="#121624" stroke="#3b82f6" stroke-width="6"/>
  <line x1="64" y1="28" x2="64" y2="78" stroke="#22d3ee" stroke-width="10" stroke-linecap="round"/>
  <polyline points="40,58 64,82 88,58" fill="none" stroke="#3b82f6" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"/>
  <line x1="34" y1="100" x2="94" y2="100" stroke="#10b981" stroke-width="9" stroke-linecap="round"/>
</svg>"##;

pub const SERVICE_WORKER_JS: &str = r##"const CACHE = "rustidm-pwa-v1";
self.addEventListener("install", (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(["/", "/manifest.json", "/icon.svg"])));
  self.skipWaiting();
});
self.addEventListener("activate", (e) => {
  e.waitUntil(self.clients.claim());
});
self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== "GET" || url.pathname === "/list" || url.pathname === "/health") {
    return;
  }
  e.respondWith(fetch(e.request).catch(() => caches.match(e.request)));
});
"##;

pub const MOBILE_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
  <meta name="theme-color" content="#0f111a" />
  <meta name="apple-mobile-web-app-capable" content="yes" />
  <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent" />
  <link rel="manifest" href="/manifest.json" />
  <link rel="icon" href="/icon.svg" type="image/svg+xml" />
  <link rel="apple-touch-icon" href="/icon.svg" />
  <title>RustIDM Pro Mobile</title>
  <style>
    :root {
      --bg: #0f111a;
      --sidebar: #141824;
      --surface: #1a1f2e;
      --card: #202638;
      --border: #303850;
      --blue: #3b82f6;
      --cyan: #22d3ee;
      --purple: #8b5cf6;
      --green: #10b981;
      --amber: #f59e0b;
      --red: #ef4444;
      --text: #f1f5f9;
      --muted: #94a3b8;
    }
    * { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
    body {
      margin: 0;
      font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
      background: var(--bg);
      color: var(--text);
      padding-bottom: calc(88px + env(safe-area-inset-bottom));
    }
    header {
      position: sticky;
      top: 0;
      z-index: 20;
      background: rgba(20, 24, 36, 0.94);
      backdrop-filter: blur(12px);
      border-bottom: 1px solid var(--border);
      padding: calc(12px + env(safe-area-inset-top)) 16px 12px;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
    }
    .brand { display: flex; align-items: center; gap: 10px; }
    .brand img { width: 32px; height: 32px; }
    .brand h1 { margin: 0; font-size: 17px; font-weight: 700; }
    .brand small { display: block; font-size: 11px; color: var(--cyan); }
    .pill {
      font-size: 12px;
      font-weight: 600;
      padding: 6px 10px;
      border-radius: 999px;
      background: var(--surface);
      border: 1px solid var(--border);
      white-space: nowrap;
    }
    .pill.online { color: var(--green); border-color: rgba(16,185,129,0.5); }
    .pill.offline { color: var(--red); border-color: rgba(239,68,68,0.5); }

    .summary {
      display: grid;
      grid-template-columns: repeat(3, 1fr);
      gap: 8px;
      padding: 12px 16px 6px;
    }
    .stat {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 10px;
      text-align: center;
    }
    .stat .val { font-size: 15px; font-weight: 700; color: var(--cyan); }
    .stat .lbl { font-size: 11px; color: var(--muted); margin-top: 2px; }

    .filters {
      display: flex;
      gap: 8px;
      overflow-x: auto;
      padding: 8px 16px 10px;
      scrollbar-width: none;
    }
    .filters::-webkit-scrollbar { display: none; }
    .chip {
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--text);
      padding: 7px 14px;
      border-radius: 999px;
      font-size: 13px;
      font-weight: 500;
      white-space: nowrap;
      cursor: pointer;
    }
    .chip.active { background: var(--blue); border-color: var(--blue); color: #fff; }
    .chip.torrent.active { background: var(--purple); border-color: var(--purple); }

    main { padding: 4px 16px 16px; display: flex; flex-direction: column; gap: 10px; }
    .card {
      background: var(--card);
      border: 1px solid var(--border);
      border-radius: 14px;
      padding: 14px;
    }
    .card-top { display: flex; align-items: flex-start; gap: 8px; }
    .badge {
      font-size: 10px;
      font-weight: 700;
      padding: 3px 7px;
      border-radius: 6px;
      color: #fff;
      background: var(--blue);
      flex-shrink: 0;
      margin-top: 2px;
    }
    .badge.torr { background: var(--purple); }
    .fname {
      font-size: 14px;
      font-weight: 600;
      word-break: break-word;
      line-height: 1.3;
    }
    .status-line { font-size: 12px; color: var(--muted); margin-top: 4px; }
    .status-dl { color: var(--cyan); }
    .status-torr { color: var(--purple); }
    .status-ok { color: var(--green); }
    .status-pause { color: var(--amber); }
    .status-err { color: var(--red); }

    .bar-track {
      height: 8px;
      background: var(--sidebar);
      border-radius: 999px;
      overflow: hidden;
      margin: 10px 0 8px;
    }
    .bar-fill {
      height: 100%;
      background: var(--cyan);
      border-radius: 999px;
      transition: width 0.25s ease;
    }
    .bar-fill.ok { background: var(--green); }
    .bar-fill.pause { background: var(--amber); }
    .bar-fill.err { background: var(--red); }
    .bar-fill.torr { background: var(--purple); }

    .meta {
      display: flex;
      justify-content: space-between;
      flex-wrap: wrap;
      gap: 6px;
      font-size: 12px;
      color: var(--muted);
    }
    .actions {
      display: flex;
      gap: 8px;
      margin-top: 12px;
    }
    .btn {
      flex: 1;
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--text);
      border-radius: 10px;
      padding: 10px;
      font-size: 13px;
      font-weight: 600;
      cursor: pointer;
    }
    .btn.primary { background: var(--blue); border-color: var(--blue); color: #fff; }
    .btn.danger { color: var(--red); border-color: rgba(239,68,68,0.4); }
    .btn:active { transform: scale(0.98); }

    .empty {
      text-align: center;
      color: var(--muted);
      padding: 48px 20px;
      font-size: 14px;
    }

    .fab {
      position: fixed;
      right: 18px;
      bottom: calc(18px + env(safe-area-inset-bottom));
      width: 58px;
      height: 58px;
      border-radius: 50%;
      border: none;
      background: linear-gradient(135deg, var(--blue), var(--purple));
      color: #fff;
      font-size: 30px;
      font-weight: 300;
      box-shadow: 0 8px 24px rgba(59,130,246,0.45);
      cursor: pointer;
      z-index: 30;
    }

    .modal-bg {
      display: none;
      position: fixed;
      inset: 0;
      background: rgba(0,0,0,0.65);
      z-index: 40;
      align-items: flex-end;
      justify-content: center;
    }
    .modal-bg.open { display: flex; }
    .modal {
      width: 100%;
      max-width: 520px;
      background: var(--sidebar);
      border-top: 1px solid var(--border);
      border-radius: 20px 20px 0 0;
      padding: 20px 18px calc(22px + env(safe-area-inset-bottom));
    }
    .modal h2 { margin: 0 0 12px; font-size: 17px; }
    label { display: block; font-size: 12px; color: var(--muted); margin: 10px 0 5px; }
    input[type="text"], input[type="url"], select {
      width: 100%;
      padding: 12px;
      border-radius: 10px;
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--text);
      font-size: 14px;
    }
    .err-msg { color: var(--red); font-size: 12px; margin-top: 8px; }
    .modal-actions { display: flex; gap: 10px; margin-top: 16px; }
    .toast {
      position: fixed;
      left: 50%;
      bottom: calc(88px + env(safe-area-inset-bottom));
      transform: translateX(-50%);
      background: var(--card);
      border: 1px solid var(--cyan);
      color: var(--text);
      padding: 10px 16px;
      border-radius: 999px;
      font-size: 13px;
      display: none;
      z-index: 50;
    }
  </style>
</head>
<body>
  <header>
    <div class="brand">
      <img src="/icon.svg" alt="RustIDM" />
      <div>
        <h1>RustIDM Pro</h1>
        <small>Mobile Remote</small>
      </div>
    </div>
    <div style="display:flex;align-items:center;gap:8px;">
      <select id="langSel" aria-label="Language" style="width:auto;padding:5px 8px;border-radius:999px;font-size:12px;background:var(--surface);color:var(--text);border:1px solid var(--border);">
        <option value="en">EN</option>
        <option value="ar">AR</option>
        <option value="fr">FR</option>
        <option value="es">ES</option>
        <option value="de">DE</option>
        <option value="pt">PT</option>
        <option value="tr">TR</option>
        <option value="ru">RU</option>
        <option value="zh">ZH</option>
        <option value="hi">HI</option>
        <option value="bn">BN</option>
        <option value="ur">UR</option>
        <option value="fa">FA</option>
        <option value="id">ID</option>
        <option value="ja">JA</option>
        <option value="ko">KO</option>
        <option value="it">IT</option>
        <option value="nl">NL</option>
        <option value="pl">PL</option>
        <option value="vi">VI</option>
      </select>
      <div id="connPill" class="pill online">● Connected</div>
    </div>
  </header>

  <section class="summary">
    <div class="stat"><div id="statActive" class="val">0</div><div class="lbl">Active</div></div>
    <div class="stat"><div id="statTorrents" class="val" style="color:var(--purple)">0</div><div class="lbl">Torrents</div></div>
    <div class="stat"><div id="statDone" class="val" style="color:var(--green)">0</div><div class="lbl">Completed</div></div>
  </section>

  <nav class="filters" id="filters">
    <button class="chip active" data-f="all">All</button>
    <button class="chip" data-f="active">Active</button>
    <button class="chip torrent" data-f="torrent">Torrents</button>
    <button class="chip" data-f="paused">Paused</button>
    <button class="chip" data-f="done">Completed</button>
    <button class="chip" data-f="error">Errors</button>
  </nav>

  <main id="list">
    <div class="empty">Loading downloads...</div>
  </main>

  <button class="fab" id="openAdd" aria-label="Add download">+</button>

  <div class="modal-bg" id="modalBg">
    <div class="modal">
      <h2>Add Download or Torrent</h2>
      <label for="urlInput">URL (HTTP / HTTPS / magnet: / .torrent)</label>
      <input id="urlInput" type="text" placeholder="https://... or magnet:?xt=urn:btih:..." autocomplete="off" />

      <label for="nameInput">Custom Filename (optional)</label>
      <input id="nameInput" type="text" placeholder="Leave empty to auto-detect" autocomplete="off" />

      <label for="threadsInput">HTTP Connections (Threads)</label>
      <select id="threadsInput">
        <option value="4">4 threads</option>
        <option value="8" selected>8 threads</option>
        <option value="12">12 threads</option>
        <option value="16">16 threads</option>
      </select>

      <div id="addErr" class="err-msg"></div>
      <div class="modal-actions">
        <button class="btn" id="cancelAdd">Cancel</button>
        <button class="btn primary" id="submitAdd">Start Download</button>
      </div>
    </div>
  </div>

  <div id="toast" class="toast"></div>

  <script>
    if ("serviceWorker" in navigator) {
      navigator.serviceWorker.register("/sw.js").catch(() => {});
    }

    const I18N = {
      en: { all:"All", active:"Active", torrent:"Torrents", paused:"Paused", done:"Completed", error:"Errors", add:"Add Download or Torrent", start:"Start Download", cancel:"Cancel", online:"● Connected", offline:"○ Offline" },
      ar: { all:"الكل", active:"النشطة", torrent:"التورنت", paused:"متوقفة", done:"مكتملة", error:"أخطاء", add:"إضافة تحميل أو تورنت", start:"بدء التحميل", cancel:"إلغاء", online:"● متصل", offline:"○ غير متصل" },
      fr: { all:"Tous", active:"Actifs", torrent:"Torrents", paused:"En pause", done:"Terminés", error:"Erreurs", add:"Ajouter un téléchargement", start:"Démarrer", cancel:"Annuler", online:"● Connecté", offline:"○ Hors ligne" },
      es: { all:"Todas", active:"Activas", torrent:"Torrents", paused:"Pausadas", done:"Completadas", error:"Errores", add:"Añadir descarga o torrent", start:"Iniciar", cancel:"Cancelar", online:"● Conectado", offline:"○ Desconectado" },
      de: { all:"Alle", active:"Aktiv", torrent:"Torrents", paused:"Pausiert", done:"Fertig", error:"Fehler", add:"Download hinzufügen", start:"Starten", cancel:"Abbrechen", online:"● Verbunden", offline:"○ Offline" },
      pt: { all:"Todos", active:"Ativos", torrent:"Torrents", paused:"Pausados", done:"Concluídos", error:"Erros", add:"Adicionar download", start:"Iniciar", cancel:"Cancelar", online:"● Conectado", offline:"○ Offline" },
      tr: { all:"Tümü", active:"Aktif", torrent:"Torrentler", paused:"Duraklatıldı", done:"Tamamlandı", error:"Hatalar", add:"İndirme ekle", start:"Başlat", cancel:"İptal", online:"● Bağlı", offline:"○ Çevrimdışı" },
      ru: { all:"Все", active:"Активные", torrent:"Торренты", paused:"На паузе", done:"Завершены", error:"Ошибки", add:"Добавить загрузку", start:"Начать", cancel:"Отмена", online:"● Подключено", offline:"○ Офлайн" },
      zh: { all:"全部", active:"进行中", torrent:"种子", paused:"已暂停", done:"已完成", error:"错误", add:"添加下载或种子", start:"开始下载", cancel:"取消", online:"● 已连接", offline:"○ 离线" },
      hi: { all:"सभी", active:"सक्रिय", torrent:"टोरेंट", paused:"रुका हुआ", done:"पूर्ण", error:"त्रुटियां", add:"डाउनलोड जोड़ें", start:"शुरू करें", cancel:"रद्द करें", online:"● जुड़ा हुआ", offline:"○ ऑफ़लाइन" },
      bn: { all:"সব", active:"সক্রিয়", torrent:"টরেন্ট", paused:"বিরতি", done:"সম্পন্ন", error:"ত্রুটি", add:"ডাউনলোড যোগ করুন", start:"শুরু করুন", cancel:"বাতিল", online:"● সংযুক্ত", offline:"○ অফলাইন" },
      ur: { all:"سب", active:"فعال", torrent:"ٹورینٹس", paused:"رکا ہوا", done:"مکمل", error:"خرابیاں", add:"ڈاؤن لوڈ شامل کریں", start:"شروع کریں", cancel:"منسوخ", online:"● منسلک", offline:"○ آف لائن" },
      fa: { all:"همه", active:"فعال", torrent:"تورنت‌ها", paused:"متوقف", done:"تکمیل‌شده", error:"خطاها", add:"افزودن دانلود", start:"شروع", cancel:"لغو", online:"● متصل", offline:"○ آفلاین" },
      id: { all:"Semua", active:"Aktif", torrent:"Torrent", paused:"Dijeda", done:"Selesai", error:"Galat", add:"Tambah Unduhan", start:"Mulai", cancel:"Batal", online:"● Terhubung", offline:"○ Offline" },
      ja: { all:"すべて", active:"実行中", torrent:"トレント", paused:"一時停止", done:"完了", error:"エラー", add:"ダウンロード追加", start:"開始", cancel:"キャンセル", online:"● 接続中", offline:"○ オフライン" },
      ko: { all:"전체", active:"진행 중", torrent:"토렌트", paused:"일시정지", done:"완료", error:"오류", add:"다운로드 추가", start:"시작", cancel:"취소", online:"● 연결됨", offline:"○ 오프라인" },
      it: { all:"Tutti", active:"Attivi", torrent:"Torrent", paused:"In pausa", done:"Completati", error:"Errori", add:"Aggiungi download", start:"Avvia", cancel:"Annulla", online:"● Connesso", offline:"○ Offline" },
      nl: { all:"Alle", active:"Actief", torrent:"Torrents", paused:"Gepauzeerd", done:"Voltooid", error:"Fouten", add:"Download toevoegen", start:"Starten", cancel:"Annuleren", online:"● Verbonden", offline:"○ Offline" },
      pl: { all:"Wszystkie", active:"Aktywne", torrent:"Torrenty", paused:"Wstrzymane", done:"Ukończone", error:"Błędy", add:"Dodaj pobieranie", start:"Rozpocznij", cancel:"Anuluj", online:"● Połączono", offline:"○ Offline" },
      vi: { all:"Tất cả", active:"Đang tải", torrent:"Torrent", paused:"Tạm dừng", done:"Hoàn tất", error:"Lỗi", add:"Thêm tải xuống", start:"Bắt đầu", cancel:"Hủy", online:"● Đã kết nối", offline:"○ Ngoại tuyến" }
    };
    const langSel = document.getElementById("langSel");
    let curLang = localStorage.getItem("rustidm_lang") || (navigator.language || "en").slice(0, 2);
    if (!I18N[curLang]) curLang = "en";
    langSel.value = curLang;

    function applyLang() {
      const t = I18N[curLang] || I18N.en;
      document.documentElement.dir = ["ar", "ur", "fa"].includes(curLang) ? "rtl" : "ltr";
      document.querySelectorAll("#filters .chip").forEach((c) => {
        if (t[c.dataset.f]) c.textContent = t[c.dataset.f];
      });
      document.querySelector("#modalBg h2").textContent = t.add;
      document.getElementById("submitAdd").textContent = t.start;
      document.getElementById("cancelAdd").textContent = t.cancel;
    }
    langSel.addEventListener("change", () => {
      curLang = langSel.value;
      localStorage.setItem("rustidm_lang", curLang);
      applyLang();
      refresh();
    });
    applyLang();

    let filter = "all";
    let items = [];

    const listEl = document.getElementById("list");
    const pillEl = document.getElementById("connPill");
    const modalBg = document.getElementById("modalBg");
    const urlInput = document.getElementById("urlInput");
    const nameInput = document.getElementById("nameInput");
    const threadsInput = document.getElementById("threadsInput");
    const addErr = document.getElementById("addErr");
    const toastEl = document.getElementById("toast");

    function toast(msg) {
      toastEl.textContent = msg;
      toastEl.style.display = "block";
      setTimeout(() => { toastEl.style.display = "none"; }, 2400);
    }

    function fmtBytes(b) {
      if (!b || b <= 0) return "0 B";
      const u = ["B", "KB", "MB", "GB", "TB"];
      let i = 0, v = b;
      while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
      return i === 0 ? `${b} B` : `${v.toFixed(2)} ${u[i]}`;
    }

    function statusKey(s) {
      if (typeof s === "string") return s;
      if (s && typeof s === "object" && "Error" in s) return "Error";
      return "Unknown";
    }

    function downloadedBytes(it) {
      if (it.kind === "Torrent") return it.downloaded_override || 0;
      return (it.segments || []).reduce((a, seg) => a + (seg.downloaded || 0), 0);
    }

    function extBadge(it) {
      if (it.kind === "Torrent") return "TORR";
      const parts = (it.filename || "").split(".");
      if (parts.length > 1) {
        const ext = parts.pop().toUpperCase();
        if (ext && ext.length <= 4) return ext;
      }
      return "FILE";
    }

    function esc(s) {
      return String(s || "").replace(/[&<>"']/g, (c) => ({
        "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"
      }[c]));
    }

    function render() {
      const activeCnt = items.filter((i) => ["Downloading", "Queued"].includes(statusKey(i.status))).length;
      const torrCnt = items.filter((i) => i.kind === "Torrent").length;
      const doneCnt = items.filter((i) => statusKey(i.status) === "Completed").length;
      document.getElementById("statActive").textContent = activeCnt;
      document.getElementById("statTorrents").textContent = torrCnt;
      document.getElementById("statDone").textContent = doneCnt;

      const filtered = items.filter((it) => {
        const st = statusKey(it.status);
        if (filter === "active") return st === "Downloading" || st === "Queued";
        if (filter === "torrent") return it.kind === "Torrent";
        if (filter === "paused") return st === "Paused";
        if (filter === "done") return st === "Completed";
        if (filter === "error") return st === "Error";
        return true;
      });

      if (filtered.length === 0) {
        listEl.innerHTML = `<div class="empty">No downloads here. Tap <b>+</b> to add a URL or magnet link.</div>`;
        return;
      }

      listEl.innerHTML = filtered.map((it) => {
        const st = statusKey(it.status);
        const isTorr = it.kind === "Torrent";
        const dl = downloadedBytes(it);
        const tot = it.total_size || 0;
        const pct = tot > 0 ? Math.min(100, (dl / tot) * 100) : (st === "Completed" ? 100 : 0);

        let stLabel = st, stCls = "", barCls = isTorr ? "torr" : "";
        if (st === "Downloading") {
          stLabel = isTorr ? "Torrenting" : `Downloading • ${(it.segments || []).length || it.num_threads} threads`;
          stCls = isTorr ? "status-torr" : "status-dl";
        } else if (st === "Completed") {
          stLabel = isTorr ? "Completed • Torrent" : "Completed";
          stCls = "status-ok"; barCls = "ok";
        } else if (st === "Paused") {
          stLabel = "Paused"; stCls = "status-pause"; barCls = "pause";
        } else if (st === "Error") {
          stLabel = `Error: ${(it.status && it.status.Error) || "Failed"}`;
          stCls = "status-err"; barCls = "err";
        }

        const canPause = st === "Downloading";
        const canResume = st === "Paused" || st === "Error" || st === "Queued";

        return `
          <div class="card">
            <div class="card-top">
              <span class="badge ${isTorr ? "torr" : ""}">${esc(extBadge(it))}</span>
              <div style="min-width:0;flex:1;">
                <div class="fname">${esc(it.filename)}</div>
                <div class="status-line ${stCls}">${esc(stLabel)}</div>
              </div>
            </div>
            <div class="bar-track"><div class="bar-fill ${barCls}" style="width:${pct.toFixed(1)}%"></div></div>
            <div class="meta">
              <span>${fmtBytes(dl)} / ${tot > 0 ? fmtBytes(tot) : "Unknown"}</span>
              <span>${pct.toFixed(1)}%</span>
            </div>
            <div class="actions">
              ${canPause ? `<button class="btn" onclick="act('/pause','${esc(it.id)}')">⏸ Pause</button>` : ""}
              ${canResume ? `<button class="btn primary" onclick="act('/resume','${esc(it.id)}')">▶ Resume</button>` : ""}
              <button class="btn danger" onclick="delItem('${esc(it.id)}','${esc(it.filename)}')">🗑 Delete</button>
            </div>
          </div>`;
      }).join("");
    }

    function apiHeaders(extra = {}) {
      const h = { ...extra };
      const pin = localStorage.getItem("rustidm_pin") || "";
      if (pin) h["X-RustIDM-Pin"] = pin;
      return h;
    }

    async function refresh() {
      if (document.hidden) return;
      try {
        const res = await fetch("/list", { headers: apiHeaders() });
        if (res.status === 401) {
          const entered = prompt("Enter RustIDM Pro Phone PIN:");
          if (entered !== null) {
            localStorage.setItem("rustidm_pin", entered.trim());
            refresh();
          }
          return;
        }
        if (!res.ok) throw new Error();
        items = await res.json();
        pillEl.textContent = "● Connected";
        pillEl.className = "pill online";
        render();
      } catch {
        pillEl.textContent = "○ Offline";
        pillEl.className = "pill offline";
      }
    }

    async function act(endpoint, id, extra = {}) {
      try {
        const r = await fetch(endpoint, {
          method: "POST",
          headers: apiHeaders({ "Content-Type": "application/json" }),
          body: JSON.stringify({ id, ...extra })
        });
        if (r.ok) {
          toast(endpoint === "/pause" ? "Paused" : endpoint === "/resume" ? "Resumed" : "Removed");
          refresh();
        }
      } catch {
        toast("Connection failed");
      }
    }

    function delItem(id, name) {
      if (confirm(`Remove "${name}" from list?`)) {
        act("/remove", id, { delete_file: false });
      }
    }

    document.getElementById("filters").addEventListener("click", (e) => {
      const btn = e.target.closest(".chip");
      if (!btn) return;
      document.querySelectorAll(".chip").forEach((c) => c.classList.remove("active"));
      btn.classList.add("active");
      filter = btn.dataset.f;
      render();
    });

    document.getElementById("openAdd").onclick = () => {
      addErr.textContent = "";
      modalBg.classList.add("open");
      urlInput.focus();
    };
    document.getElementById("cancelAdd").onclick = () => modalBg.classList.remove("open");
    modalBg.onclick = (e) => { if (e.target === modalBg) modalBg.classList.remove("open"); };

    document.getElementById("submitAdd").onclick = async () => {
      const url = urlInput.value.trim();
      const lower = url.toLowerCase();
      const valid = lower.startsWith("http://") || lower.startsWith("https://") || lower.startsWith("magnet:") || lower.split("?")[0].endsWith(".torrent");
      if (!valid) {
        addErr.textContent = "Enter a valid http://, https://, magnet: link, or .torrent URL.";
        return;
      }
      addErr.textContent = "";
      try {
        const r = await fetch("/add", {
          method: "POST",
          headers: apiHeaders({ "Content-Type": "application/json" }),
          body: JSON.stringify({
            url,
            filename: nameInput.value.trim() || null,
            threads: parseInt(threadsInput.value, 10) || 8
          })
        });
        if (!r.ok) {
          const data = await r.json().catch(() => ({}));
          addErr.textContent = data.error || `Failed (HTTP ${r.status})`;
          return;
        }
        urlInput.value = "";
        nameInput.value = "";
        modalBg.classList.remove("open");
        toast("✓ Sent to RustIDM Pro!");
        refresh();
      } catch {
        addErr.textContent = "Could not reach RustIDM Pro.";
      }
    };

    refresh();
    setInterval(refresh, 1200);
  </script>
</body>
</html>
"##;
