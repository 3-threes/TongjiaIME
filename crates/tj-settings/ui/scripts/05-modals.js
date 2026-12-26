  /* ==================== 弹窗渲染（表情与颜文字 / 模糊音） ==================== */
  const backupSections = {
    prefs: '输入设置与外观',
    app_modes: '应用中英文记忆',
    typing_stats: '字数与输入统计',
    userdb: '词库、调频与个人智能记忆',
    phrases: '常用语与自定义短语',
    clipboard_pins: '剪贴板置顶内容',
    model: '个性化重排模型',
  };

  function backupSheet(mode, options = {}) {
    const keys = Object.keys(backupSections).filter(key => !options.sections || options.sections.includes(key));
    state.backup = { mode, keys, selected: new Set(keys), ...options };
    state.activeModal = 'backup';
    renderSheetModal();
  }

  async function runBackup(button, operation) {
    if (state.backupBusy) return;
    state.backupBusy = true;
    const label = button.innerHTML;
    button.disabled = true;
    if (!button.classList.contains('switch')) button.textContent = '处理中…';
    try {
      await operation();
    } catch (e) {
      showToast(e.message || '操作失败，请重试');
    } finally {
      state.backupBusy = false;
      if (button.isConnected) {
        button.disabled = false;
        button.innerHTML = label;
      }
    }
  }

  async function backupRpc(action, data = {}) {
    const result = await rpc(action, data);
    if (!result?.ok) throw new Error(result?.error || '无法连接备份服务');
    return result.data;
  }

  async function chooseBackup(source) {
    const info = await backupRpc('inspect_backup', source);
    backupSheet('restore', { source, sections: info.sections, digest: info.digest, emptyModel: info.empty_model });
  }

  function bindBackupActions(root) {
    const save = $('#btnExportBackup');
    if (!save) return;
    save.onclick = () => backupSheet('export');
    const restore = $('#btnImportBackup');
    restore.onclick = () => runBackup(restore, async () => {
      const file = await fileDialog('import_backup');
      if (!file.cancelled && file.path) await chooseBackup({ path: file.path });
    });
    const history = $('#btnBackupHistory');
    history.onclick = () => runBackup(history, async () => {
      const { files } = await backupRpc('backup_history');
      backupSheet('history', { files });
    });
    const auto = $('#autoBackup');
    const toggle = () => runBackup(auto, async () => {
      const { enabled } = await backupRpc('set_auto_backup', { enabled: !state.data.auto_backup });
      state.data.auto_backup = enabled;
      auto.classList.toggle('on', enabled);
      auto.setAttribute('aria-checked', String(enabled));
      showToast(enabled ? '每日备份已开启' : '已停止自动备份，历史版本已保留');
    });
    auto.onclick = () => state.data.auto_backup ? toggle() :
      openConfirm('开启每日备份？', '在本机保留最近 7 份明文备份，包含字数统计、个人智能记忆和剪贴板置顶内容。', '开启', toggle);
  }

  function renderBackupSheet(box) {
    const b = state.backup;
    const history = b.mode === 'history';
    const restore = b.mode === 'restore';
    const title = history ? '历史版本' : b.confirm ? '覆盖所选数据？' : restore ? '恢复备份' : '导出备份';
    const head = `<div class="snippet-sheet-head">
      <div class="snippet-sheet-title">${title}</div>
      <button class="snippet-sheet-close" id="btnSheetDone" aria-label="关闭">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
      </button></div>`;
    if (history) {
      const lines = b.files.map(([name, time, size], i) => {
        const date = new Date(time).toLocaleString('zh-CN', { year:'numeric', month:'2-digit', day:'2-digit', hour:'2-digit', minute:'2-digit', hour12:false });
        const bytes = size >= 1048576 ? (size / 1048576).toFixed(1) + ' MB' : Math.ceil(size / 1024) + ' KB';
        return `<button type="button" class="backup-history" data-version="${i}">
          <span>${name.startsWith('daily-') ? '每日' : '恢复前'}</span>${date}<small>${bytes}　›</small></button>`;
      }).join('');
      box.innerHTML = head + `<div class="backup-list">${lines || '<div class="empty-state">暂无历史版本</div>'}</div>`;
      box.querySelectorAll('[data-version]').forEach(btn => {
        btn.onclick = () => runBackup(btn, () => chooseBackup({ history: b.files[Number(btn.dataset.version)][0] }));
      });
      return;
    }
    const label = k => {
      if (restore && k === 'prefs') return '输入设置与外观（替换本机设置）';
      if (restore && k === 'model' && b.emptyModel) return '个性化重排模型（空）';
      return backupSections[k];
    };
    const checks = b.keys.map(k => `<label class="backup-item">
      <input type="checkbox" value="${k}" ${b.selected.has(k) ? 'checked' : ''}>${label(k)}</label>`).join('');
    const main = b.confirm ? `<div class="backup-warning">${[...b.selected].map(label).join('、')}<br>覆盖前会在本机保留一份副本。</div>` :
      `<div class="backup-list">${checks}</div>`;
    const notice = !restore ? '<div class="backup-warning">备份为明文，请妥善保管。</div>' : '';
    box.innerHTML = head + main + notice + `<div class="backup-tools">
      ${b.confirm ? '<button class="btn-pill-cancel" id="backupBack">返回</button>' :
        '<button class="backup-link" id="backupAll" type="button"></button>'}
      ${restore && !b.confirm ? `<label class="backup-item backup-replace" style="width:auto">
        <input id="backupReplace" type="checkbox" ${b.replace ? 'checked' : ''}>覆盖所选</label>` : ''}
      <button class="btn-pill-submit" type="button" id="backupGo"></button>
    </div>`;
    const go = $('#backupGo');
    const update = () => {
      go.disabled = b.selected.size === 0;
      if (!b.confirm) $('#backupAll').textContent = b.selected.size === b.keys.length ? '取消全选' : '全选';
      go.textContent = b.confirm ? '确认覆盖' : restore ? (b.replace ? '下一步' : '合并恢复') : '导出';
      if (b.confirm) go.style.background = 'var(--danger)';
    };
    update();
    if (b.confirm) {
      $('#backupBack').onclick = () => { b.confirm = false; renderSheetModal(); };
    } else {
      box.querySelectorAll('.backup-list input').forEach(input => {
        input.onchange = () => {
          if (input.checked) b.selected.add(input.value);
          else b.selected.delete(input.value);
          update();
        };
      });
      $('#backupAll').onclick = () => {
        b.selected = new Set(b.selected.size === b.keys.length ? [] : b.keys);
        renderSheetModal();
      };
      if (restore) $('#backupReplace').onchange = e => { b.replace = e.target.checked; update(); };
    }
    go.onclick = () => {
      if (b.replace && !b.confirm) { b.confirm = true; renderSheetModal(); return; }
      runBackup(go, async () => {
        const sections = [...b.selected];
        if (!restore) {
          const file = await fileDialog('export_backup');
          if (file.cancelled || !file.path) return;
          await backupRpc('export_backup', {path:file.path, sections});
        } else {
          await backupRpc('import_backup', { ...b.source, digest:b.digest, sections, replace:!!b.replace });
        }
        if (state.backup === b) closeSheetModal();
        if (restore) {
          const fresh = await rpc('get_state');
          if (fresh?.ok) { state.data = fresh.data; applyThemeTokens(); render(); }
        }
        showToast(restore ? '已恢复所选数据' : '备份已导出');
      });
    };
  }

  function closeSheetModal() {
    if (state.activeModal === 'backup') state.backup = null;
    if (state.activeModal === 'onboarding' && state.data && state.data.prefs && !state.data.prefs.onboarding_completed) {
      savePrefs(p => { p.onboarding_completed = true; }, '');
    }
    state.activeModal = null;
    state.editingSnippetIdx = null;
    state.pendingFuzzyKey = null;
    state.fuzzyScrollTop = 0;
    $('#sheetMask').classList.remove('open');
  }

  function renderFuzzyDemoPy(parts) {
    return `${escapeHtml(parts[0])}<span class="hl">${escapeHtml(parts[1])}</span>${escapeHtml(parts[2])}`;
  }

  function renderSheetModal() {
    const mask = $('#sheetMask');
    const box = $('#sheetBox');
    if (!state.activeModal || !state.data) {
      mask.classList.remove('open');
      return;
    }
    if (typeof demoCtrl !== 'undefined') demoCtrl.hideImmediate();
    const prevScrollEl = box.querySelector('.fuzzy-scroll');
    if (prevScrollEl) {
      state.fuzzyScrollTop = prevScrollEl.scrollTop;
    }

    const p = state.data.prefs;
    box.classList.toggle('backup-sheet', state.activeModal === 'backup');
    if (state.activeModal === 'backup') box.className = 'sheet-box backup-sheet';
    box.classList.toggle('fuzzy-sheet', state.activeModal === 'fuzzy');
    box.classList.toggle('snippet-sheet', state.activeModal === 'snippet');
    box.classList.toggle('lex-sheet', state.activeModal === 'userwords' || state.activeModal === 'personal' || state.activeModal === 'blocked' || state.activeModal === 'voice_history' || state.activeModal === 'voice_vocab');
    box.classList.toggle('ai-compact-sheet', state.activeModal === 'ai_prompt' || state.activeModal === 'voice_models' || state.activeModal === 'onboarding');
    box.classList.toggle('sp-map-sheet', state.activeModal === 'shuangpin_map');

    if (state.activeModal === 'shuangpin_map') {
      const SP_MAPS = {
        xiaohe: {
          name: '小鹤双拼',
          initials: { u: 'sh', i: 'ch', v: 'zh' },
          zero: '零声母：单字母双击 aa/ee/oo · 双字母直拼 ai/an/ao/ei/en/er/ou · 三字母首母+韵母键 ah/eg',
          finals: { q:'iu', w:'ei', e:'e', r:'uan', t:'ue/ve', y:'un', u:'u', i:'i', o:'uo/o', p:'ie', a:'a', s:'iong/ong', d:'ai', f:'en', g:'eng', h:'ang', j:'an', k:'ing/uai', l:'iang/uang', z:'ou', x:'ia/ua', c:'ao', v:'ui/v', b:'in', n:'iao', m:'ian' }
        },
        xiaohe_yinxing: {
          name: '小鹤音形',
          initials: { u: 'sh', i: 'ch', v: 'zh' },
          zero: '双拼键位同小鹤，后接 2 位鹤形辅助码可实现四码直出，也支持双拼整句连打',
          finals: { q:'iu', w:'ei', e:'e', r:'uan', t:'ue/ve', y:'un', u:'u', i:'i', o:'uo/o', p:'ie', a:'a', s:'iong/ong', d:'ai', f:'en', g:'eng', h:'ang', j:'an', k:'ing/uai', l:'iang/uang', z:'ou', x:'ia/ua', c:'ao', v:'ui/v', b:'in', n:'iao', m:'ian' }
        },
        ziranma: {
          name: '自然码',
          initials: { u: 'sh', i: 'ch', v: 'zh' },
          zero: '零声母：单字母双击 aa/ee/oo · 双字母直拼 ai/an/ao/ei/en/er/ou · 三字母 ah/eg',
          finals: { q:'iu', w:'ia/ua', e:'e', r:'uan/er', t:'ue/ve', y:'ing/uai', u:'u', i:'i', o:'uo/o', p:'un', a:'a', s:'iong/ong', d:'iang/uang', f:'en', g:'eng', h:'ang', j:'an', k:'ao', l:'ai', z:'ei', x:'ie', c:'iao', v:'ui/v', b:'ou', n:'in', m:'ian' }
        },
        microsoft: {
          name: '微软双拼',
          initials: { u: 'sh', i: 'ch', v: 'zh' },
          zero: '零声母：统一用 O 引导（如 oa=a, ol=ai, oj=an, oh=ang, oe=e, oz=ei, or=er）；分号 ; = ing',
          hasSemi: true,
          finals: { q:'iu', w:'ia/ua', e:'e', r:'uan/er', t:'ue/ve', y:'uai/v', u:'u', i:'i', o:'uo/o', p:'un', a:'a', s:'iong/ong', d:'iang/uang', f:'en', g:'eng', h:'ang', j:'an', k:'ao', l:'ai', ';':'ing', z:'ei', x:'ie', c:'iao', v:'ui/ve', b:'ou', n:'in', m:'ian' }
        },
        shoudao: {
          name: '首道双拼',
          initials: { v: 'zh', i: 'ch', e: 'sh' },
          zero: '零声母：支持 o / u 引导（如 oa/ua=a, ol/ul=ai, ok/uk=an）及标准 a/o 直拼',
          finals: { q:'iu', w:'ia/ua', e:'e', r:'ie', t:'uan', y:'en', u:'u', i:'i', o:'uo/o', p:'iao', a:'a', s:'ou', d:'ao', f:'eng', g:'ing/uai', h:'iong/ong', j:'ang', k:'an', l:'ai', z:'un', x:'iang/uang', c:'in', v:'ui/v', b:'ue/ve', n:'ian', m:'ei' }
        },
        zhineng_abc: {
          name: '智能ABC',
          initials: { a: 'zh', e: 'ch', v: 'sh' },
          zero: '零声母：固定用 O 引导（如 oa=a, ol=ai, oj=an, oh=ang, oq=ei, of=en, og=eng）',
          finals: { q:'ei', w:'ian', e:'e', r:'iu/er', t:'iang/uang', y:'ing', u:'u', i:'i', o:'uo/o', p:'uan', a:'a', s:'iong/ong', d:'ia/ua', f:'en', g:'eng', h:'ang', j:'an', k:'ao', l:'ai', z:'iao', x:'ie', c:'in/uai', v:'v/ve/ui', b:'ou', n:'un', m:'ui/ue' }
        },
        pinyin_jiajia: {
          name: '拼音加加',
          initials: { v: 'zh', u: 'ch', i: 'sh' },
          zero: '零声母：韵母首字母 + 韵母键（aa/as/af/ag/ad/ee/ew/er/et/eq/oo/op，亦兼容直拼）',
          finals: { q:'ing/er/iu', w:'ei', e:'e', r:'en', t:'eng', y:'iong/ong', u:'u', i:'i', o:'uo/o', p:'ou', a:'a', s:'ai', d:'ao', f:'an', g:'ang', h:'iang/uang', j:'ian', k:'iao', l:'in', z:'un', x:'uai/ue', c:'uan', v:'ui/v', b:'ia/ua', n:'iu', m:'ie' }
        }
      };
      const curKey = SP_MAPS[state.spMapScheme] ? state.spMapScheme : 'xiaohe';
      const spec = SP_MAPS[curKey];
      const rows = [
        ['q','w','e','r','t','y','u','i','o','p'],
        spec.hasSemi ? ['a','s','d','f','g','h','j','k','l',';'] : ['a','s','d','f','g','h','j','k','l'],
        ['z','x','c','v','b','n','m']
      ];
      const isCurrentActive = (p.shuangpin === curKey);
      box.innerHTML = `
        <div class="sp-map-wrap">
          <div class="snippet-sheet-head" style="padding:0;border:none;">
            <div class="snippet-sheet-title">双拼键位图</div>
            <button class="snippet-sheet-close" id="btnSpMapClose" aria-label="关闭">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
            </button>
          </div>
          <div class="sp-map-tabs">
            ${Object.keys(SP_MAPS).map(k => `<button type="button" class="btn ${k === curKey ? 'btn-primary' : ''}" data-sp-map-tab="${k}" style="height:28px;padding:0 10px;font-size:12px;">${SP_MAPS[k].name}</button>`).join('')}
          </div>
          <div class="sp-kbd">
            ${rows.map((row, rIdx) => `
              <div class="sp-kbd-row r${rIdx}">
                ${row.map(k => {
                  const ini = spec.initials[k] || '';
                  const fin = spec.finals[k] || '';
                  return `<div class="sp-key ${ini ? 'has-ini' : ''}">
                    <div class="sp-key-top"><span class="sp-key-ch">${k.toUpperCase()}</span>${ini ? `<span class="sp-key-ini">${ini}</span>` : ''}</div>
                    <div class="sp-key-fin">${escapeHtml(fin)}</div>
                  </div>`;
                }).join('')}
              </div>
            `).join('')}
          </div>
          <div class="sp-map-zero">${escapeHtml(spec.zero)}</div>
          <div class="sp-map-foot">
            <span class="sp-map-legend"><i class="sp-dot-ini"></i> 声母 &nbsp;&nbsp;<i class="sp-dot-fin"></i> 韵母</span>
            ${isCurrentActive
              ? '<span class="count-tag accent">当前已启用</span>'
              : `<button type="button" class="btn btn-primary" id="btnSpMapUse">设为当前方案</button>`}
          </div>
        </div>
      `;
      $('#btnSpMapClose').onclick = closeSheetModal;
      box.querySelectorAll('[data-sp-map-tab]').forEach(btn => {
        btn.onclick = () => {
          state.spMapScheme = btn.dataset.spMapTab;
          renderSheetModal();
        };
      });
      const useBtn = $('#btnSpMapUse');
      if (useBtn) {
        useBtn.onclick = async () => {
          state.lastShuangpin = curKey;
          await savePrefs(pr => { pr.shuangpin = curKey; }, `已切换至${spec.name}`);
          renderSheetModal();
        };
      }
      return;
    }

    if (state.activeModal === 'onboarding') {
      const step = Math.max(0, Math.min(2, Number(state.onboardingStep || 0)));
      const curScheme = p.shuangpin || 'full';
      const schemeChoice = curScheme === 'full' ? 'full' : (isWubiScheme(curScheme) ? 'wubi' : (isCangjieScheme(curScheme) ? 'cangjie' : 'shuangpin'));
      const voiceOn = Boolean(p.voice_enabled);
      const stepBodies = [
        `
          <div class="ob-title">选择常用输入方案</div>
          <div class="ob-grid">
            <button type="button" class="ob-card ${schemeChoice === 'full' ? 'active' : ''}" data-ob-scheme="full">
              <strong>全拼输入</strong><span>默认推荐 · 中英混输</span>
            </button>
            <button type="button" class="ob-card ${schemeChoice === 'shuangpin' ? 'active' : ''}" data-ob-scheme="shuangpin">
              <strong>双拼 / 小鹤</strong><span>两键一字 · 高效连打</span>
            </button>
            <button type="button" class="ob-card ${schemeChoice === 'wubi' ? 'active' : ''}" data-ob-scheme="wubi">
              <strong>五笔输入</strong><span>86 / 98 / 新世纪</span>
            </button>
            <button type="button" class="ob-card ${schemeChoice === 'cangjie' ? 'active' : ''}" data-ob-scheme="cangjie">
              <strong>仓颉输入</strong><span>三代 / 五代 / 六代</span>
            </button>
          </div>
        `,
        `
          <div class="ob-title">按需开启语音与 AI</div>
          <div class="card" style="margin-top:4px;">
            <div class="setting-row">
              <div class="row-title">开启语音输入（按住右 Alt 说话）</div>
              <div class="row-right">
                <button type="button" class="switch ${voiceOn ? 'on' : ''}" id="btnObVoiceToggle" aria-label="开启语音输入"></button>
              </div>
            </div>
            <div class="setting-row">
              <div class="row-title">离线语音与翻译模型</div>
              <div class="row-right">
                <button type="button" class="btn" id="btnObGotoModels">去下载</button>
              </div>
            </div>
          </div>
        `,
        `
          <div class="ob-title">记住这 2 个键就够了</div>
          <div class="ob-keys">
            <div class="ob-key-row">
              <span class="kbd-group"><kbd>右 Alt</kbd></span>
              <span>说话上屏 · 选中文字说话即改写</span>
            </div>
            <div class="ob-key-row">
              <span class="kbd-group"><kbd>Alt</kbd><span class="kbd-plus">+</span><kbd>Q</kbd></span>
              <span>选区文字 AI · 连按两次直接原地润色</span>
            </div>
          </div>
          <input type="text" class="ai-input" id="obTryInput" placeholder="在这里试打一句中文体验一下…" style="margin-top:6px;" />
        `
      ];
      box.innerHTML = `
        <div class="ob-wrap">
          <div class="ob-head">
            <div class="ob-dots" aria-hidden="true">
              <i class="${step === 0 ? 'on' : ''}"></i>
              <i class="${step === 1 ? 'on' : ''}"></i>
              <i class="${step === 2 ? 'on' : ''}"></i>
            </div>
            <button type="button" class="ai-key-clear-link" id="btnObSkip">跳过</button>
          </div>
          <div class="ob-body">${stepBodies[step]}</div>
          <div class="ob-foot">
            ${step > 0 ? '<button type="button" class="btn" id="btnObPrev">上一步</button>' : '<span></span>'}
            <button type="button" class="btn btn-primary" id="btnObNext">${step < 2 ? '下一步' : '开始使用'}</button>
          </div>
        </div>
      `;
      const finishOb = () => {
        state.activeModal = null;
        renderSheetModal();
        savePrefs(pr => { pr.onboarding_completed = true; }, '');
      };
      $('#btnObSkip').onclick = finishOb;
      const prevBtn = $('#btnObPrev');
      if (prevBtn) prevBtn.onclick = () => { state.onboardingStep = step - 1; renderSheetModal(); };
      $('#btnObNext').onclick = () => {
        if (step < 2) { state.onboardingStep = step + 1; renderSheetModal(); }
        else finishOb();
      };
      box.querySelectorAll('[data-ob-scheme]').forEach(btn => {
        btn.onclick = () => {
          const v = btn.dataset.obScheme;
          const target = v === 'full' ? 'full' : (v === 'wubi' ? (state.lastWubi || 'wubi86') : (v === 'cangjie' ? (state.lastCangjie || 'cangjie5') : (state.lastShuangpin || 'xiaohe')));
          savePrefs(pr => { pr.shuangpin = target; }, '').then(() => renderSheetModal());
        };
      });
      const vTog = $('#btnObVoiceToggle');
      if (vTog) {
        vTog.onclick = () => {
          savePrefs(pr => { pr.voice_enabled = !pr.voice_enabled; }, '').then(() => renderSheetModal());
        };
      }
      const mBtn = $('#btnObGotoModels');
      if (mBtn) {
        mBtn.onclick = () => {
          savePrefs(pr => { pr.onboarding_completed = true; }, '');
          state.tab = 'voice';
          state.activeModal = 'voice_models';
          render();
          renderSheetModal();
        };
      }
      if (step === 2) {
        requestAnimationFrame(() => { const el = $('#obTryInput'); if (el) el.focus(); });
      }
      return;
    }

    if (state.activeModal === 'voice_models') {
      const v = state.data.voice || {};
      const installed = Array.isArray(v.installed_models)
        ? v.installed_models
        : (v.model_installed ? ['standard'] : []);
      const activeTier = (v.active_local_model || p.voice_local_model) === 'large' ? 'large' : 'standard';
      const cat = getVoiceCatalogModels();
      const dlTier = state.voiceDownloadTier || '';
      const dlLabel = state.voiceDownload || '';
      const dlPct = Number(state.voiceDownloadPercent || 0);

      const waveGlyph = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 12v0M8 8v8M12 5v14M16 8v8M20 12v0"/></svg>';
      const proGlyph = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1L7 17M17 7l2.1-2.1"/></svg>';
      const dlSvg = '<svg width="12.5" height="12.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11M7 11l5 5 5-5M5 20h14"/></svg>';
      const okSvg = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 13l4 4L19 7"/></svg>';

      const renderTierRow = (tier, glyph, tag, spec, desc, info) => {
        const modelName = info.name || (tier === 'large' ? 'Qwen3-ASR-0.6B' : 'X-ASR-zh-en');
        const isInstalled = installed.includes(tier);
        const isActive = isInstalled && activeTier === tier;
        const isDownloading = Boolean(dlLabel && dlTier === tier);
        const canDownload = Boolean(info.available);
        const sizeText = `${!canDownload && !isInstalled ? '约 ' : ''}${info.size_mb} MB`;

        let rightHtml = '';
        if (isDownloading) {
          rightHtml = `<button type="button" class="vm-dl-btn" disabled>${escapeHtml(dlLabel)}</button>`;
        } else if (isActive) {
          rightHtml = `<span class="vm-active-check" title="当前使用">${okSvg}</span>`;
        } else if (isInstalled) {
          rightHtml = `<button type="button" class="vm-use-btn" data-pick-voice-tier="${tier}">使用</button>`;
        } else if (canDownload) {
          rightHtml = `<button type="button" class="vm-dl-btn" data-dl-voice-tier="${tier}" ${dlLabel ? 'disabled' : ''}>${dlSvg}<span>下载</span></button>`;
        } else {
          rightHtml = '<span class="vm-soon-text">即将推出</span>';
        }

        const itemCls = isActive
          ? 'vm-item active'
          : (!isInstalled && !canDownload ? 'vm-item muted' : 'vm-item selectable');

        return `
          <div class="${itemCls}" ${isInstalled && !isActive ? `data-pick-voice-tier="${tier}"` : ''}>
            <div class="vm-item-left">
              <span class="vm-glyph">${glyph}</span>
              <div class="vm-info">
                <div class="vm-title-line">
                  <span class="vm-model-name">${escapeHtml(modelName)}</span>
                  <span class="vm-tag ${tier === 'standard' ? 'accent' : ''}">${tag}</span>
                </div>
                <div class="vm-sub">${sizeText} · ${spec}</div>
                <div class="vm-desc">${desc}</div>
              </div>
            </div>
            <div class="vm-item-right">${rightHtml}</div>
            ${isDownloading ? `<div class="vm-progress-bar"><i style="width:${Math.max(8, dlPct)}%"></i></div>` : ''}
          </div>
        `;
      };

      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>离线语音模型</span></div>
          <button class="lex-close-btn" id="btnVoiceModelsClose" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="vm-sheet-intro">纯本地离线识别，无需联网；两个模型可同时安装、随时切换。</div>
        <div class="vm-sheet-body">
          <div class="vm-list">
            ${renderTierRow('standard', waveGlyph, '推荐', 'Zipformer2 INT8', '轻量极速、低占用，适合日常中英混排短句', cat.standard)}
            ${renderTierRow('large', proGlyph, '高精度', '通义千问 INT8', '支持 52 语种与 22 种中文方言，长句更准', cat.large)}
          </div>
        </div>
        <div class="vm-sheet-foot">
          <button type="button" class="vm-cloud-link" id="btnVoiceModelsToCloud">
            <span>或改用云端语音 AI</span>
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>
          </button>
        </div>
      `;
      const closeModels = () => { state.activeModal = null; renderSheetModal(); };
      $('#btnVoiceModelsClose').onclick = closeModels;
      $('#btnVoiceModelsToCloud').onclick = () => {
        state.activeModal = null;
        state.tab = 'ai';
        state.aiSubTab = 'voice';
        renderSheetModal();
        render();
      };
      box.querySelectorAll('[data-pick-voice-tier]').forEach(el => {
        el.onclick = async (e) => {
          e.stopPropagation();
          const tier = el.dataset.pickVoiceTier === 'large' ? 'large' : 'standard';
          const name = tier === 'large' ? (cat.large.name || 'Qwen3-ASR-0.6B') : (cat.standard.name || 'X-ASR-zh-en');
          await savePrefs(pr => { pr.voice_local_model = tier; }, `已切换至 ${name}`);
          if (state.data.voice) state.data.voice.active_local_model = tier;
          renderSheetModal();
          render();
        };
      });
      box.querySelectorAll('[data-dl-voice-tier]').forEach(btn => {
        btn.onclick = (e) => {
          e.stopPropagation();
          startVoiceModelDownload(btn.dataset.dlVoiceTier === 'large' ? 'large' : 'standard');
        };
      });
      mask.onclick = e => { if (e.target === mask) closeModels(); };
      mask.classList.add('open');
      return;
    }

    if (state.activeModal === 'ai_prompt') {
      const curPrompt = p.voice_ai_custom_prompt || '';
      const packs = Array.isArray(state.aiStylesDraft) ? state.aiStylesDraft : (state.aiStyles || []);
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>提示词与风格包</span></div>
          <button class="lex-close-btn" id="btnAiPromptClose" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="ai-sheet-body ai-styles-scroll">
          <div class="ai-style-sec-head">
            <span>全局补充提示词</span>
          </div>
          <textarea id="aiPromptModalArea" class="ai-prompt-textarea" style="min-height:76px;" placeholder="例如：保持口语自然，专业术语保留英文">${escapeHtml(curPrompt)}</textarea>
          <div class="ai-style-sec-head" style="margin-top:14px;">
            <span>自定义风格包（按应用自动切换，并同步到 Alt+Q）</span>
            <button type="button" class="btn-text-subtle" id="btnAddAiStylePack">+ 添加</button>
          </div>
          <div class="ai-style-list" id="aiStylePackList">
            ${packs.length === 0 ? '<div class="ai-style-empty">暂无风格包，点击右上角添加</div>' : packs.map((pk, idx) => `
              <div class="ai-style-card" data-pack-idx="${idx}">
                <div class="ai-style-card-top">
                  <input class="ai-input ai-style-name" data-pack-field="name" data-pack-idx="${idx}" value="${escapeHtml(pk.name || '')}" placeholder="风格名（如 英文 PR）" maxlength="24" />
                  <input class="ai-input ai-style-apps mono" data-pack-field="apps" data-pack-idx="${idx}" value="${escapeHtml(Array.isArray(pk.apps) ? pk.apps.join(', ') : '')}" placeholder="绑定进程（如 Code.exe, WeChat.exe）" />
                  <button type="button" class="voice-mini-btn danger" data-pack-del="${idx}">删</button>
                </div>
                <textarea class="ai-prompt-textarea ai-style-prompt" data-pack-field="prompt" data-pack-idx="${idx}" placeholder="风格要求，如：改写为简洁地道的技术英文">${escapeHtml(pk.prompt || '')}</textarea>
              </div>
            `).join('')}
          </div>
        </div>
        <div class="lex-foot">
          <button type="button" class="btn-text-subtle" id="btnAiPromptClear" ${curPrompt ? '' : 'disabled'}>清空全局</button>
          <div style="display:inline-flex;gap:8px;align-items:center;">
            <button type="button" class="btn-text-subtle" id="btnAiPromptCancel">取消</button>
            <button type="button" class="btn-pill-done" id="btnAiPromptSave">保存</button>
          </div>
        </div>
      `;
      const collectDraft = () => {
        const list = [];
        box.querySelectorAll('.ai-style-card').forEach((card, idx) => {
          const name = (card.querySelector('[data-pack-field="name"]')?.value || '').trim();
          const appsRaw = (card.querySelector('[data-pack-field="apps"]')?.value || '').trim();
          const prompt = (card.querySelector('[data-pack-field="prompt"]')?.value || '').trim();
          const prev = packs[idx];
          const apps = appsRaw ? appsRaw.split(/[,，\s]+/).map(s => s.trim()).filter(Boolean) : [];
          list.push({ id: (prev && prev.id) || `style-${Date.now()}-${idx}`, name, prompt, apps });
        });
        state.aiStylesDraft = list;
        return list;
      };
      const closePrompt = () => { state.activeModal = null; renderSheetModal(); };
      $('#btnAiPromptClose').onclick = closePrompt;
      $('#btnAiPromptCancel').onclick = closePrompt;
      $('#btnAiPromptClear').onclick = () => {
        const ta = $('#aiPromptModalArea');
        if (ta) ta.value = '';
      };
      const btnAdd = $('#btnAddAiStylePack');
      if (btnAdd) {
        btnAdd.onclick = () => {
          const cur = collectDraft();
          cur.push({ id: `style-${Date.now()}`, name: '', prompt: '', apps: [] });
          state.aiStylesDraft = cur;
          renderSheetModal();
        };
      }
      box.querySelectorAll('[data-pack-del]').forEach(btn => {
        btn.onclick = () => {
          const idx = Number(btn.dataset.packDel);
          const cur = collectDraft();
          cur.splice(idx, 1);
          state.aiStylesDraft = cur;
          renderSheetModal();
        };
      });
      $('#btnAiPromptSave').onclick = async () => {
        const val = ($('#aiPromptModalArea') && $('#aiPromptModalArea').value) || '';
        const draftPacks = collectDraft().filter(pk => pk.name && pk.prompt);
        await savePrefs(pr => { pr.voice_ai_custom_prompt = val; }, '');
        const res = await rpc('ai_styles_save', { items: draftPacks }).catch(() => null);
        if (res && res.ok && res.data && Array.isArray(res.data.items)) {
          state.aiStyles = res.data.items;
        } else {
          state.aiStyles = draftPacks;
        }
        showToast('提示词与风格包已保存');
        closePrompt();
        render();
      };
      mask.onclick = e => { if (e.target === mask) closePrompt(); };
      mask.classList.add('open');
      return;
    }

    if (state.activeModal === 'ai_usage') {
      const usageAll = state.data.ai_usage || {};
      const range = state.aiUsageRange || 'today';
      const u = usageAll[range] || {
        text_calls: 0, prompt_tokens: 0, completion_tokens: 0, total_tokens: 0,
        estimated_calls: 0, text_avg_ms: 0, polish_calls: 0, translate_calls: 0,
        lookup_calls: 0, rewrite_calls: 0, voice_cloud_calls: 0,
        voice_cloud_audio_ms: 0, voice_cloud_avg_ms: 0
      };
      const hasUsageAny = Number(usageAll.total?.text_calls || 0) > 0 || Number(usageAll.total?.voice_cloud_calls || 0) > 0;
      const tokTotal = Math.max(Number(u.total_tokens || 0), 0);
      const promptPct = tokTotal > 0 ? Math.round((Number(u.prompt_tokens || 0) / tokTotal) * 100) : 0;
      const compPct = tokTotal > 0 ? Math.max(0, 100 - promptPct) : 0;
      const cloudCalls = Math.max(Number(u.voice_cloud_calls || 0), 0);
      const sceneParts = [];
      if (Number(u.translate_calls || 0) > 0) sceneParts.push(`翻译 ${u.translate_calls}`);
      if (Number(u.polish_calls || 0) > 0) sceneParts.push(`润色 ${u.polish_calls}`);
      if (Number(u.lookup_calls || 0) > 0) sceneParts.push(`划词 ${u.lookup_calls}`);
      if (Number(u.rewrite_calls || 0) > 0) sceneParts.push(`改写 ${u.rewrite_calls}`);

      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>AI 用量明细</span></div>
          <div style="display:inline-flex;align-items:center;gap:8px;">
            <div class="segmented" style="height:28px;" role="radiogroup" aria-label="统计范围">
              <button type="button" class="seg-btn ${range === 'today' ? 'active' : ''}" data-ai-sheet-range="today">今日</button>
              <button type="button" class="seg-btn ${range === 'month' ? 'active' : ''}" data-ai-sheet-range="month">本月</button>
              <button type="button" class="seg-btn ${range === 'total' ? 'active' : ''}" data-ai-sheet-range="total">全部</button>
            </div>
            <button class="lex-close-btn" id="btnAiUsageClose" aria-label="关闭" type="button">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
            </button>
          </div>
        </div>
        <div class="ai-sheet-body">
          <div class="ai-usage-sheet-grid">
            <div class="ai-usage-sheet-box">
              <span class="ai-usage-col-title">文字 AI</span>
              <div class="ai-usage-big">
                <span class="ai-usage-num">${u.estimated_calls > 0 && tokTotal > 0 ? '~' : ''}${formatAiUsageNumber(tokTotal)}</span>
                <span class="ai-usage-unit">Token</span>
              </div>
              <div class="ai-usage-bar" aria-hidden="true">
                ${promptPct > 0 ? `<span class="ai-usage-bar-a" style="width:${promptPct}%"></span>` : ''}
                ${compPct > 0 ? `<span class="ai-usage-bar-b" style="width:${compPct}%"></span>` : ''}
              </div>
              <div class="ai-usage-meta">
                <span class="ai-usage-dot a"><i></i>输入 ${formatCompactTokens(u.prompt_tokens)}</span>
                <span class="ai-usage-dot b"><i></i>输出 ${formatCompactTokens(u.completion_tokens)}</span>
                <span>${u.text_calls || 0} 次</span>
                ${u.text_avg_ms ? `<span>均 ${u.text_avg_ms} ms</span>` : ''}
              </div>
              ${sceneParts.length ? `<div class="ai-usage-scenes">${sceneParts.join(' · ')}</div>` : ''}
            </div>

            <div class="ai-usage-sheet-box">
              <span class="ai-usage-col-title">语音 AI</span>
              <div class="ai-usage-big">
                <span class="ai-usage-num">${formatAiUsageNumber(cloudCalls)}</span>
                <span class="ai-usage-unit">次 · ${formatDurationShort(u.voice_cloud_audio_ms)}</span>
              </div>
              <div class="ai-usage-bar" aria-hidden="true">
                ${cloudCalls > 0 ? '<span class="ai-usage-bar-a" style="width:100%"></span>' : ''}
              </div>
              <div class="ai-usage-meta">
                <span>${p.voice_engine === 'cloud' ? '云端识别' : '本地离线'}</span>
                ${u.voice_cloud_avg_ms ? `<span>均 ${u.voice_cloud_avg_ms} ms</span>` : ''}
              </div>
            </div>
          </div>
        </div>
        <div class="lex-foot">
          <button type="button" class="btn-text-subtle" id="btnResetAiUsageModal" ${hasUsageAny ? '' : 'disabled'}>清空统计</button>
          <button type="button" class="btn-pill-done" id="btnSheetDone">完成</button>
        </div>
      `;
      const closeUsage = () => { state.activeModal = null; renderSheetModal(); };
      $('#btnAiUsageClose').onclick = closeUsage;
      $('#btnSheetDone').onclick = closeUsage;
      box.querySelectorAll('[data-ai-sheet-range]').forEach(btn => {
        btn.onclick = () => {
          state.aiUsageRange = btn.dataset.aiSheetRange || 'today';
          renderSheetModal();
        };
      });
      const btnReset = $('#btnResetAiUsageModal');
      if (btnReset) {
        btnReset.onclick = () => {
          openConfirm('清空 AI 用量统计', '将清空本地记录的 Token 与调用次数统计，不影响接口配置与密钥。', '清空', async () => {
            const res = await rpc('ai_usage_reset', {});
            if (res && res.ok && res.data) {
              state.data.ai_usage = res.data;
              showToast('已清空 AI 用量统计');
              renderSheetModal();
              render();
            }
          });
        };
      }
      mask.onclick = e => { if (e.target === mask) closeUsage(); };
      mask.classList.add('open');
      requestAnimationFrame(() => syncSegmentedSliders());
      return;
    }

    if (state.activeModal === 'backup') {
      renderBackupSheet(box);
      $('#btnSheetDone').onclick = closeSheetModal;
      mask.onclick = e => { if (e.target === mask) closeSheetModal(); };
      mask.classList.add('open');
      return;
    }
    if (state.activeModal === 'voice_vocab') {
      const rawLines = (state.voiceVocabText || '')
        .split(/\r?\n/)
        .map(s => s.trim())
        .filter(s => s && !s.startsWith('#'));
      const rules = [];
      const terms = [];
      rawLines.forEach((line, idx) => {
        const m = line.match(/^(.+?)(?:=>|->|→)(.+)$/);
        if (m) rules.push({ idx, from: m[1].trim(), to: m[2].trim() });
        else terms.push({ idx, word: line });
      });
      const textMode = Boolean(state.voiceVocabTextMode);
      const saveVocabContent = async (content, toastMsg) => {
        const res = await rpc('voice_vocab_save', { content });
        if (res && res.ok) {
          if (res.data && res.data.voice) state.data.voice = res.data.voice;
          state.voiceVocabText = content;
          if (toastMsg) showToast(toastMsg);
          renderSheetModal();
          render();
        } else {
          showToast((res && res.error) || '保存失败');
        }
      };

      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>术语与纠错词典</span><span class="section-count">${rawLines.length}</span></div>
          <div style="display:inline-flex;align-items:center;gap:8px;">
            <div class="segmented" style="height:26px;">
              <button type="button" class="seg-btn ${!textMode ? 'active' : ''}" data-vv-view="list">列表</button>
              <button type="button" class="seg-btn ${textMode ? 'active' : ''}" data-vv-view="text">批量</button>
            </div>
            <button class="lex-close-btn" id="btnVoiceVocabClose" aria-label="关闭" type="button">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
            </button>
          </div>
        </div>
        ${textMode ? `
          <div style="flex:1;min-height:0;padding:0 20px 14px;display:flex;flex-direction:column;">
            <textarea id="voiceVocabArea" class="snippet-textarea" style="flex:1;min-height:220px;" placeholder="通家=>桐家&#10;桐家输入法&#10;TypeScript">${escapeHtml(state.voiceVocabText || '')}</textarea>
          </div>
          <div class="lex-foot">
            <button type="button" class="btn-text-subtle" id="btnVoiceVocabCancel">取消</button>
            <button type="button" class="btn-pill-done" id="btnVoiceVocabSave">保存</button>
          </div>
        ` : `
          <div class="vocab-add-bar">
            <input class="vocab-add-input" id="vvFromInput" type="text" placeholder="专有词 / 错词" autocomplete="off" />
            <span class="vocab-arrow">→</span>
            <input class="vocab-add-input" id="vvToInput" type="text" placeholder="替换为（留空即热词）" autocomplete="off" />
            <button type="button" class="btn btn-primary" id="btnVvAdd">添加</button>
          </div>
          <div class="vocab-body">
            ${rawLines.length === 0 ? `
              <div class="lex-empty">
                <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" style="opacity:.45;"><path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/></svg>
                <span>暂无术语或纠错规则</span>
              </div>
            ` : `
              ${rules.length > 0 ? `
                <div>
                  <div class="vocab-group-label">纠错替换</div>
                  <div class="lex-card">
                    ${rules.map(r => `
                      <div class="vocab-rule-row">
                        <span class="vocab-rule-pair"><span class="vocab-src">${escapeHtml(r.from)}</span><span class="vocab-arrow">→</span><span class="vocab-dst">${escapeHtml(r.to)}</span></span>
                        <button type="button" class="lex-pill-del" data-vv-del="${r.idx}" aria-label="删除"><svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
                      </div>
                    `).join('')}
                  </div>
                </div>
              ` : ''}
              ${terms.length > 0 ? `
                <div>
                  <div class="vocab-group-label">专有热词</div>
                  <div class="vocab-chip-grid">
                    ${terms.map(t => `
                      <span class="vocab-chip">
                        <span>${escapeHtml(t.word)}</span>
                        <button type="button" class="lex-pill-del" data-vv-del="${t.idx}" aria-label="删除"><svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
                      </span>
                    `).join('')}
                  </div>
                </div>
              ` : ''}
            `}
          </div>
          <div class="lex-foot">
            <span></span>
            <button type="button" class="btn-pill-done" id="btnSheetDone">完成</button>
          </div>
        `}
      `;
      const closeVocab = () => { state.activeModal = null; renderSheetModal(); };
      $('#btnVoiceVocabClose').onclick = closeVocab;
      box.querySelectorAll('[data-vv-view]').forEach(btn => {
        btn.onclick = () => {
          state.voiceVocabTextMode = btn.dataset.vvView === 'text';
          renderSheetModal();
        };
      });
      if (textMode) {
        $('#btnVoiceVocabCancel').onclick = closeVocab;
        $('#btnVoiceVocabSave').onclick = async () => {
          const content = ($('#voiceVocabArea') && $('#voiceVocabArea').value) || '';
          await saveVocabContent(content, '词典已保存');
          closeVocab();
        };
      } else {
        const doAdd = async () => {
          const fromEl = $('#vvFromInput');
          const toEl = $('#vvToInput');
          const from = fromEl ? fromEl.value.trim() : '';
          const to = toEl ? toEl.value.trim() : '';
          if (!from) return;
          const entry = to ? `${from}=>${to}` : from;
          const next = [entry, ...rawLines.filter(l => l !== entry)].join('\n');
          await saveVocabContent(next, '已添加');
        };
        $('#btnVvAdd').onclick = doAdd;
        ['#vvFromInput', '#vvToInput'].forEach(sel => {
          const el = $(sel);
          if (el) el.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); doAdd(); } };
        });
        box.querySelectorAll('[data-vv-del]').forEach(btn => {
          btn.onclick = async () => {
            const idx = Number(btn.dataset.vvDel);
            const next = rawLines.filter((_, i) => i !== idx).join('\n');
            await saveVocabContent(next, '已删除');
          };
        });
        const doneEl = $('#btnSheetDone');
        if (doneEl) doneEl.onclick = closeVocab;
      }
      mask.onclick = (e) => { if (e.target === mask) closeVocab(); };
      mask.classList.add('open');
      return;
    }

    if (state.activeModal === 'voice_history') {
      const mode = state.voiceHistMode || 'all';
      const query = state.voiceHistQuery || '';
      const items = state.voiceHistItems || [];
      const modeNames = { dictate: '口述', translate: '翻译', rewrite: '改写', lookup: '划词' };
      const fmtTime = (ts) => {
        if (!ts) return '';
        const d = new Date(ts * 1000);
        const pad = n => String(n).padStart(2, '0');
        return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
      };
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>语音历史记录</span><span class="section-count">${items.length}</span></div>
          <button class="lex-close-btn" id="btnVoiceHistClose" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="voice-hist-toolbar">
          <input class="voice-hist-search" id="voiceHistSearch" type="text" value="${escapeHtml(query)}" placeholder="搜索内容或应用…" />
          <div class="segmented" role="tablist">
            <button class="seg-btn ${mode === 'all' ? 'active' : ''}" data-vh-mode="all">全部</button>
            <button class="seg-btn ${mode === 'dictate' ? 'active' : ''}" data-vh-mode="dictate">口述</button>
            <button class="seg-btn ${mode === 'translate' ? 'active' : ''}" data-vh-mode="translate">翻译</button>
            <button class="seg-btn ${mode === 'rewrite' ? 'active' : ''}" data-vh-mode="rewrite">改写</button>
          </div>
        </div>
        <div class="voice-hist-list">
          ${items.length === 0 ? `
            <div class="lex-empty">
              <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" style="opacity:.45;"><rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10a7 7 0 0 0 14 0"/><line x1="12" y1="17" x2="12" y2="21"/></svg>
              <span>暂无语音记录</span>
            </div>
          ` : items.map(it => `
            <div class="voice-hist-item">
              <div class="voice-hist-head">
                <div class="voice-hist-meta">
                  <span class="voice-hist-tag">${modeNames[it.mode] || it.mode}</span>
                  ${it.app_name ? `<span>${escapeHtml(it.app_name)}</span>` : ''}
                  <span>${fmtTime(it.timestamp)}</span>
                </div>
                <div class="voice-hist-acts">
                  ${it.can_retry ? `<button type="button" class="voice-mini-btn" data-vh-retry="${it.id}">换引擎重转</button>` : ''}
                  ${it.raw_text && it.raw_text !== it.final_text ? `<button type="button" class="voice-mini-btn" data-vh-raw="${it.id}">复制原稿</button>` : ''}
                  <button type="button" class="voice-mini-btn" data-vh-copy="${it.id}">复制</button>
                  <button type="button" class="voice-mini-btn danger" data-vh-del="${it.id}">删除</button>
                </div>
              </div>
              <div class="voice-hist-final">${escapeHtml(it.final_text || '')}</div>
              ${it.raw_text && it.raw_text !== it.final_text ? `<div class="voice-hist-raw">${escapeHtml(it.raw_text)}</div>` : ''}
            </div>
          `).join('')}
        </div>
        <div class="lex-foot">
          ${items.length > 0 ? '<button type="button" class="btn-text-subtle" id="btnVoiceHistClear">清空全部</button>' : '<span></span>'}
          <button type="button" class="btn-pill-done" id="btnVoiceHistDone">完成</button>
        </div>
      `;
      const closeHist = () => { state.activeModal = null; renderSheetModal(); };
      const reloadHist = async () => {
        const res = await rpc('voice_history_list', { mode: state.voiceHistMode || 'all', query: state.voiceHistQuery || '', limit: 80 });
        state.voiceHistItems = (res && res.ok && res.data && Array.isArray(res.data.items)) ? res.data.items : [];
        state.voiceRetryEngines = (res && res.ok && res.data && Array.isArray(res.data.retry_engines)) ? res.data.retry_engines : [];
        renderSheetModal();
      };
      box.querySelectorAll('[data-vh-retry]').forEach(btn => {
        btn.onclick = async () => {
          const id = Number(btn.dataset.vhRetry);
          btn.disabled = true;
          btn.textContent = '重转中…';
          const res = await rpc('voice_retry_audio', { id, engine: 'auto' }).catch(() => null);
          if (res && res.ok) {
            showToast(`已用 ${res.data?.engine || '备选引擎'} 重转并复制`);
            reloadHist();
          } else {
            showToast((res && res.error) || '录音缓存已过期');
            btn.disabled = false;
            btn.textContent = '换引擎重转';
          }
        };
      });
      $('#btnVoiceHistClose').onclick = closeHist;
      $('#btnVoiceHistDone').onclick = closeHist;
      box.querySelectorAll('[data-vh-mode]').forEach(btn => {
        btn.onclick = () => { state.voiceHistMode = btn.dataset.vhMode; reloadHist(); };
      });
      const searchEl = $('#voiceHistSearch');
      if (searchEl) {
        searchEl.oninput = () => {
          state.voiceHistQuery = searchEl.value;
          clearTimeout(state._vhTimer);
          state._vhTimer = setTimeout(reloadHist, 180);
        };
      }
      box.querySelectorAll('[data-vh-copy]').forEach(btn => {
        btn.onclick = async () => {
          const it = items.find(x => String(x.id) === String(btn.dataset.vhCopy));
          if (!it) return;
          const res = await rpc('voice_history_copy', { text: it.final_text || '' });
          if (res && res.ok) showToast('已复制');
        };
      });
      box.querySelectorAll('[data-vh-raw]').forEach(btn => {
        btn.onclick = async () => {
          const it = items.find(x => String(x.id) === String(btn.dataset.vhRaw));
          if (!it || !it.raw_text) return;
          const res = await rpc('voice_history_copy', { text: it.raw_text });
          if (res && res.ok) showToast('已复制未润色原稿');
        };
      });
      box.querySelectorAll('[data-vh-del]').forEach(btn => {
        btn.onclick = async () => {
          const res = await rpc('voice_history_delete', { id: Number(btn.dataset.vhDel) });
          if (res && res.ok && res.data && res.data.voice) state.data.voice = res.data.voice;
          reloadHist();
          render();
        };
      });
      const btnClear = $('#btnVoiceHistClear');
      if (btnClear) {
        btnClear.onclick = () => {
          openConfirm('清空语音历史', '确认清空全部语音历史记录吗？', '全部清空', async () => {
            const res = await rpc('voice_history_clear', {});
            if (res && res.ok && res.data && res.data.voice) state.data.voice = res.data.voice;
            state.voiceHistItems = [];
            showToast('已清空');
            renderSheetModal();
            render();
          });
        };
      }
      mask.onclick = (e) => { if (e.target === mask) closeHist(); };
      mask.classList.add('open');
      return;
    }

    if (state.activeModal === 'snippet') {
      const isEdit = state.editingSnippetIdx !== null && state.editingSnippetIdx >= 0;
      const existing = isEdit
        ? parseSnippetEntry((state.data.snippets || [])[state.editingSnippetIdx])
        : { trigger: '', text: '' };
      box.innerHTML = `
        <div class="snippet-sheet-head">
          <div class="snippet-sheet-title">${isEdit ? '编辑常用语' : '添加常用语'}</div>
          <button class="snippet-sheet-close" id="btnSnipClose" title="关闭" aria-label="关闭">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="snippet-form-row">
          <label class="snippet-form-label" for="snipContentInput">内容</label>
          <div class="snippet-form-field">
            <div class="snippet-textarea-wrap">
              <textarea id="snipContentInput" class="snippet-textarea" maxlength="5000" placeholder="输入常用语">${escapeHtml(existing.text)}</textarea>
              <span class="snippet-char-count" id="snipCharCount">${existing.text.length}/5000</span>
            </div>
          </div>
        </div>
        <div class="snippet-form-row">
          <label class="snippet-form-label" for="snipTriggerInput">触发词</label>
          <div class="snippet-form-field">
            <input id="snipTriggerInput" class="snippet-trigger-input" type="text" maxlength="8" placeholder="留空默认取前 3 字首字母" value="${escapeHtml(existing.trigger)}" autocomplete="off" spellcheck="false" />
          </div>
        </div>
        <div class="snippet-sheet-foot">
          <button class="btn-pill-cancel" id="btnSnipCancel">取消</button>
          <button class="btn-pill-submit" id="btnSnipSubmit" ${existing.text.trim() ? '' : 'disabled'}>${isEdit ? '保存' : '添加'}</button>
        </div>
      `;

      const contentEl = $('#snipContentInput');
      const triggerEl = $('#snipTriggerInput');
      const countEl = $('#snipCharCount');
      const submitBtn = $('#btnSnipSubmit');

      const syncSubmit = () => {
        const len = contentEl.value.length;
        countEl.textContent = `${len}/5000`;
        submitBtn.disabled = contentEl.value.trim().length === 0;
      };
      contentEl.oninput = syncSubmit;
      triggerEl.oninput = () => {
        const cleaned = triggerEl.value.replace(/[^\u4e00-\u9fa5a-zA-Z0-9]/g, '').slice(0, 8);
        if (cleaned !== triggerEl.value) triggerEl.value = cleaned;
      };

      $('#btnSnipClose').onclick = closeSheetModal;
      $('#btnSnipCancel').onclick = closeSheetModal;
      submitBtn.onclick = async () => {
        const text = contentEl.value.trim();
        if (!text) return;
        const trigger = triggerEl.value.replace(/[^\u4e00-\u9fa5a-zA-Z0-9]/g, '').slice(0, 8);
        const serialized = serializeSnippetEntry(trigger, text);
        const list = [...(state.data.snippets || [])];
        if (isEdit && state.editingSnippetIdx < list.length) {
          list[state.editingSnippetIdx] = serialized;
        } else {
          list.unshift(serialized);
        }
        const res = await rpc('save_snippets', list);
        if (res.ok) {
          state.data.snippets = res.data;
          closeSheetModal();
          render();
          showToast(isEdit ? '常用语已更新' : '已添加常用语并立即生效');
        } else {
          showToast(res.error || '保存失败');
        }
      };
      requestAnimationFrame(() => contentEl.focus());
    } else if (state.activeModal === 'emoji') {
      const emOn = Boolean(p.enable_emoji_hint);
      const kmOn = Boolean(p.enable_kaomoji_hint);
      box.innerHTML = `
        <div class="sheet-head">
          <div class="sheet-title">表情和颜文字推荐</div>
          <button class="lex-close-btn sheet-head-action" id="btnSheetCloseX" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="hint-card">
          <div class="hint-card-row">
            <span class="hint-card-title">Emoji 推荐</span>
            <button class="switch ${emOn ? 'on' : ''}" id="modalSwEmoji" aria-label="Emoji 推荐"></button>
          </div>
          <div class="hint-card-well">
            <div class="mini-cand-bar ${emOn ? '' : 'muted'}">
              <span class="mini-cand"><span class="n">1</span>哈哈</span>
              <span class="mini-cand hl"><span class="n">2</span>😀</span>
              <span class="mini-cand"><span class="n">3</span>好好</span>
              <span class="mini-cand"><span class="n">4</span>还好</span>
              <span class="mini-cand"><span class="n">5</span>很好</span>
              <span class="mini-cand"><span class="n">6</span>呵呵</span>
              <span class="mini-cand"><span class="n">7</span>还会</span>
            </div>
          </div>
        </div>
        <div class="hint-card">
          <div class="hint-card-row">
            <span class="hint-card-title">颜文字推荐</span>
            <button class="switch ${kmOn ? 'on' : ''}" id="modalSwKaomoji" aria-label="颜文字推荐"></button>
          </div>
          <div class="hint-card-well">
            <div class="mini-cand-bar ${kmOn ? '' : 'muted'}">
              <span class="mini-cand"><span class="n">1</span>开心</span>
              <span class="mini-cand hl"><span class="n">2</span>~\\(≧▽≦)/~</span>
              <span class="mini-cand"><span class="n">3</span>可惜</span>
              <span class="mini-cand"><span class="n">4</span>开学</span>
              <span class="mini-cand"><span class="n">5</span>看下</span>
              <span class="mini-cand"><span class="n">6</span>科学</span>
            </div>
          </div>
        </div>
        <div class="sheet-foot">
          <button class="btn-pill-done" id="btnSheetDone">完成</button>
        </div>
      `;
      $('#modalSwEmoji').onclick = () => savePrefs(pr => { pr.enable_emoji_hint = !pr.enable_emoji_hint; });
      $('#modalSwKaomoji').onclick = () => savePrefs(pr => { pr.enable_kaomoji_hint = !(pr.enable_kaomoji_hint !== false); });
      const xEm = $('#btnSheetCloseX');
      if (xEm) xEm.onclick = closeSheetModal;
    } else if (state.activeModal === 'fuzzy') {
      const fzOn = Boolean(p.fuzzy_enabled);
      const pendingItem = state.pendingFuzzyKey
        ? FUZZY_ITEMS.find(it => it.key === state.pendingFuzzyKey)
        : null;
      const renderGroup = (title, items) => `
        <div>
          ${title ? `<div class="fuzzy-group-title">${title}</div>` : ''}
          <div class="fuzzy-list-card">
            ${items.map(item => `
              <div class="fuzzy-list-row">
                <span class="fuzzy-pair-label">${item.label}</span>
                <button class="switch ${p.fuzzy[item.key] ? 'on' : ''}" data-modal-fuzzy="${item.key}" aria-label="${item.label}" ${fzOn ? '' : 'tabindex="-1"'}></button>
              </div>
            `).join('')}
          </div>
        </div>
      `;

      box.innerHTML = `
        <div class="fuzzy-sheet-top">
          <div class="sheet-head">
            <div class="sheet-title">模糊拼音</div>
            <button class="lex-close-btn sheet-head-action" id="btnSheetCloseX" aria-label="关闭" type="button">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
            </button>
          </div>
          <div class="fuzzy-list-card">
            <div class="fuzzy-list-row">
              <span class="hint-card-title">模糊拼音</span>
              <button class="switch ${fzOn ? 'on' : ''}" id="modalSwFuzzyMaster" aria-label="模糊拼音总开关"></button>
            </div>
          </div>
        </div>
        <div class="fuzzy-scroll ${fzOn ? '' : 'is-disabled'}" id="fuzzyScrollArea">
          ${renderGroup('声母', FUZZY_INITIALS)}
          ${renderGroup('韵母', FUZZY_FINALS)}
          ${renderGroup('其他', FUZZY_WHOLE)}
        </div>
        <div class="fuzzy-sheet-foot">
          <button class="btn-pill-done" id="btnSheetDone">完成</button>
        </div>
        ${pendingItem ? `
          <div class="fuzzy-confirm-mask" id="fuzzyConfirmMask">
            <div class="fuzzy-confirm-box" role="dialog" aria-modal="true">
              <div class="fuzzy-confirm-cards">
                <div class="fuzzy-demo-card">
                  <div class="fuzzy-demo-py">${renderFuzzyDemoPy(pendingItem.l)}</div>
                  <div class="fuzzy-demo-words">${pendingItem.words.map(w => `<span>${w}</span>`).join('')}</div>
                </div>
                <span class="fuzzy-demo-eq">=</span>
                <div class="fuzzy-demo-card">
                  <div class="fuzzy-demo-py">${renderFuzzyDemoPy(pendingItem.r)}</div>
                  <div class="fuzzy-demo-words">${pendingItem.words.map(w => `<span>${w}</span>`).join('')}</div>
                </div>
              </div>
              <div class="fuzzy-confirm-foot">
                <button class="btn" id="btnFuzzyCancel">取消</button>
                <button class="btn btn-primary" id="btnFuzzyConfirm">开启</button>
              </div>
            </div>
          </div>
        ` : ''}
      `;

      const scrollEl = $('#fuzzyScrollArea');
      if (scrollEl) {
        scrollEl.scrollTop = state.fuzzyScrollTop;
        scrollEl.onscroll = () => { state.fuzzyScrollTop = scrollEl.scrollTop; };
      }

      $('#modalSwFuzzyMaster').onclick = () => {
        state.pendingFuzzyKey = null;
        savePrefs(pr => { pr.fuzzy_enabled = !pr.fuzzy_enabled; });
      };
      const xFz = $('#btnSheetCloseX');
      if (xFz) xFz.onclick = closeSheetModal;

      box.querySelectorAll('[data-modal-fuzzy]').forEach(el => {
        el.onclick = () => {
          if (!state.data.prefs.fuzzy_enabled) return;
          const key = el.dataset.modalFuzzy;
          if (state.data.prefs.fuzzy[key]) {
            // 关闭直接生效
            savePrefs(pr => { pr.fuzzy[key] = false; });
          } else {
            // 开启弹出对比示例确认浮层（对齐图一）
            state.pendingFuzzyKey = key;
            renderSheetModal();
          }
        };
      });

      if (pendingItem) {
        const cancelConfirm = () => {
          state.pendingFuzzyKey = null;
          renderSheetModal();
        };
        $('#btnFuzzyCancel').onclick = cancelConfirm;
        $('#fuzzyConfirmMask').onclick = (e) => {
          if (e.target.id === 'fuzzyConfirmMask') cancelConfirm();
        };
        $('#btnFuzzyConfirm').onclick = () => {
          const k = pendingItem.key;
          state.pendingFuzzyKey = null;
          savePrefs(pr => { pr.fuzzy[k] = true; });
        };
      }
    } else if (state.activeModal === 'userwords') {
      const userWords = state.data.user_words || [];
      const userWordsTotal = Number(state.data.user_words_total ?? userWords.length);
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>个人学习词</span><span class="section-count" id="modalUwCount">${userWordsTotal}</span></div>
          <div class="lex-head-right">
            <div class="lex-view-switch" role="tablist" aria-label="切换视图">
              <button class="lex-view-btn ${state.userWordView === 'list' ? 'active' : ''}" data-uw-view="list" title="列表视图" aria-label="列表视图" type="button">
                <svg width="13.5" height="13.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h16"/></svg>
              </button>
              <button class="lex-view-btn ${state.userWordView === 'grid' ? 'active' : ''}" data-uw-view="grid" title="网格视图" aria-label="网格视图" type="button">
                <svg width="13.5" height="13.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></svg>
              </button>
            </div>
            <button class="lex-close-btn" id="btnSheetCloseX" title="关闭" aria-label="关闭" type="button">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
            </button>
          </div>
        </div>
        <div class="lex-bar">
          <div class="lex-input-shell">
            <svg class="lex-input-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
            <input type="text" class="lex-input" id="modalUserWordSearch" value="${escapeHtml(state.userWordQuery || '')}" autocomplete="off" spellcheck="false" />
          </div>
        </div>
        <div class="lex-scroll" id="modalUserWordsList">${renderUserWordsMarkup(userWords)}</div>
        <div class="lex-foot">
          <span></span>
          <button class="btn-pill-done" id="btnSheetDone">完成</button>
        </div>
      `;
      const bindDel = () => {
        const listEl = $('#modalUserWordsList');
        if (!listEl) return;
        listEl.querySelectorAll('[data-del-userword-word]').forEach(btn => {
          btn.onclick = async () => {
            const pinyin = btn.dataset.delUserwordPy;
            const word = btn.dataset.delUserwordWord;
            const res = await rpc('delete_user_word', { pinyin, word });
            if (res.ok) {
              state.data.user_words_total = res.data.total;
              state.data.user_words = (state.data.user_words || []).filter(
                w => !(w.pinyin === pinyin && w.word === word)
              );
              const badge = $('#modalUwCount');
              if (badge) badge.textContent = String(res.data.total);
              listEl.innerHTML = renderUserWordsMarkup(state.data.user_words);
              bindDel();
              render();
              showToast(`已移除「${word}」`);
            }
          };
        });
      };
      bindDel();
      box.querySelectorAll('[data-uw-view]').forEach(btn => {
        btn.onclick = () => {
          const next = btn.dataset.uwView === 'grid' ? 'grid' : 'list';
          if (state.userWordView === next) return;
          state.userWordView = next;
          try { localStorage.setItem('tj_uw_view', next); } catch {}
          box.querySelectorAll('[data-uw-view]').forEach(b => b.classList.toggle('active', b === btn));
          const listEl = $('#modalUserWordsList');
          if (listEl) {
            listEl.innerHTML = renderUserWordsMarkup(state.data.user_words || []);
            bindDel();
          }
        };
      });
      const uwInput = $('#modalUserWordSearch');
      if (uwInput) {
        let uwTimer = null;
        uwInput.oninput = () => {
          state.userWordQuery = uwInput.value;
          clearTimeout(uwTimer);
          uwTimer = setTimeout(async () => {
            const res = await rpc('list_user_words', { query: state.userWordQuery, limit: 80 });
            if (res.ok && res.data && state.activeModal === 'userwords') {
              state.data.user_words_total = res.data.total;
              state.data.user_words = res.data.items || [];
              const badge = $('#modalUwCount');
              if (badge) badge.textContent = String(res.data.total);
              const listEl = $('#modalUserWordsList');
              if (listEl) {
                listEl.innerHTML = renderUserWordsMarkup(state.data.user_words);
                bindDel();
              }
            }
          }, 140);
        };
      }
      const xBtn = $('#btnSheetCloseX');
      if (xBtn) xBtn.onclick = closeSheetModal;

    } else if (state.activeModal === 'personal') {
      const items = state.data.personal_entities || [];
      const total = Number(state.data.personal_entities_total ?? items.length);
      const customCats = state.data.personal_categories || [];
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>个人智能记忆</span><span class="section-count" id="modalPeCount">${total}</span></div>
          <button class="lex-close-btn" id="btnSheetCloseX" title="关闭" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="lex-bar">
          <div class="lex-input-shell">
            <svg class="lex-input-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>
            <input type="text" class="lex-input" id="modalPeInput" autocomplete="off" spellcheck="false" />
            <button class="lex-add-btn" type="button" id="btnPeAdd">添加</button>
          </div>
          <div class="lex-filter-pills" role="tablist">
            ${PERSONAL_KINDS.map(k => `
              <button class="lex-pill ${state.personalFilter === k.key ? 'active' : ''}" data-pe-filter="${k.key}" type="button">${k.label}</button>
            `).join('')}
            ${customCats.map(cat => `
              <button class="lex-pill ${state.personalFilter === `custom:${cat}` ? 'active' : ''}" data-pe-filter="custom:${escapeHtml(cat)}" type="button">
                <span>${escapeHtml(cat)}</span>
                <span class="lex-pill-del" data-del-pe-cat="${escapeHtml(cat)}" title="删除分类" role="button" tabindex="-1">
                  <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
                </span>
              </button>
            `).join('')}
            ${state.personalCatAdding
              ? `<input class="lex-pill-input" id="modalPeCatInput" type="text" maxlength="12" placeholder="分类名" autocomplete="off" />`
              : `<button class="lex-pill-add" id="btnAddPeCat" title="添加分类" aria-label="添加分类" type="button"><svg width="11.5" height="11.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg></button>`
            }
          </div>
        </div>
        <div class="lex-scroll" id="modalPeList">${renderPersonalEntitiesMarkup(items)}</div>
        <div class="lex-foot">
          ${items.length > 0 ? '<button class="btn-text-subtle" id="btnModalClearPe" type="button">全部清空</button>' : '<span></span>'}
          <button class="btn-pill-done" id="btnSheetDone">完成</button>
        </div>
      `;
      const refreshPeList = () => {
        const listEl = $('#modalPeList');
        const badge = $('#modalPeCount');
        const cur = state.data.personal_entities || [];
        if (badge) badge.textContent = String(cur.length);
        if (listEl) {
          listEl.innerHTML = renderPersonalEntitiesMarkup(cur);
          listEl.querySelectorAll('[data-copy-personal]').forEach(btn => {
            btn.onclick = () => {
              const v = btn.dataset.copyPersonal || '';
              if (navigator.clipboard && v) {
                navigator.clipboard.writeText(v).catch(() => {});
              }
              showToast('已复制');
            };
          });
          listEl.querySelectorAll('[data-del-personal]').forEach(btn => {
            btn.onclick = async () => {
              const value = btn.dataset.delPersonal;
              const res = await rpc('remove_personal_entity', { value });
              if (res.ok && res.data) {
                state.data.personal_entities = res.data.items || [];
                state.data.personal_entities_total = res.data.total;
                renderSheetModal();
                render();
                showToast('已移除');
              }
            };
          });
        }
      };
      refreshPeList();
      box.querySelectorAll('[data-pe-filter]').forEach(btn => {
        btn.onclick = (e) => {
          if (e.target.closest('[data-del-pe-cat]')) return;
          state.personalFilter = btn.dataset.peFilter || '';
          box.querySelectorAll('[data-pe-filter]').forEach(b => b.classList.toggle('active', b === btn));
          refreshPeList();
        };
      });
      box.querySelectorAll('[data-del-pe-cat]').forEach(delBtn => {
        delBtn.onclick = async (e) => {
          e.stopPropagation();
          const name = delBtn.dataset.delPeCat;
          const res = await rpc('remove_personal_category', { name });
          if (res.ok && res.data) {
            state.data.personal_entities = res.data.items || [];
            state.data.personal_entities_total = res.data.total;
            state.data.personal_categories = res.data.categories || [];
            if (state.personalFilter === `custom:${name}`) state.personalFilter = '';
            renderSheetModal();
            showToast(`已移除分类「${name}」`);
          }
        };
      });
      const btnAddPeCat = $('#btnAddPeCat');
      if (btnAddPeCat) {
        btnAddPeCat.onclick = () => {
          state.personalCatAdding = true;
          renderSheetModal();
          const ci = $('#modalPeCatInput');
          if (ci) ci.focus();
        };
      }
      const peCatInp = $('#modalPeCatInput');
      if (peCatInp) {
        const commitPeCat = async () => {
          const name = peCatInp.value.trim();
          state.personalCatAdding = false;
          if (name) {
            const res = await rpc('add_personal_category', { name });
            if (res.ok && res.data) {
              state.data.personal_categories = res.data.categories || [];
              state.personalFilter = `custom:${name}`;
            }
          }
          renderSheetModal();
        };
        peCatInp.onkeydown = (e) => {
          if (e.key === 'Enter') { e.preventDefault(); commitPeCat(); }
          else if (e.key === 'Escape') { e.preventDefault(); state.personalCatAdding = false; renderSheetModal(); }
        };
        peCatInp.onblur = () => { commitPeCat(); };
      }
      const doAddPe = async () => {
        const inp = $('#modalPeInput');
        const value = inp ? inp.value.trim() : '';
        if (!value) return;
        const kind = state.personalFilter || '';
        const res = await rpc('add_personal_entity', { kind, value });
        if (res.ok && res.data) {
          state.data.personal_entities = res.data.items || [];
          state.data.personal_entities_total = res.data.total;
          if (Array.isArray(res.data.categories)) state.data.personal_categories = res.data.categories;
          renderSheetModal();
          render();
          showToast(res.data.added > 0 ? '已添加' : '已存在');
        } else {
          showToast(res.error || '添加失败');
        }
      };
      const addBtn = $('#btnPeAdd');
      if (addBtn) addBtn.onclick = doAddPe;
      const peInput = $('#modalPeInput');
      if (peInput) {
        peInput.onkeydown = (e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            doAddPe();
          }
        };
      }
      const clrPeBtn = $('#btnModalClearPe');
      if (clrPeBtn) {
        clrPeBtn.onclick = () => {
          openConfirm('清空全部个人记忆', '确认删除当前全部个人记忆吗？', '全部清空', async () => {
            const res = await rpc('clear_personal_entities');
            if (res.ok) {
              state.data.personal_entities = [];
              state.data.personal_entities_total = 0;
              renderSheetModal();
              render();
              showToast(`已清空 ${res.data.cleared} 条`);
            }
          });
        };
      }
      const xBtn = $('#btnSheetCloseX');
      if (xBtn) xBtn.onclick = closeSheetModal;

    } else if (state.activeModal === 'blocked') {
      const blocked = state.data.blocked || [];
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title"><span>已屏蔽词</span><span class="section-count">${blocked.length}</span></div>
          <button class="lex-close-btn" id="btnSheetCloseX" title="关闭" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="lex-scroll">
          ${blocked.length === 0
            ? `<div class="lex-empty">
                 <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" style="opacity:.45;"><circle cx="12" cy="12" r="9"/><path d="M5.6 5.6l12.8 12.8"/></svg>
                 <span>暂无屏蔽词</span>
               </div>`
            : `<div class="lex-card">
                ${blocked.map(b => `
                  <div class="lex-row">
                    <div class="lex-row-main">
                      <span class="lex-word">${escapeHtml(b.word)}</span>
                      <span class="lex-py">${escapeHtml(b.pinyin)}</span>
                    </div>
                    <button class="lex-restore-btn" data-modal-unblock-py="${escapeHtml(b.pinyin)}" data-modal-unblock-word="${escapeHtml(b.word)}" type="button">恢复</button>
                  </div>
                `).join('')}
              </div>`
          }
        </div>
        <div class="lex-foot">
          ${blocked.length > 0 ? '<button class="btn-text-subtle" id="btnModalClearBlocked" type="button">全部恢复</button>' : '<span></span>'}
          <button class="btn-pill-done" id="btnSheetDone">完成</button>
        </div>
      `;
      box.querySelectorAll('[data-modal-unblock-word]').forEach(btn => {
        btn.onclick = async () => {
          const pinyin = btn.dataset.modalUnblockPy;
          const word = btn.dataset.modalUnblockWord;
          const res = await rpc('unblock_word', { pinyin, word });
          if (res.ok) {
            state.data.blocked = res.data.blocked;
            renderSheetModal();
            render();
            showToast(`已恢复「${word}」`);
          }
        };
      });
      const clrBtn = $('#btnModalClearBlocked');
      if (clrBtn) {
        clrBtn.onclick = () => {
          openConfirm('恢复全部屏蔽词', '确认恢复当前全部屏蔽词吗？', '全部恢复', async () => {
            const res = await rpc('clear_blocked');
            if (res.ok) {
              state.data.blocked = [];
              renderSheetModal();
              render();
              showToast(`已恢复 ${res.data.cleared} 条`);
            }
          });
        };
      }
      const xBtn = $('#btnSheetCloseX');
      if (xBtn) xBtn.onclick = closeSheetModal;
    } else if (state.activeModal === 'feedback') {
      const email = 'wotrix@foxmail.com';
      box.className = 'sheet-box doc-sheet';
      box.style.width = '440px';
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title">反馈与联系</div>
          <button class="lex-close-btn" id="btnSheetCloseX" title="关闭" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="doc-sheet-body">
          <div class="feedback-mail-box">
            <span class="feedback-mail-addr">${email}</span>
            <button class="btn" id="btnModalCopyEmail" type="button">复制</button>
          </div>
          <div>遇到异常或有功能建议时，可将情况与导出的诊断日志一并发送至上述邮箱。</div>
        </div>
        <div class="feedback-actions">
          <button class="btn" id="btnModalExportDiag" type="button">导出诊断日志</button>
          <button class="btn btn-primary" id="btnModalOpenMailto" type="button">打开邮件客户端</button>
        </div>
      `;
      const xBtn = $('#btnSheetCloseX');
      if (xBtn) xBtn.onclick = closeSheetModal;
      const copyBtn = $('#btnModalCopyEmail');
      if (copyBtn) {
        copyBtn.onclick = async () => {
          try {
            if (navigator.clipboard && navigator.clipboard.writeText) {
              await navigator.clipboard.writeText(email);
            } else {
              const ta = document.createElement('textarea');
              ta.value = email;
              document.body.appendChild(ta);
              ta.select();
              document.execCommand('copy');
              document.body.removeChild(ta);
            }
            showToast(`已复制 ${email}`);
          } catch {
            showToast(email);
          }
        };
      }
      const mailBtn = $('#btnModalOpenMailto');
      if (mailBtn) {
        mailBtn.onclick = async () => {
          const subject = encodeURIComponent(`桐家输入法反馈 (${formatAppVersion(state.data.build_version)})`);
          const url = `mailto:${email}?subject=${subject}`;
          const res = await rpc('open_external_url', { url });
          if (res && res.ok) {
            showToast('正在打开默认邮件客户端…');
          } else {
            window.open(url, '_blank');
          }
        };
      }
      const diagBtn = $('#btnModalExportDiag');
      if (diagBtn) {
        diagBtn.onclick = async () => {
          const res = await fileDialog('export_diag');
          if (res.cancelled) return;
          if (res.ok) showToast('诊断日志已导出');
          else showToast(res.error || '导出失败');
        };
      }
    } else if (state.activeModal === 'terms') {
      box.className = 'sheet-box doc-sheet';
      box.style.width = '500px';
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title">用户协议与版权声明</div>
          <button class="lex-close-btn" id="btnSheetCloseX" title="关闭" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="doc-sheet-body">
          <div>
            <div class="doc-section-h">1. 开源软件许可（GPL-3.0）</div>
            <div>桐家输入法（Tongjia IME）依据 GNU General Public License v3.0（GPL-3.0-only）开源发布。在遵守协议的前提下，您可免费使用、研究、修改与分发；对外分发修改版本须保留原有版权与无担保声明、标明修改记录并随附 LICENSE 与 NOTICE.md。</div>
          </div>
          <div>
            <div class="doc-section-h">2. 知识产权与商标</div>
            <div>本软件原创代码、界面与文档版权归 Copyright © 2026 3-threes 及贡献者所有。「桐家输入法」「Tongjia IME」名称及专属图标的商标与品牌权益予以保留，GPL-3.0 不自动授予商标或官方背书许可；第三方开源组件、词库及 Unicode CLDR 数据归其各自权利人所有。</div>
          </div>
          <div>
            <div class="doc-section-h">3. 使用规范与第三方接口</div>
            <div>本软件仅提供本地输入、剪贴板辅助、离线/可选云端语音转写等工具能力。您应确保输入内容、导入词库及自行配置的第三方云端 ASR / AI 接口符合适用法律法规；第三方接口的计费与服务协议由您与对应服务商直接约定。</div>
          </div>
          <div>
            <div class="doc-section-h">4. 免责声明与联系</div>
            <div>依据 GPL-3.0，本软件按「现状（AS IS）」提供，不附带任何明示或默示担保。对因系统变更、异常断电或误操作导致的数据丢失不承担额外赔偿责任，建议定期备份个人数据。版权或协议疑问请联系 wotrix@foxmail.com。</div>
          </div>
        </div>
      `;
      const xBtn = $('#btnSheetCloseX');
      if (xBtn) xBtn.onclick = closeSheetModal;
    } else if (state.activeModal === 'privacy') {
      box.className = 'sheet-box doc-sheet';
      box.style.width = '500px';
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title">隐私政策</div>
          <button class="lex-close-btn" id="btnSheetCloseX" title="关闭" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="doc-sheet-body">
          <div>
            <div class="doc-section-h">1. 零云端上报与零遥测</div>
            <div>桐家输入法默认完全离线运行。您的按键记录、候选习惯、剪贴板历史、语音历史、常用语与打字统计均不会上传至任何远程服务器，软件不含广告 SDK、行为埋点或静默遥测。</div>
          </div>
          <div>
            <div class="doc-section-h">2. 本机数据与剪贴板保护</div>
            <div>设置、词库和输入统计保存在 %APPDATA%\\Tongjia\\，个性化重排数据保存在 %LOCALAPPDATA%\\Tongjia\\reranker\\。剪贴板历史会自动跳过带有 Windows 隐私标记（如密码管理器）的敏感内容。</div>
          </div>
          <div>
            <div>备份为明文，可能含个人记忆和剪贴板置顶内容。每日备份默认关闭，开启后保留最近 7 份。恢复前另存所选数据，保留最近 3 份。清除原数据后，仍需单独删除数据目录下 backups 中的副本及自行导出的文件。</div>
          </div>
          <div>
            <div class="doc-section-h">3. 麦克风与语音识别</div>
            <div>仅在您主动触发语音输入或点击麦克风测试时按需采集音频，平时不后台监听。默认使用本机离线模型在本地完成转写，音频数据不离开设备。</div>
          </div>
          <div>
            <div class="doc-section-h">4. 可选第三方接口与诊断日志</div>
            <div>仅当您主动启用「云端语音 API」或「AI 语音润色 / 翻译」时，音频或转写文本才会直连发送至您指定的第三方服务端；API 密钥经 Windows DPAPI 绑定当前本机用户加密保存。导出的诊断日志为脱敏本地文件，不会自动上传。</div>
          </div>
        </div>
      `;
      const xBtn = $('#btnSheetCloseX');
      if (xBtn) xBtn.onclick = closeSheetModal;
    } else if (state.activeModal === 'credits') {
      const credits = [
        { name: 'Unicode Emoji 17.0 & CLDR', role: 'Copyright © 1991-2026 Unicode, Inc. · Emoji 全量数据与中文检索注释', lic: 'Unicode-3.0' },
        { name: 'Rime 万象语言模型与词库', role: '中文统计语法模型与基础词库（amzxyz / rime_wanxiang）', lic: 'CC-BY-4.0 / GPL-3.0' },
        { name: 'Sherpa-ONNX / X-ASR-zh-en & Silero VAD', role: 'k2-fsa 离线中英语音识别模型与 Silero 语音端点检测', lic: 'Apache-2.0 / MIT' },
        { name: 'Qwen3-ASR-0.6B', role: '阿里通义千问开源多语种与方言离线语音识别模型（INT8 ONNX）', lic: 'Apache-2.0' },
        { name: 'Helsinki-NLP OPUS-MT (zh↔en)', role: '赫尔辛基大学语言技术组开源中英双向离线神经翻译模型（INT8 ONNX）', lic: 'CC-BY-4.0' },
        { name: 'chinese-ime-lm & 神经重排训练语料', role: 'metasequoiaime 底座与 C4 / FineWeb-2 / LCCC / COIG-CQIA / BelleGroup', lic: 'Apache-2.0 / ODC-BY / MIT' },
        { name: 'ONNX Runtime & ort', role: '本地神经网络推理引擎与 Rust 绑定（Microsoft / pykeio）', lic: 'MIT / Apache-2.0' },
        { name: 'Rime 五笔 86 / 98 / 新世纪 06', role: 'rime-wubi、rime-wubi98 与 rime-wubi06 开源五笔码表', lic: 'LGPL-3.0 / GPL-3.0 / Apache-2.0' },
        { name: '小鹤音形 & Rime 仓颉三 / 五 / 六代', role: '小鹤音形词表与 rime-cangjie 开源形码表（参考 juxu 整理）', lic: 'LGPL-3.0 / GPL-3.0' },
        { name: '雾凇拼音 radical_pinyin & CyIME 分类词库', role: 'U 模式万字拆字词表（iDvel）与 6 大垂直分类词库（Cyletix）', lic: 'GPL-3.0' },
        { name: 'OpenCC / ECDICT / rime_kaomoji_dict', role: '简繁转换词表、离线英汉释义与颜文字扩展数据', lic: 'Apache-2.0 / MIT' },
        { name: 'Rust & windows-rs / WebView2', role: '原生 TSF 输入框架与桌面设置界面底层支持', lic: 'MIT / Apache-2.0' }
      ];
      box.className = 'sheet-box doc-sheet';
      box.style.width = '540px';
      box.innerHTML = `
        <div class="lex-head">
          <div class="lex-title">开源致谢与版权署名</div>
          <button class="lex-close-btn" id="btnSheetCloseX" title="关闭" aria-label="关闭" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
        </div>
        <div class="doc-sheet-body">
          <div class="credits-list">
            ${credits.map(c => `
              <div class="credit-row">
                <div class="credit-main">
                  <div class="credit-name">${escapeHtml(c.name)}</div>
                  <div class="credit-role">${escapeHtml(c.role)}</div>
                </div>
                <span class="credit-lic">${escapeHtml(c.lic)}</span>
              </div>
            `).join('')}
          </div>
          <div style="font-size:11.5px;color:var(--text-3);margin-top:8px;">完整第三方许可声明、Unicode License v3 全文与贡献者协议（CLA）详见软件目录 LICENSE、NOTICE.md 与仓库 CLA.md。</div>
        </div>
      `;
      const xBtn = $('#btnSheetCloseX');
      if (xBtn) xBtn.onclick = closeSheetModal;
    }

    const doneBtn = $('#btnSheetDone');
    if (doneBtn) doneBtn.onclick = closeSheetModal;
    mask.onclick = (e) => { if (e.target === mask) closeSheetModal(); };
    mask.classList.add('open');
  }

  function render() {
    if (!state.data) return;
    renderNav();
    renderTopbar();

    let html = '';
    if (state.search.trim()) {
      html = renderSearchResults(state.search);
    } else if (state.tab === 'input') {
      html = renderInputTab();
    } else if (state.tab === 'voice') {
      html = renderVoiceTab();
    } else if (state.tab === 'ai') {
      html = renderAiTab();
    } else if (state.tab === 'snippets') {
      html = renderSnippetsTab();
    } else if (state.tab === 'appearance') {
      html = renderAppearanceTab();
    } else if (state.tab === 'dict') {
      html = renderDictTab();
    } else if (state.tab === 'shortcuts') {
      html = renderShortcutsTab();
    } else if (state.tab === 'updates') {
      html = renderUpdatesTab();
    }

    const pcEl = $('#pageContent');
    const viewSig = state.search.trim() ? `search` : `${state.tab}:${state.snippetsSubtab}`;
    const tabChanged = state._lastViewSig !== undefined && state._lastViewSig !== viewSig;
    state._lastViewSig = viewSig;
    pcEl.innerHTML = html;
    if (tabChanged) {
      if (state.tabEnterTimer) {
        clearTimeout(state.tabEnterTimer);
        state.tabEnterTimer = null;
      }
      pcEl.classList.remove('tab-entering');
      void pcEl.offsetWidth;
      pcEl.classList.add('tab-entering');
      state.tabEnterTimer = setTimeout(() => {
        pcEl.classList.remove('tab-entering');
        state.tabEnterTimer = null;
      }, 360);
    } else {
      pcEl.classList.remove('tab-entering');
    }
    bindContentEvents();
    startVoiceAuroraPreview();
    syncSegmentedSliders();
    renderSheetModal();
    syncSwitchTransitions();
    syncPanelPreviewTransitions();
    if (typeof demoCtrl !== 'undefined' && demoCtrl.activeKey) {
      const sameRow = pcEl.querySelector(`.setting-row[data-demo="${demoCtrl.activeKey}"]`);
      if (!sameRow || state.activeModal) {
        demoCtrl.hideImmediate();
      } else {
        demoCtrl.activeRow = sameRow;
        demoCtrl.positionFor(sameRow, true);
      }
    }
  }

  /* ==================== 分段选择器 & 药丸开关丝滑过渡（跨 DOM 重建 FLIP） ==================== */
  const segRectCache = new Map();
  const switchStateCache = new Map();

  function syncSegmentedSliders() {
    const pcEl = $('#pageContent');
    if (!pcEl) return;
    pcEl.querySelectorAll('.segmented').forEach((seg, idx) => {
      const activeBtn = seg.querySelector('.seg-btn.active');
      if (!activeBtn) return;
      const aria = seg.getAttribute('aria-label') || '';
      const segKey = seg.dataset.segId || (aria ? `seg-${state.tab}-${aria}` : `seg-${state.tab}-${idx}`);
      let slider = seg.querySelector('.seg-slider');
      if (!slider) {
        slider = document.createElement('div');
        slider.className = 'seg-slider';
        slider.setAttribute('aria-hidden', 'true');
        seg.insertBefore(slider, seg.firstChild);
      }
      seg.classList.add('has-slider');
      const targetX = activeBtn.offsetLeft;
      const targetW = activeBtn.offsetWidth;
      if (targetW <= 0) return;
      const prev = segRectCache.get(segKey);
      if (prev && (prev.x !== targetX || prev.w !== targetW)) {
        slider.style.transition = 'none';
        slider.style.width = `${prev.w}px`;
        slider.style.transform = `translateX(${prev.x}px)`;
        void slider.offsetWidth;
        slider.style.transition = '';
        requestAnimationFrame(() => {
          slider.style.width = `${targetW}px`;
          slider.style.transform = `translateX(${targetX}px)`;
        });
      } else {
        slider.style.transition = 'none';
        slider.style.width = `${targetW}px`;
        slider.style.transform = `translateX(${targetX}px)`;
        void slider.offsetWidth;
        slider.style.transition = '';
      }
      segRectCache.set(segKey, { x: targetX, w: targetW });
    });
  }

  function syncSwitchTransitions() {
    document.querySelectorAll('#pageContent .switch, #sheetBox .switch').forEach((sw, idx) => {
      const scope = sw.closest('#sheetBox') ? `sheet-${state.activeModal || ''}` : state.tab;
      const key = `${scope}|${sw.dataset.toggle || sw.dataset.fuzzy || sw.getAttribute('aria-label') || idx}`;
      const isOn = sw.classList.contains('on');
      const prev = switchStateCache.get(key);
      if (prev !== undefined && prev !== isOn) {
        sw.classList.add('no-anim');
        sw.classList.toggle('on', prev);
        void sw.offsetWidth;
        sw.classList.remove('no-anim');
        requestAnimationFrame(() => {
          sw.classList.toggle('on', isOn);
        });
      }
      switchStateCache.set(key, isOn);
    });
  }

  let panelPreviewCache = null;
  let _panelDemoTimer = null;
  const PANEL_MINI_ORDER = ['clipboard', 'snippets', 'emoji', 'kaomoji', 'symbols'];
  const PANEL_MINI_PLACEHOLDERS = {
    clipboard: '搜索剪贴板…',
    snippets: '搜索常用语…',
    emoji: '搜索 Emoji…',
    kaomoji: '搜索颜文字…',
    symbols: '搜索符号…',
  };

  function stopPanelPreviewDemo() {
    if (_panelDemoTimer) {
      clearTimeout(_panelDemoTimer);
      _panelDemoTimer = null;
    }
  }

  function applyPanelMiniTab(win, tabKey, animate = true) {
    const tabsEl = win.querySelector('#panelMiniTabs');
    const bodyEl = win.querySelector('#panelMiniBody');
    const searchTextEl = win.querySelector('#panelMiniSearchText');
    if (!tabsEl) return;
    let slider = tabsEl.querySelector('.panel-mini-tab-slider');
    if (!slider) {
      slider = document.createElement('div');
      slider.className = 'panel-mini-tab-slider';
      slider.setAttribute('aria-hidden', 'true');
      tabsEl.insertBefore(slider, tabsEl.firstChild);
    }
    tabsEl.querySelectorAll('.panel-mini-tab').forEach(el => {
      el.classList.toggle('active', el.dataset.miniTab === tabKey);
    });
    if (bodyEl) {
      bodyEl.querySelectorAll('.panel-mini-pane').forEach(el => {
        el.classList.toggle('active', el.dataset.miniPane === tabKey);
      });
    }
    if (searchTextEl) {
      searchTextEl.textContent = PANEL_MINI_PLACEHOLDERS[tabKey] || '搜索…';
    }
    const activeTabEl = tabsEl.querySelector(`.panel-mini-tab[data-mini-tab="${tabKey}"]`);
    if (activeTabEl && activeTabEl.offsetWidth > 0) {
      const tx = activeTabEl.offsetLeft;
      const tw = activeTabEl.offsetWidth;
      if (!animate) {
        slider.style.transition = 'none';
        slider.style.width = `${tw}px`;
        slider.style.transform = `translateX(${tx}px)`;
        void slider.offsetWidth;
        slider.style.transition = '';
      } else {
        slider.style.width = `${tw}px`;
        slider.style.transform = `translateX(${tx}px)`;
      }
      panelPreviewCache = { ...(panelPreviewCache || {}), tabX: tx, tabW: tw, liveTab: tabKey };
    }
  }

  function syncPanelPreviewTransitions() {
    stopPanelPreviewDemo();
    const win = $('#panelMiniWin');
    if (!win) return;
    const curBd = win.dataset.bd || 'standard';
    const curTab = win.dataset.tab || 'clipboard';
    const curFocus = win.dataset.focus === '1';
    const curSkin = win.dataset.skin || '';
    const tabsEl = $('#panelMiniTabs');
    const searchEl = $('#panelMiniSearch');
    const emojiEl = $('#panelMiniEmoji');

    // 修改 Emoji 肤色时自动滑到 Emoji 页展示弹跳变色
    const skinChanged = Boolean(panelPreviewCache && panelPreviewCache.skin !== undefined && panelPreviewCache.skin !== curSkin);
    const targetTab = skinChanged ? 'emoji' : curTab;

    // 1. 迷你标签栏物理滑动胶囊（跨重绘 FLIP）
    if (tabsEl) {
      let slider = tabsEl.querySelector('.panel-mini-tab-slider');
      if (!slider) {
        slider = document.createElement('div');
        slider.className = 'panel-mini-tab-slider';
        slider.setAttribute('aria-hidden', 'true');
        tabsEl.insertBefore(slider, tabsEl.firstChild);
      }
      const prevTab = panelPreviewCache && (panelPreviewCache.liveTab || panelPreviewCache.tab);
      const prevW = panelPreviewCache && panelPreviewCache.tabW;
      const prevX = panelPreviewCache && panelPreviewCache.tabX;
      if (prevTab && prevTab !== targetTab && prevW > 0) {
        slider.style.transition = 'none';
        slider.style.width = `${prevW}px`;
        slider.style.transform = `translateX(${prevX}px)`;
        void slider.offsetWidth;
        slider.style.transition = '';
        requestAnimationFrame(() => applyPanelMiniTab(win, targetTab, true));
      } else {
        applyPanelMiniTab(win, targetTab, false);
      }

      // 允许直接点击迷你窗口顶部任意标签体验切页动画
      tabsEl.querySelectorAll('.panel-mini-tab').forEach(btn => {
        btn.onclick = () => {
          const tk = btn.dataset.miniTab;
          if (!tk) return;
          applyPanelMiniTab(win, tk, true);
          schedulePanelDemo(4200);
        };
      });
    }

    // 2. 通透度 / 聚焦搜索 / Emoji 肤色跨重绘平滑衔接
    if (panelPreviewCache) {
      if (panelPreviewCache.bd && panelPreviewCache.bd !== curBd) {
        win.classList.add('no-anim');
        win.classList.remove(`bd-${curBd}`);
        win.classList.add(`bd-${panelPreviewCache.bd}`);
        void win.offsetWidth;
        win.classList.remove('no-anim');
        requestAnimationFrame(() => {
          win.classList.remove(`bd-${panelPreviewCache.bd}`);
          win.classList.add(`bd-${curBd}`);
        });
      }
      if (searchEl && panelPreviewCache.focus !== undefined && panelPreviewCache.focus !== curFocus) {
        searchEl.style.transition = 'none';
        searchEl.classList.toggle('is-focus', panelPreviewCache.focus);
        void searchEl.offsetWidth;
        searchEl.style.transition = '';
        requestAnimationFrame(() => {
          searchEl.classList.toggle('is-focus', curFocus);
        });
      }
      if (emojiEl && skinChanged) {
        emojiEl.classList.remove('pop');
        void emojiEl.offsetWidth;
        emojiEl.classList.add('pop');
      }
    }

    panelPreviewCache = {
      ...(panelPreviewCache || {}),
      bd: curBd,
      tab: curTab,
      liveTab: targetTab,
      focus: curFocus,
      skin: curSkin,
    };

    // 3. 柔和连贯自动轮播（切完设置后先停 3.6s 供确认，之后按序轻柔滑行演示 5 个面板页）
    const reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const schedulePanelDemo = (delayMs) => {
      stopPanelPreviewDemo();
      if (reduced) return;
      _panelDemoTimer = setTimeout(() => {
        if (!win.isConnected || state.tab !== 'snippets' || state.snippetsSubtab !== 'panel') {
          stopPanelPreviewDemo();
          return;
        }
        const cur = (panelPreviewCache && panelPreviewCache.liveTab) || targetTab;
        const nextIdx = (PANEL_MINI_ORDER.indexOf(cur) + 1) % PANEL_MINI_ORDER.length;
        applyPanelMiniTab(win, PANEL_MINI_ORDER[nextIdx], true);
        schedulePanelDemo(2600);
      }, delayMs);
    };
    schedulePanelDemo(skinChanged ? 3800 : 2800);
  }

