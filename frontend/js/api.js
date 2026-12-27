// REST API client for ModX_HTeam_AutoUocNRB.exe
(function (W) {
  async function req(method, url, body) {
    const opts = { method, headers: {} };
    if (body !== undefined) {
      opts.headers['Content-Type'] = 'application/json';
      opts.body = JSON.stringify(body);
    }
    const r = await fetch(url, opts);
    const data = await r.json().catch(() => ({ ok: false, err: 'Phản hồi JSON lỗi' }));
    if (!r.ok && data.ok !== false) {
      return { ok: false, err: data.err || ('HTTP ' + r.status) };
    }
    return data;
  }

  W.NRB_API = {
    getState: () => req('GET', '/api/state'),
    getCatalogs: () => req('GET', '/api/catalogs'),
    searchItems: (q) => req('GET', '/api/items?q=' + encodeURIComponent(q || '')),

    addAccount: (payload) => req('POST', '/api/accounts/add', payload),
    editAccount: (payload) => req('POST', '/api/accounts/edit', payload),
    importAccounts: (payload) => req('POST', '/api/accounts/import', payload),
    deleteAccounts: (ids) => req('POST', '/api/accounts/delete', { ids }),
    saveConfig: (payload) => req('POST', '/api/accounts/config', payload),
    clearWarn: (ids) => req('POST', '/api/accounts/clear_warn', { ids: ids || [] }),
    resetDaily: (ids) => req('POST', '/api/accounts/reset_daily', { ids: ids || [] }),

    startRun: (ids, mode) => req('POST', '/api/run/start', { ids, mode: mode || '' }),
    stopRun: (ids) => req('POST', '/api/run/stop', { ids }),
    stopAll: () => req('POST', '/api/run/stop_all', {}),
    scanIntrinsic: (id) => req('POST', '/api/run/scan_intrinsic', { id }),

    startBatch: (payload) => req('POST', '/api/batch/start', payload),
    stopBatch: () => req('POST', '/api/batch/stop', {}),

    importProxies: (text, defaultScheme) => req('POST', '/api/proxies/import', { text, defaultScheme }),
    checkProxies: () => req('POST', '/api/proxies/check', {}),
    assignProxies: (payload) => req('POST', '/api/proxies/assign', payload),
    deleteDieProxies: () => req('POST', '/api/proxies/delete_die', {}),
    deleteProxies: (ids) => req('POST', '/api/proxies/delete', { ids: ids || [] }),

    saveSettings: (payload) => req('POST', '/api/settings', payload),
    checkCaptchaKey: (url, apiKey) => req('POST', '/api/captcha/check', { url, apiKey }),
    clearHistory: () => req('POST', '/api/history/clear', {}),
    clearLogs: () => req('POST', '/api/logs/clear', {}),
    trimRam: () => req('POST', '/api/system/trim_ram', {}),
    arrangeWindows: () => req('POST', '/api/system/arrange', {})
  };
})(window);
