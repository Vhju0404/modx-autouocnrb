// Modals: Add/Edit Account, Bulk Import Accounts, Live RMS Item ID Picker.
(function (W) {
  const S = W.NRB_STATE;
  const U = W.NRB_UTIL;
  const API = W.NRB_API;

  function closeModal() {
    const root = document.getElementById('modalRoot');
    if (root) root.innerHTML = '';
  }

  function mountModal(title, bodyHtml, footHtml, wide) {
    const root = document.getElementById('modalRoot');
    if (!root) return null;
    root.innerHTML = `
      <div class="modal-backdrop" id="activeBackdrop">
        <div class="modal-dialog ${wide ? 'modal-lg' : ''}" role="dialog" aria-modal="true">
          <div class="modal-head">
            <div class="modal-title">${U.esc(title)}</div>
            <button class="modal-close" type="button" id="btnModalX">&times;</button>
          </div>
          <div class="modal-body">${bodyHtml}</div>
          <div class="modal-foot">${footHtml}</div>
        </div>
      </div>`;
    document.getElementById('btnModalX').onclick = closeModal;
    document.getElementById('activeBackdrop').onclick = (e) => {
      if (e.target && e.target.id === 'activeBackdrop') closeModal();
    };
    return root;
  }

  function serverOptions(selected) {
    return (S.catalogs.servers || [])
      .map((sv) => `<option value="${sv.index}" ${Number(sv.index) === Number(selected) ? 'selected' : ''}>${U.esc(sv.name)}</option>`)
      .join('');
  }

  function openAccountModal(acc) {
    const isEdit = Boolean(acc);
    const title = isEdit ? `Sửa Tài Khoản — ${acc.username}` : 'Thêm 1 Tài Khoản Mới';
    const body = `
      <div class="form-grid">
        <div class="field">
          <label>Tài khoản (Email / SĐT)</label>
          <input class="input" id="mAccUser" value="${U.esc(isEdit ? acc.username : '')}" placeholder="vd: nick01@gmail.com" />
        </div>
        <div class="field">
          <label>Mật khẩu ${isEdit ? '(bỏ trống = giữ nguyên)' : ''}</label>
          <input class="input" id="mAccPass" type="password" placeholder="${isEdit ? '••••••••' : 'Nhập mật khẩu'}" />
        </div>
        <div class="field">
          <label>Server</label>
          <select class="select" id="mAccSv">${serverOptions(isEdit ? acc.serverIndex : 0)}</select>
        </div>
        <div class="field">
          <label>Chế độ chạy mặc định</label>
          <select class="select" id="mAccMode">
            <option value="hidden" ${(!isEdit || acc.launchMode !== 'visible') ? 'selected' : ''}>Chạy Ẩn (Rust IOCP nhẹ RAM)</option>
            <option value="visible" ${(isEdit && acc.launchMode === 'visible') ? 'selected' : ''}>Chạy Hiện (Cửa sổ Win32)</option>
          </select>
        </div>
        <div class="field field-full">
          <label>Proxy riêng (để trống = chạy IP gốc hoặc chia từ Kho Proxy)</label>
          <input class="input mono" id="mAccProxy" value="${U.esc(isEdit ? acc.proxyMasked : '')}" placeholder="ip:port · ip:port:user:pass · socks5://user:pass@ip:port" />
          ${isEdit && acc.hasProxy ? '<span class="field-hint">Đang có proxy — để nguyên nếu không đổi, xóa trắng để gỡ proxy.</span>' : ''}
        </div>
        <div class="field">
          <label>FPS Tab Game (10–60)</label>
          <input class="input" id="mAccFps" type="number" min="10" max="60" value="${isEdit ? acc.targetFps : 15}" />
        </div>
        <div class="field">
          <label>Tốc độ game (1.0–4.0)</label>
          <input class="input" id="mAccSpd" type="number" step="0.1" min="1.0" max="4.0" value="${isEdit ? acc.gameSpeed : 1.0}" />
        </div>
        <div class="field field-full">
          <label>Ghi chú</label>
          <input class="input" id="mAccNote" value="${U.esc(isEdit ? acc.note : '')}" placeholder="vd: Đệ TDHS · Acc chính..." />
        </div>
      </div>`;
    const foot = `
      <button class="btn btn-secondary" type="button" id="mAccCancel">Đóng</button>
      <button class="btn btn-sky" type="button" id="mAccSave">${isEdit ? 'Lưu Thay Đổi' : 'Thêm Tài Khoản'}</button>`;
    mountModal(title, body, foot, false);
    document.getElementById('mAccCancel').onclick = closeModal;
    document.getElementById('mAccSave').onclick = async () => {
      const proxyVal = document.getElementById('mAccProxy').value.trim();
      const keepProxy = Boolean(isEdit && acc.hasProxy && proxyVal === acc.proxyMasked);
      const payload = {
        username: document.getElementById('mAccUser').value.trim(),
        password: document.getElementById('mAccPass').value,
        serverIndex: parseInt(document.getElementById('mAccSv').value, 10) || 0,
        launchMode: document.getElementById('mAccMode').value,
        proxySpec: keepProxy ? '' : proxyVal,
        keepProxy,
        targetFps: parseInt(document.getElementById('mAccFps').value, 10) || 15,
        gameSpeed: parseFloat(document.getElementById('mAccSpd').value) || 1.0,
        note: document.getElementById('mAccNote').value.trim()
      };
      const res = isEdit
        ? await API.editAccount(Object.assign({ id: acc.id }, payload))
        : await API.addAccount(payload);
      if (res.ok) {
        U.toast(isEdit ? 'Đã cập nhật tài khoản' : 'Đã thêm tài khoản mới', 'ok');
        closeModal();
        W.NRB_APP.refreshNow();
      } else {
        U.toast(res.err || 'Lỗi lưu tài khoản', 'err');
      }
    };
  }

  function openImportModal() {
    const body = `
      <div class="callout callout-sky">
        Mỗi dòng 1 tài khoản theo mẫu: <span class="mono">taikhoan|matkhau</span> hoặc <span class="mono">taikhoan|matkhau|serverIndex|proxy</span>.<br/>
        Tài khoản mới tự kế thừa <b>Cấu Hình Ước NRB Mặc Định</b> hiện tại.
      </div>
      <div class="form-grid">
        <div class="field">
          <label>Server mặc định (nếu dòng không ghi cột 3)</label>
          <select class="select" id="mImpSv">${serverOptions(0)}</select>
        </div>
        <div class="field">
          <label>Chế độ mở mặc định</label>
          <select class="select" id="mImpMode">
            <option value="hidden">Chạy Ẩn (Rust IOCP)</option>
            <option value="visible">Chạy Hiện (Win32)</option>
          </select>
        </div>
      </div>
      <div class="field">
        <label>Danh sách tài khoản</label>
        <textarea class="textarea" id="mImpText" rows="8" placeholder="acc01@gmail.com|matkhau123|0&#10;acc02@gmail.com|matkhau456|2|1.2.3.4:8080:u:p"></textarea>
      </div>`;
    const foot = `
      <button class="btn btn-secondary" type="button" id="mImpCancel">Hủy</button>
      <button class="btn btn-emerald" type="button" id="mImpGo">Nhập Danh Sách</button>`;
    mountModal('Nhập Hàng Loạt Tài Khoản', body, foot, false);
    document.getElementById('mImpCancel').onclick = closeModal;
    document.getElementById('mImpGo').onclick = async () => {
      const text = document.getElementById('mImpText').value;
      if (!text.trim()) { U.toast('Chưa dán danh sách tài khoản', 'err'); return; }
      const res = await API.importAccounts({
        text,
        serverIndex: parseInt(document.getElementById('mImpSv').value, 10) || 0,
        launchMode: document.getElementById('mImpMode').value
      });
      if (res.ok) {
        U.toast(`Đã nhập ${res.added || 0} tài khoản mới`, 'ok');
        closeModal();
        W.NRB_APP.refreshNow();
      } else {
        U.toast(res.err || 'Lỗi nhập tài khoản', 'err');
      }
    };
  }

  function openItemPickerModal(targetLabel, onPick) {
    const title = targetLabel ? `Tìm ID Vật Phẩm (RMS) → ${targetLabel}` : 'Tra Cứu ID Vật Phẩm Từ Dữ Liệu RMS Game';
    const body = `
      <div class="id-row">
        <input class="input" id="mItemQ" placeholder="Gõ tên vật phẩm hoặc ID (vd: 1958, keo noel, da nang cap, sieu than)..." autocomplete="off" />
        <button class="btn btn-sky-soft" type="button" id="mItemSearchBtn">Tìm</button>
      </div>
      <div class="field-hint">Dữ liệu đọc trực tiếp từ <span class="mono">data/shared/vj^n^ritem1.rs</span>. Các ID bất khả xâm phạm (1958, 925–931) sẽ tự bỏ qua nếu chọn vào mục bán/cất/vứt.</div>
      <div class="item-hit-list" id="mItemHits">
        <div class="empty-box">Đang tải danh mục vật phẩm...</div>
      </div>`;
    const foot = `<button class="btn btn-secondary" type="button" id="mItemClose">Đóng</button>`;
    mountModal(title, body, foot, true);
    document.getElementById('mItemClose').onclick = closeModal;

    const input = document.getElementById('mItemQ');
    const listEl = document.getElementById('mItemHits');
    let timer = null;

    async function runSearch() {
      const res = await API.searchItems(input.value.trim());
      const items = (res && res.items) || [];
      if (!items.length) {
        listEl.innerHTML = '<div class="empty-box">Không tìm thấy vật phẩm phù hợp.</div>';
        return;
      }
      listEl.innerHTML = items.map((it) => `
        <div class="item-hit-row">
          <div>
            <span class="badge badge-sky mono">#${it.id}</span>
            <strong style="margin-left:6px">${U.esc(it.name)}</strong>
            <span class="text-muted" style="margin-left:6px;font-size:11px">type ${it.itemType}</span>
          </div>
          ${onPick ? `<button class="btn btn-xs btn-emerald" type="button" data-pick-id="${it.id}">+ Thêm ID</button>` : ''}
        </div>`).join('');
      if (onPick) {
        listEl.querySelectorAll('[data-pick-id]').forEach((btn) => {
          btn.onclick = () => {
            const id = parseInt(btn.getAttribute('data-pick-id'), 10);
            onPick(id);
            U.toast(`Đã thêm ID ${id} vào ${targetLabel}`, 'ok');
          };
        });
      }
    }

    input.oninput = () => {
      clearTimeout(timer);
      timer = setTimeout(runSearch, 180);
    };
    document.getElementById('mItemSearchBtn').onclick = runSearch;
    input.focus();
    runSearch();
  }

  W.NRB_MODALS = { closeModal, openAccountModal, openImportModal, openItemPickerModal };
})(window);
