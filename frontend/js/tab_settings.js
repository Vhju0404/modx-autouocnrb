// Tab 5: Global VPS Optimization, Concurrency Limits, Window Sizing & RMS Lookup.
(function (W) {
  const S = W.NRB_STATE;
  const U = W.NRB_UTIL;
  const API = W.NRB_API;

  let mounted = false;

  function render(forceReload) {
    const el = document.getElementById('tab-settings');
    if (!el) return;
    if (mounted && !forceReload) return;
    mounted = true;

    const st = S.settings || {};
    el.innerHTML = `
      <div class="sticky-bar">
        <div>
          <div style="font-weight:700">Cài Đặt Chung &amp; Tối Ưu Đa Luồng VPS</div>
          <span class="field-hint">Áp dụng cho bộ lập lịch cuốn chiếu và các cửa sổ game Win32 (100% Pure Rust, tương thích Win Server 2012 R2 – Win 11).</span>
        </div>
        <div class="toolbar-group">
          <button class="btn btn-sm btn-sky-soft" id="btnBrowseRms" type="button">Tra Cứu ID Vật Phẩm RMS</button>
          <button class="btn btn-sm btn-emerald" id="btnSaveGlobalSettings" type="button">Lưu Cài Đặt Chung</button>
        </div>
      </div>

      <div class="cfg-grid">
        <div class="card">
          <div class="card-title"><span>Đa Luồng &amp; Vòng Đời Tab Game</span></div>
          <div class="form-grid" style="margin-bottom:10px">
            <div class="field">
              <label>Số luồng chạy cuốn chiếu mặc định (1–200)</label>
              <input class="input" id="setMaxThr" type="number" min="1" max="200" value="${st.maxThreads || 5}" />
            </div>
            <div class="field">
              <label>Giãn nhịp mở tab liên tiếp (ms)</label>
              <input class="input" id="setStagger" type="number" min="100" max="15000" value="${st.staggerMs || 800}" />
            </div>
            <div class="field field-full">
              <label>Chế độ chạy mặc định cho nick mới</label>
              <select class="select" id="setDefMode">
                <option value="hidden" ${st.defaultMode !== 'visible' ? 'selected' : ''}>Chạy Ẩn (nro-nrb-swarm.exe · 1 tiến trình IOCP, siêu nhẹ VPS)</option>
                <option value="visible" ${st.defaultMode === 'visible' ? 'selected' : ''}>Chạy Hiện (nro-nrb-client.exe · Cửa sổ GDI xem trực tiếp)</option>
              </select>
            </div>
          </div>
          <div class="toggle-row">
            <div class="toggle-info">
              <span class="toggle-label">Tự đóng tab sau khi hoàn thành (Done)</span>
              <span class="toggle-desc">Giữ độ trễ 1.5s đảm bảo đồng bộ bộ đếm vào Vault trước khi đóng và xoay acc tiếp theo</span>
            </div>
            <label class="switch"><input type="checkbox" id="setAutoClose" ${st.autoCloseOnDone !== false ? 'checked' : ''} /><span class="switch-slider"></span></label>
          </div>
        </div>

        <div class="card">
          <div class="card-title card-title-gold"><span>Cửa Sổ Hiện (Win32) &amp; Tài Nguyên Game</span></div>
          <div class="form-grid" style="margin-bottom:10px">
            <div class="field">
              <label>Chiều rộng cửa sổ Hiện (px)</label>
              <input class="input" id="setTabW" type="number" min="320" max="1920" value="${st.tabWidth || 480}" />
            </div>
            <div class="field">
              <label>Chiều cao cửa sổ Hiện (px)</label>
              <input class="input" id="setTabH" type="number" min="240" max="1080" value="${st.tabHeight || 320}" />
            </div>
            <div class="field field-full">
              <label>Thư mục Assets game tùy chọn (để trống = tự tìm <span class="mono">data/shared</span>)</label>
              <input class="input mono" id="setAssetsDir" value="${U.esc(st.assetsDir || '')}" placeholder="vd: C:\\NRO\\Dragonboy_vn_v250_Data" />
            </div>
          </div>
          <div class="toolbar-group">
            <button class="btn btn-sm btn-secondary" id="btnSetArrange" type="button">Xếp Gọn Cửa Sổ Hiện</button>
            <button class="btn btn-sm btn-secondary" id="btnSetTrim" type="button">Dọn RAM Hệ Thống</button>
          </div>
        </div>

        <div class="card" style="grid-column:1 / -1">
          <div class="card-title"><span>Giải Captcha AI Tự Động (Công Nghệ Mới · antibug.online)</span></div>
          <div class="toggle-row" style="margin-bottom:10px">
            <div class="toggle-info">
              <span class="toggle-label">Bật tự động giải Captcha khi farm / ước bị quái Captcha</span>
              <span class="toggle-desc">Tự gọi API giải + gửi phản hồi đúng/sai để AI tự học; gõ tay trong cửa sổ game sẽ tự nhường</span>
            </div>
            <label class="switch"><input type="checkbox" id="setCapAuto" ${st.captchaAutoSolve !== false ? 'checked' : ''} /><span class="switch-slider"></span></label>
          </div>
          <div class="form-grid" style="margin-bottom:10px">
            <div class="field">
              <label>URL API giải Captcha</label>
              <input class="input mono" id="setCapUrl" value="${U.esc(st.captchaUrl || 'https://antibug.online/api/solve-text')}" placeholder="https://antibug.online/api/solve-text" />
            </div>
            <div class="field">
              <label>API Key Captcha (lấy tại antibug.online)</label>
              <input class="input mono" id="setCapKey" value="${U.esc(st.captchaApiKey || '')}" placeholder="Dán API Key vào đây..." />
            </div>
          </div>
          <div class="toolbar-group" style="align-items:center">
            <button class="btn btn-sm btn-sky-soft" id="btnCheckCapKey" type="button">Kiểm Tra API Key</button>
            <span id="capKeyStatus" class="field-hint"></span>
          </div>
        </div>
      </div>`;

    document.getElementById('btnBrowseRms').onclick = () => W.NRB_MODALS.openItemPickerModal('', null);
    document.getElementById('btnSetArrange').onclick = async () => {
      const r = await API.arrangeWindows();
      U.toast(`Đã xếp gọn ${r.arranged || 0} cửa sổ game`, 'info');
    };
    document.getElementById('btnSetTrim').onclick = async () => {
      const r = await API.trimRam();
      U.toast(`Dọn RAM: ${r.beforeMb || 0} MB → ${r.afterMb || 0} MB`, 'ok');
      W.NRB_APP.refreshNow();
    };
    document.getElementById('btnCheckCapKey').onclick = async () => {
      const badge = document.getElementById('capKeyStatus');
      badge.textContent = 'Đang kiểm tra API Key...';
      badge.style.color = '#94a3b8';
      const u = document.getElementById('setCapUrl').value.trim();
      const k = document.getElementById('setCapKey').value.trim();
      const r = await API.checkCaptchaKey(u, k);
      badge.textContent = r.message || r.err || 'Không rõ kết quả';
      badge.style.color = r.alive ? '#34d399' : '#f87171';
    };
    document.getElementById('btnSaveGlobalSettings').onclick = async () => {
      const payload = {
        maxThreads: parseInt(document.getElementById('setMaxThr').value, 10) || 5,
        staggerMs: parseInt(document.getElementById('setStagger').value, 10) || 800,
        defaultMode: document.getElementById('setDefMode').value,
        autoCloseOnDone: document.getElementById('setAutoClose').checked,
        tabWidth: parseInt(document.getElementById('setTabW').value, 10) || 480,
        tabHeight: parseInt(document.getElementById('setTabH').value, 10) || 320,
        assetsDir: document.getElementById('setAssetsDir').value.trim(),
        captchaAutoSolve: document.getElementById('setCapAuto').checked,
        captchaUrl: document.getElementById('setCapUrl').value.trim(),
        captchaApiKey: document.getElementById('setCapKey').value.trim()
      };
      const res = await API.saveSettings(payload);
      if (res.ok) {
        U.toast('Đã lưu cài đặt chung', 'ok');
        W.NRB_APP.refreshNow();
      } else {
        U.toast(res.err || 'Lỗi lưu cài đặt', 'err');
      }
    };
  }

  W.NRB_TAB_SETTINGS = { render };
})(window);
