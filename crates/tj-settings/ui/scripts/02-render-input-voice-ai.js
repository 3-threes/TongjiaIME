  /* ==================== 渲染导航与顶栏 ==================== */
  function updateSidebarGlow(targetBtn) {
    const sb = $('#sidebar');
    const nav = $('#navList');
    if (!sb || !nav) return;
    const pill = nav.querySelector('.nav-active-pill');
    const btn = targetBtn || nav.querySelector('.nav-item.active');
    if (!btn) {
      sb.style.setProperty('--glow-opacity', '0');
      if (pill) pill.style.opacity = '0';
      return;
    }
    const sbRect = sb.getBoundingClientRect();
    const btnRect = btn.getBoundingClientRect();
    const centerY = (btnRect.top - sbRect.top) + btnRect.height / 2;
    if (centerY > 0) {
      sb.style.setProperty('--glow-y', `${Math.round(centerY)}px`);
      sb.style.setProperty('--glow-opacity', '1');
    }
    if (pill) {
      const top = btn.offsetTop;
      const height = btn.offsetHeight || 40;
      const firstInit = !pill.dataset.ready;
      if (firstInit) {
        pill.style.transition = 'none';
        pill.dataset.ready = '1';
      }
      pill.style.transform = `translate3d(0, ${top}px, 0)`;
      pill.style.height = `${height}px`;
      pill.style.opacity = '1';
      if (firstInit) {
        void pill.offsetHeight;
        pill.style.transition = '';
      }
    }
  }

  function triggerNavIconPop(btn, ev) {
    if (!btn) return;
    btn.classList.remove('is-popping');
    void btn.offsetWidth;
    btn.classList.add('is-popping');
    clearTimeout(btn._popTimer);
    btn._popTimer = setTimeout(() => btn.classList.remove('is-popping'), 620);

    // 点击处实时扩散柔光涟漪，增强点击确认感
    const oldRip = btn.querySelector('.nav-ripple');
    if (oldRip) oldRip.remove();
    const rip = document.createElement('span');
    rip.className = 'nav-ripple';
    const rc = btn.getBoundingClientRect();
    const rx = (ev && typeof ev.clientX === 'number' && ev.clientX > 0) ? (ev.clientX - rc.left) : 22;
    const ry = (ev && typeof ev.clientY === 'number' && ev.clientY > 0) ? (ev.clientY - rc.top) : (rc.height / 2);
    rip.style.left = `${Math.round(rx)}px`;
    rip.style.top = `${Math.round(ry)}px`;
    btn.appendChild(rip);
    setTimeout(() => rip.remove(), 520);
  }

  function renderNav() {
    const nav = $('#navList');
    if (!nav) return;
    // 仅首次构建 DOM，后续原地切换 .active，保留弹簧滑动指示胶囊与部件级图标动效
    if (!nav.dataset.built) {
      nav.innerHTML = `<div class="nav-active-pill" aria-hidden="true"></div>` + NAV_ITEMS.map(item => `
        <button class="nav-item" data-tab="${item.id}" type="button">
          <span class="nav-ico">${item.icon}</span>
          <span class="nav-label">${item.label}</span>
        </button>
      `).join('');
      nav.dataset.built = '1';

      nav.querySelectorAll('.nav-item').forEach(btn => {
        btn.onclick = (ev) => {
          const nextTab = btn.dataset.tab;
          state.tab = nextTab;
          state.activeModal = null;
          state.dropdownOpen = null;
          if (state.search) {
            state.search = '';
            $('#searchInput').value = '';
            $('#searchClear').classList.remove('show');
          }
          $('#scrollBody').scrollTop = 0;
          triggerNavIconPop(btn, ev);
          render();
        };
      });
    }

    const activeId = state.search ? '' : state.tab;
    let activeBtn = null;
    nav.querySelectorAll('.nav-item').forEach(btn => {
      const isAct = btn.dataset.tab === activeId;
      btn.classList.toggle('active', isAct);
      if (isAct) activeBtn = btn;
    });

    requestAnimationFrame(() => updateSidebarGlow(activeBtn));
  }

  function renderTopbar() {
    const backBtn = $('#backBtn');
    const titleEl = $('#pageTitle');
    backBtn.style.display = 'none';
    if (state.search.trim()) {
      titleEl.textContent = '搜索结果';
    } else {
      const cur = NAV_ITEMS.find(n => n.id === state.tab);
      titleEl.textContent = cur ? cur.label : '设置';
    }
  }

  function emojiHintSummary(p) {
    const em = Boolean(p.enable_emoji_hint);
    const km = Boolean(p.enable_kaomoji_hint);
    if (em && km) return '全部开启';
    if (em) return '仅 Emoji';
    if (km) return '仅颜文字';
    return '已关闭';
  }

  /* ==================== 各页内容渲染 ==================== */
  function renderInputTab() {
    const p = state.data.prefs;
    const isFull = p.shuangpin === 'full';
    const isWubi = isWubiScheme(p.shuangpin);
    const isCangjie = isCangjieScheme(p.shuangpin);
    const isShape = isWubi || isCangjie;
    const isSp = !isFull && !isShape;
    const curSpKey = isSp ? p.shuangpin : state.lastShuangpin;
    const curWbKey = isWubi ? p.shuangpin : state.lastWubi;
    const curCjKey = isCangjie ? p.shuangpin : state.lastCangjie;
    const fzCount = fuzzyEnabledCount();
    const typoOn = p.typo_level !== 'off';
    const hintText = emojiHintSummary(p);
    const hintAnyOn = Boolean(p.enable_emoji_hint) || (Boolean(p.enable_kaomoji_hint));

    const chevDown = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>';
    const dropCheck = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 13l4 4L19 7"/></svg>';

    return `
      <div class="section-group">
        <div class="section-label"><span>输入方案</span></div>
        <div class="card">
          <div class="setting-row clickable" id="rowFullPinyin">
            <div class="radio-row">
              <span class="radio-dot ${isFull ? 'checked' : ''}"></span>
              <span class="row-title">拼音输入</span>
            </div>
          </div>
          <div class="setting-row clickable" id="rowShuangpin">
            <div class="radio-row">
              <span class="radio-dot ${isSp ? 'checked' : ''}"></span>
              <span class="row-title">双拼与音形</span>
            </div>
            <div class="row-right">
              <div class="dropdown-wrap" data-scheme-drop="sp">
                <button class="select-trigger" data-scheme-trigger="sp" type="button">
                  <span>${shuangpinName(curSpKey)}</span>
                  ${chevDown}
                </button>
                <div class="dropdown-menu ${state.dropdownOpen === 'sp' ? 'open' : ''}" data-scheme-menu="sp">
                  ${SHUANGPIN_SCHEMES.map(s => `
                    <button class="dropdown-item ${curSpKey === s.key ? 'selected' : ''}" data-sp="${s.key}" type="button">
                      <span>${s.name}</span>
                      ${curSpKey === s.key ? dropCheck : ''}
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
          </div>
          <div class="setting-row clickable" id="rowWubi">
            <div class="radio-row">
              <span class="radio-dot ${isWubi ? 'checked' : ''}"></span>
              <span class="row-title">五笔输入</span>
            </div>
            <div class="row-right">
              <div class="dropdown-wrap" data-scheme-drop="wb">
                <button class="select-trigger" data-scheme-trigger="wb" type="button">
                  <span>${wubiSchemeName(curWbKey)}</span>
                  ${chevDown}
                </button>
                <div class="dropdown-menu ${state.dropdownOpen === 'wb' ? 'open' : ''}" data-scheme-menu="wb">
                  ${WUBI_SCHEMES.map(s => `
                    <button class="dropdown-item ${curWbKey === s.key ? 'selected' : ''}" data-wb="${s.key}" type="button">
                      <span>${s.name}</span>
                      ${curWbKey === s.key ? dropCheck : ''}
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
          </div>
          <div class="setting-row clickable" id="rowCangjie">
            <div class="radio-row">
              <span class="radio-dot ${isCangjie ? 'checked' : ''}"></span>
              <span class="row-title">仓颉输入</span>
            </div>
            <div class="row-right">
              <div class="dropdown-wrap" data-scheme-drop="cj">
                <button class="select-trigger" data-scheme-trigger="cj" type="button">
                  <span>${cangjieSchemeName(curCjKey)}</span>
                  ${chevDown}
                </button>
                <div class="dropdown-menu ${state.dropdownOpen === 'cj' ? 'open' : ''}" data-scheme-menu="cj">
                  ${CANGJIE_SCHEMES.map(s => `
                    <button class="dropdown-item ${curCjKey === s.key ? 'selected' : ''}" data-cj="${s.key}" type="button">
                      <span>${s.name}</span>
                      ${curCjKey === s.key ? dropCheck : ''}
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
          </div>
          ${isShape ? `
            <div class="setting-row" data-demo="shape_mix">
              <div class="row-title">${isCangjie ? '仓颉拼音混输' : '五笔拼音混输'}</div>
              <div class="row-right">
                <button class="switch ${p.wubi_pinyin_mix !== false ? 'on' : ''}" data-toggle="wubi_pinyin_mix" aria-label="${isCangjie ? '仓颉拼音混输' : '五笔拼音混输'}"></button>
              </div>
            </div>
            <div class="setting-row" data-demo="shape_auto_commit">
              <div class="row-title">${isCangjie ? '五码唯一自动上屏' : '四码唯一自动上屏'}</div>
              <div class="row-right">
                <button class="switch ${p.wubi_auto_commit_unique !== false ? 'on' : ''}" data-toggle="wubi_auto_commit_unique" aria-label="${isCangjie ? '五码唯一自动上屏' : '四码唯一自动上屏'}"></button>
              </div>
            </div>
          ` : ''}
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>拼写与候选</span></div>
        <div class="card">
          <div class="setting-row" data-demo="typo">
            <div class="row-title">智能拼写纠错</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="智能拼写纠错强度">
                <button class="seg-btn ${p.typo_level === 'off' ? 'active' : ''}" data-typo-level="off">关闭</button>
                <button class="seg-btn ${p.typo_level === 'standard' || !p.typo_level ? 'active' : ''}" data-typo-level="standard">标准</button>
                <button class="seg-btn ${p.typo_level === 'strong' ? 'active' : ''}" data-typo-level="strong">强力</button>
              </div>
            </div>
          </div>

          <div class="setting-row" data-demo="correction_pinyin">
            <div class="row-title">纠错拼音提示</div>
            <div class="row-right">
              <button class="switch ${p.show_correction_pinyin ? 'on' : ''}" data-toggle="show_correction_pinyin" aria-label="纠错拼音提示"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="mixed_english">
            <div class="row-title">中英混输候选</div>
            <div class="row-right">
              <button class="switch ${p.enable_mixed_english !== false ? 'on' : ''}" data-toggle="enable_mixed_english" aria-label="中英混输候选"></button>
            </div>
          </div>

          <div class="setting-row">
            <div class="row-title">优先常用汉字</div>
            <div class="row-right">
              <button class="switch ${p.prefer_common_han ? 'on' : ''}" data-toggle="prefer_common_han" aria-label="优先常用汉字"></button>
            </div>
          </div>

          <div class="setting-row clickable" id="rowOpenEmojiModal" data-demo="emoji_kaomoji">
            <div class="row-title">表情和颜文字推荐</div>
            <div class="row-right">
              <span class="count-tag ${hintAnyOn ? 'accent' : ''}">${hintText}</span>
              <button class="btn" type="button" id="btnOpenEmojiModal">设置</button>
            </div>
          </div>

          <div class="setting-row clickable" id="rowOpenFuzzyModal" data-demo="fuzzy">
            <div class="row-title">模糊拼音</div>
            <div class="row-right">
              <span class="count-tag ${p.fuzzy_enabled ? 'accent' : ''}">${p.fuzzy_enabled ? (fzCount > 0 ? `已开 ${fzCount} 项` : '已开启') : '关闭'}</span>
              <button class="btn" type="button" id="btnOpenFuzzyModal">设置</button>
            </div>
          </div>

          <div class="setting-row" data-demo="en_gloss">
            <div class="row-title">英文单词释义</div>
            <div class="row-right">
              <button class="switch ${p.enable_en_gloss ? 'on' : ''}" data-toggle="enable_en_gloss" aria-label="英文单词释义"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="backspace_revert">
            <div class="row-title">误选退格自动降权</div>
            <div class="row-right">
              <button class="switch ${p.enable_backspace_revert !== false ? 'on' : ''}" data-toggle="enable_backspace_revert" aria-label="误选退格自动降权"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="auto_adapt">
            <div class="row-title">智能调频</div>
            <div class="row-right" style="gap:8px;">
              <button class="btn" id="btnResetAutoAdapt" type="button" style="height:26px;padding:0 10px;font-size:12px;">重置</button>
              <button class="switch ${p.enable_auto_adapt !== false ? 'on' : ''}" data-toggle="enable_auto_adapt" aria-label="智能调频"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="neural_rerank">
            <div class="row-title">语义上下文重排</div>
            <div class="row-right" style="gap:8px;">
              ${p.enable_neural_rerank !== false && Number(state.data.neural_avg_ms || 0) > 0 ? `<span class="count-tag accent">${Number(state.data.neural_avg_ms).toFixed(1)} ms</span>` : ''}
              <button class="switch ${p.enable_neural_rerank !== false ? 'on' : ''}" data-toggle="enable_neural_rerank" aria-label="语义上下文重排"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="local_learning">
            <div class="row-title">
              <span>本地个性化重排</span>
              <span class="beta-badge">Beta</span>
            </div>
            <div class="row-right" style="gap:8px;">
              <span class="count-tag" id="localLearningStatus" aria-live="polite" style="display:none;"></span>
              <button class="btn" id="btnResetPersonalRanker" type="button" style="height:26px;padding:0 10px;font-size:12px;">重置</button>
              <button class="switch ${p.enable_local_learning ? 'on' : ''}" data-toggle="enable_local_learning" aria-label="本地个性化重排"></button>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>快捷模式</span></div>
        <div class="card">
          <div class="setting-row" data-demo="datetime">
            <div class="row-title">
              <span>日期时间快捷输入</span>
              <span class="inline-demo">rq · sj · xq</span>
            </div>
            <div class="row-right">
              <button class="switch ${Boolean(p.enable_datetime_shortcut) ? 'on' : ''}" data-toggle="enable_datetime_shortcut" aria-label="日期时间快捷输入"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="translate">
            <div class="row-title">
              <span>离线词典翻译</span>
              <span class="inline-demo">fy</span>
            </div>
            <div class="row-right">
              <button class="switch ${Boolean(p.enable_offline_translate) ? 'on' : ''}" data-toggle="enable_offline_translate" aria-label="离线词典翻译"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="vmode">
            <div class="row-title">
              <span>V 模式菜单与换算</span>
              <span class="inline-demo">v</span>
            </div>
            <div class="row-right">
              <button class="switch ${p.enable_v_mode !== false ? 'on' : ''}" data-toggle="enable_v_mode" aria-label="V 模式菜单与换算"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="umode">
            <div class="row-title">
              <span>U 模式拆字输入</span>
              <span class="inline-demo">u</span>
            </div>
            <div class="row-right">
              <button class="switch ${p.enable_u_mode !== false ? 'on' : ''}" data-toggle="enable_u_mode" aria-label="U 模式拆字输入"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="smart_format">
            <div class="row-title">邮箱网址智能补全</div>
            <div class="row-right">
              <button class="switch ${p.enable_smart_format !== false ? 'on' : ''}" data-toggle="enable_smart_format" aria-label="邮箱网址智能补全"></button>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>标点与场景</span></div>
        <div class="card">

          <div class="setting-row" data-demo="slash_dunhao">
            <div class="row-title">按 / 输出顿号</div>
            <div class="row-right">
              <button class="switch ${p.slash_to_dunhao ? 'on' : ''}" data-toggle="slash_to_dunhao" aria-label="按 / 输出顿号"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="number_punct">
            <div class="row-title">数字 / 英文后半角标点</div>
            <div class="row-right">
              <button class="switch ${p.auto_number_punct !== false ? 'on' : ''}" data-toggle="auto_number_punct" aria-label="数字和英文后半角标点"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="semicolon_select">
            <div class="row-title">分号 / 引号快选 2、3 位</div>
            <div class="row-right">
              <button class="switch ${p.quick_select_semicolon ? 'on' : ''}" data-toggle="quick_select_semicolon" aria-label="分号引号快选第2、3位"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="auto_pair">
            <div class="row-title">成对标点补全</div>
            <div class="row-right">
              <button class="switch ${p.auto_pair_punctuation ? 'on' : ''}" data-toggle="auto_pair_punctuation" aria-label="成对标点补全"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="corner_quotes">
            <div class="row-title">直角引号</div>
            <div class="row-right">
              <button class="switch ${p.corner_quotes ? 'on' : ''}" data-toggle="corner_quotes" aria-label="直角引号"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="auto_space">
            <div class="row-title">中英文自动留白</div>
            <div class="row-right">
              <button class="switch ${p.auto_space ? 'on' : ''}" data-toggle="auto_space" aria-label="中英文自动留白"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="traditional">
            <div class="row-title">通用繁体输出</div>
            <div class="row-right">
              <div class="kbd-group" aria-hidden="true"><kbd>Ctrl</kbd><span class="kbd-plus">+</span><kbd>Shift</kbd><span class="kbd-plus">+</span><kbd>F</kbd></div>
              <button class="switch ${p.traditional_mode ? 'on' : ''}" data-toggle="traditional_mode" aria-label="通用繁体输出"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="deferred_mode">
            <div class="row-title">免切换延迟转换</div>
            <div class="row-right">
              <button class="switch ${p.deferred_mode ? 'on' : ''}" data-toggle="deferred_mode" aria-label="免切换延迟转换"></button>
            </div>
          </div>

          ${p.deferred_mode ? `
          <div class="setting-row">
            <div class="row-title">延迟转换触发键</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="延迟转换触发键">
                <button class="seg-btn ${p.deferred_trigger_key !== 'right_alt' ? 'active' : ''}" data-deferred-trigger="shift_space">Shift + 空格</button>
                <button class="seg-btn ${p.deferred_trigger_key === 'right_alt' ? 'active' : ''}" data-deferred-trigger="right_alt">右 Alt</button>
              </div>
            </div>
          </div>
          ${Boolean(p.voice_enabled) && p.deferred_trigger_key === 'right_alt' ? `
          <div class="voice-conflict-inline">
            <div class="voice-conflict-text">
              <div class="voice-conflict-title">右 Alt 与「语音输入」快捷键冲突</div>
              <div class="voice-conflict-desc">当前右 Alt 归延迟转换，语音输入已暂停</div>
            </div>
            <button class="btn btn-primary" data-fix-voice-conflict>改用 Shift + 空格</button>
          </div>
          ` : ''}
          ` : ''}

          <div class="setting-row" data-demo="game_guard">
            <div class="row-title">全屏游戏防误触</div>
            <div class="row-right">
              <div class="kbd-group" aria-hidden="true"><kbd>Ctrl</kbd><span class="kbd-plus">+</span><kbd>Space</kbd></div>
              <button class="switch ${p.game_mode_guard !== false ? 'on' : ''}" data-toggle="game_mode_guard" aria-label="全屏游戏防误触"></button>
            </div>
          </div>
          <div class="setting-row" data-demo="app_aware">
            <div class="row-title">应用中英记忆</div>
            <div class="row-right">
              <button class="switch ${p.app_aware_mode !== false ? 'on' : ''}" data-toggle="app_aware_mode" aria-label="应用中英记忆"></button>
            </div>
          </div>
        </div>
      </div>
    `;
  }

  function parseSnippetEntry(raw) {
    const str = String(raw || '');
    const tabIdx = str.indexOf('\t');
    if (tabIdx !== -1) {
      return {
        trigger: str.slice(0, tabIdx).trim(),
        text: str.slice(tabIdx + 1).replace(/\\n/g, '\n')
      };
    }
    return { trigger: '', text: str.replace(/\\n/g, '\n') };
  }

  function serializeSnippetEntry(trigger, text) {
    const cleanText = String(text || '').trim().replace(/\r\n/g, '\\n').replace(/[\r\n]/g, '\\n');
    const cleanTrigger = String(trigger || '').trim().replace(/[\r\n\t\s]/g, '');
    return cleanTrigger ? `${cleanTrigger}\t${cleanText}` : cleanText;
  }

  const VOICE_CLOUD_PRESETS = [
    { id: 'siliconflow', label: '硅基流动', url: 'https://api.siliconflow.cn/v1', model: 'FunAudioLLM/SenseVoiceSmall', models: ['FunAudioLLM/SenseVoiceSmall', 'TeleAI/TeleSpeechASR'] },
    { id: 'openai', label: 'OpenAI', url: 'https://api.openai.com/v1', model: 'gpt-4o-mini-transcribe', models: ['gpt-4o-mini-transcribe', 'gpt-4o-transcribe', 'whisper-1'] },
    { id: 'groq', label: 'Groq', url: 'https://api.groq.com/openai/v1', model: 'whisper-large-v3-turbo', models: ['whisper-large-v3-turbo', 'whisper-large-v3'] },
    { id: 'dashscope', label: '阿里百炼', url: 'https://dashscope.aliyuncs.com/compatible-mode/v1', model: 'paraformer-realtime-v2', models: ['paraformer-realtime-v2', 'paraformer-v2'] }
  ];

  const VOICE_LLM_PRESETS = [
    { id: 'deepseek', label: 'DeepSeek', url: 'https://api.deepseek.com/v1', model: 'deepseek-chat', models: ['deepseek-chat', 'deepseek-reasoner'] },
    { id: 'dashscope', label: '阿里百炼', url: 'https://dashscope.aliyuncs.com/compatible-mode/v1', model: 'qwen-turbo-latest', models: ['qwen-turbo-latest', 'qwen-plus-latest', 'qwen-max-latest'] },
    { id: 'ark', label: '火山豆包', url: 'https://ark.cn-beijing.volces.com/api/v3', model: 'doubao-1-5-lite-32k-250115', models: ['doubao-1-5-lite-32k-250115', 'doubao-1-5-pro-32k-250115'] },
    { id: 'siliconflow', label: '硅基流动', url: 'https://api.siliconflow.cn/v1', model: 'Qwen/Qwen2.5-7B-Instruct', models: ['Qwen/Qwen2.5-7B-Instruct', 'deepseek-ai/DeepSeek-V3'] },
    { id: 'openai', label: 'OpenAI', url: 'https://api.openai.com/v1', model: 'gpt-4o-mini', models: ['gpt-4o-mini', 'gpt-4.1-mini', 'gpt-4o'] },
    { id: 'gemini', label: 'Gemini', url: 'https://generativelanguage.googleapis.com/v1beta/openai', model: 'gemini-2.5-flash', models: ['gemini-2.5-flash', 'gemini-2.5-pro'] },
    { id: 'zhipu', label: '智谱 GLM', url: 'https://open.bigmodel.cn/api/paas/v4', model: 'glm-4-flash', models: ['glm-4-flash', 'glm-4-air', 'glm-4-plus'] },
    { id: 'moonshot', label: 'Kimi', url: 'https://api.moonshot.cn/v1', model: 'moonshot-v1-8k', models: ['moonshot-v1-8k', 'kimi-k2-0711-preview'] },
    { id: 'openrouter', label: 'OpenRouter', url: 'https://openrouter.ai/api/v1', model: 'openai/gpt-4o-mini', models: ['openai/gpt-4o-mini', 'deepseek/deepseek-chat-v3-0324', 'google/gemini-2.5-flash'] },
    { id: 'ollama', label: '本地 Ollama', url: 'http://127.0.0.1:11434/v1', model: 'qwen2.5:7b', models: ['qwen2.5:7b', 'qwen2.5:14b', 'deepseek-r1:7b'] }
  ];

  // 官方品牌矢量图标（离线内联，来自 @lobehub/icons-static-svg，深浅色自适应）
  const AI_PROVIDER_LOGOS = {"deepseek": {"vb": "0 0 24 24", "mono": false, "inner": "<path d=\"M23.748 4.482c-.254-.124-.364.113-.512.234-.051.039-.094.09-.137.136-.372.397-.806.657-1.373.626-.829-.046-1.537.214-2.163.848-.133-.782-.575-1.248-1.247-1.548-.352-.156-.708-.311-.955-.65-.172-.241-.219-.51-.305-.774-.055-.16-.11-.323-.293-.35-.2-.031-.278.136-.356.276-.313.572-.434 1.202-.422 1.84.027 1.436.633 2.58 1.838 3.393.137.093.172.187.129.323-.082.28-.18.552-.266.833-.055.179-.137.217-.329.14a5.526 5.526 0 01-1.736-1.18c-.857-.828-1.631-1.742-2.597-2.458a11.365 11.365 0 00-.689-.471c-.985-.957.13-1.743.388-1.836.27-.098.093-.432-.779-.428-.872.004-1.67.295-2.687.684a3.055 3.055 0 01-.465.137 9.597 9.597 0 00-2.883-.102c-1.885.21-3.39 1.102-4.497 2.623C.082 8.606-.231 10.684.152 12.85c.403 2.284 1.569 4.175 3.36 5.653 1.858 1.533 3.997 2.284 6.438 2.14 1.482-.085 3.133-.284 4.994-1.86.47.234.962.327 1.78.397.63.059 1.236-.03 1.705-.128.735-.156.684-.837.419-.961-2.155-1.004-1.682-.595-2.113-.926 1.096-1.296 2.746-2.642 3.392-7.003.05-.347.007-.565 0-.845-.004-.17.035-.237.23-.256a4.173 4.173 0 001.545-.475c1.396-.763 1.96-2.015 2.093-3.517.02-.23-.004-.467-.247-.588zM11.581 18c-2.089-1.642-3.102-2.183-3.52-2.16-.392.024-.321.471-.235.763.09.288.207.486.371.739.114.167.192.416-.113.603-.673.416-1.842-.14-1.897-.167-1.361-.802-2.5-1.86-3.301-3.307-.774-1.393-1.224-2.887-1.298-4.482-.02-.386.093-.522.477-.592a4.696 4.696 0 011.529-.039c2.132.312 3.946 1.265 5.468 2.774.868.86 1.525 1.887 2.202 2.891.72 1.066 1.494 2.082 2.48 2.914.348.292.625.514.891.677-.802.09-2.14.11-3.054-.614zm1-6.44a.306.306 0 01.415-.287.302.302 0 01.2.288.306.306 0 01-.31.307.303.303 0 01-.304-.308zm3.11 1.596c-.2.081-.399.151-.59.16a1.245 1.245 0 01-.798-.254c-.274-.23-.47-.358-.552-.758a1.73 1.73 0 01.016-.588c.07-.327-.008-.537-.239-.727-.187-.156-.426-.199-.688-.199a.559.559 0 01-.254-.078c-.11-.054-.2-.19-.114-.358.028-.054.16-.186.192-.21.356-.202.767-.136 1.146.016.352.144.618.408 1.001.782.391.451.462.576.685.914.176.265.336.537.445.848.067.195-.019.354-.25.452z\" fill=\"#4D6BFE\"></path>"}, "dashscope": {"vb": "0 0 24 24", "mono": false, "inner": "<path d=\"M19.713 2.825h-5.907c0-.251-.066-.503-.196-.728L12.819.728A1.46 1.46 0 0 0 11.559 0h-1.58c-.52 0-1 .275-1.26.728l-2.42 4.19a1.45 1.45 0 0 0 0 1.453l.791 1.37c.26.448.74.727 1.26.727h11.36c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451l-.79-1.37a1.46 1.46 0 0 0-1.26-.728zM.195 9.905l2.951 5.115a1.46 1.46 0 0 0-.531.531l-.791 1.37a1.45 1.45 0 0 0 0 1.452l.79 1.37c.26.448.74.727 1.26.727h4.84c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451L5.086 7.083a1.46 1.46 0 0 0-1.26-.728h-1.58c-.52 0-1 .276-1.26.728l-.79 1.37a1.45 1.45 0 0 0 0 1.452m15.888 13.367 2.951-5.115c.217.125.469.196.728.196h1.582c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451l-2.42-4.191a1.46 1.46 0 0 0-1.259-.728h-1.582c-.52 0-1 .276-1.259.728l-5.678 9.838a1.45 1.45 0 0 0 0 1.452l.79 1.37c.26.448.74.727 1.26.727h1.582c.52 0 1-.275 1.26-.728z\" fill=\"#082dff\"></path>"}, "ark": {"vb": "0 0 24 24", "mono": false, "inner": "<path d=\"M5.31 15.756c.172-3.75 1.883-5.999 2.549-6.739-3.26 2.058-5.425 5.658-6.358 8.308v1.12C1.501 21.513 4.226 24 7.59 24a6.59 6.59 0 002.2-.375c.353-.12.7-.248 1.039-.378.913-.899 1.65-1.91 2.243-2.992-4.877 2.431-7.974.072-7.763-4.5l.002.001z\" fill=\"#1E37FC\"></path><path d=\"M22.57 10.283c-1.212-.901-4.109-2.404-7.397-2.8.295 3.792.093 8.766-2.1 12.773a12.782 12.782 0 01-2.244 2.992c3.764-1.448 6.746-3.457 8.596-5.219 2.82-2.683 3.353-5.178 3.361-6.66a2.737 2.737 0 00-.216-1.084v-.002z\" fill=\"#37E1BE\"></path><path d=\"M14.303 1.867C12.955.7 11.248 0 9.39 0 7.532 0 5.883.677 4.545 1.807 2.791 3.29 1.627 5.557 1.5 8.125v9.201c.932-2.65 3.097-6.25 6.357-8.307.5-.318 1.025-.595 1.569-.829 1.883-.801 3.878-.932 5.746-.706-.222-2.83-.718-5.002-.87-5.617h.001z\" fill=\"#A569FF\"></path><path d=\"M17.305 4.961a199.47 199.47 0 01-1.08-1.094c-.202-.213-.398-.419-.586-.622l-1.333-1.378c.151.615.648 2.786.869 5.617 3.288.395 6.185 1.898 7.396 2.8-1.306-1.275-3.475-3.487-5.266-5.323z\" fill=\"#1E37FC\"></path>"}, "siliconflow": {"vb": "0 0 24 24", "mono": false, "inner": "<path clip-rule=\"evenodd\" d=\"M22.956 6.521H12.522c-.577 0-1.044.468-1.044 1.044v3.13c0 .577-.466 1.044-1.043 1.044H1.044c-.577 0-1.044.467-1.044 1.044v4.174C0 17.533.467 18 1.044 18h10.434c.577 0 1.044-.467 1.044-1.043v-3.13c0-.578.466-1.044 1.043-1.044h9.391c.577 0 1.044-.467 1.044-1.044V7.565c0-.576-.467-1.044-1.044-1.044z\" fill=\"#6E29F6\" fill-rule=\"evenodd\"></path>"}, "openai": {"vb": "0 0 24 24", "mono": true, "inner": "<g fill=\"currentColor\"><path d=\"M9.205 8.658v-2.26c0-.19.072-.333.238-.428l4.543-2.616c.619-.357 1.356-.523 2.117-.523 2.854 0 4.662 2.212 4.662 4.566 0 .167 0 .357-.024.547l-4.71-2.759a.797.797 0 00-.856 0l-5.97 3.473zm10.609 8.8V12.06c0-.333-.143-.57-.429-.737l-5.97-3.473 1.95-1.118a.433.433 0 01.476 0l4.543 2.617c1.309.76 2.189 2.378 2.189 3.948 0 1.808-1.07 3.473-2.76 4.163zM7.802 12.703l-1.95-1.142c-.167-.095-.239-.238-.239-.428V5.899c0-2.545 1.95-4.472 4.591-4.472 1 0 1.927.333 2.712.928L8.23 5.067c-.285.166-.428.404-.428.737v6.898zM12 15.128l-2.795-1.57v-3.33L12 8.658l2.795 1.57v3.33L12 15.128zm1.796 7.23c-1 0-1.927-.332-2.712-.927l4.686-2.712c.285-.166.428-.404.428-.737v-6.898l1.974 1.142c.167.095.238.238.238.428v5.233c0 2.545-1.974 4.472-4.614 4.472zm-5.637-5.303l-4.544-2.617c-1.308-.761-2.188-2.378-2.188-3.948A4.482 4.482 0 014.21 6.327v5.423c0 .333.143.571.428.738l5.947 3.449-1.95 1.118a.432.432 0 01-.476 0zm-.262 3.9c-2.688 0-4.662-2.021-4.662-4.519 0-.19.024-.38.047-.57l4.686 2.71c.286.167.571.167.856 0l5.97-3.448v2.26c0 .19-.07.333-.237.428l-4.543 2.616c-.619.357-1.356.523-2.117.523zm5.899 2.83a5.947 5.947 0 005.827-4.756C22.287 18.339 24 15.84 24 13.296c0-1.665-.713-3.282-1.998-4.448.119-.5.19-.999.19-1.498 0-3.401-2.759-5.947-5.946-5.947-.642 0-1.26.095-1.88.31A5.962 5.962 0 0010.205 0a5.947 5.947 0 00-5.827 4.757C1.713 5.447 0 7.945 0 10.49c0 1.666.713 3.283 1.998 4.448-.119.5-.19 1-.19 1.499 0 3.401 2.759 5.946 5.946 5.946.642 0 1.26-.095 1.88-.309a5.96 5.96 0 004.162 1.713z\"></path></g>"}, "gemini": {"vb": "0 0 24 24", "mono": false, "inner": "<path d=\"M20.616 10.835a14.147 14.147 0 01-4.45-3.001 14.111 14.111 0 01-3.678-6.452.503.503 0 00-.975 0 14.134 14.134 0 01-3.679 6.452 14.155 14.155 0 01-4.45 3.001c-.65.28-1.318.505-2.002.678a.502.502 0 000 .975c.684.172 1.35.397 2.002.677a14.147 14.147 0 014.45 3.001 14.112 14.112 0 013.679 6.453.502.502 0 00.975 0c.172-.685.397-1.351.677-2.003a14.145 14.145 0 013.001-4.45 14.113 14.113 0 016.453-3.678.503.503 0 000-.975 13.245 13.245 0 01-2.003-.678z\" fill=\"#3186FF\"></path><path d=\"M20.616 10.835a14.147 14.147 0 01-4.45-3.001 14.111 14.111 0 01-3.678-6.452.503.503 0 00-.975 0 14.134 14.134 0 01-3.679 6.452 14.155 14.155 0 01-4.45 3.001c-.65.28-1.318.505-2.002.678a.502.502 0 000 .975c.684.172 1.35.397 2.002.677a14.147 14.147 0 014.45 3.001 14.112 14.112 0 013.679 6.453.502.502 0 00.975 0c.172-.685.397-1.351.677-2.003a14.145 14.145 0 013.001-4.45 14.113 14.113 0 016.453-3.678.503.503 0 000-.975 13.245 13.245 0 01-2.003-.678z\" fill=\"url(#lgo-gemini-__S__-lobe-icons-gemini-0-_R_0_)\"></path><path d=\"M20.616 10.835a14.147 14.147 0 01-4.45-3.001 14.111 14.111 0 01-3.678-6.452.503.503 0 00-.975 0 14.134 14.134 0 01-3.679 6.452 14.155 14.155 0 01-4.45 3.001c-.65.28-1.318.505-2.002.678a.502.502 0 000 .975c.684.172 1.35.397 2.002.677a14.147 14.147 0 014.45 3.001 14.112 14.112 0 013.679 6.453.502.502 0 00.975 0c.172-.685.397-1.351.677-2.003a14.145 14.145 0 013.001-4.45 14.113 14.113 0 016.453-3.678.503.503 0 000-.975 13.245 13.245 0 01-2.003-.678z\" fill=\"url(#lgo-gemini-__S__-lobe-icons-gemini-1-_R_0_)\"></path><path d=\"M20.616 10.835a14.147 14.147 0 01-4.45-3.001 14.111 14.111 0 01-3.678-6.452.503.503 0 00-.975 0 14.134 14.134 0 01-3.679 6.452 14.155 14.155 0 01-4.45 3.001c-.65.28-1.318.505-2.002.678a.502.502 0 000 .975c.684.172 1.35.397 2.002.677a14.147 14.147 0 014.45 3.001 14.112 14.112 0 013.679 6.453.502.502 0 00.975 0c.172-.685.397-1.351.677-2.003a14.145 14.145 0 013.001-4.45 14.113 14.113 0 016.453-3.678.503.503 0 000-.975 13.245 13.245 0 01-2.003-.678z\" fill=\"url(#lgo-gemini-__S__-lobe-icons-gemini-2-_R_0_)\"></path><defs><linearGradient gradientUnits=\"userSpaceOnUse\" id=\"lgo-gemini-__S__-lobe-icons-gemini-0-_R_0_\" x1=\"7\" x2=\"11\" y1=\"15.5\" y2=\"12\"><stop stop-color=\"#08B962\"></stop><stop offset=\"1\" stop-color=\"#08B962\" stop-opacity=\"0\"></stop></linearGradient><linearGradient gradientUnits=\"userSpaceOnUse\" id=\"lgo-gemini-__S__-lobe-icons-gemini-1-_R_0_\" x1=\"8\" x2=\"11.5\" y1=\"5.5\" y2=\"11\"><stop stop-color=\"#F94543\"></stop><stop offset=\"1\" stop-color=\"#F94543\" stop-opacity=\"0\"></stop></linearGradient><linearGradient gradientUnits=\"userSpaceOnUse\" id=\"lgo-gemini-__S__-lobe-icons-gemini-2-_R_0_\" x1=\"3.5\" x2=\"17.5\" y1=\"13.5\" y2=\"12\"><stop stop-color=\"#FABC12\"></stop><stop offset=\".46\" stop-color=\"#FABC12\" stop-opacity=\"0\"></stop></linearGradient></defs>"}, "zhipu": {"vb": "0 0 24 24", "mono": false, "inner": "<path d=\"M11.991 23.503a.24.24 0 00-.244.248.24.24 0 00.244.249.24.24 0 00.245-.249.24.24 0 00-.22-.247l-.025-.001zM9.671 5.365a1.697 1.697 0 011.099 2.132l-.071.172-.016.04-.018.054c-.07.16-.104.32-.104.498-.035.71.47 1.279 1.186 1.314h.366c1.309.053 2.338 1.173 2.286 2.523-.052 1.332-1.152 2.38-2.478 2.327h-.174c-.715.018-1.274.64-1.239 1.368 0 .124.018.23.053.337.209.373.54.658.96.8.75.23 1.517-.125 1.9-.782l.018-.035c.402-.64 1.17-.96 1.92-.711.854.284 1.378 1.226 1.099 2.167a1.661 1.661 0 01-2.077 1.102 1.711 1.711 0 01-.907-.711l-.017-.035c-.2-.323-.463-.58-.851-.711l-.056-.018a1.646 1.646 0 00-1.954.746 1.66 1.66 0 01-1.065.764 1.677 1.677 0 01-1.989-1.279c-.209-.906.332-1.83 1.257-2.043a1.51 1.51 0 01.296-.035h.018c.68-.071 1.151-.622 1.116-1.333a1.307 1.307 0 00-.227-.693 2.515 2.515 0 01-.366-1.403 2.39 2.39 0 01.366-1.208c.14-.195.21-.444.227-.693.018-.71-.506-1.261-1.186-1.332l-.07-.018a1.43 1.43 0 01-.299-.07l-.05-.019a1.7 1.7 0 01-1.047-2.114 1.68 1.68 0 012.094-1.101zm-5.575 10.11c.26-.264.639-.367.994-.27.355.096.633.379.728.74.095.362-.007.748-.267 1.013-.402.41-1.053.41-1.455 0a1.062 1.062 0 010-1.482zm14.845-.294c.359-.09.738.024.992.297.254.274.344.665.237 1.025-.107.36-.396.634-.756.718-.551.128-1.1-.22-1.23-.781a1.05 1.05 0 01.757-1.26zm-.064-4.39c.314.32.49.753.49 1.206 0 .452-.176.886-.49 1.206-.315.32-.74.5-1.185.5-.444 0-.87-.18-1.184-.5a1.727 1.727 0 010-2.412 1.654 1.654 0 012.369 0zm-11.243.163c.364.484.447 1.128.218 1.691a1.665 1.665 0 01-2.188.923c-.855-.36-1.26-1.358-.907-2.228a1.68 1.68 0 011.33-1.038c.593-.08 1.183.169 1.547.652zm11.545-4.221c.368 0 .708.2.892.524.184.324.184.724 0 1.048a1.026 1.026 0 01-.892.524c-.568 0-1.03-.47-1.03-1.048 0-.579.462-1.048 1.03-1.048zm-14.358 0c.368 0 .707.2.891.524.184.324.184.724 0 1.048a1.026 1.026 0 01-.891.524c-.569 0-1.03-.47-1.03-1.048 0-.579.461-1.048 1.03-1.048zm10.031-1.475c.925 0 1.675.764 1.675 1.706s-.75 1.705-1.675 1.705-1.674-.763-1.674-1.705c0-.942.75-1.706 1.674-1.706zm-2.626-.684c.362-.082.653-.356.761-.718a1.062 1.062 0 00-.238-1.028 1.017 1.017 0 00-.996-.294c-.547.14-.881.7-.752 1.257.13.558.675.907 1.225.783zm0 16.876c.359-.087.644-.36.75-.72a1.062 1.062 0 00-.237-1.019 1.018 1.018 0 00-.985-.301 1.037 1.037 0 00-.762.717c-.108.361-.017.754.239 1.028.245.263.606.377.953.305l.043-.01zM17.19 3.5a.631.631 0 00.628-.64c0-.355-.279-.64-.628-.64a.631.631 0 00-.628.64c0 .355.28.64.628.64zm-10.38 0a.631.631 0 00.628-.64c0-.355-.28-.64-.628-.64a.631.631 0 00-.628.64c0 .355.279.64.628.64zm-5.182 7.852a.631.631 0 00-.628.64c0 .354.28.639.628.639a.63.63 0 00.627-.606l.001-.034a.62.62 0 00-.628-.64zm5.182 9.13a.631.631 0 00-.628.64c0 .355.279.64.628.64a.631.631 0 00.628-.64c0-.355-.28-.64-.628-.64zm10.38.018a.631.631 0 00-.628.64c0 .355.28.64.628.64a.631.631 0 00.628-.64c0-.355-.279-.64-.628-.64zm5.182-9.148a.631.631 0 00-.628.64c0 .354.279.639.628.639a.631.631 0 00.628-.64c0-.355-.28-.64-.628-.64zm-.384-4.992a.24.24 0 00.244-.249.24.24 0 00-.244-.249.24.24 0 00-.244.249c0 .142.122.249.244.249zM11.991.497a.24.24 0 00.245-.248A.24.24 0 0011.99 0a.24.24 0 00-.244.249c0 .133.108.236.223.247l.021.001zM2.011 6.36a.24.24 0 00.245-.249.24.24 0 00-.244-.249.24.24 0 00-.244.249.24.24 0 00.244.249zm0 11.263a.24.24 0 00-.243.248.24.24 0 00.244.249.24.24 0 00.244-.249.252.252 0 00-.244-.248zm19.995-.018a.24.24 0 00-.245.248.24.24 0 00.245.25.24.24 0 00.244-.25.252.252 0 00-.244-.248z\" fill=\"#3859FF\" fill-rule=\"nonzero\"></path>"}, "moonshot": {"vb": "0 0 24 24", "mono": false, "inner": "<path d=\"M21.846 0a1.923 1.923 0 110 3.846H20.15a.226.226 0 01-.227-.226V1.923C19.923.861 20.784 0 21.846 0z\" fill=\"#1783FF\"></path><path d=\"M11.065 11.199l7.257-7.2c.137-.136.06-.41-.116-.41H14.3a.164.164 0 00-.117.051l-7.82 7.756c-.122.12-.302.013-.302-.179V3.82c0-.127-.083-.23-.185-.23H3.186c-.103 0-.186.103-.186.23V19.77c0 .128.083.23.186.23h2.69c.103 0 .186-.102.186-.23v-3.25c0-.069.025-.135.069-.178l2.424-2.406a.158.158 0 01.205-.023l6.484 4.772a7.677 7.677 0 003.453 1.283c.108.012.2-.095.2-.23v-3.06c0-.117-.07-.212-.164-.227a5.028 5.028 0 01-2.027-.807l-5.613-4.064c-.117-.078-.132-.279-.028-.381z\" fill=\"currentColor\"></path>"}, "openrouter": {"vb": "0 0 24 24", "mono": true, "inner": "<g fill=\"currentColor\"><path d=\"M18.654 3.87a5.087 5.087 0 110 10.174L23.7 19.09c.64.641.187 1.737-.72 1.737H8.48a8.479 8.479 0 010-16.958h10.175zM8.479 7.26a5.087 5.087 0 100 10.176 5.087 5.087 0 000-10.175z\"></path></g>"}, "ollama": {"vb": "0 0 24 24", "mono": true, "inner": "<g fill=\"currentColor\"><path d=\"M7.905 1.09c.216.085.411.225.588.41.295.306.544.744.734 1.263.191.522.315 1.1.362 1.68a5.054 5.054 0 012.049-.636l.051-.004c.87-.07 1.73.087 2.48.474.101.053.2.11.297.17.05-.569.172-1.134.36-1.644.19-.52.439-.957.733-1.264a1.67 1.67 0 01.589-.41c.257-.1.53-.118.796-.042.401.114.745.368 1.016.737.248.337.434.769.561 1.287.23.934.27 2.163.115 3.645l.053.04.026.019c.757.576 1.284 1.397 1.563 2.35.435 1.487.216 3.155-.534 4.088l-.018.021.002.003c.417.762.67 1.567.724 2.4l.002.03c.064 1.065-.2 2.137-.814 3.19l-.007.01.01.024c.472 1.157.62 2.322.438 3.486l-.006.039a.651.651 0 01-.747.536.648.648 0 01-.54-.742c.167-1.033.01-2.069-.48-3.123a.643.643 0 01.04-.617l.004-.006c.604-.924.854-1.83.8-2.72-.046-.779-.325-1.544-.8-2.273a.644.644 0 01.18-.886l.009-.006c.243-.159.467-.565.58-1.12a4.229 4.229 0 00-.095-1.974c-.205-.7-.58-1.284-1.105-1.683-.595-.454-1.383-.673-2.38-.61a.653.653 0 01-.632-.371c-.314-.665-.772-1.141-1.343-1.436a3.288 3.288 0 00-1.772-.332c-1.245.099-2.343.801-2.67 1.686a.652.652 0 01-.61.425c-1.067.002-1.893.252-2.497.703-.522.39-.878.935-1.066 1.588a4.07 4.07 0 00-.068 1.886c.112.558.331 1.02.582 1.269l.008.007c.212.207.257.53.109.785-.36.622-.629 1.549-.673 2.44-.05 1.018.186 1.902.719 2.536l.016.019a.643.643 0 01.095.69c-.576 1.236-.753 2.252-.562 3.052a.652.652 0 01-1.269.298c-.243-1.018-.078-2.184.473-3.498l.014-.035-.008-.012a4.339 4.339 0 01-.598-1.309l-.005-.019a5.764 5.764 0 01-.177-1.785c.044-.91.278-1.842.622-2.59l.012-.026-.002-.002c-.293-.418-.51-.953-.63-1.545l-.005-.024a5.352 5.352 0 01.093-2.49c.262-.915.777-1.701 1.536-2.269.06-.045.123-.09.186-.132-.159-1.493-.119-2.73.112-3.67.127-.518.314-.95.562-1.287.27-.368.614-.622 1.015-.737.266-.076.54-.059.797.042zm4.116 9.09c.936 0 1.8.313 2.446.855.63.527 1.005 1.235 1.005 1.94 0 .888-.406 1.58-1.133 2.022-.62.375-1.451.557-2.403.557-1.009 0-1.871-.259-2.493-.734-.617-.47-.963-1.13-.963-1.845 0-.707.398-1.417 1.056-1.946.668-.537 1.55-.849 2.485-.849zm0 .896a3.07 3.07 0 00-1.916.65c-.461.37-.722.835-.722 1.25 0 .428.21.829.61 1.134.455.347 1.124.548 1.943.548.799 0 1.473-.147 1.932-.426.463-.28.7-.686.7-1.257 0-.423-.246-.89-.683-1.256-.484-.405-1.14-.643-1.864-.643zm.662 1.21l.004.004c.12.151.095.37-.056.49l-.292.23v.446a.375.375 0 01-.376.373.375.375 0 01-.376-.373v-.46l-.271-.218a.347.347 0 01-.052-.49.353.353 0 01.494-.051l.215.172.22-.174a.353.353 0 01.49.051zm-5.04-1.919c.478 0 .867.39.867.871a.87.87 0 01-.868.871.87.87 0 01-.867-.87.87.87 0 01.867-.872zm8.706 0c.48 0 .868.39.868.871a.87.87 0 01-.868.871.87.87 0 01-.867-.87.87.87 0 01.867-.872zM7.44 2.3l-.003.002a.659.659 0 00-.285.238l-.005.006c-.138.189-.258.467-.348.832-.17.692-.216 1.631-.124 2.782.43-.128.899-.208 1.404-.237l.01-.001.019-.034c.046-.082.095-.161.148-.239.123-.771.022-1.692-.253-2.444-.134-.364-.297-.65-.453-.813a.628.628 0 00-.107-.09L7.44 2.3zm9.174.04l-.002.001a.628.628 0 00-.107.09c-.156.163-.32.45-.453.814-.29.794-.387 1.776-.23 2.572l.058.097.008.014h.03a5.184 5.184 0 011.466.212c.086-1.124.038-2.043-.128-2.722-.09-.365-.21-.643-.349-.832l-.004-.006a.659.659 0 00-.285-.239h-.004z\"></path></g>"}, "groq": {"vb": "0 0 24 24", "mono": true, "inner": "<g fill=\"currentColor\"><path d=\"M12.036 2c-3.853-.035-7 3-7.036 6.781-.035 3.782 3.055 6.872 6.908 6.907h2.42v-2.566h-2.292c-2.407.028-4.38-1.866-4.408-4.23-.029-2.362 1.901-4.298 4.308-4.326h.1c2.407 0 4.358 1.915 4.365 4.278v6.305c0 2.342-1.944 4.25-4.323 4.279a4.375 4.375 0 01-3.033-1.252l-1.851 1.818A7 7 0 0012.029 22h.092c3.803-.056 6.858-3.083 6.879-6.816v-6.5C18.907 4.963 15.817 2 12.036 2z\"></path></g>"}};

  let _aiLogoSeq = 0;
  function renderAiProviderIcon(preset) {
    const id = preset ? preset.id : 'custom';
    const spec = AI_PROVIDER_LOGOS[id];
    if (spec) {
      _aiLogoSeq = (_aiLogoSeq + 1) % 100000;
      const inner = spec.mono ? spec.inner : spec.inner.replaceAll('__S__', String(_aiLogoSeq));
      const colorCls = (!spec.mono && id !== 'moonshot') ? ' is-color' : '';
      return `<span class="ai-provider-ico${colorCls}" aria-hidden="true"><svg viewBox="${spec.vb}" width="14" height="14">${inner}</svg></span>`;
    }
    return `<span class="ai-provider-ico" aria-hidden="true"><svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg></span>`;
  }

  function isLocalApiUrl(url) {
    return /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])(:\d+)?(\/|$)/i.test((url || '').trim());
  }

  function normalizeApiUrl(url) {
    return (url || '').trim().replace(/\/+$/, '');
  }

  function matchAiPreset(presets, url) {
    const norm = normalizeApiUrl(url);
    if (!norm) return null;
    return presets.find(pr => normalizeApiUrl(pr.url) === norm) || null;
  }

  function getAiDraft(kind) {
    const p = (state.data && state.data.prefs) || {};
    const isVoice = kind === 'voice';
    const keyName = isVoice ? 'aiVoiceDraft' : 'aiTextDraft';
    const presets = isVoice ? VOICE_CLOUD_PRESETS : VOICE_LLM_PRESETS;
    const savedUrl = (isVoice ? (p.voice_cloud_base_url || 'https://api.openai.com/v1') : (p.voice_ai_base_url || 'https://api.deepseek.com/v1')).trim();
    const savedModel = (isVoice ? (p.voice_cloud_model || 'whisper-1') : (p.voice_ai_model || 'deepseek-chat')).trim();
    if (!state[keyName]) {
      const preset = matchAiPreset(presets, savedUrl);
      state[keyName] = {
        customMode: !preset,
        url: savedUrl,
        model: savedModel,
        key: '',
        syncedUrl: savedUrl,
        syncedModel: savedModel
      };
    } else if (state[keyName].syncedUrl !== savedUrl || state[keyName].syncedModel !== savedModel) {
      // 仅当草稿未修改过时随外部配置同步
      const d = state[keyName];
      const wasClean = d.url === d.syncedUrl && d.model === d.syncedModel && !d.key;
      d.syncedUrl = savedUrl;
      d.syncedModel = savedModel;
      if (wasClean) {
        d.url = savedUrl;
        d.model = savedModel;
        d.customMode = !matchAiPreset(presets, savedUrl);
      }
    }
    return state[keyName];
  }

  function isAiDraftDirty(kind) {
    const d = getAiDraft(kind);
    return d.url.trim() !== d.syncedUrl || d.model.trim() !== d.syncedModel || Boolean(d.key.trim());
  }

  const VOICE_AI_STYLES = [
    { key: 'auto', name: '自动跟随应用' },
    { key: 'clean', name: '通用清晰' },
    { key: 'chat', name: '轻松口语' },
    { key: 'formal', name: '正式书面' },
    { key: 'prompt', name: '编程 / Prompt' }
  ];

  const VOICE_TRANSLATE_LANGS = [
    { key: 'en', name: '英语' },
    { key: 'ja', name: '日语' },
    { key: 'ko', name: '韩语' },
    { key: 'zh', name: '简体中文' },
    { key: 'fr', name: '法语' },
    { key: 'de', name: '德语' }
  ];

  function voiceTranslateLangName(key) {
    return (VOICE_TRANSLATE_LANGS.find(x => x.key === key) || VOICE_TRANSLATE_LANGS[0]).name;
  }

  function voiceAiStyleName(key) {
    return (VOICE_AI_STYLES.find(x => x.key === key) || VOICE_AI_STYLES[0]).name;
  }

  const VOICE_LANGUAGES = [
    { key: 'auto', name: '自动检测' },
    { key: 'zh', name: '中文' },
    { key: 'en', name: 'English' },
    { key: 'yue', name: '粤语' },
    { key: 'ja', name: '日本語' },
    { key: 'ko', name: '한국어' }
  ];

  const VOICE_WAVE_HEIGHTS = [7, 11, 16, 12, 20, 15, 22, 18, 21, 14, 19, 13, 16, 10, 12, 7];

  function voiceLangName(key) {
    return (VOICE_LANGUAGES.find(x => x.key === key) || VOICE_LANGUAGES[0]).name;
  }

  function isVoiceRightAltConflict(p) {
    return (Boolean(p.voice_enabled)) && Boolean(p.deferred_mode) && p.deferred_trigger_key === 'right_alt';
  }

  function renderVoicePillInner() {
    return `
      <span class="voice-cf-layer voice-cf-layer-idle">
        <span class="voice-cf-idle-dots"><i></i><i></i><i></i><i></i><i></i></span>
      </span>
      <span class="voice-cf-layer voice-cf-layer-wave">
        <span class="voice-cf-side cancel"><svg width="9" height="9" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round"><path d="M2.6 2.6l6.8 6.8M9.4 2.6L2.6 9.4"/></svg></span>
        <span class="voice-cf-bars">
          <i style="--d:4;--h:9px"></i><i style="--d:3;--h:13px"></i><i style="--d:2;--h:16px"></i><i style="--d:1;--h:19px"></i><i style="--d:0;--h:20px"></i><i style="--d:1;--h:19px"></i><i style="--d:2;--h:16px"></i><i style="--d:3;--h:13px"></i><i style="--d:4;--h:9px"></i>
        </span>
        <span class="voice-cf-side confirm"><svg width="10" height="10" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.8 7.3L5.7 10.2L11.4 4.2"/></svg></span>
      </span>
      <span class="voice-cf-layer voice-cf-layer-think">
        <span class="voice-cf-dots"><i style="--i:0"></i><i style="--i:1"></i><i style="--i:2"></i></span>
      </span>
      <span class="voice-cf-layer voice-cf-layer-done">
        <span class="voice-cf-done-chip">
          <span class="voice-cf-done-ico"><svg width="9" height="9" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"><path d="M2.8 7.3L5.7 10.2L11.4 4.2"/></svg></span>
          <span>已上屏</span>
        </span>
      </span>
    `;
  }

  function getVoiceCatalogModels() {
    const raw = (state.voiceCatalog && Array.isArray(state.voiceCatalog.models))
      ? state.voiceCatalog.models
      : [
          { tier: 'standard', name: 'X-ASR-zh-en', available: true, size_mb: 131 },
          { tier: 'large', name: 'Qwen3-ASR-0.6B', available: true, size_mb: 803 }
        ];
    return {
      standard: raw.find(m => m.tier === 'standard') || { tier: 'standard', name: 'X-ASR-zh-en', available: true, size_mb: 131 },
      large: raw.find(m => m.tier === 'large') || { tier: 'large', name: 'Qwen3-ASR-0.6B', available: true, size_mb: 803 }
    };
  }

  function voiceEngineLabel(eng) {
    if (eng === 'auto') return '智能调度';
    if (eng === 'cloud') return '云端识别';
    return '本地离线';
  }

  function renderVoiceTab() {
    const p = state.data.prefs || {};
    const v = state.data.voice || {};
    const enabled = Boolean(p.voice_enabled);
    const engine = (p.voice_engine === 'cloud' || p.voice_engine === 'auto') ? p.voice_engine : 'local';
    const isCloud = engine === 'cloud';
    const isAuto = engine === 'auto';
    const cloudIsLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((p.voice_cloud_base_url || '').trim());
    const cloudReady = Boolean(v.has_cloud_api_key) || cloudIsLocal;
    const activeLocalTier = (v.active_local_model || p.voice_local_model) === 'large' ? 'large' : 'standard';
    const catModels = getVoiceCatalogModels();
    const localModelLabel = activeLocalTier === 'large' ? (catModels.large.name || 'Qwen3-ASR-0.6B') : (catModels.standard.name || 'X-ASR-zh-en');
    const quickPhrases = Boolean(p.voice_quick_phrases);
    const micId = p.voice_mic_id || 'default';
    const mics = state.voiceMics || [];
    const defaultMicObj = mics.find(m => m.is_default) || mics[0];
    const currentMicName = micId === 'default'
      ? (defaultMicObj ? `系统默认（${defaultMicObj.name}）` : '系统默认')
      : ((mics.find(m => m.id === micId) || {}).name || '已选设备');
    const micTesting = Boolean(state.voiceMicTesting);
    const triggerMode = p.voice_trigger_mode || 'smart';
    const aiIsLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((p.voice_ai_base_url || '').trim());
    const aiReady = Boolean(v.has_llm_api_key) || aiIsLocal;
    const conflict = isVoiceRightAltConflict(p);
    const lang = p.voice_language || 'auto';
    const checkSvg = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 13l4 4L19 7"/></svg>';
    const chevSvg = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>';

    return `
      ${conflict ? `
      <div class="voice-conflict-banner">
        <div class="voice-conflict-text">
          <div class="voice-conflict-title">右 Alt 已被「免切换延迟转换」占用</div>
        </div>
        <button class="btn btn-primary" data-fix-voice-conflict>改为 Shift + 空格</button>
      </div>
      ` : ''}

      <div class="section-group">
        <div class="voice-hero-card">
          <div class="voice-aurora-stage">
            <div id="voiceHeroBubble" class="voice-preview-bubble ${enabled ? '' : 'is-off'}" aria-hidden="true">
              <span id="voiceHeroBubbleText">今天天气真不错</span>
              <i id="voiceHeroCaret" class="voice-preview-caret"></i>
            </div>
            <div id="voiceHeroPill" class="voice-cf-pill ${enabled ? '' : 'is-off'}" data-stage="${enabled ? 'hold' : 'idle'}" aria-hidden="true">
              ${renderVoicePillInner()}
            </div>
          </div>

          <div class="voice-hero-foot">
            <div class="voice-hero-hint">
              <span>语音输入</span>
              <kbd>右 Alt</kbd>
            </div>
            <button class="switch ${enabled ? 'on' : ''}" data-toggle="voice_enabled" aria-label="启用语音输入"></button>
          </div>
        </div>
      </div>

      ${v.model_installed === false ? `
      <div class="section-group">
        <div class="card">
          <div class="setting-row clickable" id="btnOpenVoiceModelModal">
            <div class="row-title">
              <span>离线语音模型</span>
              <span class="count-tag">${escapeHtml(catModels.standard.name || 'X-ASR-zh-en')} / ${escapeHtml(catModels.large.name || 'Qwen3-ASR-0.6B')}</span>
            </div>
            <div class="row-right" style="gap:8px">
              <button type="button" class="vm-dl-btn" aria-live="polite"
                ${state.voiceDownload ? 'disabled' : ''}>${state.voiceDownload || '选择并下载'}</button>
            </div>
          </div>
        </div>
      </div>
      ` : ''}

      <div class="voice-settings-body ${enabled ? '' : 'is-disabled'}" ${enabled ? '' : 'inert'}>
      <div class="section-group">
        <div class="section-label"><span>音频与触发</span></div>
        <div class="card">
          <div class="setting-row">
            <div class="row-title">麦克风</div>
            <div class="row-right">
              <div class="dropdown-wrap" id="voiceMicDropWrap">
                <button type="button" class="select-trigger voice-mic-trigger" id="btnVoiceMicDrop" aria-haspopup="listbox" aria-expanded="${state.voiceMicOpen ? 'true' : 'false'}">
                  <span class="voice-mic-dot" aria-hidden="true"></span>
                  <span class="voice-mic-name">${escapeHtml(currentMicName)}</span>
                  ${chevSvg}
                </button>
                <div class="dropdown-menu ${state.voiceMicOpen ? 'open' : ''}" id="voiceMicMenu" role="listbox">
                  <button type="button" class="dropdown-item ${micId === 'default' ? 'selected' : ''}" data-voice-mic="default">
                    <span>${escapeHtml(defaultMicObj ? `系统默认（${defaultMicObj.name}）` : '系统默认')}</span>
                    ${micId === 'default' ? checkSvg : ''}
                  </button>
                  ${mics.map(m => `
                    <button type="button" class="dropdown-item ${micId === m.id ? 'selected' : ''}" data-voice-mic="${escapeHtml(m.id)}">
                      <span>${escapeHtml(m.name)}${m.is_default ? ' · 默认' : ''}</span>
                      ${micId === m.id ? checkSvg : ''}
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
          </div>

          <div class="setting-row">
            <div class="row-title">输入音量</div>
            <div class="row-right">
              <div class="voice-vol-wrap">
                ${micTesting ? '<span class="voice-vol-readout" id="voiceVolReadout">请说话 · 0%</span>' : ''}
                <span class="voice-vol-bars" id="voiceVolBars" aria-hidden="true">${'<i></i>'.repeat(18)}</span>
                <button type="button" class="btn voice-vol-btn ${micTesting ? 'btn-primary' : ''}" id="btnVoiceMicTest">${micTesting ? '停止' : '测试'}</button>
              </div>
            </div>
          </div>

          <div class="setting-row" data-demo="voice_trigger">
            <div class="row-title">触发方式</div>
            <div class="row-right">
              <div class="segmented" role="radiogroup" aria-label="语音触发方式">
                <button class="seg-btn ${triggerMode === 'smart' ? 'active' : ''}" data-voice-trigger="smart">智能</button>
                <button class="seg-btn ${triggerMode === 'hold' ? 'active' : ''}" data-voice-trigger="hold">按住</button>
                <button class="seg-btn ${triggerMode === 'toggle' ? 'active' : ''}" data-voice-trigger="toggle">点按</button>
              </div>
            </div>
          </div>

          <div class="setting-row" data-demo="voice_other_ime">
            <div class="row-title">在其他输入法下也可用</div>
            <div class="row-right">
              <button class="switch ${Boolean(p.voice_other_ime_enabled) ? 'on' : ''}" data-toggle="voice_other_ime_enabled" aria-label="在其他输入法下也可用"></button>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>转写与呈现</span></div>
        <div class="card">
          <div class="setting-row" data-demo="voice_engine">
            <div class="row-title">识别方式</div>
            <div class="row-right" style="gap:8px">
              ${(isCloud || isAuto) ? (cloudReady
                ? `<span class="count-tag ai-status-pill accent"><i class="ai-status-dot ok"></i><span>${escapeHtml(p.voice_cloud_model || '云端')}</span></span>`
                : `<button type="button" class="btn" id="btnGotoVoiceAiTab" style="height:28px;padding:0 10px;font-size:12px;">配置云端</button>`) : ''}
              <div class="segmented" data-seg-id="voice-engine-seg" role="radiogroup" aria-label="语音识别方式">
                <button type="button" class="seg-btn ${isAuto ? 'active' : ''}" data-voice-engine="auto">智能</button>
                <button type="button" class="seg-btn ${engine === 'local' ? 'active' : ''}" data-voice-engine="local">本地</button>
                <button type="button" class="seg-btn ${isCloud ? 'active' : ''}" data-voice-engine="cloud">云端</button>
              </div>
            </div>
          </div>

          ${v.model_installed ? `
          <div class="setting-row clickable" id="btnOpenVoiceModelModal">
            <div class="row-title">离线模型</div>
            <div class="row-right" style="gap:8px">
              <span class="count-tag">${escapeHtml(localModelLabel)}${v.model_size_mb ? ` · ${Math.round(v.model_size_mb)} MB` : ''}</span>
              <span class="btn">${state.voiceDownload || '更换'}</span>
            </div>
          </div>
          ` : ''}

          <div class="setting-row">
            <div class="row-title">识别语言</div>
            <div class="row-right">
              <div class="dropdown-wrap" id="voiceLangDropWrap">
                <button type="button" class="select-trigger" id="btnVoiceLangDrop" aria-haspopup="listbox" aria-expanded="${state.voiceLangOpen ? 'true' : 'false'}">
                  <span>${voiceLangName(lang)}</span>
                  ${chevSvg}
                </button>
                <div class="dropdown-menu ${state.voiceLangOpen ? 'open' : ''}" id="voiceLangMenu" role="listbox">
                  ${VOICE_LANGUAGES.map(it => `
                    <button type="button" class="dropdown-item ${lang === it.key ? 'selected' : ''}" data-voice-lang="${it.key}">
                      <span>${it.name}</span>
                      ${lang === it.key ? checkSvg : ''}
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
          </div>

          <div class="setting-row" data-demo="voice_punctuate">
            <div class="row-title">自动标点</div>
            <div class="row-right">
              <button class="switch ${p.voice_punctuate !== false ? 'on' : ''}" data-toggle="voice_punctuate" aria-label="自动标点"></button>
            </div>
          </div>

          <div class="setting-row" data-demo="voice_live_preview">
            <div class="row-title">实时文字预览</div>
            <div class="row-right">
              <button class="switch ${Boolean(p.voice_live_preview) ? 'on' : ''}" data-toggle="voice_live_preview" aria-label="实时文字预览"></button>
            </div>
          </div>
        </div>
      </div>

      <div class="section-group">
        <div class="section-label"><span>短语与记录</span></div>
        <div class="card">
          <div class="setting-row" data-demo="voice_quick_phrases">
            <div class="row-title">快捷短语口令</div>
            <div class="row-right" style="gap:8px">
              <button type="button" class="btn" id="btnVoiceOpenSnippets">常用语</button>
              <button class="switch ${quickPhrases ? 'on' : ''}" data-toggle="voice_quick_phrases" aria-label="快捷短语口令"></button>
            </div>
          </div>

          <div class="setting-row clickable" id="btnOpenVoiceVocab" data-demo="voice_vocab">
            <div class="row-title">术语与纠错词典</div>
            <div class="row-right" style="gap:8px">
              <span class="count-tag">${v.vocab_count || 0}</span>
              <span class="btn">管理</span>
            </div>
          </div>

          <div class="setting-row clickable" id="btnOpenVoiceHistory">
            <div class="row-title">语音历史记录</div>
            <div class="row-right" style="gap:8px">
              <span class="count-tag">${v.history_count || 0}</span>
              <span class="btn">查看</span>
            </div>
          </div>
        </div>
      </div>
      </div>

      <div class="section-group">
        <div class="card">
          <div class="setting-row clickable" id="btnGotoAiTab">
            <div class="row-title">AI</div>
            <div class="row-right" style="gap:6px">
              <span class="count-tag ${aiReady ? 'accent' : ''}">${voiceEngineLabel(engine)} · ${aiReady ? escapeHtml(p.voice_ai_model || '已配置') : '未配置文字 AI'}</span>
              <svg class="ai-nav-chevron" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>
            </div>
          </div>
        </div>
      </div>
    `;
  }

  function formatCompactTokens(n) {
    const v = Number(n || 0);
    if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(2).replace(/\.?0+$/, '')}M`;
    if (v >= 1_000) return `${(v / 1_000).toFixed(1).replace(/\.0$/, '')}K`;
    return String(v);
  }

  function formatDurationShort(ms) {
    const sec = Math.round(Number(ms || 0) / 1000);
    if (sec <= 0) return '0s';
    if (sec < 60) return `${sec}s`;
    const m = Math.floor(sec / 60);
    const s = sec % 60;
    if (m < 60) return s > 0 ? `${m}m ${s}s` : `${m}m`;
    const h = Math.floor(m / 60);
    const rm = m % 60;
    return rm > 0 ? `${h}h ${rm}m` : `${h}h`;
  }

  function formatAiUsageNumber(n) {
    const num = Math.max(0, Math.round(Number(n || 0)));
    if (num >= 1000000) return (num / 1000000).toFixed(1).replace(/\.0$/, '') + 'M';
    return num.toLocaleString('en-US');
  }

  function renderAiTab() {
    const p = state.data.prefs || {};
    const v = state.data.voice || {};
    const usageAll = state.data.ai_usage || {};
    const range = state.aiUsageRange || 'today';
    const u = usageAll[range] || {
      text_calls: 0, prompt_tokens: 0, completion_tokens: 0, total_tokens: 0,
      estimated_calls: 0, text_avg_ms: 0, polish_calls: 0, translate_calls: 0,
      lookup_calls: 0, rewrite_calls: 0, voice_cloud_calls: 0,
      voice_cloud_audio_ms: 0, voice_cloud_avg_ms: 0
    };

    const sub = state.aiSubTab === 'voice' ? 'voice' : (state.aiSubTab === 'recorder' ? 'recorder' : 'text');
    const voiceEngine = (p.voice_engine === 'cloud' || p.voice_engine === 'auto') ? p.voice_engine : 'local';
    const isCloud = voiceEngine === 'cloud';
    const isAuto = voiceEngine === 'auto';
    const usesCloud = isCloud || isAuto;
    const aiPolish = Boolean(p.voice_ai_polish);
    const aiStyle = p.voice_ai_style || 'auto';
    const transTarget = p.voice_translate_target || 'en';
    const lookupEnabled = Boolean(p.voice_lookup_enabled);
    const selRewrite = Boolean(p.voice_selection_rewrite);

    const textDraft = getAiDraft('text');
    const llmUrl = textDraft.url;
    const llmModel = textDraft.model;
    const aiIsLocal = isLocalApiUrl(llmUrl);
    const llmSavedReady = Boolean(v.has_llm_api_key) || isLocalApiUrl((p.voice_ai_base_url || '').trim());
    const aiReady = Boolean(v.has_llm_api_key) || Boolean(textDraft.key.trim()) || aiIsLocal;
    const activeLlmPreset = textDraft.customMode ? null : matchAiPreset(VOICE_LLM_PRESETS, llmUrl);
    const llmModels = (activeLlmPreset && activeLlmPreset.models) || [];
    const textDirty = isAiDraftDirty('text');

    const voiceDraft = getAiDraft('voice');
    const cloudUrl = voiceDraft.url;
    const cloudModel = voiceDraft.model;
    const cloudIsLocal = isLocalApiUrl(cloudUrl);
    const cloudReady = Boolean(v.has_cloud_api_key) || Boolean(voiceDraft.key.trim()) || cloudIsLocal;
    const activeCloudPreset = voiceDraft.customMode ? null : matchAiPreset(VOICE_CLOUD_PRESETS, cloudUrl);
    const cloudModels = (activeCloudPreset && activeCloudPreset.models) || [];
    const voiceDirty = isAiDraftDirty('voice');

    const hasUsageAny = Number(usageAll.total?.text_calls || 0) > 0 || Number(usageAll.total?.voice_cloud_calls || 0) > 0;
    const tokTotal = Math.max(Number(u.total_tokens || 0), 0);
    const promptPct = tokTotal > 0 ? Math.round((Number(u.prompt_tokens || 0) / tokTotal) * 100) : 0;
    const compPct = tokTotal > 0 ? Math.max(0, 100 - promptPct) : 0;

    const cloudCalls = Math.max(Number(u.voice_cloud_calls || 0), 0);
    const cloudAudioMs = Number(u.voice_cloud_audio_ms || 0);
    const cloudAvgMs = Number(u.voice_cloud_avg_ms || 0);

    const sceneParts = [];
    if (Number(u.translate_calls || 0) > 0) sceneParts.push(`翻译 ${u.translate_calls}`);
    if (Number(u.polish_calls || 0) > 0) sceneParts.push(`润色 ${u.polish_calls}`);
    if (Number(u.lookup_calls || 0) > 0) sceneParts.push(`划词 ${u.lookup_calls}`);
    if (Number(u.rewrite_calls || 0) > 0) sceneParts.push(`改写 ${u.rewrite_calls}`);

    const llmTest = state.voiceLlmTestState;
    const llmStatusCls = state.voiceLlmTesting
      ? ''
      : (llmTest ? (llmTest.ok ? 'ok' : 'err') : (textDirty ? 'warn' : ''));
    const llmStatusText = state.voiceLlmTesting
      ? '正在测试连接…'
      : (llmTest
          ? (llmTest.ok ? `连接正常${llmTest.latency_ms ? ` · ${llmTest.latency_ms} ms` : ''}${textDirty ? '（未保存）' : ''}` : llmTest.msg)
          : (textDirty ? '有未保存更改' : (aiIsLocal ? '本地免密钥' : (aiReady ? '已就绪' : '未配置'))));

    const cloudTest = state.voiceTestState;
    const cloudStatusCls = state.voiceTesting
      ? ''
      : (cloudTest ? (cloudTest.ok ? 'ok' : 'err') : (voiceDirty ? 'warn' : ''));
    const cloudStatusText = state.voiceTesting
      ? '正在测试连接…'
      : (cloudTest
          ? (cloudTest.ok ? `连接正常${cloudTest.latency_ms ? ` · ${cloudTest.latency_ms} ms` : ''}${voiceDirty ? '（未保存）' : ''}` : cloudTest.msg)
          : (voiceDirty ? '有未保存更改' : (cloudIsLocal ? '本地免密钥' : (cloudReady ? '已就绪' : '未配置'))));

    const checkSvg = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 13l4 4L19 7"/></svg>';
    const chevDownSvg = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>';
    const chevRightSvg = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>';
    const eyeSvg = '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12s3.8-7 10-7 10 7 10 7-3.8 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/></svg>';
    const eyeOffSvg = '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M17.9 17.9A10.7 10.7 0 0 1 12 19c-6.2 0-10-7-10-7a18.6 18.6 0 0 1 5.1-5.9M9.9 5.2A10.6 10.6 0 0 1 12 5c6.2 0 10 7 10 7a18.5 18.5 0 0 1-2.2 3.2M14.1 14.1a3 3 0 0 1-4.2-4.2M3 3l18 18"/></svg>';

    const customPromptSet = Boolean((p.voice_ai_custom_prompt || '').trim());

    const topBar = `
      <div class="ai-top-bar">
        <div class="segmented" data-seg-id="ai-subtab" role="tablist" aria-label="AI 类型">
          <button type="button" class="seg-btn ${sub === 'text' ? 'active' : ''}" role="tab" aria-selected="${sub === 'text' ? 'true' : 'false'}" data-ai-subtab="text">文字 AI</button>
          <button type="button" class="seg-btn ${sub === 'voice' ? 'active' : ''}" role="tab" aria-selected="${sub === 'voice' ? 'true' : 'false'}" data-ai-subtab="voice">语音 AI</button>
          <button type="button" class="seg-btn ${sub === 'recorder' ? 'active' : ''}" role="tab" aria-selected="${sub === 'recorder' ? 'true' : 'false'}" data-ai-subtab="recorder">录音笔</button>
        </div>
        ${sub === 'recorder' ? '' : `
        <div class="ai-top-bar-right">
          <div class="ai-range-tabs" role="radiogroup" aria-label="用量统计范围">
            <button type="button" class="ai-range-tab ${range === 'today' ? 'active' : ''}" data-ai-range="today">今日</button>
            <button type="button" class="ai-range-tab ${range === 'month' ? 'active' : ''}" data-ai-range="month">本月</button>
            <button type="button" class="ai-range-tab ${range === 'total' ? 'active' : ''}" data-ai-range="total">全部</button>
          </div>
          <span class="ai-top-sep" aria-hidden="true"></span>
          <button type="button" class="ai-reset-btn" id="btnResetAiUsage" ${hasUsageAny ? '' : 'disabled'}>清空</button>
        </div>
        `}
      </div>
    `;

    const textPane = `
      <div class="panel-subtab-pane" data-ai-pane="text">
        <div class="section-group">
          <div class="ai-metric-strip">
            <div class="ai-metric-main">
              <div class="ai-metric-primary">
                <span class="ai-usage-num">${u.estimated_calls > 0 && tokTotal > 0 ? '~' : ''}${formatAiUsageNumber(tokTotal)}</span>
                <span class="ai-usage-unit">Token</span>
              </div>
              <div class="ai-metric-inline">
                <span class="ai-usage-dot a"><i></i>输入 ${formatCompactTokens(u.prompt_tokens)}</span>
                <span class="ai-usage-dot b"><i></i>输出 ${formatCompactTokens(u.completion_tokens)}</span>
                <span>${u.text_calls || 0} 次</span>
                ${u.text_avg_ms ? `<span>均 ${u.text_avg_ms} ms</span>` : ''}
                ${sceneParts.length ? `<span class="ai-usage-scenes">${sceneParts.join(' · ')}</span>` : ''}
              </div>
            </div>
            ${tokTotal > 0 ? `
            <div class="ai-usage-bar" aria-hidden="true">
              ${promptPct > 0 ? `<span class="ai-usage-bar-a" style="width:${promptPct}%"></span>` : ''}
              ${compPct > 0 ? `<span class="ai-usage-bar-b" style="width:${compPct}%"></span>` : ''}
            </div>
            ` : ''}
          </div>
        </div>

        <div class="section-group">
          <div class="ai-config-card">
            <div class="ai-card-head">
              <div class="ai-card-head-left">
                <span class="ai-card-title">模型接口</span>
              </div>
              <span class="ai-conn-status ${llmStatusCls}" id="aiTextStatus" title="${escapeHtml(llmStatusText)}">${escapeHtml(llmStatusText)}</span>
            </div>

            <div class="ai-form">
              <div class="ai-form-grid">
                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">服务商</span>
                  </div>
                  <div class="ai-control-wrap" id="aiProviderDropWrap">
                    <button type="button" class="ai-select-btn" id="btnAiProviderDrop" aria-haspopup="listbox" aria-expanded="${state.aiProviderDropOpen ? 'true' : 'false'}">
                      <span class="ai-provider-val">
                        ${renderAiProviderIcon(activeLlmPreset)}
                        <span>${activeLlmPreset ? activeLlmPreset.label : '自定义'}</span>
                      </span>
                      ${chevDownSvg}
                    </button>
                    <div class="ai-dropdown ai-provider-menu ${state.aiProviderDropOpen ? 'open' : ''}" id="aiProviderMenu" role="listbox">
                      <div class="ai-provider-grid">
                        ${VOICE_LLM_PRESETS.map(pr => `
                          <button type="button" class="ai-dropdown-item ${activeLlmPreset && activeLlmPreset.id === pr.id ? 'selected' : ''}" data-voice-llm-preset="${pr.id}">
                            <span class="ai-provider-val">${renderAiProviderIcon(pr)}<span>${pr.label}</span></span>
                            ${activeLlmPreset && activeLlmPreset.id === pr.id ? checkSvg : ''}
                          </button>
                        `).join('')}
                      </div>
                      <div class="ai-provider-divider"></div>
                      <button type="button" class="ai-dropdown-item custom-entry ${!activeLlmPreset ? 'selected' : ''}" data-voice-llm-preset="custom">
                        <span class="ai-provider-val">${renderAiProviderIcon(null)}<span>自定义接口</span></span>
                        <span class="ai-dropdown-hint">${!activeLlmPreset ? checkSvg : 'OpenAI 兼容'}</span>
                      </button>
                    </div>
                  </div>
                </div>

                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">模型</span>
                  </div>
                  <div class="ai-control-wrap" id="aiModelDropWrap">
                    <input class="ai-input mono ${llmModels.length ? 'has-right-icon' : ''}" id="voiceAiModel" type="text" value="${escapeHtml(llmModel)}" placeholder="${activeLlmPreset ? escapeHtml(activeLlmPreset.model) : '如 gpt-4o-mini / qwen2.5:7b'}" spellcheck="false" />
                    ${llmModels.length ? `
                      <button type="button" class="ai-inline-btn" id="btnAiModelDrop" aria-label="选择推荐模型" aria-expanded="${state.aiModelDropOpen ? 'true' : 'false'}">${chevDownSvg}</button>
                      <div class="ai-dropdown ${state.aiModelDropOpen ? 'open' : ''}" id="aiModelMenu" role="listbox">
                        ${llmModels.map(m => `
                          <button type="button" class="ai-dropdown-item ${llmModel === m ? 'selected' : ''}" data-ai-model-pick="${escapeHtml(m)}">
                            <span>${escapeHtml(m)}</span>
                            ${llmModel === m ? checkSvg : ''}
                          </button>
                        `).join('')}
                      </div>
                    ` : ''}
                  </div>
                </div>

                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">API 地址</span>
                    <span class="ai-field-meta" id="aiUrlHint">${aiIsLocal ? '本地免密钥' : (!activeLlmPreset ? 'OpenAI 兼容' : '')}</span>
                  </div>
                  <input class="ai-input mono" id="voiceAiUrl" type="text" value="${escapeHtml(llmUrl)}" placeholder="${activeLlmPreset ? escapeHtml(activeLlmPreset.url) : 'https://your-api.example.com/v1'}" spellcheck="false" />
                </div>

                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">API Key</span>
                    <span class="ai-field-meta" id="aiTextKeyMeta">
                      ${v.has_llm_api_key
                        ? '<span class="ai-field-meta-ok">已加密保存</span><span class="ai-meta-sep" aria-hidden="true"></span><button type="button" class="ai-key-clear-link" id="btnClearVoiceAiKey">清除</button>'
                        : (aiIsLocal ? '本地无需密钥' : '仅本机加密')}
                    </span>
                  </div>
                  <div class="ai-control-wrap">
                    <input class="ai-input mono has-right-icon" id="voiceAiKey" type="${state.aiKeyVisible ? 'text' : 'password'}" value="${escapeHtml(textDraft.key)}" placeholder="${v.has_llm_api_key ? '留空保持已存密钥，或输入新密钥' : (aiIsLocal ? '可选' : 'sk-...')}" autocomplete="off" spellcheck="false" />
                    <button type="button" class="ai-inline-btn" id="btnToggleAiKeyVis" title="${state.aiKeyVisible ? '隐藏输入' : '显示输入'}" aria-label="切换密钥可见性">${state.aiKeyVisible ? eyeOffSvg : eyeSvg}</button>
                  </div>
                </div>
              </div>

              <div class="ai-config-footer">
                <button type="button" class="ai-prompt-pill" id="btnOpenAiPromptSheet">
                  <span>提示词与风格包</span>
                  <span class="ai-prompt-pill-meta">${(state.aiStyles && state.aiStyles.length > 0) ? `<span class="has-val">${state.aiStyles.length} 套</span>` : (customPromptSet ? '<span class="has-val">已设</span>' : '')}${chevRightSvg}</span>
                </button>
                <div class="ai-form-actions">
                  <button type="button" class="btn" id="btnTestVoiceAi" ${state.voiceLlmTesting ? 'disabled' : ''}>${state.voiceLlmTesting ? '测试中…' : '测试连接'}</button>
                  <button type="button" class="btn btn-primary" id="btnSaveVoiceAiKey">${textDirty ? '保存更改' : '保存配置'}</button>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div class="section-group">
          <div class="section-label">
            <span>功能设置</span>
            ${!llmSavedReady ? '<span class="ai-sec-hint">需先保存上方文字 AI 接口或本地 Ollama</span>' : ''}
          </div>
          <div class="card">
            <div class="setting-row" data-demo="voice_translate">
              <div class="row-title">边打边译与语音翻译</div>
              <div class="row-right" style="gap:10px">
                <span class="kbd-group" aria-hidden="true"><kbd>右 Alt</kbd><span class="kbd-plus">+</span><kbd>空格</kbd></span>
                <div class="dropdown-wrap" id="voiceTransDropWrap">
                  <button type="button" class="select-trigger" id="btnVoiceTransDrop" aria-haspopup="listbox" aria-expanded="${state.voiceTransOpen ? 'true' : 'false'}">
                    <span>${voiceTranslateLangName(transTarget)}</span>
                    ${chevDownSvg}
                  </button>
                  <div class="dropdown-menu ${state.voiceTransOpen ? 'open' : ''}" id="voiceTransMenu" role="listbox">
                    ${VOICE_TRANSLATE_LANGS.map(it => `
                      <button type="button" class="dropdown-item ${transTarget === it.key ? 'selected' : ''}" data-voice-trans="${it.key}">
                        <span>${it.name}</span>
                        ${transTarget === it.key ? checkSvg : ''}
                      </button>
                    `).join('')}
                  </div>
                </div>
              </div>
            </div>

            <div class="setting-row">
              <div class="row-title">
                <span>离线中英翻译</span>
                <span class="count-tag">${escapeHtml((state.translateModel && state.translateModel.name) || 'OPUS-MT zh-en')} · ${(state.translateModel && state.translateModel.size_mb) || 151} MB</span>
              </div>
              <div class="row-right">
                ${state.translateModel && state.translateModel.installed
                  ? '<span class="count-tag">已安装</span>'
                  : `<button type="button" class="btn" data-dl-translate-model="1" ${state.translateDownload ? 'disabled' : ''}>${escapeHtml(state.translateDownload || '下载离线包')}</button>`}
              </div>
            </div>

            <div class="setting-row" data-demo="voice_lookup">
              <div class="row-title">划词翻译</div>
              <div class="row-right" style="gap:10px">
                <span class="kbd-group" aria-hidden="true"><kbd>右 Alt</kbd><span class="kbd-plus">+</span><kbd>回车</kbd></span>
                <button class="switch ${lookupEnabled ? 'on' : ''}" data-toggle="voice_lookup_enabled" aria-label="划词翻译"></button>
              </div>
            </div>

            <div class="setting-row" data-demo="voice_ai_polish">
              <div class="row-title">口述润色</div>
              <div class="row-right" style="gap:10px">
                <div class="dropdown-wrap" id="voiceStyleDropWrap">
                  <button type="button" class="select-trigger" id="btnVoiceStyleDrop" aria-haspopup="listbox" aria-expanded="${state.voiceStyleOpen ? 'true' : 'false'}">
                    <span>${voiceAiStyleName(aiStyle)}</span>
                    ${chevDownSvg}
                  </button>
                  <div class="dropdown-menu ${state.voiceStyleOpen ? 'open' : ''}" id="voiceStyleMenu" role="listbox">
                    ${VOICE_AI_STYLES.map(it => `
                      <button type="button" class="dropdown-item ${aiStyle === it.key ? 'selected' : ''}" data-voice-style="${it.key}">
                        <span>${it.name}</span>
                        ${aiStyle === it.key ? checkSvg : ''}
                      </button>
                    `).join('')}
                  </div>
                </div>
                <button class="switch ${aiPolish ? 'on' : ''}" data-toggle="voice_ai_polish" aria-label="口述润色"></button>
              </div>
            </div>

            <div class="setting-row" data-demo="voice_selection_rewrite">
              <div class="row-title">选区语音改写</div>
              <div class="row-right">
                <button class="switch ${selRewrite ? 'on' : ''}" data-toggle="voice_selection_rewrite" aria-label="选区语音改写"></button>
              </div>
            </div>

            <div class="setting-row">
              <div class="row-title">选区文字 AI 指令条</div>
              <div class="row-right">
                <span class="kbd-group" aria-hidden="true"><kbd>Alt</kbd><span class="kbd-plus">+</span><kbd>Q</kbd></span>
              </div>
            </div>

            <div class="setting-row">
              <div class="row-title">实时双语字幕条</div>
              <div class="row-right">
                <button type="button" class="btn" id="btnToggleSubtitle">开启 / 关闭</button>
              </div>
            </div>
          </div>
        </div>
      </div>
    `;

    const voicePane = `
      <div class="panel-subtab-pane" data-ai-pane="voice">
        <div class="section-group">
          <div class="ai-metric-strip">
            <div class="ai-metric-main">
              <div class="ai-metric-primary">
                <span class="ai-usage-num">${formatAiUsageNumber(cloudCalls)}</span>
                <span class="ai-usage-unit">次 · ${formatDurationShort(cloudAudioMs)}</span>
              </div>
              <div class="ai-metric-inline">
                <span>${voiceEngineLabel(voiceEngine)}</span>
                ${cloudAvgMs ? `<span>均 ${cloudAvgMs} ms</span>` : ''}
              </div>
            </div>
          </div>
        </div>

        <div class="section-group">
          <div class="ai-config-card">
            <div class="ai-card-head">
              <div class="ai-card-head-left">
                <span class="ai-card-title">云端语音接口</span>
              </div>
              <span class="ai-conn-status ${cloudStatusCls}" id="aiVoiceStatus" title="${escapeHtml(cloudStatusText)}">${escapeHtml(cloudStatusText)}</span>
            </div>

            <div class="ai-form">
              <div class="ai-form-grid">
                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">服务商</span>
                  </div>
                  <div class="ai-control-wrap" id="aiProviderDropWrap">
                    <button type="button" class="ai-select-btn" id="btnAiProviderDrop" aria-haspopup="listbox" aria-expanded="${state.aiProviderDropOpen ? 'true' : 'false'}">
                      <span class="ai-provider-val">
                        ${renderAiProviderIcon(activeCloudPreset)}
                        <span>${activeCloudPreset ? activeCloudPreset.label : '自定义'}</span>
                      </span>
                      ${chevDownSvg}
                    </button>
                    <div class="ai-dropdown ai-provider-menu-single ${state.aiProviderDropOpen ? 'open' : ''}" id="aiProviderMenu" role="listbox">
                      <div class="ai-provider-list">
                        ${VOICE_CLOUD_PRESETS.map(pr => `
                          <button type="button" class="ai-dropdown-item ${activeCloudPreset && activeCloudPreset.id === pr.id ? 'selected' : ''}" data-voice-preset="${pr.id}">
                            <span class="ai-provider-val">${renderAiProviderIcon(pr)}<span>${pr.label}</span></span>
                            ${activeCloudPreset && activeCloudPreset.id === pr.id ? checkSvg : ''}
                          </button>
                        `).join('')}
                      </div>
                      <div class="ai-provider-divider"></div>
                      <button type="button" class="ai-dropdown-item custom-entry ${!activeCloudPreset ? 'selected' : ''}" data-voice-preset="custom">
                        <span class="ai-provider-val">${renderAiProviderIcon(null)}<span>自定义接口</span></span>
                        <span class="ai-dropdown-hint">${!activeCloudPreset ? checkSvg : 'Whisper 兼容'}</span>
                      </button>
                    </div>
                  </div>
                </div>

                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">模型</span>
                  </div>
                  <div class="ai-control-wrap" id="aiModelDropWrap">
                    <input class="ai-input mono ${cloudModels.length ? 'has-right-icon' : ''}" id="voiceCloudModel" type="text" value="${escapeHtml(cloudModel)}" placeholder="${activeCloudPreset ? escapeHtml(activeCloudPreset.model) : '如 whisper-1 / SenseVoiceSmall'}" spellcheck="false" />
                    ${cloudModels.length ? `
                      <button type="button" class="ai-inline-btn" id="btnAiModelDrop" aria-label="选择推荐模型" aria-expanded="${state.aiModelDropOpen ? 'true' : 'false'}">${chevDownSvg}</button>
                      <div class="ai-dropdown ${state.aiModelDropOpen ? 'open' : ''}" id="aiModelMenu" role="listbox">
                        ${cloudModels.map(m => `
                          <button type="button" class="ai-dropdown-item ${cloudModel === m ? 'selected' : ''}" data-ai-cloud-model-pick="${escapeHtml(m)}">
                            <span>${escapeHtml(m)}</span>
                            ${cloudModel === m ? checkSvg : ''}
                          </button>
                        `).join('')}
                      </div>
                    ` : ''}
                  </div>
                </div>

                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">API 地址</span>
                    <span class="ai-field-meta" id="aiCloudUrlHint">${cloudIsLocal ? '本地免密钥' : (!activeCloudPreset ? 'Whisper 兼容' : '')}</span>
                  </div>
                  <input class="ai-input mono" id="voiceCloudUrl" type="text" value="${escapeHtml(cloudUrl)}" placeholder="${activeCloudPreset ? escapeHtml(activeCloudPreset.url) : 'https://your-asr.example.com/v1'}" spellcheck="false" />
                </div>

                <div class="ai-field">
                  <div class="ai-field-head">
                    <span class="ai-field-label">API Key</span>
                    <span class="ai-field-meta" id="aiVoiceKeyMeta">
                      ${v.has_cloud_api_key
                        ? '<span class="ai-field-meta-ok">已加密保存</span><span class="ai-meta-sep" aria-hidden="true"></span><button type="button" class="ai-key-clear-link" id="btnClearVoiceKey">清除</button>'
                        : (cloudIsLocal ? '本地无需密钥' : '仅本机加密')}
                    </span>
                  </div>
                  <div class="ai-control-wrap">
                    <input class="ai-input mono has-right-icon" id="voiceCloudKey" type="${state.voiceKeyVisible ? 'text' : 'password'}" value="${escapeHtml(voiceDraft.key)}" placeholder="${v.has_cloud_api_key ? '留空保持已存密钥，或输入新密钥' : (cloudIsLocal ? '可选' : 'sk-...')}" autocomplete="off" spellcheck="false" />
                    <button type="button" class="ai-inline-btn" id="btnToggleVoiceKeyVis" title="${state.voiceKeyVisible ? '隐藏输入' : '显示输入'}" aria-label="切换密钥可见性">${state.voiceKeyVisible ? eyeOffSvg : eyeSvg}</button>
                  </div>
                </div>
              </div>

              <div class="ai-config-footer">
                <span></span>
                <div class="ai-form-actions">
                  <button type="button" class="btn" id="btnTestVoiceCloud" ${state.voiceTesting ? 'disabled' : ''}>${state.voiceTesting ? '测试中…' : '测试连接'}</button>
                  <button type="button" class="btn btn-primary" id="btnSaveVoiceKey">${voiceDirty ? '保存更改' : '保存配置'}</button>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div class="section-group">
          <div class="section-label">
            <span>功能设置</span>
            ${!llmSavedReady ? '<span class="ai-sec-hint">本地语音仅转写，润色、改写与翻译需配置文字 AI <button type="button" class="ai-sec-link" id="btnGotoTextAiCfg">去配置</button></span>' : ''}
          </div>
          <div class="card">
            <div class="setting-row">
              <div class="row-title">识别方式</div>
              <div class="row-right">
                <div class="segmented" data-seg-id="ai-voice-engine-seg" role="radiogroup" aria-label="语音识别方式">
                  <button type="button" class="seg-btn ${isAuto ? 'active' : ''}" data-voice-engine="auto">智能</button>
                  <button type="button" class="seg-btn ${voiceEngine === 'local' ? 'active' : ''}" data-voice-engine="local">本地</button>
                  <button type="button" class="seg-btn ${isCloud ? 'active' : ''}" data-voice-engine="cloud">云端</button>
                </div>
              </div>
            </div>

            ${usesCloud ? `
            <div class="setting-row">
              <div class="row-title">异常时切回本地</div>
              <div class="row-right">
                <button class="switch ${p.voice_cloud_fallback_local !== false ? 'on' : ''}" data-toggle="voice_cloud_fallback_local" aria-label="异常时切回本地"></button>
              </div>
            </div>
            ` : ''}

            <div class="setting-row" data-demo="voice_ai_polish">
              <div class="row-title">口述润色</div>
              <div class="row-right" style="gap:10px">
                <div class="dropdown-wrap" id="voiceStyleDropWrap">
                  <button type="button" class="select-trigger" id="btnVoiceStyleDrop" aria-haspopup="listbox" aria-expanded="${state.voiceStyleOpen ? 'true' : 'false'}">
                    <span>${voiceAiStyleName(aiStyle)}</span>
                    ${chevDownSvg}
                  </button>
                  <div class="dropdown-menu ${state.voiceStyleOpen ? 'open' : ''}" id="voiceStyleMenu" role="listbox">
                    ${VOICE_AI_STYLES.map(it => `
                      <button type="button" class="dropdown-item ${aiStyle === it.key ? 'selected' : ''}" data-voice-style="${it.key}">
                        <span>${it.name}</span>
                        ${aiStyle === it.key ? checkSvg : ''}
                      </button>
                    `).join('')}
                  </div>
                </div>
                <button class="switch ${aiPolish ? 'on' : ''}" data-toggle="voice_ai_polish" aria-label="口述润色"></button>
              </div>
            </div>

            <div class="setting-row" data-demo="voice_selection_rewrite">
              <div class="row-title">选区语音改写</div>
              <div class="row-right">
                <button class="switch ${selRewrite ? 'on' : ''}" data-toggle="voice_selection_rewrite" aria-label="选区语音改写"></button>
              </div>
            </div>

            <div class="setting-row" data-demo="voice_translate">
              <div class="row-title">语音翻译</div>
              <div class="row-right" style="gap:10px">
                <span class="kbd-group" aria-hidden="true"><kbd>右 Alt</kbd><span class="kbd-plus">+</span><kbd>空格</kbd></span>
                <div class="dropdown-wrap" id="voiceTransDropWrap">
                  <button type="button" class="select-trigger" id="btnVoiceTransDrop" aria-haspopup="listbox" aria-expanded="${state.voiceTransOpen ? 'true' : 'false'}">
                    <span>${voiceTranslateLangName(transTarget)}</span>
                    ${chevDownSvg}
                  </button>
                  <div class="dropdown-menu ${state.voiceTransOpen ? 'open' : ''}" id="voiceTransMenu" role="listbox">
                    ${VOICE_TRANSLATE_LANGS.map(it => `
                      <button type="button" class="dropdown-item ${transTarget === it.key ? 'selected' : ''}" data-voice-trans="${it.key}">
                        <span>${it.name}</span>
                        ${transTarget === it.key ? checkSvg : ''}
                      </button>
                    `).join('')}
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    `;

    return `
      ${topBar}
      ${sub === 'recorder' ? renderRecorderPane() : (sub === 'voice' ? voicePane : textPane)}
    `;
  }

  let _voiceHeroTimer = null;
  let _voiceHeroCycle = 0;
  function stopVoiceAuroraPreview() {
    if (_voiceHeroTimer) {
      clearTimeout(_voiceHeroTimer);
      _voiceHeroTimer = null;
    }
  }
  function startVoiceAuroraPreview() {
    stopVoiceAuroraPreview();
    if (state.tab !== 'voice') return;
    // 首次进入语音页时自动静默获取默认麦克风名称，无需点开下拉框即可展示真实设备名
    if (!state._voiceMicsLoaded) {
      state._voiceMicsLoaded = true;
      rpc('voice_list_mics', {}).then(res => {
        if (res && res.ok && res.data && Array.isArray(res.data.devices)) {
          state.voiceMics = res.data.devices;
          if (state.tab === 'voice' && !state.voiceMicOpen) {
            const nameEl = $('.voice-mic-name');
            const p = state.data.prefs || {};
            const micId = p.voice_mic_id || 'default';
            const def = state.voiceMics.find(m => m.is_default) || state.voiceMics[0];
            if (nameEl && micId === 'default' && def) {
              nameEl.textContent = `系统默认（${def.name}）`;
            }
          }
        }
      });
    }
    const pill = $('#voiceHeroPill');
    const bubble = $('#voiceHeroBubble');
    const bubbleText = $('#voiceHeroBubbleText');
    const caret = $('#voiceHeroCaret');
    if (!pill) return;
    const p = state.data.prefs || {};
    const enabled = Boolean(p.voice_enabled);
    if (!enabled) {
      pill.dataset.stage = 'idle';
      if (bubble) bubble.classList.remove('is-visible');
      return;
    }
    const reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (reduced) {
      pill.dataset.stage = p.voice_trigger_mode === 'toggle' ? 'dictate' : 'hold';
      return;
    }
    const punct = p.voice_punctuate !== false;
    const livePreview = Boolean(p.voice_live_preview);
    const triggerMode = p.voice_trigger_mode || 'smart';
    const listenStage = triggerMode === 'toggle'
      ? 'dictate'
      : (triggerMode === 'hold' ? 'hold' : (_voiceHeroCycle % 2 === 0 ? 'hold' : 'dictate'));
    const doneText = punct ? '今天天气真不错，适合出门。' : '今天天气真不错 适合出门';
    const steps = [
      { stage: 'idle', bubble: '', caret: false, done: false, ms: 960 },
      { stage: 'hover', bubble: '', caret: false, done: false, ms: 560 },
      { stage: listenStage, bubble: livePreview ? '今天天气' : '', caret: true, done: false, ms: 820 },
      { stage: listenStage, bubble: livePreview ? '今天天气真不错' : '', caret: true, done: false, ms: 980 },
      { stage: listenStage, bubble: livePreview ? '今天天气真不错 适合出门' : '', caret: true, done: false, ms: 820 },
      { stage: 'think', bubble: livePreview ? '今天天气真不错 适合出门' : '', caret: false, done: false, ms: 920 },
      { stage: 'done', bubble: doneText, caret: false, done: true, ms: 1450 }
    ];
    let idx = 2; // 初次进入即呈现活态收音，随后完整顺滑演进并首尾循环
    const tick = () => {
      if (state.tab !== 'voice' || !pill.isConnected) {
        stopVoiceAuroraPreview();
        return;
      }
      const cur = steps[idx];
      pill.dataset.stage = cur.stage;
      if (bubble && bubbleText && caret) {
        if (cur.bubble) {
          bubbleText.textContent = cur.bubble;
          caret.style.display = cur.caret ? '' : 'none';
          bubble.classList.toggle('is-done', Boolean(cur.done));
          bubble.classList.add('is-visible');
        } else {
          bubble.classList.remove('is-visible', 'is-done');
        }
      }
      idx = (idx + 1) % steps.length;
      if (idx === 0) _voiceHeroCycle++;
      _voiceHeroTimer = setTimeout(tick, cur.ms);
    };
    tick();
  }

