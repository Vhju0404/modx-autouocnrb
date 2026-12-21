// Tab 4: Persisted Wish History & Audit Log with CSV Export.
(function (W) {
  const S = W.NRB_STATE;
  const U = W.NRB_UTIL;
  const API = W.NRB_API;

  let mounted = false;

  function mount() {
    const el = document.getElementById('tab-history');
    if (!el || mounted) return;
    mounted = true;
    el.innerHTML = `
      <div class="toolbar-card">
        <div class="toolbar-group">
          <input class="input input-sm" id="histSearch" placeholder="Tìm tài khoản / chi tiết..." style="width:220px" />
          <select class="select-sm" id="histStatus">
            <option value="ALL">Mọi kết quả</option>
            <option value="DONE">Đạt mục tiêu (DONE)</option>
            <option value="WISH">Lượt ước (WISH)</option>
            <option value="ERROR">Báo đỏ (ERROR)</option>
          </select>
        </div>
        <div class="toolbar-group">
          <a class="btn btn-sm btn-emerald" href="/api/history/export.csv" style="text-decoration:none">Xuất CSV Excel</a>
          <button class="btn btn-sm btn-danger-outline" id="btnClearHist" type="button">Xóa Lịch Sử</button>
        </div>
      </div>

      <div class="table-card">
        <div class="table-scroll">
          <table class="data-table">
            <thead>
              <tr>
                <th style="width:155px">Thời Gian</th>
                <th>Tài Khoản</th>
                <th style="width:110px">Server</th>
                <th style="width:95px">Điều Ước</th>
                <th style="width:100px">Kết Quả</th>
                <th>Chi Tiết</th>
              </tr>
            </thead>
            <tbody id="historyTbody"></tbody>
          </table>
        </div>
      </div>`;

    document.getElementById('histSearch').oninput = (e) => {
      S.histSearch = (e.target.value || '').trim().toLowerCase();
      render();
    };
    document.getElementById('histStatus').onchange = (e) => {
      S.histFilter = e.target.value;
      render();
    };
    document.getElementById('btnClearHist').onclick = async () => {
      if (!confirm('Xóa toàn bộ lịch sử ước đã lưu?')) return;
      await API.clearHistory();
      U.toast('Đã xóa lịch sử ước', 'info');
      W.NRB_APP.refreshNow();
    };
  }

  function render() {
    mount();
    const list = (S.history || []).filter((h) => {
      if (S.histFilter !== 'ALL' && h.status !== S.histFilter) return false;
      if (S.histSearch) {
        const hay = `${h.account} ${h.serverName} ${h.detail}`.toLowerCase();
        if (!hay.includes(S.histSearch)) return false;
      }
      return true;
    });
    const tbody = document.getElementById('historyTbody');
    if (!list.length) {
      tbody.innerHTML = '<tr><td colspan="6"><div class="empty-box"><div class="empty-box-title">Chưa có bản ghi lịch sử ước</div>Mọi lượt ước, hoàn thành mục tiêu (DONE) và lỗi báo đỏ sẽ tự động lưu tại đây.</div></td></tr>';
      return;
    }
    tbody.innerHTML = list.map((h) => {
      const badge = h.status === 'DONE'
        ? '<span class="badge badge-green">DONE</span>'
        : h.status === 'ERROR'
          ? '<span class="badge badge-red">BÁO ĐỎ</span>'
          : '<span class="badge badge-sky">Ước</span>';
      return `<tr>
        <td class="mono text-muted" style="font-size:11.5px">${U.esc(h.time)}</td>
        <td><strong>${U.esc(U.maskUser(h.account))}</strong></td>
        <td><span class="sv-pill">${U.esc(h.serverName)}</span></td>
        <td class="mono">Ước ${h.wishMode || '-'}</td>
        <td>${badge}</td>
        <td>${U.esc(h.detail)}</td>
      </tr>`;
    }).join('');
  }

  W.NRB_TAB_HISTORY = { render };
})(window);
