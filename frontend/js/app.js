// Main Application Bootstrap: Navigation, KPI Updates, Log Drawer, and 1s State Polling.
(function (W) {
  const S = W.NRB_STATE;
  const U = W.NRB_UTIL;
  const API = W.NRB_API;

  const TAB_HEADERS = {
    accounts: [
      'Quản Lý Tài Khoản Auto Ước Ngọc Rồng Băng',
      'Đảo Kamê (Map 5) · Tự mở Túi [1958] · Tự dọn hành trang · Fail-Closed Proxy'
    ],
    config: [
      'Cấu Hình Auto Ước Ngọc Rồng Băng (5 Nhóm)',
      'Đầy đủ 7 điều ước (kèm ĐƯ 6 Hồng Ngọc & ĐƯ 7 Giảm 200tr SM), lọc Chiêu 3&4 Đệ tử, 25 Nội tại & dọn hành trang 3 bậc'
    ],
    proxies: [
      'Quản Lý Kho Proxy (HTTP / SOCKS5 Fail-Closed)',
      'Kiểm tra sống TCP thật, đo ping và tự động phân bổ đều cho tài khoản'
    ],
    history: [
      'Lịch Sử Ước & Đối Soát Kết Quả',
      'Ghi nhận từng lượt ước, trạng thái Done mục tiêu và cảnh báo lỗi đỏ · Xuất CSV Excel'
    ],
    settings: [
      'Cài Đặt Chung & Tối Ưu VPS',
      'Số luồng cuốn chiếu, giãn nhịp mở tab, kích thước cửa sổ Win32 và giải phóng RAM'
    ]
  };

  let settingsBooted = false;
  let configBooted = false;

  function switchTab(tab) {
    S.activeTab = tab;
    document.querySelectorAll('#mainNav .nav-item').forEach((b) => {
      b.classList.toggle('active', b.getAttribute('data-tab') === tab);
    });
    document.querySelectorAll('.tab-panel').forEach((p) => {
      p.classList.toggle('active', p.id === 'tab-' + tab);
    });
    const meta = TAB_HEADERS[tab] || TAB_HEADERS.accounts;
    document.getElementById('pageTitle').textContent = meta[0];
    document.getElementById('pageHint').textContent = meta[1];
    renderActiveTab();
  }

  function renderActiveTab() {
    if (S.activeTab === 'accounts') W.NRB_TAB_ACCOUNTS.render();
    else if (S.activeTab === 'config') W.NRB_TAB_CONFIG.render(!configBooted);
    else if (S.activeTab === 'proxies') W.NRB_TAB_PROXIES.render();
    else if (S.activeTab === 'history') W.NRB_TAB_HISTORY.render();
    else if (S.activeTab === 'settings') W.NRB_TAB_SETTINGS.render(!settingsBooted);
    if (S.activeTab === 'config') configBooted = true;
    if (S.activeTab === 'settings') settingsBooted = true;
  }

  function updateKpisAndChrome() {
    const accs = S.accounts || [];
    const proxies = S.proxies || [];
    const hist = S.history || [];

    const totalPouches = accs.reduce((a, x) => a + Number(x.pouchQty || 0), 0);
    const accHasPouch = accs.filter((x) => Number(x.pouchQty || 0) > 0).length;
    const avgSlots = accs.length ? Math.round(accs.reduce((a, x) => a + Number(x.freeSlots || 0), 0) / accs.length) : 0;

    const sumDaily = accs.reduce((a, x) => a + Number(x.dailyWishes || 0), 0);
    const sumTotal = accs.reduce((a, x) => a + Number(x.totalWishes || 0), 0);
    const w6Count = accs.filter((x) => x.wish6Done).length;

    const runList = accs.filter((x) => x.status === 'running' || x.status === 'starting');
    const runHid = runList.filter((x) => x.activeMode !== 'visible').length;
    const runVis = runList.filter((x) => x.activeMode === 'visible').length;
    const doneCnt = accs.filter((x) => x.status === 'done').length;
    const errCnt = accs.filter((x) => x.isError || x.status === 'error').length;
    const livePx = proxies.filter((p) => p.live).length;

    document.getElementById('navCountAccounts').textContent = accs.length;
    document.getElementById('navCountProxies').textContent = `${livePx}/${proxies.length}`;
    document.getElementById('navCountHistory').textContent = hist.length;

    document.getElementById('kpiPouches').textContent = totalPouches;
    document.getElementById('kpiPouchesSub').textContent = `${accHasPouch} acc còn túi · TB ${avgSlots} ô trống`;
    document.getElementById('kpiDailyWishes').textContent = sumDaily;
    document.getElementById('kpiDailyWishesSub').textContent = `Tích lũy: ${sumTotal} · Ước 6 xong: ${w6Count}`;
    document.getElementById('kpiRunning').textContent = `${runList.length} / ${accs.length}`;
    document.getElementById('kpiRunningSub').textContent = `Ẩn IOCP: ${runHid} · Hiện Win32: ${runVis}`;
    document.getElementById('kpiDoneErr').textContent = `${doneCnt} / ${errCnt}`;
    document.getElementById('kpiDoneErrSub').textContent = `${doneCnt} đạt mục tiêu · ${errCnt} báo đỏ`;
    document.getElementById('kpiProxyRam').textContent = `${livePx} LIVE`;
    document.getElementById('kpiProxyRamSub').textContent = `RAM tổng: ${S.system.ramMb || 0} MB`;

    document.getElementById('connDot').className = 'status-dot ' + (S.online ? 'dot-online' : 'dot-offline');
    document.getElementById('connText').textContent = S.online ? 'Hub & Web Sẵn Sàng' : 'Mất kết nối QLTK';
    document.getElementById('portInfo').textContent = `Web :${S.system.httpPort || 20345} · Hub :${S.system.hubPort || 20344}`;
    document.getElementById('ramInfo').textContent = `RAM: ${S.system.ramMb || 0} MB · v${S.system.version || '1.0.0'}`;
  }

  function renderLogs() {
    const logs = S.logs || [];
    document.getElementById('logUnreadBadge').textContent = logs.length;
    document.getElementById('logCountPill').textContent = `${logs.length} dòng`;
    document.getElementById('logLatestPreview').textContent = logs.length ? logs[logs.length - 1] : '';

    const filtered = logs.filter((l) => {
      if (S.logFilter === 'DONE') return l.includes('[DONE]');
      if (S.logFilter === 'ERR') return l.includes('[ERR]') || l.includes('[MENU_DUMP]');
      if (S.logFilter === 'BATCH') return l.includes('[BATCH]') || l.includes('[PROXY]');
      return true;
    });
    const listEl = document.getElementById('logList');
    if (!filtered.length) {
      listEl.innerHTML = '<div class="text-muted" style="padding:8px 0">Chưa có dòng nhật ký nào.</div>';
      return;
    }
    listEl.innerHTML = filtered.slice(-150).map((line) => {
      let cls = 'log-line';
      if (line.includes('[DONE]')) cls += ' log-done';
      else if (line.includes('[ERR]') || line.includes('[MENU_DUMP]')) cls += ' log-err';
      else if (line.includes('[BATCH]') || line.includes('[PROXY]')) cls += ' log-batch';
      else if (line.includes('[HUB]') || line.includes('[HTTP]')) cls += ' log-hub';
      return `<div class="${cls}">${U.esc(line)}</div>`;
    }).join('');
    if (S.logOpen) listEl.scrollTop = listEl.scrollHeight;
  }

  function setLogOpen(open) {
    S.logOpen = open;
    const dr = document.getElementById('logDrawer');
    dr.classList.toggle('collapsed', !open);
    document.getElementById('btnCollapseLogs').textContent = open ? 'Thu gọn' : 'Mở rộng';
    if (open) renderLogs();
  }

  async function refreshNow() {
    try {
      const st = await API.getState();
      if (!st || !st.ok) {
        S.online = false;
        updateKpisAndChrome();
        return;
      }
      S.online = true;
      S.accounts = st.accounts || [];
      S.proxies = st.proxies || [];
      S.history = st.history || [];
      S.logs = st.logs || [];
      S.settings = st.settings || S.settings;
      S.defaultNrb = st.defaultNrb || S.defaultNrb;
      S.batch = st.batch || S.batch;
      S.system = st.system || S.system;

      // Sync batch thread input only on first load if user isn't editing it
      const thrEl = document.getElementById('batchThreads');
      if (thrEl && document.activeElement !== thrEl && S.batch && S.batch.maxThreads) {
        thrEl.value = S.batch.maxThreads;
      }

      updateKpisAndChrome();
      renderLogs();
      renderActiveTab();
    } catch (_) {
      S.online = false;
      updateKpisAndChrome();
    }
  }

  function wireChrome() {
    document.querySelectorAll('#mainNav .nav-item').forEach((btn) => {
      btn.onclick = () => switchTab(btn.getAttribute('data-tab'));
    });

    document.getElementById('btnStopAll').onclick = async () => {
      await API.stopAll();
      U.toast('Đã dừng toàn bộ tab game & cuốn chiếu', 'info');
      refreshNow();
    };
    document.getElementById('btnArrange').onclick = async () => {
      const r = await API.arrangeWindows();
      U.toast(`Đã xếp gọn ${r.arranged || 0} cửa sổ game Hiện`, 'info');
    };
    document.getElementById('btnTrimRam').onclick = async () => {
      const r = await API.trimRam();
      U.toast(`Đã dọn RAM: ${r.beforeMb || 0} MB → ${r.afterMb || 0} MB`, 'ok');
      refreshNow();
    };
    document.getElementById('btnTogglePrivacy').onclick = () => {
      S.privacy = !S.privacy;
      const b = document.getElementById('btnTogglePrivacy');
      b.classList.toggle('active-toggle', S.privacy);
      b.textContent = S.privacy ? 'Hiện Tên' : 'Ẩn Tên';
      renderActiveTab();
    };

    document.getElementById('btnToggleLogs').onclick = () => setLogOpen(!S.logOpen);
    document.getElementById('btnCollapseLogs').onclick = (e) => {
      e.stopPropagation();
      setLogOpen(!S.logOpen);
    };
    document.getElementById('logDrawerHead').onclick = (e) => {
      if (e.target.closest('select') || e.target.closest('button')) return;
      setLogOpen(!S.logOpen);
    };
    document.getElementById('logFilter').onchange = (e) => {
      S.logFilter = e.target.value;
      renderLogs();
    };
    document.getElementById('btnClearLogs').onclick = async (e) => {
      e.stopPropagation();
      await API.clearLogs();
      refreshNow();
    };
  }

  async function init() {
    wireChrome();
    try {
      const cat = await API.getCatalogs();
      if (cat && cat.ok) {
        S.catalogs.servers = cat.servers || [];
        S.catalogs.petSkill3 = cat.petSkill3 || [];
        S.catalogs.petSkill4 = cat.petSkill4 || [];
        S.catalogs.intrinsics = cat.intrinsics || [];
      }
    } catch (_) {}
    await refreshNow();
    setInterval(refreshNow, 1200);
  }

  W.NRB_APP = { switchTab, refreshNow };
  document.addEventListener('DOMContentLoaded', init);
})(window);
