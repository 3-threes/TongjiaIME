  function renderSnippetsTab() {
    const p = state.data.prefs || {};
    const rawSnippets = state.data.snippets || [];
    const snippets = rawSnippets.map(parseSnippetEntry);
    const clipCount = state.data.clipboard_count || 0;
    const sub = state.snippetsSubtab || 'snippets';
    const isSnip = sub === 'snippets';
    const isClip = sub === 'clipboard';
    const isPanelCfg = sub === 'panel';
    const backdrop = p.panel_backdrop || 'standard';
    const defTab = p.panel_default_tab || 'last';
    const autoFocus = Boolean(p.panel_auto_focus_search);
    const skinId = p.panel_emoji_skin || '';
    const skinMeta = PANEL_SKIN_TONES.find(s => s.id === skinId) || PANEL_SKIN_TONES[0];
    const activePreviewTab = defTab === 'last' ? 'clipboard' : defTab;

    return `
      <div class="subtab-bar">
        <div class="segmented" data-seg-id="input-panel-subtab" role="tablist">
          <button class="seg-btn ${isSnip ? 'active' : ''}" data-snip-subtab="snippets">常用语</button>
          <button class="seg-btn ${isClip ? 'active' : ''}" data-snip-subtab="clipboard">剪贴板</button>
          <button class="seg-btn ${isPanelCfg ? 'active' : ''}" data-snip-subtab="panel">面板设置</button>
        </div>
      </div>

      ${isPanelCfg ? `
        <div class="panel-subtab-pane">
        <div class="section-group">
          <div class="panel-preview-stage">
            <div class="panel-mini-win bd-${escapeHtml(backdrop)}" id="panelMiniWin" data-bd="${escapeHtml(backdrop)}" data-tab="${escapeHtml(activePreviewTab)}" data-focus="${autoFocus ? '1' : '0'}" data-skin="${escapeHtml(skinId)}">
              <div class="panel-mini-tabs" id="panelMiniTabs">
                <span class="panel-mini-tab ${activePreviewTab === 'clipboard' ? 'active' : ''}" data-mini-tab="clipboard">剪贴</span>
                <span class="panel-mini-tab ${activePreviewTab === 'snippets' ? 'active' : ''}" data-mini-tab="snippets">常用</span>
                <span class="panel-mini-tab ${activePreviewTab === 'emoji' ? 'active' : ''}" data-mini-tab="emoji">Emoji</span>
                <span class="panel-mini-tab ${activePreviewTab === 'kaomoji' ? 'active' : ''}" data-mini-tab="kaomoji">颜文</span>
                <span class="panel-mini-tab ${activePreviewTab === 'symbols' ? 'active' : ''}" data-mini-tab="symbols">符号</span>
              </div>
              <div class="panel-mini-search ${autoFocus ? 'is-focus' : ''}" id="panelMiniSearch">
                <svg class="panel-mini-search-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.6-3.6"/></svg>
                <span id="panelMiniSearchText">搜索剪贴板…</span>
                <i class="panel-mini-caret" aria-hidden="true"></i>
              </div>
              <div class="panel-mini-body" id="panelMiniBody">
                <div class="panel-mini-pane ${activePreviewTab === 'clipboard' ? 'active' : ''}" data-mini-pane="clipboard">
                  <div class="panel-mini-card is-hl"><span class="panel-mini-card-text">今天下午三点评审新版本</span><span class="panel-mini-tag">置顶</span></div>
                  <div class="panel-mini-card"><span class="panel-mini-card-text">https://tongjia.ime</span><span class="panel-mini-time">刚刚</span></div>
                </div>
                <div class="panel-mini-pane ${activePreviewTab === 'snippets' ? 'active' : ''}" data-mini-pane="snippets">
                  <div class="panel-mini-card is-hl"><span class="panel-mini-card-text">wotrix@foxmail.com</span><span class="panel-mini-tag">yx</span></div>
                  <div class="panel-mini-card"><span class="panel-mini-card-text">收到，我马上跟进处理</span><span class="panel-mini-tag">sd</span></div>
                </div>
                <div class="panel-mini-pane ${activePreviewTab === 'emoji' ? 'active' : ''}" data-mini-pane="emoji">
                  <div class="panel-mini-grid">
                    <span class="panel-mini-cell is-hl"><span class="panel-mini-emoji" id="panelMiniEmoji">${skinMeta.sample}</span></span>
                    <span class="panel-mini-cell">✨</span>
                    <span class="panel-mini-cell">🎉</span>
                    <span class="panel-mini-cell">🚀</span>
                    <span class="panel-mini-cell">👍</span>
                    <span class="panel-mini-cell">❤️</span>
                    <span class="panel-mini-cell">🔥</span>
                    <span class="panel-mini-cell">💡</span>
                  </div>
                </div>
                <div class="panel-mini-pane ${activePreviewTab === 'kaomoji' ? 'active' : ''}" data-mini-pane="kaomoji">
                  <div class="panel-mini-grid cols-2">
                    <span class="panel-mini-cell kao is-hl">(｡･ω･｡)ﾉ♡</span>
                    <span class="panel-mini-cell kao">٩(ˊᗜˋ*)و</span>
                    <span class="panel-mini-cell kao">(ง •̀_•́)ง</span>
                    <span class="panel-mini-cell kao">(=^･ω･^=)</span>
                  </div>
                </div>
                <div class="panel-mini-pane ${activePreviewTab === 'symbols' ? 'active' : ''}" data-mini-pane="symbols">
                  <div class="panel-mini-grid">
                    <span class="panel-mini-cell sym is-hl">「」</span>
                    <span class="panel-mini-cell sym">→</span>
                    <span class="panel-mini-cell sym">★</span>
                    <span class="panel-mini-cell sym">⌘</span>
                    <span class="panel-mini-cell sym">✓</span>
                    <span class="panel-mini-cell sym">·</span>
                    <span class="panel-mini-cell sym">©</span>
                    <span class="panel-mini-cell sym">∞</span>
                  </div>
                </div>
              </div>
            </div>
            <div class="panel-preview-info">
              <div class="panel-preview-title">输入板与剪贴板</div>
              <div class="panel-preview-actions">
                <div class="panel-preview-action-row">
                  <button class="btn btn-primary" type="button" id="btnOpenInputPanelNow">输入板</button>
                  <div class="kbd-group" aria-hidden="true">${renderHotkeyKbd(resolveHotkeyStr(p, 'panel_hotkey', 'Alt+V'))}</div>
                </div>
                <div class="panel-preview-action-row">
                  <button class="btn" type="button" id="btnOpenClipboardNow">剪贴板</button>
                  <div class="kbd-group" aria-hidden="true">${renderHotkeyKbd(resolveHotkeyStr(p, 'clipboard_hotkey', 'Alt+W'))}</div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div class="section-group">
          <div class="card">
            <div class="setting-row">
              <div class="row-title">毛玻璃通透度</div>
              <div class="row-right">
                <div class="segmented" data-seg-id="panel-backdrop">
                  <button class="seg-btn ${backdrop === 'translucent' ? 'active' : ''}" data-panel-backdrop="translucent">通透</button>
                  <button class="seg-btn ${backdrop === 'standard' ? 'active' : ''}" data-panel-backdrop="standard">标准</button>
                  <button class="seg-btn ${backdrop === 'solid' ? 'active' : ''}" data-panel-backdrop="solid">实底</button>
                </div>
              </div>
            </div>
            <div class="setting-row">
              <div class="row-title">默认打开页</div>
              <div class="row-right">
                <div class="segmented" data-seg-id="panel-default-tab">
                  ${PANEL_DEFAULT_TABS.map(t => `
                    <button class="seg-btn ${defTab === t.key ? 'active' : ''}" data-panel-deftab="${t.key}">${t.label}</button>
                  `).join('')}
                </div>
              </div>
            </div>
            <div class="setting-row">
              <div class="row-title">Emoji 肤色</div>
              <div class="row-right">
                <div class="skin-picker-row">
                  ${PANEL_SKIN_TONES.map(s => `
                    <button class="skin-dot-btn ${skinId === s.id ? 'active' : ''}" data-panel-skin="${escapeHtml(s.id)}" title="${s.label} ${s.sample}" aria-label="${s.label}" type="button">
                      <span style="background:${s.color};"></span>
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
            <div class="setting-row">
              <div class="row-title">打开时聚焦搜索</div>
              <div class="row-right">
                <button class="switch ${autoFocus ? 'on' : ''}" role="switch" aria-checked="${autoFocus}" data-toggle="panel_auto_focus_search" type="button"></button>
              </div>
            </div>
          </div>
        </div>
        </div>
      ` : isClip ? `
        <div class="section-group">
          <div class="card">
            <div class="setting-row">
              <div class="row-title">剪贴板历史</div>
              <div class="row-right">
                <button class="switch ${p.clipboard_history_enabled ? 'on' : ''}" data-toggle="clipboard_history_enabled" aria-label="记录剪贴板历史"></button>
              </div>
            </div>
            <div class="setting-row">
              <span class="count-tag">${clipCount} 条</span>
              <div class="row-right">
                <button class="btn-text-subtle" type="button" id="btnClearUnpinnedClip">清空未置顶</button>
                <button class="btn btn-primary" type="button" id="btnOpenClipboard">打开面板</button>
              </div>
            </div>
          </div>
        </div>

        <div class="section-group">
          <div class="section-label"><span>剪贴板分类</span></div>
          <div class="card">
            <div class="clip-cats-body">
              <span class="clip-cat-chip">文本</span>
              <span class="clip-cat-chip">图片</span>
              <span class="clip-cat-chip">链接</span>
              <span class="clip-cat-chip">代码</span>
              ${(state.data.clipboard_categories || []).map(cat => `
                <span class="clip-cat-chip custom">
                  <span>${escapeHtml(cat)}</span>
                  <button class="lex-pill-del" data-del-clip-cat="${escapeHtml(cat)}" title="删除分类" aria-label="删除 ${escapeHtml(cat)}" type="button">
                    <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
                  </button>
                </span>
              `).join('')}
              ${state.clipCatAdding
                ? `<input class="lex-pill-input" id="clipCatInput" type="text" maxlength="12" placeholder="分类名" autocomplete="off" />`
                : `<button class="lex-pill-add" id="btnAddClipCat" title="添加分类" aria-label="添加分类" type="button"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg></button>`
              }
            </div>
          </div>
        </div>
      ` : `
        ${snippets.length === 0 ? `
          <div class="snippet-guide-card">
            <div class="snippet-guide-stage">
              <div class="snippet-guide-py"><span>tj</span><span class="snippet-guide-caret"></span></div>
              <div class="snippet-guide-bar">
                <span class="snippet-guide-hl">1 桐家输入法 · 本地离线中文输入</span>
                <span class="snippet-guide-alt">2 桐家</span>
              </div>
            </div>
            <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;">
              <span class="snippet-guide-tip">暂无常用语</span>
              <button class="btn btn-primary" id="btnOpenAddSnippet" style="min-width:88px;height:32px;border-radius:8px;">添加常用语</button>
            </div>
          </div>
        ` : `
          <div class="section-group">
            <div class="section-label">
              <span class="section-title-group"><span>常用语</span><span class="section-count">${snippets.length}</span></span>
              <span style="display:inline-flex;align-items:center;gap:8px;">
                <button class="btn btn-ghost" id="btnOpenSnippetsTxt" style="height:26px;padding:0 8px;font-size:12px;">编辑文件</button>
                <button class="btn btn-primary" id="btnOpenAddSnippet" style="height:28px;padding:0 14px;font-size:12.5px;">添加</button>
              </span>
            </div>
            <div class="card">
              <div class="item-list">
                ${snippets.map((item, idx) => `
                  <div class="snippet-list-row" data-edit-snippet="${idx}">
                    <div class="snippet-list-main">
                      <span class="snippet-list-text" title="${escapeHtml(item.text)}">${escapeHtml(item.text.replace(/\n/g, ' '))}</span>
                      ${item.trigger ? `<span class="snippet-list-meta"><span class="snippet-trigger-badge">${escapeHtml(item.trigger)}</span></span>` : ''}
                    </div>
                    <button class="icon-del-btn" data-del-snippet="${idx}" title="删除" aria-label="删除常用语">
                      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
                    </button>
                  </div>
                `).join('')}
              </div>
            </div>
          </div>
        `}
      `}
    `;
  }

  function renderAppearanceTab() {
    const p = state.data.prefs;
    const isVertical = Boolean(p.vertical_candidates);
    const showPinyinRow = Boolean(p.show_pinyin_row);
    const sampleCands = showPinyinRow
      ? ['桐家方案', '桐家反感', '桐家', '同价', '通假', '铜价', '通家', '痛加', '童佳']
      : PREVIEW_SAMPLE_CANDS;
    const visibleCands = sampleCands.slice(0, isVertical ? Math.min(5, p.page_size) : p.page_size);
    const stepIdx = fontSizeStepIndex(p.candidate_font_size);
    const previewPx = FONT_SIZE_PREVIEW_PX[stepIdx];
    const pct = (stepIdx / (FONT_SIZE_STEPS.length - 1)) * 100;
    const themeMode = p.theme_mode || 'auto';
    const candMotionOn = (p.candidate_motion || 'on') !== 'off';
    const candMotion = candMotionOn ? 'on' : 'off';
    const showToolbarOn = Boolean(p.show_toolbar);
    const pinyinPreviewHtml = showPinyinRow ? `
      <div class="preview-pinyin-bar" aria-label="顶部拼音行预览">
        <span>tong</span><span class="preview-pinyin-sep">'</span><span>jia</span><span class="preview-pinyin-sep">'</span><span class="preview-pinyin-accent" title="歧义音节自动高亮">fang</span><span class="preview-pinyin-sep">'</span><span class="preview-pinyin-accent" title="歧义音节自动高亮">an</span><span class="preview-pinyin-caret" aria-hidden="true"></span>
      </div>
    ` : '';

    return `
      <div class="section-group">
        <div class="font-card">
          <div class="font-card-head">候选窗预览与字号</div>
          <div class="preview-stage ${isVertical ? 'is-vertical' : ''}">
            ${isVertical ? `
              <div class="preview-vertical-box" data-motion="${candMotion}" style="--preview-fs:${previewPx}px;">
                ${pinyinPreviewHtml}
                ${visibleCands.map((w, i) => `
                  <span class="preview-cand ${i === 0 ? 'active' : ''}">
                    <span class="n">${i + 1}</span>
                    <span>${w}</span>
                  </span>
                `).join('')}
                <div class="preview-vertical-foot">
                  <span>1 / 2</span>
                  <span>∨ · ⋯</span>
                </div>
              </div>
            ` : `
              <div class="preview-bar ${showPinyinRow ? 'has-pinyin' : ''}" data-motion="${candMotion}" style="--preview-fs:${previewPx}px;">
                ${pinyinPreviewHtml}
                ${showPinyinRow ? `<div class="preview-bar-row">` : ''}
                ${visibleCands.map((w, i) => `
                  <span class="preview-cand ${i === 0 ? 'active' : ''}">
                    <span class="n">${i + 1}</span>
                    <span>${w}</span>
                  </span>
                `).join('')}
                ${showPinyinRow ? `</div>` : ''}
              </div>
            `}
          </div>
          <div class="font-slider-box">
            <div class="step-slider-wrap">
              <div class="step-slider-track">
                <div class="step-slider-fill" style="width:${pct}%;"></div>
              </div>
              <div class="step-slider-dots" aria-hidden="true">
                ${FONT_SIZE_STEPS.map((_, idx) => `<span class="step-dot ${idx <= stepIdx ? 'filled' : ''}"></span>`).join('')}
              </div>
              <div class="step-slider-thumb" style="left:calc(10px + (100% - 20px) * ${stepIdx / (FONT_SIZE_STEPS.length - 1)});"></div>
              <input id="fontSizeRange" class="step-slider-input" type="range" min="0" max="${FONT_SIZE_STEPS.length - 1}" step="1" value="${stepIdx}" aria-label="候选字大小" />
            </div>
            <div class="font-slider-ends" aria-hidden="true">
              <span class="a-sm">A</span>
              <span class="a-lg">A</span>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="card">
          <div class="setting-row">
            <div class="row-title">候选排列</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="候选排列">
                <button class="seg-btn ${!isVertical ? 'active' : ''}" data-layout-dir="horizontal">横向</button>
                <button class="seg-btn ${isVertical ? 'active' : ''}" data-layout-dir="vertical">竖向</button>
              </div>
            </div>
          </div>

          <div class="setting-row" data-demo="pinyin_row">
            <div class="row-title">候选窗顶部拼音行</div>
            <div class="row-right">
              <button class="switch ${showPinyinRow ? 'on' : ''}" data-toggle="show_pinyin_row" aria-label="候选窗顶部拼音行"></button>
            </div>
          </div>

          <div class="setting-row">
            <div class="row-title">主题色</div>
            <div class="row-right">
              <div class="swatch-grid">
                ${ACCENTS.map(a => `
                  <button class="swatch-btn ${p.accent_theme === a.id ? 'active' : ''}" data-accent-pick="${a.id}">
                    <span class="swatch-dot" style="background:${a.color};"></span>
                    <span>${a.name}</span>
                  </button>
                `).join('')}
              </div>
            </div>
          </div>

          <div class="setting-row" data-demo="cand_motion">
            <div class="row-title">候选窗动效</div>
            <div class="row-right">
              <button class="switch ${candMotionOn ? 'on' : ''}" data-cand-motion-toggle aria-label="候选窗动效"></button>
            </div>
          </div>

          <div class="setting-row">
            <div class="row-title">主题模式</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="主题模式">
                ${THEME_MODES.map(m => `
                  <button class="seg-btn ${themeMode === m.key ? 'active' : ''}" data-theme-mode="${m.key}">${m.name}</button>
                `).join('')}
              </div>
            </div>
          </div>

          <div class="setting-row" data-demo="floating_toolbar">
            <div class="row-title">悬浮工具栏</div>
            <div class="row-right">
              <button class="switch ${showToolbarOn ? 'on' : ''}" data-toggle="show_toolbar" aria-label="悬浮工具栏"></button>
            </div>
          </div>

          <div class="setting-row">
            <div class="row-title">每页候选数</div>
            <div class="row-right">
              <div class="segmented">
                ${[5, 7, 9].map(n => `
                  <button class="seg-btn ${p.page_size === n ? 'active' : ''}" data-pagesize="${n}">${n} 个</button>
                `).join('')}
              </div>
            </div>
          </div>
        </div>
      </div>
    `;
  }

  function renderUserWordsMarkup(items) {
    if (!items || items.length === 0) {
      return `<div class="lex-empty">
        <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" style="opacity:.45;"><path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20"/></svg>
        <span>${state.userWordQuery ? '未找到匹配词条' : '暂无学习词'}</span>
      </div>`;
    }
    if (state.userWordView === 'grid') {
      return `<div class="lex-grid">
        ${items.map(w => `
          <div class="lex-grid-card">
            <div class="lex-grid-top">
              <span class="lex-word" title="${escapeHtml(w.word)}">${escapeHtml(w.word)}</span>
              <span class="lex-freq">${Number(w.count || 1)}×</span>
            </div>
            <span class="lex-py" title="${escapeHtml(w.segmented_pinyin || w.pinyin)}">${escapeHtml(w.segmented_pinyin || w.pinyin)}</span>
            <button class="lex-grid-del" data-del-userword-py="${escapeHtml(w.pinyin)}" data-del-userword-word="${escapeHtml(w.word)}" title="删除" aria-label="删除 ${escapeHtml(w.word)}" type="button">
              <svg width="11.5" height="11.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
            </button>
          </div>
        `).join('')}
      </div>`;
    }
    return `<div class="lex-card">
      ${items.map(w => `
        <div class="lex-row">
          <div class="lex-row-main">
            <span class="lex-word" title="${escapeHtml(w.word)}">${escapeHtml(w.word)}</span>
            <span class="lex-py">${escapeHtml(w.segmented_pinyin || w.pinyin)}</span>
          </div>
          <span class="lex-freq">${Number(w.count || 1)}×</span>
          <div class="lex-row-acts">
            <button class="lex-act-btn danger" data-del-userword-py="${escapeHtml(w.pinyin)}" data-del-userword-word="${escapeHtml(w.word)}" title="删除" aria-label="删除 ${escapeHtml(w.word)}" type="button">
              <svg width="13.5" height="13.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14"/></svg>
            </button>
          </div>
        </div>
      `).join('')}
    </div>`;
  }

  const PERSONAL_KINDS = [
    { key: '', label: '全部' },
    { key: 'phone', label: '手机号' },
    { key: 'id_card', label: '身份证' },
    { key: 'email', label: '邮箱' },
    { key: 'address', label: '地址' },
    { key: 'long_number', label: '号码' },
    { key: 'url', label: '网址' },
    { key: 'ip', label: 'IP' },
  ];

  function renderPersonalEntitiesMarkup(items) {
    const filtered = state.personalFilter
      ? (items || []).filter(it => it.kind === state.personalFilter)
      : (items || []);
    if (filtered.length === 0) {
      return `<div class="lex-empty">
        <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" style="opacity:.45;"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M7 10h6M7 14h10"/></svg>
        <span>暂无记录</span>
      </div>`;
    }
    return `<div class="lex-card">
      ${filtered.map(it => `
        <div class="lex-row">
          <span class="lex-kind-tag">${escapeHtml(it.label || '记忆')}</span>
          <div class="lex-row-main">
            <span class="lex-val" title="${escapeHtml(it.value)}">${escapeHtml(it.value)}</span>
          </div>
          <div class="lex-row-acts">
            <button class="lex-act-btn" data-copy-personal="${escapeHtml(it.value)}" title="复制" aria-label="复制" type="button">
              <svg width="13.5" height="13.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
            </button>
            <button class="lex-act-btn danger" data-del-personal="${escapeHtml(it.value)}" title="删除" aria-label="删除" type="button">
              <svg width="13.5" height="13.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14"/></svg>
            </button>
          </div>
        </div>
      `).join('')}
    </div>`;
  }

  function formatCompactAxis(n) {
    if (n >= 10000) return `${(n / 10000).toFixed(1)}w`;
    if (n >= 1000) return `${(n / 1000).toFixed(1)}k`;
    return String(Math.round(n));
  }

  function describeCharEquivalent(chars) {
    const n = Number(chars || 0);
    if (n <= 0) return '开始打字后实时统计';
    if (n < 300) return `约等于 ${Math.max(1, Math.round(n / 40))} 条日常聊天消息`;
    if (n < 1500) return `约等于 ${Math.max(1, Math.round(n / 500))} 篇工作备忘录`;
    if (n < 12000) return `约等于 ${Math.max(1, Math.round(n / 2000))} 篇深度工作日报`;
    if (n < 60000) return `约等于 ${Math.max(1, Math.round(n / 6000))} 篇技术专栏长文`;
    return `约等于 ${(n / 50000).toFixed(1)} 部中篇小说`;
  }

  function buildCompanionNote(ts) {
    const h = new Date().getHours();
    const greet = h >= 5 && h < 9 ? '清晨好'
      : h >= 9 && h < 12 ? '上午好'
      : h >= 12 && h < 14 ? '午间好'
      : h >= 14 && h < 18 ? '午后好'
      : h >= 18 && h < 21 ? '傍晚好'
      : '夜深了';
    const activeDays = Math.max(1, Number(ts.active_days || ts.streak_days || 1));
    const streakDays = Math.max(1, Number(ts.streak_days || activeDays));
    const todayChars = Number(ts.today_chars || 0);
    const allChars = Number(ts.total_chars || 0);
    const fmtBrief = (n) => n >= 10000 ? `${(n / 10000).toFixed(1)} 万` : Number(n).toLocaleString('zh-CN');

    let message = '';
    if ((h >= 22 || h < 5) && todayChars > 0) {
      message = `这么晚还在落笔，辛苦啦。今天已经写下 ${todayChars.toLocaleString('zh-CN')} 字，记得早点歇一歇。`;
    } else if (activeDays >= 7 && allChars > 0) {
      message = `安静陪你写字的第 ${activeDays} 天，已经一起落笔 ${fmtBrief(allChars)} 字，愿每次敲字都顺心顺手。`;
    } else if (todayChars >= 300) {
      message = `今天已经轻松写下 ${todayChars.toLocaleString('zh-CN')} 字，思绪很流畅呢，桐家一直在旁边陪着你。`;
    } else if (allChars > 0) {
      message = `一起记录了 ${fmtBrief(allChars)} 字，每次按下空格，桐家都在慢慢记住你的表达习惯。`;
    } else {
      message = `很高兴遇见你，从今天起，心里每一句想说的话都交给我稳稳接住。`;
    }

    return {
      greet,
      daysLabel: `相伴第 ${activeDays} 天`,
      message,
      footLeft: streakDays > 1 ? `连续相伴 ${streakDays} 天` : '纯本地安静记录',
      footRight: allChars > 0 ? `累计 ${fmtBrief(allChars)} 字` : '随时开始写字'
    };
  }

  function renderDictTab() {
    const blocked = state.data.blocked || [];
    const userWords = state.data.user_words || [];
    const userWordsTotal = Number(state.data.user_words_total ?? userWords.length);
    const personalEntities = state.data.personal_entities || [];
    const personalTotal = Number(state.data.personal_entities_total ?? personalEntities.length);
    const neuralOn = state.data.prefs.enable_neural_rerank !== false;

    const ts = state.data.typing_stats || {};
    const ranges = ts.ranges || {};
    const activeRangeKey = ranges[state.statsRange] ? state.statsRange : (ranges.today ? 'today' : Object.keys(ranges)[0] || 'today');
    const rg = ranges[activeRangeKey] || {
      subtitle: `今日数据 · 实时统计中（${ts.today_label || ''}）`,
      total_chars: ts.today_chars || 0,
      total_commits: ts.today_commits || 0,
      delta_pct: null,
      avg_cpm: 0,
      peak_cpm: 0,
      voice_chars: ts.voice_chars || 0,
      voice_ratio: 0,
      saved_minutes: 0,
      top1_rate: ts.top1_rate || 0,
      trend: [],
      methods: [
        { key: 'keyboard', label: '键盘打字', chars: 0, pct: 0 },
        { key: 'voice', label: '语音输入', chars: 0, pct: 0 },
        { key: 'clipboard', label: '剪贴板/短语', chars: 0, pct: 0 },
        { key: 'symbol', label: '表情符号', chars: 0, pct: 0 }
      ],
      apps: []
    };

    const fmtNum = (n) => Number(n || 0).toLocaleString('zh-CN');
    const trend = Array.isArray(rg.trend) ? rg.trend : [];
    const rawMax = Math.max(0, ...trend.map(t => Number(t.total || 0)));
    const niceStep = rawMax <= 30 ? 10 : (rawMax <= 150 ? 50 : (rawMax <= 600 ? 200 : (rawMax <= 2100 ? 700 : Math.ceil(rawMax / 3 / 500) * 500)));
    const niceMax = Math.max(niceStep * 3, Math.ceil(rawMax / niceStep) * niceStep);
    const yTicks = [niceMax, (niceMax * 2) / 3, niceMax / 3, 0];

    const methodColors = {
      keyboard: 'var(--accent)',
      voice: 'color-mix(in srgb, var(--accent) 56%, #6366F1)',
      clipboard: 'color-mix(in srgb, var(--accent) 44%, #94A3B8)',
      symbol: 'var(--border-control-hover)'
    };
    const shortMethodLabels = {
      keyboard: '键盘打字',
      voice: '语音输入',
      clipboard: '剪贴/短语',
      symbol: '表情符号'
    };
    const methods = Array.isArray(rg.methods) ? rg.methods : [];
    const methodSum = methods.reduce((acc, m) => acc + Number(m.chars || 0), 0);
    const R = 42;
    const C = 2 * Math.PI * R;
    let accLen = 0;
    const donutArcs = methods.map((m) => {
      const frac = methodSum > 0 ? Number(m.chars || 0) / methodSum : 0;
      const len = Math.max(0, frac * C - (frac > 0.01 ? 2.2 : 0));
      const dashOffset = -accLen;
      accLen += frac * C;
      return {
        ...m,
        shortLabel: shortMethodLabels[m.key] || m.label,
        color: methodColors[m.key] || 'var(--border-control-hover)',
        len,
        dashOffset
      };
    });

    const sceneApps = Array.isArray(rg.apps) ? rg.apps : [];
    const topWords = Array.isArray(ts.top_words) ? ts.top_words : [];
    const activeScene = state.statsSceneTab === 'auto'
      ? (sceneApps.length > 0 ? 'apps' : 'words')
      : state.statsSceneTab;
    const barShades = [
      'var(--accent)',
      'color-mix(in srgb, var(--accent) 78%, var(--bg-seg-track))',
      'color-mix(in srgb, var(--accent) 60%, var(--bg-seg-track))',
      'color-mix(in srgb, var(--accent) 44%, var(--bg-seg-track))',
      'color-mix(in srgb, var(--accent) 32%, var(--bg-seg-track))'
    ];
    const heatmap = Array.isArray(ts.heatmap_18w) ? ts.heatmap_18w : [];
    const companion = buildCompanionNote(ts);

    const deltaHtml = rg.delta_pct !== null && rg.delta_pct !== undefined
      ? `<span class="stats-delta-pill ${rg.delta_pct >= 0 ? 'up' : ''} stats-secret">${rg.delta_pct >= 0 ? '+' : ''}${Number(rg.delta_pct).toFixed(1)}%</span>`
      : `<span class="stats-delta-pill stats-secret">${fmtNum(rg.total_commits)} 次上屏</span>`;

    return `
      <div class="stats-dash ${state.statsPrivacy ? 'is-privacy' : ''}" id="statsDashRoot">
        <!-- 第一层：桐家柔光英雄主卡 + 温暖拟人陪伴手记 -->
        <div class="stats-hero-card">
          <div class="stats-hero-top">
            <div class="segmented" data-seg-id="stats-range">
              <button class="seg-btn ${activeRangeKey === 'today' ? 'active' : ''}" data-stats-range="today" type="button">今日</button>
              <button class="seg-btn ${activeRangeKey === 'week' ? 'active' : ''}" data-stats-range="week" type="button">本周</button>
              <button class="seg-btn ${activeRangeKey === 'month' ? 'active' : ''}" data-stats-range="month" type="button">本月</button>
              <button class="seg-btn ${activeRangeKey === 'all' ? 'active' : ''}" data-stats-range="all" type="button">全部</button>
            </div>
            <div class="stats-hero-tools">
              <button class="stats-icon-chip ${state.statsPrivacy ? 'active' : ''}" id="btnStatsPrivacy" type="button" title="一键打码保护隐私">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg>
                <span>隐私</span>
              </button>
            </div>
          </div>

          <div class="stats-hero-body">
            <div>
              <div class="stats-hero-kicker">
                <span>${escapeHtml(activeRangeKey === 'today' ? (ts.today_label || '今日') : (activeRangeKey === 'week' ? '近 7 天' : (activeRangeKey === 'month' ? '近 30 天' : '累计')))}</span>
                ${deltaHtml}
              </div>
              <div class="stats-hero-figure">
                <span class="stats-hero-num stats-secret">${fmtNum(rg.total_chars)}</span>
                <span class="stats-hero-unit">字</span>
              </div>
              <div class="stats-hero-note stats-secret">${escapeHtml(describeCharEquivalent(rg.total_chars))}</div>
            </div>
            <div class="stats-companion-card">
              <div class="companion-head">
                <span class="companion-greet"><span class="companion-pulse"></span>${escapeHtml(companion.greet)}</span>
                <span class="companion-days-pill stats-secret">${escapeHtml(companion.daysLabel)}</span>
              </div>
              <div class="companion-msg stats-secret">${escapeHtml(companion.message)}</div>
              <div class="companion-foot">
                <span class="stats-secret">${escapeHtml(companion.footLeft)}</span>
                <span class="stats-secret">${escapeHtml(companion.footRight)}</span>
              </div>
            </div>
          </div>

          <div class="stats-hero-strip">
            <div class="stats-strip-cell">
              <span class="stats-strip-k">输入速度</span>
              <div class="stats-strip-v stats-secret">${fmtNum(rg.avg_cpm)}<small>字/分</small></div>
              ${rg.peak_cpm > 0 ? `<span class="stats-strip-sub stats-secret">峰值 ${fmtNum(rg.peak_cpm)}</span>` : ''}
            </div>
            <div class="stats-strip-cell">
              <span class="stats-strip-k">首选直出率</span>
              <div class="stats-strip-v stats-secret">${Number(rg.top1_rate || 0) > 0 ? `${Number(rg.top1_rate).toFixed(1)}%` : '—'}</div>
            </div>
            <div class="stats-strip-cell">
              <span class="stats-strip-k">语音占比</span>
              <div class="stats-strip-v stats-secret">${Number(rg.voice_ratio || 0).toFixed(1)}%</div>
              ${rg.voice_chars > 0 ? `<span class="stats-strip-sub stats-secret">省约 ${rg.saved_minutes} 分钟</span>` : ''}
            </div>
          </div>
        </div>

        <!-- 第二层：Bento 双栏（趋势对比 + 输入方式构成） -->
        <div class="bento-row-main">
          <div class="stats-panel">
            <div class="stats-panel-head">
              <div class="stats-panel-title">输入趋势</div>
              <div class="stats-legend">
                <span class="stats-legend-item"><span class="stats-legend-sq" style="background:var(--accent);"></span>键盘</span>
                <span class="stats-legend-item"><span class="stats-legend-sq" style="background:color-mix(in srgb, var(--accent) 40%, #6366F1);"></span>语音</span>
              </div>
            </div>
            <div class="trend-chart-wrap" id="trendChartWrap">
              <div class="trend-yaxis">
                ${yTicks.map(v => `<span>${formatCompactAxis(v)}</span>`).join('')}
              </div>
              <div class="trend-plot">
                <div class="trend-gridlines">
                  <div class="trend-gridline"></div>
                  <div class="trend-gridline"></div>
                  <div class="trend-gridline"></div>
                  <div class="trend-gridline"></div>
                </div>
                <div class="trend-bars">
                  ${trend.map((b, i) => {
                    const kb = Number(b.keyboard || 0);
                    const vc = Number(b.voice || 0);
                    const tot = kb + vc;
                    const kbPct = tot > 0 ? Math.max(kb > 0 ? 5 : 0, Math.round((kb / niceMax) * 100)) : 0;
                    const vcPct = tot > 0 ? Math.max(vc > 0 ? 5 : 0, Math.round((vc / niceMax) * 100)) : 0;
                    const compactTick = trend.length >= 10 && i % 2 === 1;
                    return `
                      <div class="trend-col" data-trend-idx="${i}" data-label="${escapeHtml(b.full_label || b.label)}" data-kb="${kb}" data-vc="${vc}" data-total="${tot}">
                        <div class="trend-stack">
                          ${tot === 0
                            ? '<div class="trend-seg-zero"></div>'
                            : `${vc > 0 ? `<div class="trend-seg-voice" style="height:${vcPct}%;"></div>` : ''}
                               ${kb > 0 ? `<div class="trend-seg-kb" style="height:${kbPct}%;"></div>` : ''}`}
                        </div>
                        <span class="trend-xlabel">${compactTick ? '' : escapeHtml(b.label)}</span>
                      </div>
                    `;
                  }).join('')}
                </div>
                <div class="trend-tooltip" id="trendTooltip" aria-hidden="true"></div>
              </div>
            </div>
          </div>

          <div class="stats-panel">
            <div class="stats-panel-head">
              <div class="stats-panel-title">输入方式</div>
            </div>
            <div class="donut-compact">
              <div class="donut-wrap">
                <svg class="donut-svg" viewBox="0 0 112 112">
                  <circle cx="56" cy="56" r="${R}" fill="none" stroke="var(--bg-seg-track)" stroke-width="13" />
                  ${methodSum > 0 ? donutArcs.map((a, idx) => a.len > 0 ? `
                    <circle
                      class="donut-arc"
                      data-donut-idx="${idx}"
                      data-label="${escapeHtml(a.shortLabel)}"
                      data-pct="${Number(a.pct).toFixed(0)}%"
                      data-chars="${a.chars}"
                      cx="56" cy="56" r="${R}"
                      stroke="${a.color}"
                      stroke-dasharray="${a.len.toFixed(2)} ${C.toFixed(2)}"
                      stroke-dashoffset="${a.dashOffset.toFixed(2)}"
                    />
                  ` : '').join('') : ''}
                </svg>
                <div class="donut-center">
                  <div class="donut-center-label" id="donutCenterLabel">总占比</div>
                  <div class="donut-center-val stats-secret" id="donutCenterVal">${methodSum > 0 ? '100%' : '0%'}</div>
                </div>
              </div>
              <div class="donut-legend">
                ${donutArcs.map((a, idx) => `
                  <div class="donut-leg-row" data-donut-leg="${idx}" data-label="${escapeHtml(a.shortLabel)}" data-pct="${Number(a.pct).toFixed(0)}%" data-chars="${a.chars}">
                    <span class="donut-leg-left">
                      <span class="donut-leg-dot" style="background:${a.color};"></span>
                      <span>${escapeHtml(a.shortLabel)}</span>
                    </span>
                    <span class="donut-leg-pct stats-secret">${Number(a.pct).toFixed(0)}%</span>
                  </div>
                `).join('')}
              </div>
            </div>
          </div>
        </div>

        <!-- 第三层：Bento 双栏（场景与词频 + 输入节律热力图，匀称平衡） -->
        <div class="bento-row-bottom">
          <div class="stats-panel">
            <div class="stats-panel-head">
              <div class="stats-panel-title">场景与词频</div>
              <div class="segmented" data-seg-id="stats-scene">
                <button class="seg-btn ${activeScene === 'words' ? 'active' : ''}" data-stats-scene="words" type="button">高频词</button>
                <button class="seg-btn ${activeScene === 'apps' ? 'active' : ''}" data-stats-scene="apps" type="button">应用</button>
              </div>
            </div>
            ${activeScene === 'apps'
              ? (sceneApps.length > 0
                  ? `<div class="rank-list">
                       ${sceneApps.slice(0, 5).map((a, i) => `
                         <div class="rank-item">
                           <div class="rank-top">
                             <span class="rank-name stats-secret">${escapeHtml(a.app)}</span>
                             <span class="rank-meta stats-secret"><span>${fmtNum(a.chars)} 字</span><span>${Math.round(a.pct)}%</span></span>
                           </div>
                           <div class="rank-track"><div class="rank-fill" style="width:${Math.max(6, Math.min(100, a.pct))}%;background:${barShades[i % barShades.length]};"></div></div>
                         </div>
                       `).join('')}
                     </div>`
                  : `<div class="empty-state" style="padding:26px 8px;">在任意应用中打字后自动归类统计</div>`)
              : (topWords.length > 0
                  ? `<div class="rank-list">
                       ${topWords.slice(0, 5).map((w, i) => `
                         <div class="rank-item">
                           <div class="rank-top">
                             <span class="rank-name stats-secret">${escapeHtml(w.word)}</span>
                             <span class="rank-meta stats-secret"><span>${fmtNum(w.count)} 次</span></span>
                           </div>
                           <div class="rank-track"><div class="rank-fill" style="width:${Math.max(10, Math.min(100, w.pct))}%;background:${barShades[i % barShades.length]};"></div></div>
                         </div>
                       `).join('')}
                     </div>`
                  : `<div class="empty-state" style="padding:26px 8px;">暂无高频词记录</div>`)}
          </div>

          <div class="stats-panel">
            <div class="stats-panel-head">
              <div>
                <div class="stats-panel-title">输入节律</div>
                ${ts.peak_day_chars > 0 ? `<div class="stats-panel-sub stats-secret">最高 ${fmtNum(ts.peak_day_chars)} 字/天</div>` : ''}
              </div>
              <div class="hm-legend">
                <span>少</span>
                <span class="hm-dot hm-lv0"></span>
                <span class="hm-dot hm-lv1"></span>
                <span class="hm-dot hm-lv2"></span>
                <span class="hm-dot hm-lv3"></span>
                <span class="hm-dot hm-lv4"></span>
                <span>多</span>
              </div>
            </div>
            <div class="hm-grid-wrap">
              <div class="hm-grid">
                ${heatmap.map(c => `
                  <div class="hm-cell hm-lv${Number(c.level || 0)} ${c.is_today ? 'is-today' : ''}" title="${escapeHtml(c.date)}：${fmtNum(c.chars)} 字"></div>
                `).join('')}
              </div>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>个人词条与记忆</span></div>
        <div class="card">
          <div class="setting-row clickable" id="rowOpenUserWordsModal">
            <div class="row-title">个人学习词</div>
            <div class="row-right">
              <span class="count-tag ${userWordsTotal > 0 ? 'accent' : ''}">${userWordsTotal} 条</span>
              <button class="btn" type="button" id="btnOpenUserWordsModal">管理</button>
            </div>
          </div>
          <div class="setting-row clickable" id="rowOpenPersonalModal">
            <div class="row-title">个人智能记忆</div>
            <div class="row-right">
              <span class="count-tag ${personalTotal > 0 ? 'accent' : ''}">${personalTotal} 条</span>
              <button class="btn" type="button" id="btnOpenPersonalModal">管理</button>
            </div>
          </div>
          <div class="setting-row clickable" id="rowOpenBlockedModal">
            <div class="row-title">已屏蔽词</div>
            <div class="row-right">
              <span class="count-tag">${blocked.length} 条</span>
              <button class="btn" type="button" id="btnOpenBlockedModal">管理</button>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>数据与迁移</span></div>
        <div class="card">
          <div class="setting-row">
            <div class="row-title">
              <span>导入外部词库</span>
              <span class="inline-demo-group">
                <span class="inline-demo">.scel</span>
                <span class="inline-demo">.yaml</span>
                <span class="inline-demo">.txt</span>
              </span>
            </div>
            <div class="row-right">
              <button class="btn" id="btnImportDict">导入</button>
            </div>
          </div>
          <div class="setting-row">
            <div class="row-title">个人数据</div>
            <div class="row-right">
              <button type="button" class="btn" id="btnExportBackup">导出备份</button>
              <button type="button" class="btn" id="btnImportBackup">恢复</button>
            </div>
          </div>
          <div class="setting-row">
            <div class="row-title">每日自动备份</div>
            <div class="row-right">
              <button type="button" class="btn" id="btnBackupHistory">历史版本</button>
              <button type="button" class="switch ${state.data.auto_backup ? 'on' : ''}" id="autoBackup"
                role="switch" aria-label="每日自动备份" aria-checked="${!!state.data.auto_backup}"></button>
            </div>
          </div>
          <div class="setting-row">
            <div class="row-meta">
              <div class="row-title">数据目录</div>
              <div class="row-desc" style="font-family:var(--font-mono);font-size:11.5px;">${escapeHtml(state.data.config_dir || '%APPDATA%\\Tongjia')}</div>
            </div>
            <div class="row-right">
              <button class="btn" id="btnOpenConfigDir">打开</button>
            </div>
          </div>
        </div>
      </div>
    `;
  }

  function renderShortcutsTab() {
    const p = state.data.prefs;
    const checkSvg = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M5 13l4 4L19 7"/></svg>';
    const clipHk = resolveHotkeyStr(p, 'clipboard_hotkey', 'Alt+W');
    const panelHk = resolveHotkeyStr(p, 'panel_hotkey', 'Alt+V');
    const hkRows = [
      {
        field: 'clipboard_hotkey',
        title: '独立剪贴板',
        value: clipHk,
        tryAction: 'clipboard'
      },
      {
        field: 'panel_hotkey',
        title: '综合输入板',
        value: panelHk,
        tryAction: 'panel'
      }
    ];
    const pageKeyRows = [
      { key: 'page_key_minus_eq', label: '减号等号', prev: '-', next: '=', on: p.page_key_minus_eq !== false },
      { key: 'page_key_brackets', label: '左右中括号', prev: '[', next: ']', on: Boolean(p.page_key_brackets) },
      { key: 'page_key_comma_period', label: '逗号句号', prev: ',', next: '.', on: Boolean(p.page_key_comma_period) }
    ];

    return `
      <div class="section-group">
        <div class="hotkey-head">
          <span>全局快捷键</span>
          <button class="hotkey-reset-btn" type="button" id="btnResetGlobalHotkeys">恢复默认</button>
        </div>
        <div class="card">
          ${hkRows.map(r => {
            const isRec = state.recordingHotkey === r.field;
            const isErr = state.hotkeyError && (state.hotkeyError.field === r.field || state.hotkeyError.field === 'both');
            return `
              <div class="setting-row">
                <div class="row-title">${r.title}</div>
                <div class="hotkey-controls">
                  <button
                    type="button"
                    class="hotkey-recorder ${isRec ? 'recording' : ''} ${isErr ? 'has-error' : ''} ${!r.value && !isRec ? 'is-empty' : ''}"
                    data-hotkey-record="${r.field}"
                  >
                    ${isRec
                      ? '<span class="hotkey-recording-dot"></span><span>请按下快捷键…</span>'
                      : renderHotkeyKbd(r.value, '未设置')}
                  </button>
                  <button
                    type="button"
                    class="hotkey-icon-btn"
                    data-hotkey-clear="${r.field}"
                    ${!r.value ? 'disabled' : ''}
                  >清空</button>
                  <button
                    type="button"
                    class="hotkey-icon-btn"
                    data-hotkey-try="${r.tryAction}"
                  >打开</button>
                </div>
              </div>
            `;
          }).join('')}
          ${state.hotkeyError ? `
            <div class="hotkey-error-bar" role="alert">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" style="flex-shrink:0;margin-top:2px;"><circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg>
              <span>${escapeHtml(state.hotkeyError.message)}</span>
            </div>
          ` : ''}
          ${state.recordingHotkey ? `
            <div class="hotkey-hint-bar">
              <span>按下组合键保存 · Esc 取消 · Backspace 清空</span>
            </div>
          ` : ''}
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>按键习惯</span></div>
        <div class="card">
          <div class="setting-row">
            <div class="row-title">Shift 切换中英文</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="Shift 切换中英文">
                <button type="button" class="seg-btn ${(!p.shift_toggle_mode || p.shift_toggle_mode === 'both') ? 'active' : ''}" data-shift-toggle-mode="both">左右</button>
                <button type="button" class="seg-btn ${p.shift_toggle_mode === 'left' ? 'active' : ''}" data-shift-toggle-mode="left">仅左</button>
                <button type="button" class="seg-btn ${p.shift_toggle_mode === 'right' ? 'active' : ''}" data-shift-toggle-mode="right">仅右</button>
                <button type="button" class="seg-btn ${p.shift_toggle_mode === 'off' ? 'active' : ''}" data-shift-toggle-mode="off">关闭</button>
              </div>
            </div>
          </div>
          <div class="setting-row">
            <div class="row-title">Shift 切英文时</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="Shift 切英文时未上屏拼音处理">
                <button type="button" class="seg-btn ${p.shift_commit_raw !== false ? 'active' : ''}" data-shift-commit-raw="1">上屏拼音</button>
                <button type="button" class="seg-btn ${p.shift_commit_raw === false ? 'active' : ''}" data-shift-commit-raw="0">清空拼音</button>
              </div>
            </div>
          </div>
          <div class="setting-row">
            <div class="row-title">组词时按回车</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="组词时按回车行为">
                <button type="button" class="seg-btn ${!p.enter_commits_candidate ? 'active' : ''}" data-enter-commits="0">上屏字母</button>
                <button type="button" class="seg-btn ${p.enter_commits_candidate ? 'active' : ''}" data-enter-commits="1">上屏首选</button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="pagekey-head">
          <span>候选翻页快捷键</span>
          <span class="pagekey-cols"><span>上翻</span><span>下翻</span></span>
        </div>
        <div class="card">
          ${pageKeyRows.map(r => `
            <div class="setting-row clickable" data-pagekey-toggle="${r.key}">
              <div class="radio-row">
                <span class="check-box ${r.on ? 'checked' : ''}">${r.on ? checkSvg : ''}</span>
                <span class="row-title">${r.label}</span>
              </div>
              <div class="pagekey-pair">
                <kbd>${r.prev}</kbd>
                <kbd>${r.next}</kbd>
              </div>
            </div>
          `).join('')}
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>常用快捷键</span></div>
        <div class="shortcut-grid">
          ${SHORTCUTS.map(sc => {
            const effectiveKeys = sc.title === '中英切换'
              ? (p.shift_toggle_mode === 'left' ? ['左 Shift']
                : p.shift_toggle_mode === 'right' ? ['右 Shift']
                : p.shift_toggle_mode === 'off' ? ['Ctrl', 'Space']
                : sc.keys)
              : (sc.deferred && p.deferred_trigger_key === 'right_alt' ? ['右 Alt'] : sc.keys);
            const keysHtml = sc.prefKey
              ? renderHotkeyKbd(resolveHotkeyStr(p, sc.prefKey, sc.fallback || ''))
              : effectiveKeys.map((k, idx) => `${idx > 0 ? '<span class="kbd-plus">+</span>' : ''}<kbd>${k}</kbd>`).join('');
            return `
              <div class="shortcut-cell">
                <span class="shortcut-name">${sc.title}</span>
                <div class="kbd-group">${keysHtml}</div>
              </div>
            `;
          }).join('')}
        </div>
      </div>
    `;
  }

  function formatAppVersion(raw) {
    const s = String(raw || '').trim();
    const m = s.match(/^v?(\d+\.\d+\.\d+(?:-[\w.-]+)?(?:\+[\w.-]+)?)$/i);
    if (m) return `v${m[1]}`;
    return '—';
  }

  let releaseBusy = false;
  let availableRelease = null;
  function syncUpdateButton() {
    const btn = $('#btnCheckUpdates');
    if (!btn) return;
    btn.disabled = releaseBusy;
    btn.textContent = releaseBusy ? (availableRelease ? '正在更新…' : '正在检查…') : availableRelease ? '查看新版' : '检查更新';
  }

  async function checkRelease(automatic) {
    if (releaseBusy || $('#updateDialog').open) return;
    if (availableRelease) return showRelease(availableRelease);
    releaseBusy = true;
    syncUpdateButton();
    try {
      const ch = (state.data && state.data.prefs && state.data.prefs.update_channel) || 'stable';
      const result = await rpc('check_for_updates', { channel: ch });
      if (!result?.ok) throw new Error();
      if (result.status !== 'available') {
        if (!automatic) showToast(result.status === 'empty' ? '暂无已发布版本' : '已是最新版本');
        return;
      }
      availableRelease = result;
      if (automatic && (!state.data.prefs.auto_update || state.activeModal ||
          $('#modalMask').classList.contains('open') || state.recordingHotkey)) return;
      showRelease(result);
    } catch {
      if (!automatic) showToast('无法验证更新，请稍后重试');
    } finally {
      releaseBusy = false;
      syncUpdateButton();
    }
  }

  function showRelease(release) {
    const dialog = $('#updateDialog'), title = $('#updateTitle'), detail = $('#updateDetail');
    const action = $('#updateInstall'), later = $('#updateLater'), meter = $('#updateMeter');
    $('#updateMark').innerHTML = TONGJIA_LOGO_SVG(38);
    title.textContent = '发现新版本';
    detail.textContent = '桐家输入法 ' + formatAppVersion(release.version).replace('-beta.', ' Beta ').replace('-rc.', ' RC ');
    action.textContent = '立即更新';
    later.textContent = '稍后';
    later.onclick = () => dialog.close();
    dialog.oncancel = e => { if (releaseBusy) e.preventDefault(); };
    meter.hidden = true;
    action.disabled = later.disabled = false;
    action.onclick = async () => {
      if (releaseBusy) return;
      releaseBusy = action.disabled = true;
      syncUpdateButton();
      let active = true, polling = false, cancelRequested = false;
      later.textContent = '取消下载';
      later.onclick = async () => {
        if (!active || later.disabled) return;
        cancelRequested = true;
        later.disabled = true;
        later.textContent = '取消中…';
        const stopped = await rpc('cancel_update').catch(() => null);
        if (active && !stopped?.ok) {
          cancelRequested = false;
          later.disabled = false;
          later.textContent = '取消下载';
        }
      };
      meter.removeAttribute('value');
      meter.hidden = false;
      title.textContent = '正在下载更新';
      detail.textContent = formatAppVersion(release.version);
      action.textContent = '下载中…';
      const timer = setInterval(async () => {
        if (polling) return;
        polling = true;
        const p = await rpc('update_progress').catch(() => null);
        polling = false;
        if (!active || !p || cancelRequested) return;
        if (p.percent === 100) {
          title.textContent = p.installing ? '正在安装更新' : '正在启动安装程序';
          detail.textContent = formatAppVersion(release.version);
          action.textContent = '安装中…';
          later.hidden = true;
          meter.removeAttribute('value');
        } else if (p.percent > 0) {
          meter.value = p.percent;
          detail.textContent = p.percent + '%';
        }
      }, 350);
      let installed = false;
      try {
        const result = await rpc('install_update', {version: release.version});
        installed = result?.ok && result.installed;
        if (installed) {
          title.textContent = '更新完成';
          detail.textContent = formatAppVersion(release.version);
          availableRelease = null;
          setTimeout(() => postWindowCmd('close', { force: true }), 1100);
          return;
        }
        if (result?.reason === 'cancelled_download') {
          dialog.close();
          return;
        }
        const messages = {
          busy: ['有下载正在进行', '请稍后重试'],
          cache: ['无法保存更新', '请检查磁盘空间和目录权限'],
          cancelled: ['已取消安装', '安装包已就绪'],
          launch: ['未能启动安装程序', '请检查 Windows 安全提示'],
          setup: ['安装未完成', '请检查安装程序提示后重试'],
          activation: ['新版未能启动', '请关闭其他桐家窗口后重试'],
          stale: ['当前版本已变更', '请重新打开设置'],
          verify: ['安装包校验失败', '请重新下载'],
          download: ['下载或校验失败', '请检查网络后重试']
        };
        [title.textContent, detail.textContent] = messages[result?.reason] || ['更新失败', '请稍后重试'];
        action.textContent = result?.reason === 'cancelled' ? '继续安装' : '重试';
        if (result?.reason === 'stale') {
          availableRelease = null;
          action.textContent = '关闭设置';
          action.onclick = () => postWindowCmd('close', { force: true });
        }
      } catch {
        title.textContent = '更新失败';
        detail.textContent = '请稍后重试';
        action.textContent = '重试';
      } finally {
        active = false;
        clearInterval(timer);
        meter.hidden = true;
        later.hidden = false;
        later.textContent = '稍后';
        later.onclick = () => dialog.close();
        if (installed) {
          later.hidden = true;
          action.textContent = '已安装';
        } else {
          releaseBusy = action.disabled = later.disabled = false;
        }
        syncUpdateButton();
      }
    };
    dialog.showModal();
  }

  function renderUpdatesTab() {
    const appVer = formatAppVersion(state.data.build_version);
    const chev = '<svg class="chevron-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>';

    return `
      <div class="updates-wrap">
        <div class="updates-hero-card">
          <div class="updates-hero-top">
            <div class="updates-hero-brand">
              <div class="updates-app-icon" style="color:var(--accent-fg);">
                ${TONGJIA_LOGO_SVG(40)}
              </div>
              <div class="updates-hero-meta">
                <div class="updates-hero-title-row">
                  <span class="updates-app-name">桐家输入法</span>
                  <span class="updates-ver-pill">${escapeHtml(appVer)}</span>
                </div>
              </div>
            </div>
            <button type="button" class="btn-check-update" id="btnCheckUpdates" aria-live="polite">检查更新</button>
          </div>
          <div class="updates-hero-prefs">
            <div class="updates-pref-item">
              <span>打开设置时检查更新</span>
              <button type="button" role="switch" class="switch ${state.data.prefs.auto_update ? 'on' : ''}" aria-checked="${!!state.data.prefs.auto_update}" data-toggle="auto_update" aria-label="打开设置时检查更新"></button>
            </div>
            <div class="updates-pref-item">
              <span>更新通道</span>
              <div class="segmented" role="radiogroup" aria-label="更新通道">
                <button type="button" class="seg-btn ${state.data.prefs.update_channel !== 'beta' ? 'active' : ''}" data-update-channel="stable">稳定版</button>
                <button type="button" class="seg-btn ${state.data.prefs.update_channel === 'beta' ? 'active' : ''}" data-update-channel="beta">测试版</button>
              </div>
            </div>
          </div>
        </div>

        <div class="changelog-card">
          <div class="changelog-head">
            <div class="changelog-title">更新日志</div>
            <span class="changelog-ver">${escapeHtml(appVer)}</span>
          </div>
          <ul class="changelog-list">
            <li>支持双离线语音模型（X-ASR / Qwen3-ASR）与离线中英整句翻译</li>
            <li>新增实时双语字幕条与 Alt + Q 选区 AI（连按两次原地润色）</li>
            <li>支持自定义应用风格包、口述快捷口令与本地零延迟自动分条分段</li>
            <li>个人备份导出统一包含字数统计，新增服务一键修复与双通道更新</li>
          </ul>
        </div>

        <div class="section-group">
          <div class="section-label"><span>系统维护</span></div>
          <div class="card">
            <div class="setting-row clickable" id="btnRepairIme">
              <div class="about-row-left">
                <svg class="about-row-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/></svg>
                <span class="row-title">修复输入法状态</span>
              </div>
              <div class="row-right">${chev}</div>
            </div>

            <div class="setting-row clickable" id="btnRestartSvc">
              <div class="about-row-left">
                <svg class="about-row-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/></svg>
                <span class="row-title">重启核心服务</span>
              </div>
              <div class="row-right">${chev}</div>
            </div>

            <div class="setting-row clickable" id="btnOpenOnboarding">
              <div class="about-row-left">
                <svg class="about-row-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>
                <span class="row-title">上手引导</span>
              </div>
              <div class="row-right">${chev}</div>
            </div>

            <div class="setting-row clickable" id="btnExportDiag">
              <div class="about-row-left">
                <svg class="about-row-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/><path d="M12 18v-6"/><path d="M9 15l3 3 3-3"/></svg>
                <span class="row-title">导出诊断日志</span>
              </div>
              <div class="row-right">${chev}</div>
            </div>
          </div>
        </div>

        <div class="section-group">
          <div class="section-label"><span>支持与反馈</span></div>
          <div class="card">
            <div class="setting-row clickable" id="btnOpenFeedbackDir">
              <div class="about-row-left">
                <svg class="about-row-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>
                <span class="row-title">打开数据目录</span>
              </div>
              <div class="row-right">${chev}</div>
            </div>

            <div class="setting-row clickable" id="btnOpenFeedbackModal">
              <div class="about-row-left">
                <svg class="about-row-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="m3 7 9 6 9-6"/></svg>
                <span class="row-title">反馈邮箱</span>
              </div>
              <div class="row-right">
                <span class="about-row-val">wotrix@foxmail.com</span>
                ${chev}
              </div>
            </div>
          </div>
        </div>

        <div class="updates-footer">
          <div class="updates-legal-links">
            <button type="button" class="legal-link-btn" id="btnOpenTerms">用户协议</button>
            <span>·</span>
            <button type="button" class="legal-link-btn" id="btnOpenPrivacy">隐私政策</button>
            <span>·</span>
            <button type="button" class="legal-link-btn" id="btnOpenCredits">致谢名单</button>
          </div>
          <div class="updates-copyright">© 2026 3-threes · 桐家输入法 · GPL-3.0</div>
        </div>
      </div>
    `;
  }

  /* ==================== 跨页实时搜索过滤 ==================== */
  function renderSearchResults(q) {
    const kw = q.trim().toLowerCase();
    const p = state.data.prefs;
    const index = [
      { tab: 'input', kw: '拼音 全拼 双拼 音形 小鹤 小鹤音形 自然码 微软 五笔 86 98 新世纪 06 仓颉 三代 五代 六代 方案', title: '输入方案', desc: schemeDisplayName(p.shuangpin), action: 'goto', target: 'input' },
      { tab: 'input', kw: '五笔 仓颉 拼音 混输 反查 编码', title: '形码拼音混输', desc: 'wubi → 五笔 · ggtt / ming → 仓颉 · 日月 ab', toggle: 'wubi_pinyin_mix' },
      { tab: 'input', kw: '五笔 仓颉 四码 五码 自动上屏 顶字 万能 z键', title: '满码唯一自动上屏', desc: '五笔四码或仓颉五码无重码时自动上屏', toggle: 'wubi_auto_commit_unique' },
      { tab: 'ai', kw: 'ai token 用量 统计 润色 翻译 边打边译 划词 大模型 deepseek ollama 语音云端', title: 'AI', desc: '', action: 'goto', target: 'ai' },
      { tab: 'input', kw: '语义 上下文 神经 重排 排序 模型', title: '语义上下文重排', desc: '', toggle: 'enable_neural_rerank' },
      { tab: 'input', kw: '智能拼写 纠错 容错 漏键 误触 强力 标准 typo', title: '智能拼写纠错强度', desc: p.typo_level === 'off' ? '已关闭' : (p.typo_level === 'strong' ? '强力纠错' : '标准纠错'), action: 'goto', target: 'input' },
      { tab: 'input', kw: '纠错拼音 提示 读音 标注', title: '纠错拼音提示', desc: '', toggle: 'show_correction_pinyin' },
      { tab: 'input', kw: '中英 混输 英文 单词 vscode B站', title: '中英混输候选', desc: '', toggle: 'enable_mixed_english' },
      { tab: 'input', kw: '表情 颜文字 emoji 推荐 联想', title: '表情和颜文字推荐', desc: emojiHintSummary(p), action: 'modal-emoji' },
      { tab: 'input', kw: '模糊音 模糊拼音 平翘舌 前后鼻音 zh ch sh ang eng ing', title: '模糊拼音', desc: p.fuzzy_enabled ? `已开 ${fuzzyEnabledCount()} 项` : '已关闭', action: 'modal-fuzzy' },
      { tab: 'input', kw: '误选 退格 回撤 降权 词频 自动学习', title: '误选退格自动降权', desc: '', toggle: 'enable_backspace_revert' },
      { tab: 'input', kw: '个人自适应调节 个人 自适应 自动调节 习惯 负反馈 离线 智能调频', title: '智能调频', desc: '', toggle: 'enable_auto_adapt' },
      { tab: 'input', kw: '个人 本地 学习 重排 排序 选词 模型 lightgbm', title: '本地个性化重排', desc: '', toggle: 'enable_local_learning' },
      { tab: 'input', kw: '日期 时间 星期 rq sj sjian xq 快捷', title: '日期时间快捷输入', desc: '', toggle: 'enable_datetime_shortcut' },
      { tab: 'input', kw: '翻译 fy 离线 中译英 英译中 词典翻译', title: '离线词典翻译', desc: '', toggle: 'enable_offline_translate' },
      { tab: 'input', kw: 'v模式 计算器 人民币 大写 单位 换算 进制 v12', title: 'V 模式计算与换算', desc: 'v 开头支持四则运算、大写金额、单位与进制换算', toggle: 'enable_v_mode' },
      { tab: 'input', kw: 'u模式 拆字 生僻字 部件 umumu', title: 'U 模式拆字输入', desc: 'u 开头按字根拆字反查生僻字', toggle: 'enable_u_mode' },
      { tab: 'input', kw: '邮箱 网址 域名 扩展名 智能补全 @ https', title: '邮箱网址智能补全', desc: '输入 @ / https: / . 后自动补全邮箱域名与常见后缀', toggle: 'enable_smart_format' },
      { tab: 'input', kw: '标点 成对 自动补全 引号 括号', title: '成对标点自动补全', desc: '自动配对引号、括号并移入光标', toggle: 'auto_pair_punctuation' },
      { tab: 'input', kw: '直角引号 引号 「」 『』 标点', title: '直角引号', desc: '使用 「」『』 替代弯引号 “”‘’', toggle: 'corner_quotes' },
      { tab: 'input', kw: '顿号 斜杠 / 标点 中文', title: '按 / 输出顿号', desc: '输入中文时按 / 直接输出 、', toggle: 'slash_to_dunhao' },
      { tab: 'input', kw: '数字 标点 英文 冒号 小数点 12:00 3.14 自动转换', title: '数字间英文标点', desc: '数字间自动转为英文标点（12:00 · 3.14）', toggle: 'auto_number_punct' },
      { tab: 'input', kw: '分号 引号 快选 第2 第3 候选 ; \'', title: '分号 / 引号快选 2、3 位', desc: '按 ; 选第 2 候选，按 \' 选第 3 候选', toggle: 'quick_select_semicolon' },
      { tab: 'input', kw: '空格 中英混排 盘古之白 留白', title: '中英文混排自动留白', desc: '中英文之间自动插入半角空格', toggle: 'auto_space' },
      { tab: 'input', kw: '繁体 简繁 通用繁体', title: '通用繁体输出', desc: '自动输出通用繁体中文', toggle: 'traditional_mode' },
      { tab: 'input', kw: '免切换 延迟转换 shift 空格 space 右alt 直通英文 原地转换', title: '免切换延迟转换', desc: p.deferred_mode ? `已开启 · 触发键：${p.deferred_trigger_key === 'right_alt' ? '右 Alt' : 'Shift + 空格'}` : '英文模式下按触发键转中文', toggle: 'deferred_mode' },
      { tab: 'input', kw: '应用记忆 中英记忆 软件 进程 默认中文 英文 切换 共享 记住各应用的中英文状态 app', title: '应用中英记忆', desc: '', toggle: 'app_aware_mode' },
      { tab: 'input', kw: '游戏 全屏 防误触 shift wasd ctrl space uiless 延迟', title: '全屏游戏防误触保护', desc: '全屏游戏默认英文，禁单按 Shift 误切，支持 Ctrl+Space 切中英', toggle: 'game_mode_guard' },
      { tab: 'input', kw: '英文释义 单词 翻译', title: '英文单词候选释义', desc: '输入英文单词时附带简明中文释义', toggle: 'enable_en_gloss' },
      { tab: 'voice', kw: '语音 语音输入 说话 麦克风 录音 离线 云端 智能 api 模型 右alt ralt 跨输入法 口令', title: '语音输入', desc: Boolean(p.voice_enabled) ? `已开启 · ${voiceEngineLabel(p.voice_engine)}` : '已关闭', action: 'goto', target: 'voice' },
      { tab: 'voice', kw: '其他输入法 跨输入法 语音 全局 随处可用 右alt', title: '在其他输入法下也可用', desc: '切换至其他输入法时按右 Alt 依然可用', toggle: 'voice_other_ime_enabled' },
      { tab: 'snippets', kw: '输入板 常用语 短语 剪贴板 面板设置 毛玻璃 通透度 肤色 搜索 快捷文本 首字母 触发词 tj', title: '输入板（常用语 / 剪贴板 / 面板设置）', desc: `已配置 ${(state.data.snippets || []).length} 条常用语 · 支持毛玻璃与默认页设置`, action: 'goto', target: 'snippets' },
      { tab: 'appearance', kw: '外观 动效 动画 横向 竖向 竖排 排列 主题 颜色 紫色 浅粉 玫红 青色 曜石灰 深色 浅色 字号 大小 候选数 5 7 9', title: '外观与候选窗', desc: `${p.vertical_candidates ? '竖向' : '横向'} · 每页 ${p.page_size} 个候选词`, action: 'goto', target: 'appearance' },
      { tab: 'appearance', kw: '拼音行 顶部 拼音 双行 歧义 高亮 主题色 上方', title: '候选窗顶部拼音行', desc: '在候选词上方显示拼音，切分歧义、纠错与混输英文段自动标为主题色', toggle: 'show_pinyin_row' },
      { tab: 'appearance', kw: '悬浮 工具栏 状态栏 浮条 中英 简繁 标点 语音 输入板 剪贴板 隐藏 显示', title: '悬浮工具栏', desc: '桌面可拖动状态胶囊，快速切换中英、简繁、标点与语音/输入板', toggle: 'show_toolbar' },
      { tab: 'dict', kw: '个人 中心 数据 统计 打字 字数 趋势 词库 排序 导入 搜狗 scel rime 屏蔽 备份 自动 历史版本 恢复 迁移 导出 报表 CSV JSON 配置目录', title: '个人中心（打字统计、个人词条与数据）', desc: `今日已输入 ${Number(state.data.typing_stats?.today_chars || 0).toLocaleString('zh-CN')} 字 · 累计 ${Number(state.data.typing_stats?.total_chars || 0).toLocaleString('zh-CN')} 字`, action: 'goto', target: 'dict' },
      { tab: 'shortcuts', kw: '快捷键 翻页 减号 等号 中括号 逗号 句号 shift tab v模式 u模式 拆字', title: '快捷键与候选翻页键', desc: '配置翻页键并查看所有操作快捷键', action: 'goto', target: 'shortcuts' },
      { tab: 'updates', kw: '更新 反馈 版本 日志 wotrix 邮箱 foxmail 版权 开源 协议 许可 gpl cldr cla 用户协议 隐私政策 致谢', title: '更新和反馈', desc: formatAppVersion(state.data.build_version), action: 'goto', target: 'updates' }
    ];

    const hits = index.filter(it =>
      it.title.toLowerCase().includes(kw) ||
      it.desc.toLowerCase().includes(kw) ||
      it.kw.toLowerCase().includes(kw)
    );

    if (hits.length === 0) {
      return `
        <div class="card">
          <div class="empty-state" style="padding:44px 16px;">未找到与“${escapeHtml(q)}”相关的设置项</div>
        </div>
      `;
    }

    return `
      <div class="section-group">
        <div class="section-label"><span>找到 ${hits.length} 项匹配设置</span></div>
        <div class="card">
          ${hits.map((h, i) => `
            <div class="setting-row ${h.toggle ? '' : 'clickable'}" data-search-idx="${i}">
              <div class="row-meta">
                <div class="row-title">${h.title}</div>
                ${h.desc ? `<div class="row-desc">${h.desc}</div>` : ''}
              </div>
              <div class="row-right">
                ${h.toggle
                  ? `<button class="switch ${p[h.toggle] ? 'on' : ''}" data-toggle="${h.toggle}"></button>`
                  : `<svg class="chevron-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>`
                }
              </div>
            </div>
          `).join('')}
        </div>
      </div>
    `;
  }

