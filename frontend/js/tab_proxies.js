// Tab 3: Fail-Closed Proxy Pool Management, Async Live TCP Check, and Even Account Assignment.
(function (W) {
  const S = W.NRB_STATE;
  const U = W.NRB_UTIL;
  const API = W.NRB_API;

  let mounted = false;

  function mount() {
    const el = document.getElementById('tab-proxies');
    if (!el || mounted) return;
    mounted = true;
    el.innerHTML = `
      <div class="cfg-grid" style="margin-bottom:12px">
        <div class="card">
          <div class="card-title"><span>Nhập Proxy Vào Kho (Fail-Closed)</span></div>
          <div class="field" style="margin-bottom:8px">
            <label>Dán danh sách mỗi dòng 1 proxy (<span class="mono">ip:port</span>, <span class="mono">ip:port:user:pass</span>, <span class="mono">http://...</span>, <span class="mono">socks5://...</span>)</label>
            <textarea class="textarea" id="pxImportText" rows="4" placeholder="103.1.2.3:8080:user:pass&#10;socks5://user:pass@103.4.5.6:1080"></textarea>
          </div>
          <div class="toolbar-group">
            <select class="select-sm" id="pxDefScheme">
              <option value="http">Mặc định: HTTP</option>
              <option value="socks5">Mặc định: SOCKS5</option>
            </select>
            <button class="btn btn-sm btn-sky" id="btnPxImport" type="button">+ Thêm Vào Kho</button>
          </div>
        </div>

        <div class="card">
          <div class="card-title card-title-gold"><span>Kiểm Tra Live &amp; Phân Bổ Tự Động</span></div>
          <div class="callout callout-sky" style="margin-bottom:10px">
            Chính sách <b>Fail-Closed</b>: Proxy lỗi/sai định dạng sẽ dừng phiên ngay, tuyệt đối không rơi về IP thật.
          </div>
          <div class="form-grid" style="margin-bottom:10px">
            <div class="field">
              <label>Tối đa số acc / 1 proxy (0 = chia đều)</label>
              <input class="input" id="pxMaxPer" type="number" min="0" max="50" value="0" />
            </div>
            <div class="field" style="justify-content:flex-end">
              <label style="display:flex;align-items:center;gap:6px;cursor:pointer">
                <input type="checkbox" id="pxOverwrite" style="accent-color:var(--sky)" /> Ghi đè cả acc đã có proxy
              </label>
            </div>
          </div>
          <div class="toolbar-group">
            <button class="btn btn-sm btn-emerald" id="btnPxCheck" type="button">Check Live Tất Cả</button>
            <button class="btn btn-sm btn-gold" id="btnPxAssign" type="button">Chia Đều Cho Acc</button>
            <button class="btn btn-sm btn-secondary" id="btnPxDelDie" type="button">Xóa Proxy DIE</button>
            <button class="btn btn-sm btn-danger-outline" id="btnPxDelAll" type="button">Xóa Hết</button>
          </div>
        </div>
      </div>

      <div class="table-card">
        <div class="table-scroll">
          <table class="data-table">
            <thead>
              <tr>
                <th style="width:40px">#</th>
                <th style="width:82px">Loại</th>
                <th>Địa Chỉ Proxy (đã che auth)</th>
                <th>Trạng Thái</th>
                <th>Ping</th>
                <th>Đang Gắn</th>
                <th style="width:90px">Thao Tác</th>
              </tr>
            </thead>
            <tbody id="proxyTbody"></tbody>
          </table>
        </div>
      </div>`;

    document.getElementById('btnPxImport').onclick = async () => {
      const ta = document.getElementById('pxImportText');
      if (!ta.value.trim()) { U.toast('Chưa dán danh sách proxy', 'err'); return; }
      const res = await API.importProxies(ta.value, document.getElementById('pxDefScheme').value);
      if (res.ok) {
        ta.value = '';
        U.toast(`Đã thêm ${res.added || 0} proxy (bỏ qua ${res.badLines || 0} dòng lỗi)`, 'ok');
        W.NRB_APP.refreshNow();
      } else {
        U.toast(res.err || 'Lỗi nhập proxy', 'err');
      }
    };

    document.getElementById('btnPxCheck').onclick = async () => {
      const btn = document.getElementById('btnPxCheck');
      btn.disabled = true;
      btn.textContent = 'Đang kiểm tra TCP...';
      const res = await API.checkProxies();
      btn.disabled = false;
      btn.textContent = 'Check Live Tất Cả';
      if (res.ok) {
        U.toast(`Check xong ${res.total || 0} proxy: ${res.live || 0} LIVE · ${res.die || 0} DIE`, 'ok');
        W.NRB_APP.refreshNow();
      } else {
        U.toast(res.err || 'Lỗi kiểm tra proxy', 'err');
      }
    };

    document.getElementById('btnPxAssign').onclick = async () => {
      const res = await API.assignProxies({
        ids: [],
        maxPerProxy: parseInt(document.getElementById('pxMaxPer').value, 10) || 0,
        overwrite: document.getElementById('pxOverwrite').checked
      });
      if (res.ok) {
        U.toast(`Đã gán proxy Live cho ${res.assigned || 0} tài khoản`, 'ok');
        W.NRB_APP.refreshNow();
      } else {
        U.toast(res.err || 'Lỗi phân bổ proxy', 'err');
      }
    };

    document.getElementById('btnPxDelDie').onclick = async () => {
      const res = await API.deleteDieProxies();
      U.toast(`Đã xóa ${res.removed || 0} proxy DIE`, 'info');
      W.NRB_APP.refreshNow();
    };

    document.getElementById('btnPxDelAll').onclick = async () => {
      if (!confirm('Xóa toàn bộ Kho Proxy?')) return;
      await API.deleteProxies([]);
      U.toast('Đã làm trống Kho Proxy', 'info');
      W.NRB_APP.refreshNow();
    };
  }

  function render() {
    mount();
    const list = S.proxies || [];
    const tbody = document.getElementById('proxyTbody');
    if (!list.length) {
      tbody.innerHTML = '<tr><td colspan="7"><div class="empty-box"><div class="empty-box-title">Kho Proxy đang trống</div>Dán danh sách HTTP / SOCKS5 ở khung trên để kiểm tra Live và chia đều cho acc.</div></td></tr>';
      return;
    }
    tbody.innerHTML = list.map((p, i) => {
      const badge = !p.checked
        ? '<span class="badge badge-muted">CHƯA CHECK</span>'
        : p.live
          ? '<span class="badge badge-green">LIVE</span>'
          : '<span class="badge badge-red">DIE</span>';
      const ping = p.checked && p.pingMs >= 0 ? `<span class="mono text-sky">${p.pingMs} ms</span>` : '<span class="text-muted">—</span>';
      return `<tr class="${p.checked && !p.live ? 'row-error' : ''}">
        <td class="mono text-muted">${i + 1}</td>
        <td><span class="badge ${p.scheme === 'SOCKS5' ? 'badge-purple' : 'badge-sky'}">${U.esc(p.scheme)}</span></td>
        <td class="mono">${U.esc(p.masked)}</td>
        <td>${badge}</td>
        <td>${ping}</td>
        <td class="mono">${p.assignedCount || 0} acc</td>
        <td><button class="btn btn-xs btn-danger-outline" data-del-px="${U.esc(p.id)}" type="button">Xóa</button></td>
      </tr>`;
    }).join('');

    tbody.querySelectorAll('[data-del-px]').forEach((btn) => {
      btn.onclick = async () => {
        await API.deleteProxies([btn.getAttribute('data-del-px')]);
        W.NRB_APP.refreshNow();
      };
    });
  }

  W.NRB_TAB_PROXIES = { render };
})(window);
