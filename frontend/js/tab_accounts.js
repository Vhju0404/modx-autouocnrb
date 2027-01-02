// Tab 1: Accounts Management, Rolling Batch Strip, Filter Pills, Bulk Actions & Live Status Table.
(function (W) {
  const S = W.NRB_STATE;
  const U = W.NRB_UTIL;
  const API = W.NRB_API;

  let mounted = false;

  function mount() {
    const el = document.getElementById('tab-accounts');
    if (!el || mounted) return;
    mounted = true;
    el.innerHTML = `
      <!-- Thanh chạy cuốn chiếu -->
      <div class="batch-strip" id="batchStrip">
        <div class="batch-left">
          <button class="btn btn-emerald" id="btnBatchToggle" type="button">Bật Chạy Cuốn Chiếu</button>
          <select class="select-sm" id="batchMode" title="Chế độ mở cho lượt cuốn chiếu">
            <option value="hidden">Chế độ: Ẩn (Rust IOCP)</option>
            <option value="visible">Chế độ: Hiện (Win32)</option>
          </select>
          <label class="batch-lbl">Số luồng
            <input class="input input-num-sm" id="batchThreads" type="number" min="1" max="200" value="5" />
          </label>
          <label class="batch-lbl">Từ #
            <input class="input input-num-sm" id="batchFrom" type="number" min="1" value="1" />
          </label>
          <label class="batch-lbl">Đến #
            <input class="input input-num-sm" id="batchTo" type="number" min="0" value="0" title="0 = chạy hết danh sách" />
          </label>
        </div>
        <div class="batch-right">
          <span class="batch-status" id="batchStatusText">Đang nghỉ</span>
        </div>
      </div>

      <!-- Thanh lọc & thao tác -->
      <div class="toolbar-card">
        <div class="filter-pills" id="accFilterPills">
          <button class="filter-pill active" data-st="all" type="button">Tất cả (<span id="cntAll">0</span>)</button>
          <button class="filter-pill" data-st="running" type="button">Đang chạy (<span id="cntRun">0</span>)</button>
          <button class="filter-pill" data-st="done" type="button">Hoàn thành (<span id="cntDone">0</span>)</button>
          <button class="filter-pill" data-st="error" type="button">Báo đỏ (<span id="cntErr">0</span>)</button>
        </div>
        <div class="toolbar-group">
          <input class="input input-sm" id="accSearchInput" placeholder="Tìm tk / nhân vật / ghi chú..." style="width:190px" />
          <select class="select-sm" id="accSvFilter"><option value="all">Mọi Server</option></select>
          <button class="btn btn-sm btn-sky" id="btnAddOneAcc" type="button">+ Thêm Acc</button>
          <button class="btn btn-sm btn-gold" id="btnImportAcc" type="button">+ Nhập Nhiều</button>
          <button class="btn btn-sm btn-secondary" id="btnClearWarnAll" type="button" title="Đưa các acc Báo Đỏ / Done về trạng thái sẵn sàng">Xóa Cờ</button>
          <button class="btn btn-sm btn-secondary" id="btnResetDailyAll" type="button" title="Reset bộ đếm lượt ước trong ngày & cooldown">Reset Ngày</button>
        </div>
      </div>

      <!-- Thanh thao tác hàng loạt khi có dòng được tick -->
      <div class="bulk-bar hidden" id="bulkBar">
        <span id="bulkLabel">Đã chọn 0 tài khoản</span>
        <div class="toolbar-group">
          <button class="btn btn-xs btn-emerald" id="btnBulkStartHid" type="button">Chạy Ẩn</button>
          <button class="btn btn-xs btn-sky-soft" id="btnBulkStartVis" type="button">Chạy Hiện</button>
          <button class="btn btn-xs btn-secondary" id="btnBulkStop" type="button">Dừng</button>
          <button class="btn btn-xs btn-gold" id="btnBulkConfig" type="button">Cấu Hình Ước NRB</button>
          <button class="btn btn-xs btn-secondary" id="btnBulkClearWarn" type="button">Xóa Cờ</button>
          <button class="btn btn-xs btn-danger" id="btnBulkDel" type="button">Xóa Acc</button>
        </div>
      </div>

      <!-- Bảng tài khoản -->
      <div class="table-card">
        <div class="table-scroll">
          <table class="data-table">
            <thead>
              <tr>
                <th class="cb-col"><input type="checkbox" id="chkAllAcc" /></th>
                <th style="width:36px">#</th>
                <th>Tài Khoản · Nhân Vật</th>
                <th>Server · Vị Trí</th>
                <th>Điều Ước &amp; Mục Tiêu</th>
                <th>Nội Tại Nhận Được</th>
                <th>Túi [1958] · Ô Trống</th>
                <th>Tiến Độ Ước</th>
                <th>Proxy</th>
                <th>Trạng Thái Live</th>
                <th style="width:176px">Thao Tác</th>
              </tr>
            </thead>
            <tbody id="accountsTbody"></tbody>
          </table>
        </div>
      </div>`;

    bindEvents();
  }

  function bindEvents() {
    document.getElementById('btnBatchToggle').onclick = async () => {
      if (S.batch && S.batch.running) {
        const res = await API.stopBatch();
        if (res.ok) U.toast('Đã tắt tự mở thêm cuốn chiếu', 'info');
      } else {
        const res = await API.startBatch({
          mode: document.getElementById('batchMode').value,
          maxThreads: parseInt(document.getElementById('batchThreads').value, 10) || 5,
          fromIdx: parseInt(document.getElementById('batchFrom').value, 10) || 1,
          toIdx: parseInt(document.getElementById('batchTo').value, 10) || 0
        });
        if (res.ok) U.toast('Đã bật chạy cuốn chiếu', 'ok');
        else U.toast(res.err || 'Lỗi bật cuốn chiếu', 'err');
      }
      W.NRB_APP.refreshNow();
    };

    document.querySelectorAll('#accFilterPills .filter-pill').forEach((btn) => {
      btn.onclick = () => {
        S.accFilter = btn.getAttribute('data-st') || 'all';
        render();
      };
    });

    document.getElementById('accSearchInput').oninput = (e) => {
      S.accSearch = (e.target.value || '').trim().toLowerCase();
      render();
    };
    document.getElementById('accSvFilter').onchange = (e) => {
      S.accServerFilter = e.target.value;
      render();
    };

    document.getElementById('btnAddOneAcc').onclick = () => W.NRB_MODALS.openAccountModal(null);
    document.getElementById('btnImportAcc').onclick = () => W.NRB_MODALS.openImportModal();
    document.getElementById('btnClearWarnAll').onclick = async () => {
      await API.clearWarn([]);
      U.toast('Đã xóa cờ Done / Báo đỏ toàn bộ danh sách', 'ok');
      W.NRB_APP.refreshNow();
    };
    document.getElementById('btnResetDailyAll').onclick = async () => {
      await API.resetDaily([]);
      U.toast('Đã reset bộ đếm lượt ước ngày', 'ok');
      W.NRB_APP.refreshNow();
    };

    document.getElementById('chkAllAcc').onchange = (e) => {
      const visible = getFilteredAccounts();
      if (e.target.checked) visible.forEach((a) => S.selectedIds.add(a.id));
      else visible.forEach((a) => S.selectedIds.delete(a.id));
      render();
    };

    document.getElementById('btnBulkStartHid').onclick = () => runSelected('hidden');
    document.getElementById('btnBulkStartVis').onclick = () => runSelected('visible');
    document.getElementById('btnBulkStop').onclick = async () => {
      const ids = Array.from(S.selectedIds);
      if (!ids.length) return;
      await API.stopRun(ids);
      U.toast(`Đã dừng ${ids.length} tài khoản`, 'info');
      W.NRB_APP.refreshNow();
    };
    document.getElementById('btnBulkConfig').onclick = () => {
      const ids = Array.from(S.selectedIds);
      if (!ids.length) return;
      W.NRB_TAB_CONFIG.openForIds(ids);
      W.NRB_APP.switchTab('config');
    };
    document.getElementById('btnBulkClearWarn').onclick = async () => {
      const ids = Array.from(S.selectedIds);
      if (!ids.length) return;
      await API.clearWarn(ids);
      U.toast(`Đã xóa cờ cho ${ids.length} tài khoản`, 'ok');
      W.NRB_APP.refreshNow();
    };
    document.getElementById('btnBulkDel').onclick = async () => {
      const ids = Array.from(S.selectedIds);
      if (!ids.length || !confirm(`Xóa ${ids.length} tài khoản đã chọn?`)) return;
      await API.deleteAccounts(ids);
      ids.forEach((id) => S.selectedIds.delete(id));
      U.toast(`Đã xóa ${ids.length} tài khoản`, 'ok');
      W.NRB_APP.refreshNow();
    };
  }

  async function runSelected(mode) {
    const ids = Array.from(S.selectedIds);
    if (!ids.length) return;
    const res = await API.startRun(ids, mode);
    U.toast(`Đã mở ${res.started || 0}/${ids.length} acc (${mode === 'visible' ? 'Hiện' : 'Ẩn'})`, res.ok ? 'ok' : 'err');
    W.NRB_APP.refreshNow();
  }

  function getFilteredAccounts() {
    return (S.accounts || []).filter((a) => {
      if (S.accFilter === 'running' && a.status !== 'running' && a.status !== 'starting') return false;
      if (S.accFilter === 'done' && a.status !== 'done') return false;
      if (S.accFilter === 'error' && !a.isError && a.status !== 'error') return false;
      if (S.accServerFilter !== 'all' && String(a.serverIndex) !== S.accServerFilter) return false;
      if (S.accSearch) {
        const hay = `${a.username} ${a.charName} ${a.note} ${a.serverName} ${a.intrinsic || ''} ${a.reason}`.toLowerCase();
        if (!hay.includes(S.accSearch)) return false;
      }
      return true;
    });
  }

  function syncServerDropdown() {
    const sel = document.getElementById('accSvFilter');
    if (!sel || sel.options.length > 1 || !S.catalogs.servers.length) return;
    S.catalogs.servers.forEach((sv) => {
      const opt = document.createElement('option');
      opt.value = String(sv.index);
      opt.textContent = sv.name;
      sel.appendChild(opt);
    });
  }

  function statusBadge(a) {
    if (a.isError || a.status === 'error') return '<span class="badge badge-red">BÁO ĐỎ</span>';
    if (a.status === 'done') return '<span class="badge badge-green">DONE</span>';
    if (a.status === 'running') {
      const m = a.activeMode === 'visible' ? 'HIỆN' : 'ẨN';
      return `<span class="badge badge-sky">${a.inGame ? 'IN-GAME' : 'ĐANG VÀO'} · ${m}</span>`;
    }
    if (a.status === 'starting') return '<span class="badge badge-gold">KHỞI CHẠY</span>';
    return '<span class="badge badge-muted">NGHỈ</span>';
  }

  function render() {
    mount();
    syncServerDropdown();

    const strip = document.getElementById('batchStrip');
    const bBtn = document.getElementById('btnBatchToggle');
    const bTxt = document.getElementById('batchStatusText');
    const runningBatch = Boolean(S.batch && S.batch.running);
    strip.classList.toggle('batch-active', runningBatch);
    bBtn.className = runningBatch ? 'btn btn-gold' : 'btn btn-emerald';
    bBtn.textContent = runningBatch ? 'Dừng Cuốn Chiếu' : 'Bật Chạy Cuốn Chiếu';
    bTxt.innerHTML = runningBatch
      ? `<span class="pulse-dot"></span> ${U.esc(S.batch.statusText || 'Đang chạy')}`
      : U.esc((S.batch && S.batch.statusText) || 'Đang nghỉ');

    const accs = S.accounts || [];
    const cntRun = accs.filter((a) => a.status === 'running' || a.status === 'starting').length;
    const cntDone = accs.filter((a) => a.status === 'done').length;
    const cntErr = accs.filter((a) => a.isError || a.status === 'error').length;
    document.getElementById('cntAll').textContent = accs.length;
    document.getElementById('cntRun').textContent = cntRun;
    document.getElementById('cntDone').textContent = cntDone;
    document.getElementById('cntErr').textContent = cntErr;

    document.querySelectorAll('#accFilterPills .filter-pill').forEach((btn) => {
      const st = btn.getAttribute('data-st');
      btn.className = 'filter-pill';
      if (st === S.accFilter) {
        btn.classList.add(st === 'error' ? 'active-err' : st === 'done' ? 'active-done' : 'active');
      }
    });

    const bulkBar = document.getElementById('bulkBar');
    if (S.selectedIds.size > 0) {
      bulkBar.classList.remove('hidden');
      document.getElementById('bulkLabel').textContent = `Đã chọn ${S.selectedIds.size} tài khoản`;
    } else {
      bulkBar.classList.add('hidden');
    }

    const rows = getFilteredAccounts();
    const tbody = document.getElementById('accountsTbody');
    if (!rows.length) {
      tbody.innerHTML = `<tr><td colspan="11"><div class="empty-box"><div class="empty-box-title">Chưa có tài khoản nào phù hợp</div>Bấm <b>+ Thêm Acc</b> hoặc <b>+ Nhập Nhiều</b> để bắt đầu cấu hình ước Ngọc Rồng Băng.</div></td></tr>`;
      return;
    }

    tbody.innerHTML = rows.map((a, idx) => {
      const isRun = a.status === 'running' || a.status === 'starting';
      const rowCls = (a.isError || a.status === 'error') ? 'row-error' : a.status === 'done' ? 'row-done' : isRun ? 'row-running' : '';
      const cd = U.fmtCooldown(a.nextWishAtMs);
      const slotWarn = a.inGame && a.freeSlots < 7;
      const zoneTxt = a.mapId >= 0 ? `${U.esc(a.mapName || ('Map ' + a.mapId))} · Khu ${a.zoneId >= 0 ? a.zoneId : '?'}` : 'Chưa vào map';
      const subGoal = a.nrb && a.nrb.fixedZoneEnabled
        ? `Khu cứng ${a.nrb.fixedZone}`
        : (a.nrb && a.nrb.avoidBoss ? 'Khu vắng · Né Boss' : 'Khu ít người');
      const intrText = (a.intrinsic || '').trim();
      const intrCell = intrText
        ? `<span class="badge badge-sky" style="max-width:210px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;display:inline-block" title="${U.esc(intrText)}">${U.esc(intrText)}</span>`
        : '<span class="text-muted">—</span>';

      return `<tr class="${rowCls}">
        <td class="cb-col"><input type="checkbox" class="row-chk" data-id="${U.esc(a.id)}" ${S.selectedIds.has(a.id) ? 'checked' : ''} /></td>
        <td class="mono text-muted">${idx + 1}</td>
        <td>
          <div class="cell-stack">
            <strong>${U.esc(U.maskUser(a.username))}</strong>
            <span class="text-dim" style="font-size:11.5px">${a.charName ? `${U.esc(a.charName)} · ${U.fmtPower(a.power)}` : (a.note ? U.esc(a.note) : 'Chưa đăng nhập')}</span>
          </div>
        </td>
        <td>
          <div class="cell-stack">
            <div class="cell-inline"><span class="sv-pill">${U.esc(a.serverName)}</span> <span class="text-muted" style="font-size:11px">${a.targetFps}fps · x${Number(a.gameSpeed || 1).toFixed(1)}</span></div>
            <span class="text-dim" style="font-size:11.5px">${zoneTxt}</span>
          </div>
        </td>
        <td>
          <div class="cell-stack">
            <span class="badge badge-gold" style="width:fit-content">${U.esc(U.wishShort(a.nrb))}</span>
            <span class="text-muted" style="font-size:11px">${U.esc(subGoal)}${a.note ? ' · ' + U.esc(a.note) : ''}</span>
          </div>
        </td>
        <td>${intrCell}</td>
        <td>
          <div class="cell-stack">
            <span class="mono">Túi: <b class="${a.pouchQty > 0 ? 'text-sky' : 'text-muted'}">${a.pouchQty}</b></span>
            <span class="mono ${slotWarn ? 'text-red' : 'text-dim'}" style="font-size:11.5px">Trống: <b>${a.freeSlots}</b> ô${slotWarn ? ' (!)' : ''}</span>
          </div>
        </td>
        <td style="white-space:nowrap">
          <div class="cell-stack">
            <span class="mono"><b>${a.dailyWishes}</b> hôm nay <span class="text-muted">· tổng ${a.totalWishes}</span></span>
            <div class="cell-inline">
              ${a.wish6Done ? '<span class="badge badge-purple">Ước 6 ✓</span>' : ''}
              ${cd ? `<span class="badge badge-orange mono">Hồi ${cd}</span>` : ''}
            </div>
          </div>
        </td>
        <td class="mono" style="font-size:11.5px;white-space:nowrap">${a.hasProxy ? `<span class="text-sky">${U.esc(a.proxyMasked)}</span>` : '<span class="text-muted">IP gốc</span>'}</td>
        <td>
          <div class="cell-stack">
            <div>${statusBadge(a)}</div>
            <span class="${(a.isError || a.status === 'error') ? 'text-red' : 'text-dim'}" style="font-size:11.5px;max-width:210px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap" title="${U.esc(a.reason || a.nrbState)}">${U.esc(a.reason || a.nrbState || 'Sẵn sàng')}</span>
          </div>
        </td>
        <td>
          <div class="row-actions">
            ${isRun
              ? `<button class="btn btn-xs btn-danger" data-act="stop" data-id="${U.esc(a.id)}" type="button">Dừng</button>`
              : `<button class="btn btn-xs btn-emerald" data-act="hid" data-id="${U.esc(a.id)}" type="button" title="Mở phiên Ẩn (Rust IOCP)">Ẩn</button>
                 <button class="btn btn-xs btn-sky-soft" data-act="vis" data-id="${U.esc(a.id)}" type="button" title="Mở cửa sổ Hiện (Win32)">Hiện</button>`}
            <button class="btn btn-xs btn-secondary" data-act="cfg" data-id="${U.esc(a.id)}" type="button" title="Cấu hình Ước NRB riêng">Cấu hình</button>
            <button class="btn btn-xs btn-ghost" data-act="edit" data-id="${U.esc(a.id)}" type="button" title="Sửa tài khoản">Sửa</button>
          </div>
        </td>
      </tr>`;
    }).join('');

    tbody.querySelectorAll('.row-chk').forEach((chk) => {
      chk.onchange = () => {
        const id = chk.getAttribute('data-id');
        if (chk.checked) S.selectedIds.add(id); else S.selectedIds.delete(id);
        render();
      };
    });

    tbody.querySelectorAll('[data-act]').forEach((btn) => {
      btn.onclick = async () => {
        const act = btn.getAttribute('data-act');
        const id = btn.getAttribute('data-id');
        const acc = S.accounts.find((x) => x.id === id);
        if (act === 'hid') {
          const r = await API.startRun([id], 'hidden');
          if (!r.ok && r.errors && r.errors.length) U.toast(r.errors[0], 'err');
          W.NRB_APP.refreshNow();
        } else if (act === 'vis') {
          const r = await API.startRun([id], 'visible');
          if (!r.ok && r.errors && r.errors.length) U.toast(r.errors[0], 'err');
          W.NRB_APP.refreshNow();
        } else if (act === 'stop') {
          await API.stopRun([id]);
          W.NRB_APP.refreshNow();
        } else if (act === 'cfg') {
          W.NRB_TAB_CONFIG.openForIds([id]);
          W.NRB_APP.switchTab('config');
        } else if (act === 'edit' && acc) {
          W.NRB_MODALS.openAccountModal(acc);
        }
      };
    });
  }

  W.NRB_TAB_ACCOUNTS = { render };
})(window);
