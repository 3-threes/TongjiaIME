  async function startVoiceModelDownload(tier) {
    if (state.voiceDownload) return;
    const norm = tier === 'large' ? 'large' : 'standard';
    const update = (label, pct) => {
      state.voiceDownload = label;
      state.voiceDownloadTier = label ? norm : '';
      state.voiceDownloadPercent = pct || 0;
      if (state.activeModal === 'voice_models') renderSheetModal();
      const btn = $('#btnOpenVoiceModelModal');
      if (btn && btn.tagName === 'BUTTON') {
        btn.disabled = Boolean(label);
        btn.textContent = label || '下载模型';
      }
    };
    update('正在连接…', 8);
    const timer = setInterval(async () => {
      const res = await rpc('update_progress').catch(() => null);
      if (state.voiceDownload && res?.percent > 0) {
        update(res.percent === 99 ? '正在校验…' : `下载中 ${res.percent}%`, res.percent);
      }
    }, 800);
    try {
      const result = await rpc('download_voice_model', { tier: norm });
      if (!result?.ok) throw new Error();
      await savePrefs(pr => { pr.voice_local_model = norm; }, '');
      const status = await rpc('voice_status').catch(() => null);
      if (status?.ok && status.data) state.data.voice = status.data;
      const cat = getVoiceCatalogModels();
      const name = norm === 'large' ? (cat.large.name || 'Qwen3-ASR-0.6B') : (cat.standard.name || 'X-ASR-zh-en');
      showToast(`${name} 已就绪`);
      if (state.activeModal === 'voice_models') {
        state.activeModal = null;
        renderSheetModal();
      }
    } catch {
      showToast('语音模型未就绪，请检查网络和磁盘空间后重试');
    } finally {
      clearInterval(timer);
      update('', 0);
      render();
    }
  }

  async function startTranslateModelDownload() {
    if (state.translateDownload || state.voiceDownload) return;
    const setLabel = (label) => {
      state.translateDownload = label;
      document.querySelectorAll('[data-dl-translate-model]').forEach(btn => {
        btn.disabled = Boolean(label);
        btn.textContent = label || '下载离线包';
      });
    };
    setLabel('正在连接…');
    const timer = setInterval(async () => {
      const res = await rpc('update_progress').catch(() => null);
      if (state.translateDownload && res?.percent > 0) {
        setLabel(res.percent === 99 ? '正在校验…' : `下载中 ${res.percent}%`);
      }
    }, 800);
    try {
      const result = await rpc('download_translate_model');
      if (!result?.ok) throw new Error();
      const st = await rpc('translate_model_status').catch(() => null);
      if (st?.ok && st.data) state.translateModel = st.data;
      showToast('离线中英翻译包已就绪');
    } catch {
      showToast('离线翻译包未就绪，请检查网络和磁盘空间后重试');
    } finally {
      clearInterval(timer);
      setLabel('');
      render();
    }
  }

  function ensureLazyVoiceAiData(tab) {
    if (!state._lazyVoiceCat && (tab === 'voice' || tab === 'ai' || !tab)) {
      state._lazyVoiceCat = true;
      rpc('voice_model_catalog').then(catRes => {
        if (catRes && catRes.ok && catRes.data) {
          state.voiceCatalog = catRes.data;
          if (state.activeModal === 'voice_models' || state.tab === 'voice') {
            render();
          }
        }
      }).catch(() => { state._lazyVoiceCat = false; });
    }
    if (!state._lazyTranslate && (tab === 'ai' || !tab)) {
      state._lazyTranslate = true;
      rpc('translate_model_status').then(trRes => {
        if (trRes && trRes.ok && trRes.data) {
          state.translateModel = trRes.data;
          if (state.tab === 'ai') render();
        }
      }).catch(() => { state._lazyTranslate = false; });
    }
    if (!state._lazyAiStyles && (tab === 'ai' || !tab)) {
      state._lazyAiStyles = true;
      rpc('ai_styles_list').then(stRes => {
        if (stRes && stRes.ok && stRes.data && Array.isArray(stRes.data.items)) {
          state.aiStyles = stRes.data.items;
          if (state.tab === 'ai') render();
        }
      }).catch(() => { state._lazyAiStyles = false; });
    }
  }

  function syncSchemeMemoryFromPrefs(prefs) {
    if (!prefs) return;
    if (isWubiScheme(prefs.shuangpin)) {
      state.lastWubi = prefs.shuangpin;
    } else if (isCangjieScheme(prefs.shuangpin)) {
      state.lastCangjie = prefs.shuangpin;
    } else if (prefs.shuangpin !== 'full') {
      state.lastShuangpin = prefs.shuangpin;
    }
  }

  function applyLoadedState(data) {
    state.data = data;
    syncSchemeMemoryFromPrefs(data.prefs);
    applyThemeTokens();
    render();
  }

  // 热驻留窗口被再次唤起时瞬时切页并后台静默同步最新服务状态
  window.__tjSettingsActivate = async (opts = {}) => {
    const targetTab = opts && typeof opts.tab === 'string' ? opts.tab : '';
    if (targetTab && NAV_ITEMS.some(n => n.id === targetTab)) {
      state.tab = targetTab;
      state.activeModal = null;
      state.dropdownOpen = null;
      if (state.search) {
        state.search = '';
        const si = $('#searchInput');
        if (si) si.value = '';
        const sc = $('#searchClear');
        if (sc) sc.classList.remove('show');
      }
      const sb = $('#scrollBody');
      if (sb) sb.scrollTop = 0;
      if (state.data) render();
    }
    if (state.tab === 'voice' || state.tab === 'ai') {
      ensureLazyVoiceAiData(state.tab);
    }
    const res = await rpc('get_state').catch(() => null);
    if (res && res.ok && res.data) {
      applyLoadedState(res.data);
    }
  };

  async function init() {
    const pre = window.__TJ_PRELOAD_STATE;
    if (pre !== undefined) {
      try { delete window.__TJ_PRELOAD_STATE; } catch {}
    }
    const res = (pre && pre.ok && pre.data) ? pre : await rpc('get_state');
    if (res && res.ok && res.data) {
      applyLoadedState(res.data);
      // 等待浏览器完成首帧排版绘制后通知宿主立即呈现窗口（零白屏闪烁）
      requestAnimationFrame(() => postWindowCmd('ready'));
      if (state.tab === 'voice' || state.tab === 'ai') {
        ensureLazyVoiceAiData(state.tab);
      } else {
        setTimeout(() => ensureLazyVoiceAiData(''), 260);
      }
      if (isHost && state.data.prefs && state.data.prefs.onboarding_completed === false) {
        state.onboardingStep = 0;
        state.activeModal = 'onboarding';
        renderSheetModal();
      }
      if (isHost && state.data.prefs.auto_update) {
        setTimeout(() => { if (state.data.prefs.auto_update) checkRelease(true); }, 550);
      }
    } else {
      $('#pageContent').innerHTML = `
        <div class="card">
          <div class="empty-state" style="padding:48px 20px;">
            ${escapeHtml((res && res.error) || '无法连接到桐家输入法后台服务')}
          </div>
        </div>
      `;
      requestAnimationFrame(() => postWindowCmd('ready'));
    }
  }

  init();
})();
