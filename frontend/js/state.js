// Global reactive store, catalog helpers, and formatting utilities for Auto Ước NRB.
(function (W) {
  const S = {
    activeTab: 'accounts',
    privacy: false,
    logOpen: false,
    logFilter: 'ALL',
    accFilter: 'all', // all | running | done | error
    accServerFilter: 'all',
    accSearch: '',
    histFilter: 'ALL',
    histSearch: '',
    selectedIds: new Set(),
    configTargetIds: [], // [] = defaultNrb, [id] = single nick, [...] = multi
    configDraft: null,   // { nrb, targetFps, gameSpeed, launchMode, applyProxy, proxyMode, customProxy }
    catalogs: { servers: [], petSkill3: [], petSkill4: [], intrinsics: [] },
    accounts: [],
    proxies: [],
    history: [],
    logs: [],
    settings: {
      maxThreads: 5,
      defaultMode: 'hidden',
      staggerMs: 800,
      tabWidth: 480,
      tabHeight: 320,
      autoCloseOnDone: true,
      assetsDir: ''
    },
    defaultNrb: null,
    batch: { running: false, mode: 'hidden', maxThreads: 5, fromIdx: 1, toIdx: 0, activeCount: 0, statusText: 'Đang nghỉ' },
    system: { ramMb: 0, httpPort: 20345, hubPort: 20344, today: '', version: '1.1.1' },
    online: false
  };

  function esc(v) {
    return String(v == null ? '' : v)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function maskUser(u) {
    const s = String(u || '');
    if (!S.privacy || s.length <= 3) return s;
    return s.slice(0, 2) + '***' + s.slice(-2);
  }

  function fmtPower(p) {
    const n = Number(p || 0);
    if (n >= 1e9) return (n / 1e9).toFixed(2) + ' Tỉ';
    if (n >= 1e6) return (n / 1e6).toFixed(1) + ' Tr';
    if (n >= 1e3) return (n / 1e3).toFixed(0) + ' K';
    return String(n);
  }

  function fmtCooldown(nextAtMs) {
    const rem = Math.ceil((Number(nextAtMs || 0) - Date.now()) / 1000);
    if (rem <= 0) return '';
    const m = Math.floor(rem / 60);
    const s = rem % 60;
    return `${m}:${String(s).padStart(2, '0')}`;
  }

  function wishShort(nrb) {
    if (!nrb) return 'Ước 3 · CT Siêu Thần';
    const m = Number(nrb.wishMode || 3);
    if (m === 1) {
      const parts = [];
      if (nrb.petKeepS3On) parts.push('S3:' + skillLabel(S.catalogs.petSkill3, nrb.petKeepS3Tpl));
      if (nrb.petKeepS4On) parts.push('S4:' + skillLabel(S.catalogs.petSkill4, nrb.petKeepS4Tpl));
      return 'Ước 1 · Đệ' + (parts.length ? ' (' + parts.join(' + ') + ')' : '');
    }
    if (m === 2) {
      const it = S.catalogs.intrinsics.find((x) => x.key === nrb.intrinsicTarget);
      const short = it ? it.label.replace(/^\[[^\]]+\]\s*/, '').split('+')[0].trim() : (nrb.intrinsicTarget || 'Nội tại');
      return `Ước 2 · ${short} ≥${nrb.intrinsicMinPct || 0}%`;
    }
    if (m === 3) return 'Ước 3 · CT Siêu Thần (90d)';
    if (m === 4) return 'Ước 4 · Black Gohan Rose (90d)';
    if (m === 7) return Number(nrb.wish7StopPowerB || 0) > 0
      ? `Ước 7 · Giảm 200tr SM (≤${nrb.wish7StopPowerB} tỉ)`
      : 'Ước 7 · Giảm 200tr SM (>40 tỉ)';
    return 'Ước 5 · Đeo lưng Kẹo Noel';
  }

  function skillLabel(list, tpl) {
    const hit = (list || []).find((x) => Number(x.tplId) === Number(tpl));
    return hit ? hit.label : ('#' + tpl);
  }

  function parseIdInput(raw) {
    const out = [];
    const tokens = String(raw || '').split(/[\s,;]+/).filter(Boolean);
    for (const tok of tokens) {
      if (tok.includes('-')) {
        const [a, b] = tok.split('-').map((x) => parseInt(x, 10));
        if (!Number.isNaN(a) && !Number.isNaN(b)) {
          const lo = Math.max(0, Math.min(a, b));
          const hi = Math.min(32767, Math.max(a, b));
          for (let i = lo; i <= hi && out.length < 512; i++) {
            if (!out.includes(i)) out.push(i);
          }
          continue;
        }
      }
      const n = parseInt(tok, 10);
      if (!Number.isNaN(n) && n >= 0 && n <= 32767 && !out.includes(n) && out.length < 512) {
        out.push(n);
      }
    }
    return out.filter((id) => id !== 1958 && !(id >= 925 && id <= 931));
  }

  function toast(msg, kind) {
    const root = document.getElementById('toastRoot');
    if (!root) return;
    const el = document.createElement('div');
    el.className = 'toast toast-' + (kind || 'info');
    el.textContent = msg;
    root.appendChild(el);
    setTimeout(() => { el.remove(); }, 3400);
  }

  W.NRB_STATE = S;
  W.NRB_UTIL = { esc, maskUser, fmtPower, fmtCooldown, wishShort, skillLabel, parseIdInput, toast };
})(window);
