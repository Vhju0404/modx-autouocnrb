// Tab 2: Full 5-Section Auto Ước Ngọc Rồng Băng Configuration Workbench (mirrors SSOT NrbConfig 1-to-1).
(function (W) {
  const S = W.NRB_STATE;
  const U = W.NRB_UTIL;
  const API = W.NRB_API;

  let mounted = false;

  const WISH_META = [
    { id: 1, tag: 'Điều ước 1', title: 'Đổi chiêu 3 & 4 Đệ tử', sub: 'Lọc chuẩn S3 / S4 (AND)' },
    { id: 2, tag: 'Điều ước 2', title: 'Thay đổi Nội tại', sub: '25 nội tại · ngưỡng %' },
    { id: 3, tag: 'Điều ước 3', title: 'CT Siêu Thần (90d)', sub: '591 · 905 · 907 · 911' },
    { id: 4, tag: 'Điều ước 4', title: 'Black Gohan Rose', sub: 'ID 883 · HSD 90 ngày' },
    { id: 5, tag: 'Điều ước 5', title: 'Đeo lưng Kẹo Noel', sub: 'ID 1760 · Giữ Vĩnh Viễn' },
    { id: 7, tag: 'Điều ước 7', title: 'Giảm 200tr Sức Mạnh', sub: 'Yêu cầu > 40 tỉ SM' }
  ];

  function cloneNrb(src) {
    const base = src || S.defaultNrb || {};
    return {
      enabled: base.enabled !== false,
      autoOpenPouch: base.autoOpenPouch !== false,
      autoDropTimed: base.autoDropTimed !== false,
      preferWish6: base.preferWish6 !== false,
      sessionWishLimit: Number(base.sessionWishLimit || 0),
      zoneLowPop: base.zoneLowPop !== false,
      avoidBoss: Boolean(base.avoidBoss),
      fixedZoneEnabled: Boolean(base.fixedZoneEnabled),
      fixedZone: Number(base.fixedZone || 0),
      wishMode: Number(base.wishMode || 3),
      petKeepS3On: Boolean(base.petKeepS3On),
      petKeepS3Tpl: Number(base.petKeepS3Tpl || 8),
      petKeepS4On: base.petKeepS4On !== false,
      petKeepS4Tpl: Number(base.petKeepS4Tpl || 19),
      intrinsicTarget: base.intrinsicTarget || 'nm_heal',
      intrinsicMinPct: Number(base.intrinsicMinPct || 15),
      wish7StopPowerB: Number(base.wish7StopPowerB || 0),
      sellIds: Array.isArray(base.sellIds) ? base.sellIds.slice() : [],
      storeIds: Array.isArray(base.storeIds) ? base.storeIds.slice() : [],
      dropIds: Array.isArray(base.dropIds) ? base.dropIds.slice() : [220, 221, 222, 223, 224, 225, 226],
      wishMenuIndexOverride: base.wishMenuIndexOverride !== undefined ? Number(base.wishMenuIndexOverride) : -1
    };
  }

  function openForIds(ids) {
    S.configTargetIds = Array.isArray(ids) ? ids.slice() : [];
    const firstAcc = S.configTargetIds.length ? S.accounts.find((a) => a.id === S.configTargetIds[0]) : null;
    S.configDraft = {
      nrb: cloneNrb(firstAcc ? firstAcc.nrb : S.defaultNrb),
      targetFps: firstAcc ? firstAcc.targetFps : 30,
      gameSpeed: firstAcc ? firstAcc.gameSpeed : 1.0,
      launchMode: firstAcc ? firstAcc.launchMode : (S.settings.defaultMode || 'hidden'),
      applyProxy: false,
      proxyMode: 'pool',
      customProxy: ''
    };
    render(true);
  }

  function ensureDraft() {
    if (!S.configDraft) openForIds([]);
  }

  function renderWishDetail(nrb) {
    const m = Number(nrb.wishMode || 3);
    if (m === 1) {
      const s3Opts = (S.catalogs.petSkill3 || []).map((c) =>
        `<option value="${c.tplId}" ${Number(nrb.petKeepS3Tpl) === Number(c.tplId) ? 'selected' : ''}>${U.esc(c.label)}</option>`
      ).join('');
      const s4Opts = (S.catalogs.petSkill4 || []).map((c) =>
        `<option value="${c.tplId}" ${Number(nrb.petKeepS4Tpl) === Number(c.tplId) ? 'selected' : ''}>${U.esc(c.label)}</option>`
      ).join('');
      return `
        <div class="form-grid">
          <div class="field">
            <label><input type="checkbox" id="cfgS3On" ${nrb.petKeepS3On ? 'checked' : ''} style="accent-color:var(--green);margin-right:6px" /> Giữ khi đúng Chiêu 3 Đệ tử</label>
            <select class="select" id="cfgS3Tpl" ${nrb.petKeepS3On ? '' : 'disabled'}>${s3Opts}</select>
          </div>
          <div class="field">
            <label><input type="checkbox" id="cfgS4On" ${nrb.petKeepS4On ? 'checked' : ''} style="accent-color:var(--green);margin-right:6px" /> Giữ khi đúng Chiêu 4 Đệ tử</label>
            <select class="select" id="cfgS4Tpl" ${nrb.petKeepS4On ? '' : 'disabled'}>${s4Opts}</select>
          </div>
        </div>
        <div class="callout callout-gold" style="margin-top:10px">
          Nếu tích cả Chiêu 3 và Chiêu 4: Đệ tử phải ra <b>ĐÚNG CẢ 2 CHIÊU (AND)</b> (vd: Thái Dương Hạ San + Khiên năng lượng) mới báo Done &amp; tắt tab.
        </div>`;
    }
    if (m === 2) {
      const groups = {};
      (S.catalogs.intrinsics || []).forEach((it) => {
        if (!groups[it.planet]) groups[it.planet] = [];
        groups[it.planet].push(it);
      });
      const optGroups = Object.keys(groups).map((pl) => {
        const opts = groups[pl].map((it) =>
          `<option value="${U.esc(it.key)}" ${nrb.intrinsicTarget === it.key ? 'selected' : ''}>${U.esc(it.label)}</option>`
        ).join('');
        return `<optgroup label="${U.esc(pl)}">${opts}</optgroup>`;
      }).join('');
      const canScan = S.configTargetIds.length === 1;
      const singleAcc = canScan ? S.accounts.find((a) => a.id === S.configTargetIds[0]) : null;
      return `
        <div class="form-grid">
          <div class="field field-full">
            <label>Nội tại cần giữ (25 nội tại chuẩn game)</label>
            <div class="id-row">
              <select class="select" id="cfgIntrTarget" style="flex:1">${optGroups}</select>
              <button class="btn btn-sky-soft" type="button" id="btnScanIntr" ${canScan ? '' : 'disabled'} title="${canScan ? 'Gửi lệnh đọc nội tại trực tiếp từ tab đang chạy' : 'Chọn 1 tài khoản đang chạy để nạp từ game'}">Nạp từ game</button>
            </div>
            ${singleAcc && singleAcc.intrinsic ? `<span class="field-hint text-sky">Nội tại đang đọc từ game: <b>${U.esc(singleAcc.intrinsic)}</b></span>` : ''}
          </div>
          <div class="field">
            <label>Điều kiện giữ khi chỉ số &ge; (%)</label>
            <input class="input" id="cfgIntrPct" type="number" min="0" max="500" value="${nrb.intrinsicMinPct}" />
          </div>
          <div class="field">
            <label>Quy tắc dừng</label>
            <div class="callout callout-green" style="padding:7px 10px">Khớp đúng nội tại đã chọn và phần trăm &ge; ngưỡng là dừng báo Done ngay.</div>
          </div>
        </div>`;
    }
    if (m === 3) {
      return `<div class="callout callout-gold"><b>Điều ước 3 — Cải trang Siêu Thần (ID 591 / 905 / 907 / 911 · HSD 90 ngày):</b> Nếu bật "Tự vứt đồ HSD 90 ngày", tool tự vứt để tránh đầy rương khi ước số lượng lớn.</div>`;
    }
    if (m === 4) {
      return `<div class="callout callout-gold"><b>Điều ước 4 — Black Gohan Rose (ID 883 · HSD 90 ngày):</b> Hỗ trợ tự động vứt bản có HSD khi ước nhiều lượt tránh kẹt ô hành trang.</div>`;
    }
    if (m === 7) {
      return `
        <div class="form-grid">
          <div class="field">
            <label>Dừng khi Sức Mạnh &le; (tỉ SM · nhập 0 = chỉ theo giới hạn bộ &amp; mốc 40 tỉ)</label>
            <input class="input" id="cfgW7StopPowerB" type="number" min="0" max="999" value="${Number(nrb.wish7StopPowerB || 0)}" />
          </div>
          <div class="field">
            <label>Khóa an toàn chống bấm nhầm</label>
            <div class="callout callout-sky" style="padding:7px 10px">Mỗi lượt giảm <b>200 triệu SM</b> (yêu cầu &gt; 40 tỉ SM). Tool đối chiếu chặt cả nội dung Rồng Băng và nút <b>"Điều ước 7"</b> — thiếu/lệch là dừng báo đỏ, tuyệt đối không bấm nhầm ước khác.</div>
          </div>
        </div>`;
    }
    return `<div class="callout callout-green"><b>Điều ước 5 — Đeo lưng Kẹo Noel (ID 1760):</b> Bản có HSD sẽ tự vứt (nếu bật). Bản <b>VĨNH VIỄN</b> (không có option HSD 93/63/64/252/264) <b>KHÔNG BAO GIỜ</b> bị vứt và sẽ báo Done ngay!</div>`;
  }

  function renderChips(ids) {
    if (!ids || !ids.length) return '<span class="text-muted" style="font-size:11px">Chưa cấu hình ID nào</span>';
    return ids.slice(0, 24).map((id) => `<span class="id-chip mono">#${id}</span>`).join('')
      + (ids.length > 24 ? `<span class="id-chip">+${ids.length - 24} ID</span>` : '');
  }

  function render(forceRebuild) {
    const el = document.getElementById('tab-config');
    if (!el) return;
    ensureDraft();
    if (mounted && !forceRebuild) {
      updateTargetBannerOnly();
      return;
    }
    mounted = true;

    const d = S.configDraft;
    const nrb = d.nrb;
    const targetAccs = S.configTargetIds.map((id) => S.accounts.find((a) => a.id === id)).filter(Boolean);
    const targetText = targetAccs.length === 0
      ? 'Mặc định chung (áp dụng cho tài khoản mới nhập)'
      : targetAccs.length === 1
        ? `1 nick: ${U.maskUser(targetAccs[0].username)} (${targetAccs[0].serverName})`
        : `${targetAccs.length} nick đã chọn`;

    el.innerHTML = `
      <div class="sticky-bar">
        <div class="cell-stack">
          <div style="font-weight:700;color:var(--text)">Đang chỉnh sửa: <span class="text-gold" id="cfgTargetText">${U.esc(targetText)}</span></div>
          <span class="field-hint">Thay đổi có hiệu lực ngay lập tức (hot-push IPC) cho các tab đang chạy.</span>
        </div>
        <div class="toolbar-group">
          <button class="btn btn-secondary btn-sm" id="btnLoadDefaultCfg" type="button">Nạp Mặc Định</button>
          <button class="btn btn-sky-soft btn-sm" id="btnSaveDefaultCfg" type="button">Lưu Mặc Định Chung</button>
          ${targetAccs.length ? `<button class="btn btn-gold btn-sm" id="btnSaveTargetCfg" type="button">Lưu Cho ${targetAccs.length} Nick Đang Chọn</button>` : ''}
          <button class="btn btn-emerald btn-sm" id="btnApplyAllCfg" type="button">Áp Dụng Toàn Bộ (${S.accounts.length})</button>
        </div>
      </div>

      <div class="cfg-grid">
        <!-- NHÓM 1 -->
        <div class="card">
          <div class="card-title"><span><span class="section-num">1</span>Túi Ngọc Rồng Băng [1958] &amp; Quy Tắc Ước</span></div>
          <div class="toggle-stack">
            <div class="toggle-row">
              <div class="toggle-info">
                <span class="toggle-label">Tự mở Túi Ngọc Rồng Băng [1958] khi thiếu bộ 1–7★</span>
                <span class="toggle-desc">Ưu tiên hành trang trống ≥ 7 ô · dồn chung bộ Ngọc 1–7★ [925–931]</span>
              </div>
              <label class="switch"><input type="checkbox" id="cfgAutoOpen" ${nrb.autoOpenPouch ? 'checked' : ''} /><span class="switch-slider"></span></label>
            </div>
            <div class="toggle-row">
              <div class="toggle-info">
                <span class="toggle-label">Tự động vứt đồ HSD 90 ngày (Ước 3 / 4 / Kẹo Noel có hạn)</span>
                <span class="toggle-desc">Tự nhập '1'/'ok' xác nhận · TUYỆT ĐỐI KHÔNG vứt Kẹo Noel Vĩnh Viễn</span>
              </div>
              <label class="switch"><input type="checkbox" id="cfgAutoDrop" ${nrb.autoDropTimed ? 'checked' : ''} /><span class="switch-slider"></span></label>
            </div>
            <div class="toggle-row">
              <div class="toggle-info">
                <span class="toggle-label">Ưu tiên Điều ước 6 (1200 Hồng Ngọc — 1 lần/nick)</span>
                <span class="toggle-desc">Tự ưu tiên chọn ngay khi đủ ≥ 20 lần ước &amp; ≥ 60 tỉ sức mạnh</span>
              </div>
              <label class="switch"><input type="checkbox" id="cfgWish6" ${nrb.preferWish6 ? 'checked' : ''} /><span class="switch-slider"></span></label>
            </div>
            <div class="field" style="margin-top:4px">
              <label>Giới hạn ước / phiên (0 = mở không giới hạn, ước tới mục tiêu hoặc khi server báo hết lượt ngày · hồi 5 phút/bộ)</label>
              <input class="input" id="cfgLimit" type="number" min="0" max="999" value="${nrb.sessionWishLimit}" style="max-width:160px" />
            </div>
          </div>
        </div>

        <!-- NHÓM 2 -->
        <div class="card">
          <div class="card-title card-title-green"><span><span class="section-num">2</span>Đảo Kamê (Map 5) · Chọn Khu &amp; Né Boss</span></div>
          <div class="callout callout-sky" style="margin-bottom:10px">
            Map gọi Rồng Băng cố định tại <b>Đảo Kamê (Map 5)</b> — tool tự dẫn đường về Đảo Kamê trước khi dùng Ngọc 1 sao [925].
          </div>
          <div class="toggle-stack">
            <div class="toggle-row">
              <div class="toggle-info">
                <span class="toggle-label">Khu ít người (tự tìm khu vắng)</span>
                <span class="toggle-desc">Quét danh sách khu và ưu tiên khu ít người chơi nhất</span>
              </div>
              <label class="switch"><input type="checkbox" id="cfgLowPop" ${nrb.zoneLowPop ? 'checked' : ''} /><span class="switch-slider"></span></label>
            </div>
            <div class="toggle-row">
              <div class="toggle-info">
                <span class="toggle-label">Né tất cả Boss (gặp Boss tự đổi sang khu khác)</span>
                <span class="toggle-desc">Kiểm tra cờ Boss thật trong khu trước khi gọi Rồng</span>
              </div>
              <label class="switch"><input type="checkbox" id="cfgAvoidBoss" ${nrb.avoidBoss ? 'checked' : ''} ${nrb.fixedZoneEnabled ? 'disabled' : ''} /><span class="switch-slider"></span></label>
            </div>
            <div class="toggle-row">
              <div class="toggle-info">
                <span class="toggle-label">Khu cố định (tự bỏ tick Né Boss theo quy tắc an toàn)</span>
                <span class="toggle-desc">Ép đứng đúng 1 khu chỉ định (0–99)</span>
              </div>
              <div class="cell-inline">
                <input class="input input-num-sm" id="cfgFixedZone" type="number" min="0" max="99" value="${nrb.fixedZone}" ${nrb.fixedZoneEnabled ? '' : 'disabled'} />
                <label class="switch"><input type="checkbox" id="cfgFixedOn" ${nrb.fixedZoneEnabled ? 'checked' : ''} /><span class="switch-slider"></span></label>
              </div>
            </div>
          </div>
        </div>

        <!-- NHÓM 3 (FULL WIDTH) -->
        <div class="card card-full">
          <div class="card-title card-title-gold"><span><span class="section-num">3</span>Chọn 1 Điều Ước Chính (Chỉ chọn 1 trong 6 điều ước — khớp chặt tên menu)</span></div>
          <div class="wish-cards" id="wishCardsWrap">
            ${WISH_META.map((w) => `
              <button type="button" class="wish-card ${Number(nrb.wishMode) === w.id ? 'active' : ''}" data-wish="${w.id}">
                <span class="wish-card-num">${w.tag}</span>
                <span class="wish-card-title">${w.title}</span>
                <span class="wish-card-sub">${w.sub}</span>
              </button>`).join('')}
          </div>
          <div class="wish-detail-box" id="wishDetailBox">${renderWishDetail(nrb)}</div>
        </div>

        <!-- NHÓM 4 -->
        <div class="card">
          <div class="card-title"><span><span class="section-num">4</span>Dọn Hành Trang Theo ID (Bán · Cất · Vứt)</span></div>
          <div class="field-hint" style="margin-bottom:10px">
            Nếu thiếu 7 ô trống mở Túi [1958], tool dọn theo thứ tự ưu tiên dưới đây. Vẫn không đủ chỗ sẽ <b>báo ĐỎ</b> trên bảng QLTK.
          </div>
          <div class="toggle-stack">
            <div class="field">
              <label>Bậc 1 · ID Bán Rác (NPC Uron — Map 24+hành tinh)</label>
              <div class="id-row">
                <input class="input" id="cfgSellIds" value="${U.esc((nrb.sellIds || []).join(', '))}" placeholder="vd: 12, 13, 190" />
                <button class="btn btn-sm btn-sky-soft" type="button" data-pick-for="sell">Tìm ID</button>
              </div>
              <div class="chip-list" id="chipsSell">${renderChips(nrb.sellIds)}</div>
            </div>
            <div class="field">
              <label>Bậc 2 · ID Cất Vào Rương (Nhà 21+hành tinh · NPC 3)</label>
              <div class="id-row">
                <input class="input" id="cfgStoreIds" value="${U.esc((nrb.storeIds || []).join(', '))}" placeholder="vd: 457, 381, 382" />
                <button class="btn btn-sm btn-sky-soft" type="button" data-pick-for="store">Tìm ID</button>
              </div>
              <div class="chip-list" id="chipsStore">${renderChips(nrb.storeIds)}</div>
            </div>
            <div class="field">
              <label>Bậc 3 · ID Vứt Bỏ (vứt trực tiếp khỏi hành trang)</label>
              <div class="id-row">
                <input class="input" id="cfgDropIds" value="${U.esc((nrb.dropIds || []).join(', '))}" placeholder="220, 221, 222, 223, 224, 225, 226" />
                <button class="btn btn-sm btn-sky-soft" type="button" data-pick-for="drop">Tìm ID</button>
              </div>
              <div class="chip-list" id="chipsDrop">${renderChips(nrb.dropIds)}</div>
            </div>
          </div>
        </div>

        <!-- NHÓM 5 -->
        <div class="card">
          <div class="card-title card-title-purple"><span><span class="section-num">5</span>Tối Ưu Tab Game &amp; Phân Bổ Proxy</span></div>
          <div class="form-grid-3" style="margin-bottom:12px">
            <div class="field">
              <label>FPS Tab Game</label>
              <input class="input" id="cfgFps" type="number" min="10" max="60" value="${d.targetFps}" />
            </div>
            <div class="field">
              <label>Tốc độ chạy</label>
              <input class="input" id="cfgSpeed" type="number" step="0.1" min="1.0" max="4.0" value="${d.gameSpeed}" />
            </div>
            <div class="field">
              <label>Chế độ mở</label>
              <select class="select" id="cfgMode">
                <option value="hidden" ${d.launchMode !== 'visible' ? 'selected' : ''}>Ẩn (Rust IOCP)</option>
                <option value="visible" ${d.launchMode === 'visible' ? 'selected' : ''}>Hiện (Win32)</option>
              </select>
            </div>
          </div>
          <div class="toggle-row" style="margin-bottom:10px">
            <div class="toggle-info">
              <span class="toggle-label">Đổi Proxy cho các nick đang áp dụng khi lưu</span>
              <span class="toggle-desc">Mặc định giữ nguyên proxy hiện có của từng nick (chống ghi đè nhầm)</span>
            </div>
            <label class="switch"><input type="checkbox" id="cfgApplyProxy" ${d.applyProxy ? 'checked' : ''} /><span class="switch-slider"></span></label>
          </div>
          <div class="form-grid">
            <div class="field">
              <label>Nguồn Proxy</label>
              <select class="select" id="cfgProxyMode" ${d.applyProxy ? '' : 'disabled'}>
                <option value="pool" ${d.proxyMode !== 'custom' ? 'selected' : ''}>Tự động phân bổ từ Kho Live</option>
                <option value="custom" ${d.proxyMode === 'custom' ? 'selected' : ''}>Dùng Proxy riêng nhập bên phải</option>
              </select>
            </div>
            <div class="field">
              <label>Proxy riêng (Fail-Closed)</label>
              <input class="input mono" id="cfgCustomProxy" value="${U.esc(d.customProxy)}" placeholder="ip:port:user:pass hoặc socks5://..." ${(d.applyProxy && d.proxyMode === 'custom') ? '' : 'disabled'} />
            </div>
          </div>
        </div>
      </div>`;

    bindFormEvents();
  }

  function updateTargetBannerOnly() {
    const btnAll = document.getElementById('btnApplyAllCfg');
    if (btnAll) btnAll.textContent = `Áp Dụng Toàn Bộ (${S.accounts.length})`;
  }

  function syncDraftFromDom() {
    const d = S.configDraft;
    if (!d) return;
    const nrb = d.nrb;
    nrb.autoOpenPouch = document.getElementById('cfgAutoOpen').checked;
    nrb.autoDropTimed = document.getElementById('cfgAutoDrop').checked;
    nrb.preferWish6 = document.getElementById('cfgWish6').checked;
    nrb.sessionWishLimit = Math.max(0, parseInt(document.getElementById('cfgLimit').value, 10) || 0);
    nrb.zoneLowPop = document.getElementById('cfgLowPop').checked;
    nrb.fixedZoneEnabled = document.getElementById('cfgFixedOn').checked;
    nrb.fixedZone = Math.max(0, Math.min(99, parseInt(document.getElementById('cfgFixedZone').value, 10) || 0));
    nrb.avoidBoss = nrb.fixedZoneEnabled ? false : document.getElementById('cfgAvoidBoss').checked;

    if (nrb.wishMode === 1) {
      const s3On = document.getElementById('cfgS3On');
      const s4On = document.getElementById('cfgS4On');
      if (s3On) nrb.petKeepS3On = s3On.checked;
      if (s4On) nrb.petKeepS4On = s4On.checked;
      const s3T = document.getElementById('cfgS3Tpl');
      const s4T = document.getElementById('cfgS4Tpl');
      if (s3T) nrb.petKeepS3Tpl = parseInt(s3T.value, 10) || 8;
      if (s4T) nrb.petKeepS4Tpl = parseInt(s4T.value, 10) || 19;
    } else if (nrb.wishMode === 2) {
      const it = document.getElementById('cfgIntrTarget');
      const pct = document.getElementById('cfgIntrPct');
      if (it) nrb.intrinsicTarget = it.value;
      if (pct) nrb.intrinsicMinPct = Math.max(0, parseInt(pct.value, 10) || 0);
    } else if (nrb.wishMode === 7) {
      const sp = document.getElementById('cfgW7StopPowerB');
      if (sp) nrb.wish7StopPowerB = Math.max(0, Math.min(999, parseInt(sp.value, 10) || 0));
    }

    nrb.sellIds = U.parseIdInput(document.getElementById('cfgSellIds').value);
    nrb.storeIds = U.parseIdInput(document.getElementById('cfgStoreIds').value);
    nrb.dropIds = U.parseIdInput(document.getElementById('cfgDropIds').value);

    d.targetFps = Math.max(10, Math.min(60, parseInt(document.getElementById('cfgFps').value, 10) || 30));
    d.gameSpeed = Math.max(1.0, Math.min(4.0, parseFloat(document.getElementById('cfgSpeed').value) || 1.0));
    d.launchMode = document.getElementById('cfgMode').value;
    d.applyProxy = document.getElementById('cfgApplyProxy').checked;
    d.proxyMode = document.getElementById('cfgProxyMode').value;
    d.customProxy = document.getElementById('cfgCustomProxy').value.trim();
  }

  async function commitSave(ids, label) {
    syncDraftFromDom();
    const d = S.configDraft;
    const res = await API.saveConfig({
      ids,
      nrb: d.nrb,
      targetFps: d.targetFps,
      gameSpeed: d.gameSpeed,
      launchMode: d.launchMode,
      applyProxy: d.applyProxy,
      proxyMode: d.proxyMode,
      customProxy: d.customProxy
    });
    if (res.ok) {
      U.toast(`Đã lưu cấu hình cho ${label}`, 'ok');
      W.NRB_APP.refreshNow();
    } else {
      U.toast(res.err || 'Lỗi lưu cấu hình', 'err');
    }
  }

  function bindWishDetailEvents() {
    const s3On = document.getElementById('cfgS3On');
    if (s3On) s3On.onchange = () => { document.getElementById('cfgS3Tpl').disabled = !s3On.checked; };
    const s4On = document.getElementById('cfgS4On');
    if (s4On) s4On.onchange = () => { document.getElementById('cfgS4Tpl').disabled = !s4On.checked; };
    const btnScan = document.getElementById('btnScanIntr');
    if (btnScan) {
      btnScan.onclick = async () => {
        if (S.configTargetIds.length !== 1) return;
        const r = await API.scanIntrinsic(S.configTargetIds[0]);
        U.toast(r.ok ? 'Đã gửi lệnh đọc Nội tại từ tab game' : (r.err || 'Tài khoản chưa chạy'), r.ok ? 'ok' : 'err');
      };
    }
  }

  function bindFormEvents() {
    document.getElementById('btnLoadDefaultCfg').onclick = () => openForIds([]);
    document.getElementById('btnSaveDefaultCfg').onclick = () => commitSave([], 'Mặc Định Chung');
    const btnTgt = document.getElementById('btnSaveTargetCfg');
    if (btnTgt) btnTgt.onclick = () => commitSave(S.configTargetIds, `${S.configTargetIds.length} nick đang chọn`);
    document.getElementById('btnApplyAllCfg').onclick = () => {
      const allIds = S.accounts.map((a) => a.id);
      if (!allIds.length) { commitSave([], 'Mặc Định Chung'); return; }
      commitSave(allIds, `toàn bộ ${allIds.length} nick`);
    };

    document.getElementById('cfgFixedOn').onchange = (e) => {
      const on = e.target.checked;
      document.getElementById('cfgFixedZone').disabled = !on;
      const boss = document.getElementById('cfgAvoidBoss');
      if (on) boss.checked = false;
      boss.disabled = on;
    };

    document.querySelectorAll('#wishCardsWrap .wish-card').forEach((card) => {
      card.onclick = () => {
        syncDraftFromDom();
        S.configDraft.nrb.wishMode = parseInt(card.getAttribute('data-wish'), 10) || 3;
        document.querySelectorAll('#wishCardsWrap .wish-card').forEach((c) => {
          c.classList.toggle('active', Number(c.getAttribute('data-wish')) === S.configDraft.nrb.wishMode);
        });
        document.getElementById('wishDetailBox').innerHTML = renderWishDetail(S.configDraft.nrb);
        bindWishDetailEvents();
      };
    });
    bindWishDetailEvents();

    const wireChips = (inputId, chipId) => {
      const inp = document.getElementById(inputId);
      inp.oninput = () => {
        document.getElementById(chipId).innerHTML = renderChips(U.parseIdInput(inp.value));
      };
    };
    wireChips('cfgSellIds', 'chipsSell');
    wireChips('cfgStoreIds', 'chipsStore');
    wireChips('cfgDropIds', 'chipsDrop');

    document.querySelectorAll('[data-pick-for]').forEach((btn) => {
      btn.onclick = () => {
        const kind = btn.getAttribute('data-pick-for');
        const map = {
          sell: { id: 'cfgSellIds', chip: 'chipsSell', lbl: 'Bán Rác (Uron)' },
          store: { id: 'cfgStoreIds', chip: 'chipsStore', lbl: 'Cất Rương Nhà' },
          drop: { id: 'cfgDropIds', chip: 'chipsDrop', lbl: 'Vứt Bỏ' }
        };
        const target = map[kind];
        W.NRB_MODALS.openItemPickerModal(target.lbl, (pickedId) => {
          const inp = document.getElementById(target.id);
          const list = U.parseIdInput(inp.value);
          if (!list.includes(pickedId)) list.push(pickedId);
          inp.value = list.join(', ');
          document.getElementById(target.chip).innerHTML = renderChips(list);
        });
      };
    });

    const toggleProxyInputs = () => {
      const on = document.getElementById('cfgApplyProxy').checked;
      const mode = document.getElementById('cfgProxyMode').value;
      document.getElementById('cfgProxyMode').disabled = !on;
      document.getElementById('cfgCustomProxy').disabled = !(on && mode === 'custom');
    };
    document.getElementById('cfgApplyProxy').onchange = toggleProxyInputs;
    document.getElementById('cfgProxyMode').onchange = toggleProxyInputs;
  }

  W.NRB_TAB_CONFIG = { render, openForIds };
})(window);
