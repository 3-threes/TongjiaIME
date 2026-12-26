  /* ==================== 事件绑定 ==================== */
  function bindContentEvents() {
    const root = $('#pageContent');

    // 通用布尔开关
    root.querySelectorAll('[data-toggle]').forEach(el => {
      el.onclick = () => {
        const key = el.dataset.toggle;
        const turningOn = !state.data.prefs[key];
        const turningOnVoice = key === 'voice_enabled' && turningOn;
        const turningOnLlmFeat = turningOn && ['voice_ai_polish', 'voice_lookup_enabled', 'voice_selection_rewrite'].includes(key);
        savePrefs(p => {
          p[key] = !p[key];
          if (key === 'voice_floating_bar') {
            p.voice_bar_mode = p[key] ? 'always' : 'off';
          }
        });
        if (turningOnLlmFeat) {
          const v = state.data.voice || {};
          const p = state.data.prefs || {};
          const llmIsLocal = isLocalApiUrl(p.voice_ai_base_url || '');
          const llmSavedReady = Boolean(v.has_llm_api_key) || llmIsLocal;
          if (!llmSavedReady) {
            showToast(state.aiSubTab === 'voice'
              ? '已开启，请先在「文字 AI」配置模型与密钥后生效'
              : '已开启，填入 API Key 并保存配置后生效');
          } else if (isAiDraftDirty('text')) {
            showToast('已开启，文字 AI 接口有未保存更改');
          }
        }
        if (turningOnVoice) {
          const v = state.data.voice || {};
          const p = state.data.prefs || {};
          const cloudIsLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((p.voice_cloud_base_url || '').trim());
          const cloudReady = Boolean(v.has_cloud_api_key) || cloudIsLocal;
          if (v.model_installed === false && !cloudReady) {
            state.activeModal = 'voice_models';
            renderSheetModal();
          }
        }
      };
    });

    // 模糊音单项开关
    root.querySelectorAll('[data-fuzzy]').forEach(el => {
      el.onclick = () => {
        const key = el.dataset.fuzzy;
        savePrefs(p => { p.fuzzy[key] = !p.fuzzy[key]; });
      };
    });

    const resetPersonal = $('#btnResetPersonalRanker');
    if (resetPersonal) {
      const label = $('#localLearningStatus');
      const updateStatus = res => {
        if (!label || !res.ok || !res.data || !state.data.prefs.enable_local_learning) return;
        const s = res.data;
        label.style.display = '';
        if (!s.available) {
          label.className = 'count-tag';
          label.textContent = '初始化中';
          label.removeAttribute('title');
          return;
        }
        const total = Number(s.total || 0);
        const isActive = Boolean(s.active);
        const isShadow = Boolean(s.shadow);
        label.className = `count-tag ${isActive ? 'accent' : ''}`;
        label.textContent = isActive
          ? '已生效'
          : isShadow
            ? '验证中'
            : `${total} / 500`;
        const lines = [
          `本机记录：${total} 条`,
          `状态：${isShadow ? '验证新模型' : isActive ? '个人模型已生效' : total < 500 ? '满 500 条后尝试训练' : '等待闲时训练'}`,
        ];
        const r = s.last_report;
        if (r && r.n) {
          const pct = value => (100 * value).toFixed(1) + '%';
          lines.push(`最近回放：${r.n} 条，首选 ${pct(r.current_top1)} → ${pct(r.candidate_top1)}`);
          lines.push(`NDCG@5：${r.current_ndcg5.toFixed(4)} → ${r.candidate_ndcg5.toFixed(4)}`);
          lines.push(`排序 P95：${r.candidate_p95_us} 微秒`);
        }
        label.title = lines.join('\n');
      };
      if (state.data.prefs.enable_local_learning) {
        const refresh = async () => {
          if (!label || !label.isConnected) return;
          updateStatus(await rpc('local_learning_status'));
          if (label.isConnected) setTimeout(refresh, 5000);
        };
        setTimeout(refresh, 600);
      }
      resetPersonal.onclick = () => openConfirm('重置本地个性化重排', '将删除本机个人重排模型与选词特征记录，保留个人词库和置顶词。', '重置', async () => {
        const res = await rpc('reset_personal_reranker');
        updateStatus(res);
        showToast(res.ok ? '已重置本地个性化重排' : res.error || '重置失败');
      });
    }

    // 重置智能调频参数
    const btnResetAutoAdapt = $('#btnResetAutoAdapt');
    if (btnResetAutoAdapt) {
      btnResetAutoAdapt.onclick = () => {
        openConfirm('重置智能调频', '确认清空已记录的跳过降权、新词补偿与纠错风格参数吗？', '确认重置', async () => {
          const res = await rpc('reset_auto_adapt');
          if (res.ok) {
            showToast('已重置智能调频');
          } else {
            showToast(res.error || '重置失败');
          }
        });
      };
    }

    // 全部关闭模糊音
    const btnClearFuzzy = $('#btnClearFuzzy');
    if (btnClearFuzzy) {
      btnClearFuzzy.onclick = () => {
        savePrefs(p => {
          for (const it of FUZZY_ITEMS) p.fuzzy[it.key] = false;
        }, '已关闭全部模糊音');
      };
    }

    // 拼音 / 双拼与音形 / 五笔 / 仓颉（统一单选行 + 同款下拉框）
    const syncSchemeMenus = () => {
      root.querySelectorAll('[data-scheme-menu]').forEach(m => {
        m.classList.toggle('open', state.dropdownOpen === m.dataset.schemeMenu);
      });
    };

    const rowFull = $('#rowFullPinyin');
    if (rowFull) {
      rowFull.onclick = () => {
        state.dropdownOpen = null;
        if (state.data.prefs.shuangpin !== 'full') {
          savePrefs(p => { p.shuangpin = 'full'; }, '已切换为拼音输入');
        } else {
          syncSchemeMenus();
        }
      };
    }

    const rowSp = $('#rowShuangpin');
    if (rowSp) {
      rowSp.onclick = (e) => {
        if (e.target.closest('[data-scheme-drop]')) return;
        state.dropdownOpen = null;
        const cur = state.data.prefs.shuangpin;
        if (cur === 'full' || isWubiScheme(cur) || isCangjieScheme(cur)) {
          const target = state.lastShuangpin || 'xiaohe';
          savePrefs(p => { p.shuangpin = target; }, `已切换为${shuangpinName(target)}`);
        } else {
          syncSchemeMenus();
        }
      };
    }

    const rowWb = $('#rowWubi');
    if (rowWb) {
      rowWb.onclick = (e) => {
        if (e.target.closest('[data-scheme-drop]')) return;
        state.dropdownOpen = null;
        if (!isWubiScheme(state.data.prefs.shuangpin)) {
          const target = state.lastWubi || 'wubi86';
          savePrefs(p => { p.shuangpin = target; }, `已切换为${wubiSchemeName(target)}`);
        } else {
          syncSchemeMenus();
        }
      };
    }

    const rowCj = $('#rowCangjie');
    if (rowCj) {
      rowCj.onclick = (e) => {
        if (e.target.closest('[data-scheme-drop]')) return;
        state.dropdownOpen = null;
        if (!isCangjieScheme(state.data.prefs.shuangpin)) {
          const target = state.lastCangjie || 'cangjie5';
          savePrefs(p => { p.shuangpin = target; }, `已切换为${cangjieSchemeName(target)}`);
        } else {
          syncSchemeMenus();
        }
      };
    }

    root.querySelectorAll('[data-scheme-trigger]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const kind = btn.dataset.schemeTrigger;
        state.dropdownOpen = state.dropdownOpen === kind ? null : kind;
        syncSchemeMenus();
      };
    });

    root.querySelectorAll('[data-sp]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const key = btn.dataset.sp;
        state.lastShuangpin = key;
        state.dropdownOpen = null;
        savePrefs(p => { p.shuangpin = key; }, `已切换为${shuangpinName(key)}`);
      };
    });

    root.querySelectorAll('[data-wb]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const key = btn.dataset.wb;
        state.lastWubi = key;
        state.dropdownOpen = null;
        savePrefs(p => { p.shuangpin = key; }, `已切换为${wubiSchemeName(key)}`);
      };
    });

    root.querySelectorAll('[data-cj]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const key = btn.dataset.cj;
        state.lastCangjie = key;
        state.dropdownOpen = null;
        savePrefs(p => { p.shuangpin = key; }, `已切换为${cangjieSchemeName(key)}`);
      };
    });

    // 智能拼写纠错三档分段器（关闭 / 标准 / 强力）
    root.querySelectorAll('[data-typo-level]').forEach(btn => {
      btn.onclick = () => {
        const level = btn.dataset.typoLevel;
        if (state.data.prefs.typo_level !== level) {
          const labels = { off: '已关闭智能纠错', standard: '智能纠错已设为标准', strong: '智能纠错已设为强力' };
          savePrefs(p => { p.typo_level = level; }, labels[level] || '');
        }
      };
    });

    // 免切换延迟转换触发键选择
    root.querySelectorAll('[data-deferred-trigger]').forEach(btn => {
      btn.onclick = () => {
        const trig = btn.dataset.deferredTrigger;
        if (state.data.prefs.deferred_trigger_key !== trig) {
          const conflictHint = trig === 'right_alt' && Boolean(state.data.prefs.voice_enabled)
            ? '触发键已设为 右 Alt（与语音输入冲突，可随时改用 Shift + 空格）'
            : `触发键已设为 ${trig === 'right_alt' ? '右 Alt' : 'Shift + 空格'}`;
          savePrefs(p => { p.deferred_trigger_key = trig; }, conflictHint);
        }
      };
    });

    // 一键修复右 Alt 按键冲突（将免切换延迟转换改回 Shift + 空格）
    root.querySelectorAll('[data-fix-voice-conflict]').forEach(btn => {
      btn.onclick = async () => {
        const res = await rpc('voice_fix_conflict', {});
        if (res && res.ok && res.data) {
          if (res.data.prefs) state.data.prefs = res.data.prefs;
          if (res.data.voice) state.data.voice = res.data.voice;
          showToast('已改用 Shift + 空格');
          render();
        } else {
          showToast((res && res.error) || '修复失败');
        }
      };
    });

    // 麦克风下拉 & 实时测麦电平
    const btnVoiceMic = $('#btnVoiceMicDrop');
    if (btnVoiceMic) {
      btnVoiceMic.onclick = async (e) => {
        e.stopPropagation();
        if (!state.voiceMicOpen) {
          const res = await rpc('voice_list_mics', {});
          if (res && res.ok && res.data && Array.isArray(res.data.devices)) {
            state.voiceMics = res.data.devices;
          }
        }
        state.voiceMicOpen = !state.voiceMicOpen;
        render();
      };
    }
    root.querySelectorAll('[data-voice-mic]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const id = btn.dataset.voiceMic || 'default';
        state.voiceMicOpen = false;
        savePrefs(p => { p.voice_mic_id = id; }, id === 'default' ? '麦克风已设为跟随系统默认' : '已切换语音输入麦克风');
        if (state.voiceMicTesting) {
          rpc('voice_mic_test_start', { device_id: id });
        }
      };
    });
    const btnMicTest = $('#btnVoiceMicTest');
    if (btnMicTest) {
      btnMicTest.onclick = async () => {
        if (state.voiceMicTesting) {
          state.voiceMicTesting = false;
          state._voiceVolSmooth = 0;
          clearInterval(state._voiceMicTimer);
          state._voiceMicTimer = null;
          await rpc('voice_mic_test_stop', {});
          render();
        } else {
          const devId = (state.data.prefs && state.data.prefs.voice_mic_id) || 'default';
          await rpc('voice_mic_test_start', { device_id: devId });
          state.voiceMicTesting = true;
          state._voiceVolSmooth = 0;
          render();
          clearInterval(state._voiceMicTimer);
          state._voiceMicTimer = setInterval(async () => {
            if (!state.voiceMicTesting || state.tab !== 'voice') {
              clearInterval(state._voiceMicTimer);
              state._voiceMicTimer = null;
              state.voiceMicTesting = false;
              state._voiceVolSmooth = 0;
              rpc('voice_mic_test_stop', {});
              return;
            }
            const r = await rpc('voice_mic_test_poll', {});
            if (!r || !r.ok || !r.data) return;
            const rawLvl = Math.min(1, Math.max(0, (r.data.level || 0) / 1000));
            const prev = state._voiceVolSmooth || 0;
            const smooth = rawLvl > prev ? (prev + (rawLvl - prev) * 0.65) : (prev + (rawLvl - prev) * 0.28);
            state._voiceVolSmooth = smooth;
            const barsEl = $('#voiceVolBars');
            const readoutEl = $('#voiceVolReadout');
            if (barsEl) {
              const items = barsEl.querySelectorAll('i');
              const litCount = smooth < 0.02 ? 0 : Math.min(items.length, Math.max(1, Math.round(smooth * items.length)));
              items.forEach((el, i) => {
                const lit = i < litCount;
                el.classList.toggle('is-lit', lit);
                el.classList.toggle('is-mid', lit && i >= 6 && i < 15);
                el.classList.toggle('is-peak', lit && i >= 15);
              });
            }
            if (readoutEl) {
              const pct = Math.min(100, Math.round(smooth * 100));
              let label = `请说话 · ${pct}%`;
              let cls = 'voice-vol-readout';
              if (pct >= 86) {
                label = `音量偏大 · ${pct}%`;
                cls = 'voice-vol-readout is-high';
              } else if (pct >= 28) {
                label = `收音正常 · ${pct}%`;
                cls = 'voice-vol-readout is-ok';
              } else if (pct >= 6) {
                label = `音量偏小 · ${pct}%`;
                cls = 'voice-vol-readout is-low';
              }
              readoutEl.textContent = label;
              readoutEl.className = cls;
            }
          }, 65);
        }
      };
    }

    // 快捷短语直达设置页「输入板 → 常用语」
    const btnVoiceSnippets = $('#btnVoiceOpenSnippets');
    if (btnVoiceSnippets) {
      btnVoiceSnippets.onclick = () => {
        state.tab = 'snippets';
        state.snippetsSubtab = 'snippets';
        render();
      };
    }

    // AI 可选折叠区展开/收起
    const btnToggleAiSec = $('#btnToggleVoiceAiSection');
    if (btnToggleAiSec) {
      btnToggleAiSec.onclick = () => {
        const cur = state.voiceAiSectionOpen !== undefined ? state.voiceAiSectionOpen : Boolean(state.data.prefs.voice_ai_polish);
        state.voiceAiSectionOpen = !cur;
        render();
      };
    }

    // 语音触发方式切换（智能 / 按住 / 点按）
    root.querySelectorAll('[data-voice-trigger]').forEach(btn => {
      btn.onclick = () => {
        const m = btn.dataset.voiceTrigger;
        if (state.data.prefs.voice_trigger_mode !== m) {
          const names = { smart: '智能', hold: '按住', toggle: '点按' };
          savePrefs(p => { p.voice_trigger_mode = m; }, `触发方式已设为${names[m] || m}`);
        }
      };
    });

    // 语音识别方式切换（智能 / 本地 / 云端）
    root.querySelectorAll('[data-voice-engine]').forEach(btn => {
      btn.onclick = () => {
        const eng = btn.dataset.voiceEngine;
        if (state.data.prefs.voice_engine !== eng) {
          state.voiceTestState = null;
          const labels = { auto: '智能调度', local: '本地离线', cloud: '云端 API' };
          savePrefs(p => { p.voice_engine = eng; }, `识别方式已设为${labels[eng] || eng}`);
        }
      };
    });

    // 语音识别语言自定义下拉
    const btnVoiceLang = $('#btnVoiceLangDrop');
    if (btnVoiceLang) {
      btnVoiceLang.onclick = (e) => {
        e.stopPropagation();
        state.voiceLangOpen = !state.voiceLangOpen;
        render();
      };
    }
    root.querySelectorAll('[data-voice-lang]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const val = btn.dataset.voiceLang;
        state.voiceLangOpen = false;
        savePrefs(p => { p.voice_language = val; }, `识别语言已设为${voiceLangName(val)}`);
      };
    });

    // 云端语音服务商预设与自定义切换（实时草稿无损保留）
    const updateVoiceDirtyUi = () => {
      const dirty = isAiDraftDirty('voice');
      const saveBtn = $('#btnSaveVoiceKey');
      if (saveBtn) saveBtn.textContent = dirty ? '保存更改' : '保存配置';
      const d = getAiDraft('voice');
      const isLoc = isLocalApiUrl(d.url);
      const hintEl = $('#aiCloudUrlHint');
      if (hintEl) hintEl.textContent = isLoc ? '本地免密钥' : (d.customMode ? 'Whisper 兼容' : '');
      const hasSaved = Boolean((state.data.voice || {}).has_cloud_api_key);
      const keyMeta = $('#aiVoiceKeyMeta');
      if (keyMeta && !hasSaved) keyMeta.textContent = isLoc ? '本地无需密钥' : '仅本机加密';
      const keyEl = $('#voiceCloudKey');
      if (keyEl && !hasSaved) keyEl.placeholder = isLoc ? '可选' : 'sk-...';
      if (!state.voiceTesting && !state.voiceTestState) {
        const st = $('#aiVoiceStatus');
        if (st) {
          if (dirty) {
            st.className = 'ai-conn-status warn';
            st.textContent = '有未保存更改';
          } else {
            st.className = 'ai-conn-status';
            st.textContent = isLoc ? '本地免密钥' : ((hasSaved || d.key.trim()) ? '已就绪' : '未配置');
          }
        }
      }
    };

    root.querySelectorAll('[data-voice-preset]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        demoCtrl.hideImmediate();
        state.aiProviderDropOpen = false;
        state.aiModelDropOpen = false;
        const id = btn.dataset.voicePreset;
        const d = getAiDraft('voice');
        state.voiceTestState = null;
        if (id === 'custom') {
          if (!d.customMode) {
            const matched = matchAiPreset(VOICE_CLOUD_PRESETS, d.url);
            d.customMode = true;
            if (matched) {
              d.url = state.aiCustomMemory.voice.url || '';
              d.model = state.aiCustomMemory.voice.model || '';
            }
          }
          render();
          const u = $('#voiceCloudUrl');
          if (u) { u.focus(); u.select(); }
          return;
        }
        const pr = VOICE_CLOUD_PRESETS.find(x => x.id === id);
        if (!pr) return;
        if (d.customMode && d.url.trim() && !matchAiPreset(VOICE_CLOUD_PRESETS, d.url)) {
          state.aiCustomMemory.voice = { url: d.url.trim(), model: d.model.trim() };
        }
        d.customMode = false;
        d.url = pr.url;
        d.model = pr.model;
        render();
        showToast(`已填入 ${pr.label} 预设，请确认密钥后保存`);
      };
    });
    root.querySelectorAll('[data-ai-cloud-model-pick]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const m = btn.dataset.aiCloudModelPick || '';
        state.aiModelDropOpen = false;
        if (m) {
          const d = getAiDraft('voice');
          d.model = m;
          state.voiceTestState = null;
          render();
        }
      };
    });
    const btnToggleVoiceKeyVis = $('#btnToggleVoiceKeyVis');
    if (btnToggleVoiceKeyVis) {
      btnToggleVoiceKeyVis.onclick = () => {
        state.voiceKeyVisible = !state.voiceKeyVisible;
        const el = $('#voiceCloudKey');
        if (el) el.type = state.voiceKeyVisible ? 'text' : 'password';
        btnToggleVoiceKeyVis.title = state.voiceKeyVisible ? '隐藏输入' : '显示输入';
        btnToggleVoiceKeyVis.innerHTML = state.voiceKeyVisible
          ? '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M17.9 17.9A10.7 10.7 0 0 1 12 19c-6.2 0-10-7-10-7a18.6 18.6 0 0 1 5.1-5.9M9.9 5.2A10.6 10.6 0 0 1 12 5c6.2 0 10 7 10 7a18.5 18.5 0 0 1-2.2 3.2M14.1 14.1a3 3 0 0 1-4.2-4.2M3 3l18 18"/></svg>'
          : '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12s3.8-7 10-7 10 7 10 7-3.8 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/></svg>';
      };
    }

    const urlInput = $('#voiceCloudUrl');
    const modelInput = $('#voiceCloudModel');
    const keyCloudInput = $('#voiceCloudKey');
    if (urlInput) {
      urlInput.oninput = () => {
        const d = getAiDraft('voice');
        d.url = urlInput.value;
        const matched = matchAiPreset(VOICE_CLOUD_PRESETS, d.url);
        d.customMode = !matched;
        if (d.customMode && d.url.trim()) state.aiCustomMemory.voice.url = d.url.trim();
        state.voiceTestState = null;
        updateVoiceDirtyUi();
      };
      urlInput.onblur = () => {
        const d = getAiDraft('voice');
        d.url = urlInput.value.trim();
        const wasCustom = d.customMode;
        const nowCustom = !matchAiPreset(VOICE_CLOUD_PRESETS, d.url);
        d.customMode = nowCustom;
        if (wasCustom !== nowCustom) render();
      };
    }
    if (modelInput) {
      modelInput.oninput = () => {
        const d = getAiDraft('voice');
        d.model = modelInput.value;
        if (d.customMode && d.model.trim()) state.aiCustomMemory.voice.model = d.model.trim();
        state.voiceTestState = null;
        updateVoiceDirtyUi();
      };
    }
    if (keyCloudInput) {
      keyCloudInput.oninput = () => {
        const d = getAiDraft('voice');
        d.key = keyCloudInput.value;
        state.voiceTestState = null;
        updateVoiceDirtyUi();
      };
    }

    // 保存 / 清除云端 API Key（DPAPI 加密，不入 prefs.ini）
    const btnSaveKey = $('#btnSaveVoiceKey');
    if (btnSaveKey) {
      btnSaveKey.onclick = async () => {
        const d = getAiDraft('voice');
        const u = d.url.trim();
        const m = d.model.trim();
        const val = d.key.trim();
        if (!u || !/^https?:\/\/\S+/i.test(u)) {
          showToast('请填写以 http:// 或 https:// 开头的 API 地址');
          const el = $('#voiceCloudUrl');
          if (el) el.focus();
          return;
        }
        if (!m) {
          showToast('请填写模型名称');
          const el = $('#voiceCloudModel');
          if (el) el.focus();
          return;
        }
        if (d.customMode) {
          state.aiCustomMemory.voice = { url: u, model: m };
        }
        const prefsOk = await savePrefs(p => {
          p.voice_cloud_base_url = u;
          p.voice_cloud_model = m;
        }, '');
        if (!prefsOk) return;
        d.url = u;
        d.model = m;
        d.syncedUrl = u;
        d.syncedModel = m;
        if (val) {
          const res = await rpc('voice_save_api_key', { api_key: val });
          if (res && res.ok) {
            state.data.voice = res.data;
            d.key = '';
            state.voiceTestState = null;
            showToast('语音 AI 配置与密钥已保存');
            render();
          } else {
            const errMsg = (res && res.error) || '密钥保存失败';
            state.voiceTestState = { ok: false, msg: `地址已保存，密钥未写入：${errMsg}` };
            showToast(`地址已保存，但密钥保存失败：${errMsg}`);
            render();
          }
        } else {
          state.voiceTestState = null;
          showToast('语音 AI 配置已保存');
          render();
        }
      };
    }
    const btnClearKey = $('#btnClearVoiceKey');
    if (btnClearKey) {
      btnClearKey.onclick = () => {
        openConfirm('清除云端语音密钥', '将删除本机加密保存的语音 API Key，使用云端识别前需重新填写。', '清除密钥', async () => {
          const res = await rpc('voice_save_api_key', { api_key: '' });
          if (res && res.ok) {
            state.data.voice = res.data;
            const d = getAiDraft('voice');
            d.key = '';
            state.voiceTestState = null;
            showToast('已清除云端语音 API Key');
            render();
          }
        });
      };
    }

    // 测试云端语音连接（使用当前草稿，测试期间与返回后完整保留用户输入）
    const btnTestCloud = $('#btnTestVoiceCloud');
    if (btnTestCloud) {
      btnTestCloud.onclick = async () => {
        const d = getAiDraft('voice');
        const u = d.url.trim();
        const m = d.model.trim();
        const k = d.key.trim();
        if (!u || !/^https?:\/\/\S+/i.test(u)) {
          showToast('请先填写有效的 API 地址');
          const el = $('#voiceCloudUrl');
          if (el) el.focus();
          return;
        }
        if (!m) {
          showToast('请先填写模型名称');
          const el = $('#voiceCloudModel');
          if (el) el.focus();
          return;
        }
        state.voiceTesting = true;
        state.voiceTestState = null;
        render();
        const res = await rpc('voice_test_cloud', {
          base_url: u,
          model: m,
          language: state.data.prefs.voice_language || 'auto',
          api_key: k
        });
        state.voiceTesting = false;
        if (res && res.ok) {
          state.voiceTestState = {
            ok: true,
            msg: (res.data && res.data.message) || '连接成功',
            latency_ms: res.data && res.data.latency_ms
          };
        } else {
          state.voiceTestState = { ok: false, msg: (res && res.error) || '连接失败' };
        }
        render();
      };
    }

    const openVoiceModelBtn = $('#btnOpenVoiceModelModal');
    if (openVoiceModelBtn) {
      openVoiceModelBtn.onclick = () => {
        state.activeModal = 'voice_models';
        renderSheetModal();
      };
    }
    const gotoVoiceAiBtn = $('#btnGotoVoiceAiTab');
    if (gotoVoiceAiBtn) {
      gotoVoiceAiBtn.onclick = () => {
        state.search = '';
        state.tab = 'ai';
        state.aiSubTab = 'voice';
        render();
        const body = $('#contentBody');
        if (body) body.scrollTop = 0;
      };
    }

    // AI 整理风格 & 语音翻译目标语下拉
    const btnStyleDrop = $('#btnVoiceStyleDrop');
    if (btnStyleDrop) {
      btnStyleDrop.onclick = (e) => {
        e.stopPropagation();
        state.voiceStyleOpen = !state.voiceStyleOpen;
        state.voiceTransOpen = false;
        state.voiceLangOpen = false;
        render();
      };
    }
    root.querySelectorAll('[data-voice-style]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const val = btn.dataset.voiceStyle;
        state.voiceStyleOpen = false;
        savePrefs(p => { p.voice_ai_style = val; }, `整理风格已设为${voiceAiStyleName(val)}`);
      };
    });

    const btnTransDrop = $('#btnVoiceTransDrop');
    if (btnTransDrop) {
      btnTransDrop.onclick = (e) => {
        e.stopPropagation();
        state.voiceTransOpen = !state.voiceTransOpen;
        state.voiceStyleOpen = false;
        state.voiceLangOpen = false;
        render();
      };
    }
    root.querySelectorAll('[data-dl-translate-model]').forEach(btn => {
      btn.onclick = () => startTranslateModelDownload();
    });
    root.querySelectorAll('[data-voice-trans]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const val = btn.dataset.voiceTrans;
        state.voiceTransOpen = false;
        savePrefs(p => { p.voice_translate_target = val; }, `语音翻译目标语言已设为${voiceTranslateLangName(val)}`);
      };
    });

    // AI 子页切换（文字 AI / 语音 AI / 录音笔）、下拉、用量明细与自定义提示词弹窗
    root.querySelectorAll('[data-ai-subtab]').forEach(btn => {
      btn.onclick = () => {
        const raw = btn.dataset.aiSubtab;
        const next = raw === 'voice' ? 'voice' : (raw === 'recorder' ? 'recorder' : 'text');
        if (state.aiSubTab !== next) {
          state.aiSubTab = next;
          state.aiProviderDropOpen = false;
          state.aiModelDropOpen = false;
          state.voiceStyleOpen = false;
          state.voiceTransOpen = false;
          if (next === 'recorder') {
            state.recorder.loadedOnce = false;
          }
          render();
        }
      };
    });
    if (typeof bindRecorderEvents === 'function') {
      bindRecorderEvents(root);
    }
    const btnToggleSubtitle = $('#btnToggleSubtitle');
    if (btnToggleSubtitle) {
      btnToggleSubtitle.onclick = async () => {
        const res = await rpc('subtitle_toggle', {});
        if (res && res.ok && res.data) {
          showToast(res.data.active ? '实时双语字幕条已开启' : '实时双语字幕条已关闭');
        } else {
          showToast((res && res.error) || '切换实时字幕失败');
        }
      };
    }
    const btnAiProviderDrop = $('#btnAiProviderDrop');
    if (btnAiProviderDrop) {
      btnAiProviderDrop.onclick = (e) => {
        e.stopPropagation();
        demoCtrl.hideImmediate();
        state.aiProviderDropOpen = !state.aiProviderDropOpen;
        state.aiModelDropOpen = false;
        state.voiceStyleOpen = false;
        state.voiceTransOpen = false;
        render();
      };
    }
    const btnAiModelDrop = $('#btnAiModelDrop');
    if (btnAiModelDrop) {
      btnAiModelDrop.onclick = (e) => {
        e.stopPropagation();
        state.aiModelDropOpen = !state.aiModelDropOpen;
        state.aiProviderDropOpen = false;
        state.voiceStyleOpen = false;
        state.voiceTransOpen = false;
        render();
      };
    }
    root.querySelectorAll('[data-ai-model-pick]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const m = btn.dataset.aiModelPick || '';
        state.aiModelDropOpen = false;
        if (m) {
          const d = getAiDraft('text');
          d.model = m;
          state.voiceLlmTestState = null;
          render();
        }
      };
    });
    const btnToggleAiKeyVis = $('#btnToggleAiKeyVis');
    if (btnToggleAiKeyVis) {
      btnToggleAiKeyVis.onclick = () => {
        state.aiKeyVisible = !state.aiKeyVisible;
        const el = $('#voiceAiKey');
        if (el) el.type = state.aiKeyVisible ? 'text' : 'password';
        btnToggleAiKeyVis.title = state.aiKeyVisible ? '隐藏输入' : '显示输入';
        btnToggleAiKeyVis.innerHTML = state.aiKeyVisible
          ? '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M17.9 17.9A10.7 10.7 0 0 1 12 19c-6.2 0-10-7-10-7a18.6 18.6 0 0 1 5.1-5.9M9.9 5.2A10.6 10.6 0 0 1 12 5c6.2 0 10 7 10 7a18.5 18.5 0 0 1-2.2 3.2M14.1 14.1a3 3 0 0 1-4.2-4.2M3 3l18 18"/></svg>'
          : '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12s3.8-7 10-7 10 7 10 7-3.8 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/></svg>';
      };
    }
    root.querySelectorAll('[data-ai-range]').forEach(btn => {
      btn.onclick = () => {
        state.aiUsageRange = btn.dataset.aiRange || 'today';
        render();
      };
    });
    const btnResetAiUsage = $('#btnResetAiUsage');
    if (btnResetAiUsage) {
      btnResetAiUsage.onclick = () => {
        openConfirm('清空 AI 用量统计', '将清空本地记录的 Token 与调用次数统计，不影响接口配置与密钥。', '清空', async () => {
          const res = await rpc('ai_usage_reset', {});
          if (res && res.ok && res.data) {
            state.data.ai_usage = res.data;
            showToast('已清空 AI 用量统计');
            render();
          }
        });
      };
    }
    const btnOpenAiPromptSheet = $('#btnOpenAiPromptSheet');
    if (btnOpenAiPromptSheet) {
      btnOpenAiPromptSheet.onclick = async () => {
        const res = await rpc('ai_styles_list').catch(() => null);
        if (res && res.ok && res.data && Array.isArray(res.data.items)) {
          state.aiStyles = res.data.items;
        }
        state.aiStylesDraft = structuredClone(state.aiStyles || []);
        state.activeModal = 'ai_prompt';
        renderSheetModal();
      };
    }
    const gotoAi = () => {
      state.search = '';
      state.tab = 'ai';
      render();
      const body = $('#contentBody');
      if (body) body.scrollTop = 0;
    };
    const btnGotoAi = $('#btnGotoAiTab');
    if (btnGotoAi) btnGotoAi.onclick = gotoAi;
    const btnGotoTextAiCfg = $('#btnGotoTextAiCfg');
    if (btnGotoTextAiCfg) {
      btnGotoTextAiCfg.onclick = () => {
        state.aiSubTab = 'text';
        state.aiProviderDropOpen = false;
        state.aiModelDropOpen = false;
        render();
        const keyEl = $('#voiceAiKey');
        if (keyEl) keyEl.focus();
      };
    }

    // 语音 AI 云端开关 & 折叠配置面板
    const btnVoiceCloudSwitch = $('#btnToggleVoiceCloudSwitch');
    if (btnVoiceCloudSwitch) {
      btnVoiceCloudSwitch.onclick = () => {
        const nextCloud = state.data.prefs.voice_engine !== 'cloud';
        state.voiceTestState = null;
        if (nextCloud) {
          const v = state.data.voice || {};
          const cloudIsLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((state.data.prefs.voice_cloud_base_url || '').trim());
          if (!v.has_cloud_api_key && !cloudIsLocal) state.voiceCloudConfigOpen = true;
        }
        savePrefs(p => { p.voice_engine = nextCloud ? 'cloud' : 'local'; }, nextCloud ? '已启用云端语音识别' : '已切回本地离线语音');
      };
    }
    const btnToggleCloudCfg = $('#btnToggleVoiceCloudCfg');
    if (btnToggleCloudCfg) {
      btnToggleCloudCfg.onclick = () => {
        const p = state.data.prefs || {};
        const v = state.data.voice || {};
        const cloudIsLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((p.voice_cloud_base_url || '').trim());
        const cloudReady = Boolean(v.has_cloud_api_key) || cloudIsLocal;
        const cur = state.voiceCloudConfigOpen !== undefined ? state.voiceCloudConfigOpen : (p.voice_engine === 'cloud' && !cloudReady);
        state.voiceCloudConfigOpen = !cur;
        render();
      };
    }

    // 展开/收起 AI 模型配置面板
    const btnToggleAiCfg = $('#btnToggleVoiceAiCfg');
    if (btnToggleAiCfg) {
      btnToggleAiCfg.onclick = () => {
        const p = state.data.prefs || {};
        const v = state.data.voice || {};
        const aiIsLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((p.voice_ai_base_url || '').trim());
        const aiReady = Boolean(v.has_llm_api_key) || aiIsLocal;
        const cur = state.voiceAiConfigOpen !== undefined ? state.voiceAiConfigOpen : !aiReady;
        state.voiceAiConfigOpen = !cur;
        render();
      };
    }

    // 文字 AI 服务商预设与自定义切换（实时草稿无损保留）
    const updateTextDirtyUi = () => {
      const dirty = isAiDraftDirty('text');
      const saveBtn = $('#btnSaveVoiceAiKey');
      if (saveBtn) saveBtn.textContent = dirty ? '保存更改' : '保存配置';
      const d = getAiDraft('text');
      const isLoc = isLocalApiUrl(d.url);
      const hintEl = $('#aiUrlHint');
      if (hintEl) hintEl.textContent = isLoc ? '本地免密钥' : (d.customMode ? 'OpenAI 兼容' : '');
      const hasSaved = Boolean((state.data.voice || {}).has_llm_api_key);
      const keyMeta = $('#aiTextKeyMeta');
      if (keyMeta && !hasSaved) keyMeta.textContent = isLoc ? '本地无需密钥' : '仅本机加密';
      const keyEl = $('#voiceAiKey');
      if (keyEl && !hasSaved) keyEl.placeholder = isLoc ? '可选' : 'sk-...';
      if (!state.voiceLlmTesting && !state.voiceLlmTestState) {
        const st = $('#aiTextStatus');
        if (st) {
          if (dirty) {
            st.className = 'ai-conn-status warn';
            st.textContent = '有未保存更改';
          } else {
            st.className = 'ai-conn-status';
            st.textContent = isLoc ? '本地免密钥' : ((hasSaved || d.key.trim()) ? '已就绪' : '未配置');
          }
        }
      }
    };

    root.querySelectorAll('[data-voice-llm-preset]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        demoCtrl.hideImmediate();
        state.aiProviderDropOpen = false;
        state.aiModelDropOpen = false;
        const id = btn.dataset.voiceLlmPreset;
        const d = getAiDraft('text');
        state.voiceLlmTestState = null;
        if (id === 'custom') {
          if (!d.customMode) {
            const matched = matchAiPreset(VOICE_LLM_PRESETS, d.url);
            d.customMode = true;
            if (matched) {
              d.url = state.aiCustomMemory.text.url || '';
              d.model = state.aiCustomMemory.text.model || '';
            }
          }
          render();
          const u = $('#voiceAiUrl');
          if (u) { u.focus(); u.select(); }
          return;
        }
        const pr = VOICE_LLM_PRESETS.find(x => x.id === id);
        if (!pr) return;
        if (d.customMode && d.url.trim() && !matchAiPreset(VOICE_LLM_PRESETS, d.url)) {
          state.aiCustomMemory.text = { url: d.url.trim(), model: d.model.trim() };
        }
        d.customMode = false;
        d.url = pr.url;
        d.model = pr.model;
        render();
        showToast(`已填入 ${pr.label} 预设，请确认密钥后保存`);
      };
    });

    const aiUrlInput = $('#voiceAiUrl');
    const aiModelInput = $('#voiceAiModel');
    const aiKeyInput = $('#voiceAiKey');
    if (aiUrlInput) {
      aiUrlInput.oninput = () => {
        const d = getAiDraft('text');
        d.url = aiUrlInput.value;
        const matched = matchAiPreset(VOICE_LLM_PRESETS, d.url);
        d.customMode = !matched;
        if (d.customMode && d.url.trim()) state.aiCustomMemory.text.url = d.url.trim();
        state.voiceLlmTestState = null;
        updateTextDirtyUi();
      };
      aiUrlInput.onblur = () => {
        const d = getAiDraft('text');
        d.url = aiUrlInput.value.trim();
        const wasCustom = d.customMode;
        const nowCustom = !matchAiPreset(VOICE_LLM_PRESETS, d.url);
        d.customMode = nowCustom;
        if (wasCustom !== nowCustom) render();
      };
    }
    if (aiModelInput) {
      aiModelInput.oninput = () => {
        const d = getAiDraft('text');
        d.model = aiModelInput.value;
        if (d.customMode && d.model.trim()) state.aiCustomMemory.text.model = d.model.trim();
        state.voiceLlmTestState = null;
        updateTextDirtyUi();
      };
    }
    if (aiKeyInput) {
      aiKeyInput.oninput = () => {
        const d = getAiDraft('text');
        d.key = aiKeyInput.value;
        state.voiceLlmTestState = null;
        updateTextDirtyUi();
      };
    }

    const btnSaveAiKey = $('#btnSaveVoiceAiKey');
    if (btnSaveAiKey) {
      btnSaveAiKey.onclick = async () => {
        const d = getAiDraft('text');
        const u = d.url.trim();
        const m = d.model.trim();
        const val = d.key.trim();
        if (!u || !/^https?:\/\/\S+/i.test(u)) {
          showToast('请填写以 http:// 或 https:// 开头的 API 地址');
          const el = $('#voiceAiUrl');
          if (el) el.focus();
          return;
        }
        if (!m) {
          showToast('请填写模型名称');
          const el = $('#voiceAiModel');
          if (el) el.focus();
          return;
        }
        if (d.customMode) {
          state.aiCustomMemory.text = { url: u, model: m };
        }
        const prefsOk = await savePrefs(p => {
          p.voice_ai_base_url = u;
          p.voice_ai_model = m;
        }, '');
        if (!prefsOk) return;
        d.url = u;
        d.model = m;
        d.syncedUrl = u;
        d.syncedModel = m;
        if (val) {
          const res = await rpc('voice_save_llm_key', { api_key: val });
          if (res && res.ok) {
            if (res.data && res.data.voice) state.data.voice = res.data.voice;
            d.key = '';
            state.voiceLlmTestState = null;
            showToast('文字 AI 配置与密钥已保存');
            render();
          } else {
            const errMsg = (res && res.error) || '密钥保存失败';
            state.voiceLlmTestState = { ok: false, msg: `地址已保存，密钥未写入：${errMsg}` };
            showToast(`地址已保存，但密钥保存失败：${errMsg}`);
            render();
          }
        } else {
          state.voiceLlmTestState = null;
          showToast('文字 AI 配置已保存');
          render();
        }
      };
    }
    const btnClearAiKey = $('#btnClearVoiceAiKey');
    if (btnClearAiKey) {
      btnClearAiKey.onclick = () => {
        openConfirm('清除文字 AI 密钥', '将删除本机加密保存的 API Key，翻译、划词与润色需重新填写密钥后方可使用。', '清除密钥', async () => {
          const res = await rpc('voice_save_llm_key', { api_key: '' });
          if (res && res.ok) {
            if (res.data && res.data.voice) state.data.voice = res.data.voice;
            const d = getAiDraft('text');
            d.key = '';
            state.voiceLlmTestState = null;
            showToast('已清除文字 AI API Key');
            render();
          }
        });
      };
    }
    const btnTestAi = $('#btnTestVoiceAi');
    if (btnTestAi) {
      btnTestAi.onclick = async () => {
        const d = getAiDraft('text');
        const u = d.url.trim();
        const m = d.model.trim();
        const k = d.key.trim();
        if (!u || !/^https?:\/\/\S+/i.test(u)) {
          showToast('请先填写有效的 API 地址');
          const el = $('#voiceAiUrl');
          if (el) el.focus();
          return;
        }
        if (!m) {
          showToast('请先填写模型名称');
          const el = $('#voiceAiModel');
          if (el) el.focus();
          return;
        }
        state.voiceLlmTesting = true;
        state.voiceLlmTestState = null;
        render();
        const res = await rpc('voice_test_llm', {
          base_url: u,
          model: m,
          api_key: k
        });
        state.voiceLlmTesting = false;
        if (res && res.ok) {
          state.voiceLlmTestState = {
            ok: true,
            msg: (res.data && res.data.message) || '连接成功',
            latency_ms: res.data && res.data.latency_ms
          };
        } else {
          state.voiceLlmTestState = { ok: false, msg: (res && res.error) || '连接失败' };
        }
        render();
      };
    }

    // 打开术语词典与语音历史弹窗
    const btnOpenVocab = $('#btnOpenVoiceVocab');
    if (btnOpenVocab) {
      btnOpenVocab.onclick = async () => {
        const res = await rpc('voice_vocab_get', {});
        state.voiceVocabText = (res && res.ok && res.data && typeof res.data.content === 'string') ? res.data.content : '';
        state.activeModal = 'voice_vocab';
        renderSheetModal();
      };
    }
    const btnOpenHistory = $('#btnOpenVoiceHistory');
    if (btnOpenHistory) {
      btnOpenHistory.onclick = async () => {
        state.voiceHistMode = 'all';
        state.voiceHistQuery = '';
        const res = await rpc('voice_history_list', { mode: 'all', query: '', limit: 80 });
        state.voiceHistItems = (res && res.ok && res.data && Array.isArray(res.data.items)) ? res.data.items : [];
        state.voiceRetryEngines = (res && res.ok && res.data && Array.isArray(res.data.retry_engines)) ? res.data.retry_engines : [];
        state.activeModal = 'voice_history';
        renderSheetModal();
      };
    }

    // 弹出表情和颜文字推荐弹窗
    const openEmoji = () => {
      state.activeModal = 'emoji';
      renderSheetModal();
    };
    const rowEmoji = $('#rowOpenEmojiModal');
    if (rowEmoji) rowEmoji.onclick = openEmoji;
    const btnEmoji = $('#btnOpenEmojiModal');
    if (btnEmoji) btnEmoji.onclick = (e) => { e.stopPropagation(); openEmoji(); };

    // 弹出模糊音弹窗
    const openFuzzy = () => {
      state.activeModal = 'fuzzy';
      renderSheetModal();
    };
    const rowFuzzy = $('#rowOpenFuzzyModal');
    if (rowFuzzy) rowFuzzy.onclick = openFuzzy;
    const btnFuzzy = $('#btnOpenFuzzyModal');
    if (btnFuzzy) btnFuzzy.onclick = (e) => { e.stopPropagation(); openFuzzy(); };

    // 常用语 / 剪贴板子 Tab 切换
    root.querySelectorAll('[data-snip-subtab]').forEach(btn => {
      btn.onclick = () => {
        const next = btn.dataset.snipSubtab;
        if (state.snippetsSubtab !== next) {
          state.snippetsSubtab = next;
          render();
        }
      };
    });

    // 全局快捷键录制 / 清空 / 试用 / 恢复默认
    root.querySelectorAll('[data-hotkey-record]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const field = btn.dataset.hotkeyRecord;
        state.hotkeyError = null;
        state.recordingHotkey = state.recordingHotkey === field ? null : field;
        render();
      };
    });
    root.querySelectorAll('[data-hotkey-clear]').forEach(btn => {
      btn.onclick = async (e) => {
        e.stopPropagation();
        const field = btn.dataset.hotkeyClear;
        const p = state.data.prefs;
        const nextPanel = field === 'panel_hotkey' ? '' : resolveHotkeyStr(p, 'panel_hotkey', 'Alt+V');
        const nextClip = field === 'clipboard_hotkey' ? '' : resolveHotkeyStr(p, 'clipboard_hotkey', 'Alt+W');
        await commitHotkeyUpdate(field, nextPanel, nextClip, '已禁用该全局快捷键');
      };
    });
    root.querySelectorAll('[data-hotkey-try]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        if (btn.dataset.hotkeyTry === 'clipboard') {
          rpc('open_clipboard_panel', {});
        } else {
          rpc('open_input_panel', {});
        }
      };
    });
    const btnResetHk = $('#btnResetGlobalHotkeys');
    if (btnResetHk) {
      btnResetHk.onclick = async () => {
        await commitHotkeyUpdate('both', 'Alt+V', 'Alt+W', '已恢复默认全局快捷键（Alt+W / Alt+V）');
      };
    }

    // 候选翻页快捷键复选框
    root.querySelectorAll('[data-pagekey-toggle]').forEach(row => {
      row.onclick = () => {
        const key = row.dataset.pagekeyToggle;
        savePrefs(p => { p[key] = !(key === 'page_key_minus_eq' ? (p[key] !== false) : Boolean(p[key])); });
      };
    });

    // 外观：候选排列（横向 / 竖向）、候选字大小滑块、主题色、主题模式、候选数
    root.querySelectorAll('[data-layout-dir]').forEach(btn => {
      btn.onclick = () => {
        const wantVert = btn.dataset.layoutDir === 'vertical';
        if (Boolean(state.data.prefs.vertical_candidates) !== wantVert) {
          savePrefs(p => { p.vertical_candidates = wantVert; });
        }
      };
    });

    const fsRange = $('#fontSizeRange');
    if (fsRange) {
      fsRange.oninput = () => {
        const idx = Number(fsRange.value);
        const nextSz = FONT_SIZE_STEPS[idx] || 19;
        if (state.data.prefs.candidate_font_size !== nextSz) {
          savePrefs(p => { p.candidate_font_size = nextSz; });
        }
      };
    }

    const motToggle = root.querySelector('[data-cand-motion-toggle]');
    if (motToggle) {
      motToggle.onclick = () => {
        const next = (state.data.prefs.candidate_motion || 'on') === 'off' ? 'on' : 'off';
        savePrefs(p => { p.candidate_motion = next; });
      };
    }

    root.querySelectorAll('[data-theme-mode]').forEach(btn => {
      btn.onclick = () => {
        const mode = btn.dataset.themeMode;
        if ((state.data.prefs.theme_mode || 'auto') !== mode) {
          savePrefs(p => { p.theme_mode = mode; });
        }
      };
    });

    root.querySelectorAll('[data-accent-pick]').forEach(btn => {
      btn.onclick = () => {
        const id = Number(btn.dataset.accentPick);
        if (state.data.prefs.accent_theme !== id) {
          const a = ACCENTS.find(x => x.id === id);
          savePrefs(p => { p.accent_theme = id; }, a ? `主题色已切换为「${a.name}」` : undefined);
        }
      };
    });

    root.querySelectorAll('[data-pagesize]').forEach(btn => {
      btn.onclick = () => {
        const n = Number(btn.dataset.pagesize);
        if (state.data.prefs.page_size !== n) {
          savePrefs(p => { p.page_size = n; }, `每页候选已设为 ${n} 个`);
        }
      };
    });

    // 常用语添加/编辑弹窗与删除
    const btnOpenAddSnip = $('#btnOpenAddSnippet');
    if (btnOpenAddSnip) {
      btnOpenAddSnip.onclick = () => {
        state.editingSnippetIdx = null;
        state.activeModal = 'snippet';
        renderSheetModal();
      };
    }
    root.querySelectorAll('[data-edit-snippet]').forEach(row => {
      row.onclick = (e) => {
        if (e.target.closest('[data-del-snippet]')) return;
        state.editingSnippetIdx = Number(row.dataset.editSnippet);
        state.activeModal = 'snippet';
        renderSheetModal();
      };
    });
    root.querySelectorAll('[data-del-snippet]').forEach(btn => {
      btn.onclick = async (e) => {
        e.stopPropagation();
        const idx = Number(btn.dataset.delSnippet);
        const next = (state.data.snippets || []).filter((_, i) => i !== idx);
        const res = await rpc('save_snippets', next);
        if (res.ok) {
          state.data.snippets = res.data;
          render();
          showToast('已删除该条常用语');
        }
      };
    });

    const btnOpenSnipTxt = $('#btnOpenSnippetsTxt');
    if (btnOpenSnipTxt) btnOpenSnipTxt.onclick = () => rpc('open_snippets_file');
    const btnOpenCustomTxt = $('#btnOpenCustomTxt');
    if (btnOpenCustomTxt) btnOpenCustomTxt.onclick = () => rpc('open_custom_phrases_file');
    const btnOpenClip = $('#btnOpenClipboard');
    if (btnOpenClip) btnOpenClip.onclick = () => rpc('open_clipboard_panel', {});
    const btnOpenClipNow = $('#btnOpenClipboardNow');
    if (btnOpenClipNow) btnOpenClipNow.onclick = () => rpc('open_clipboard_panel', {});
    const btnOpenPanelNow = $('#btnOpenInputPanelNow');
    if (btnOpenPanelNow) btnOpenPanelNow.onclick = () => rpc('open_input_panel', {});
    const btnClearUnpinnedClip = $('#btnClearUnpinnedClip');
    if (btnClearUnpinnedClip) {
      btnClearUnpinnedClip.onclick = async () => {
        const res = await rpc('panel_clear_unpinned', {});
        if (res.ok) {
          state.data.clipboard_count = Math.max(0, (state.data.clipboard_count || 0) - Number(res.data?.removed || 0));
          render();
          showToast('已清空未置顶剪贴板记录');
        }
      };
    }

    // 剪贴板自定义分类
    const btnAddClipCat = $('#btnAddClipCat');
    if (btnAddClipCat) {
      btnAddClipCat.onclick = () => {
        state.clipCatAdding = true;
        render();
        const inp = $('#clipCatInput');
        if (inp) inp.focus();
      };
    }
    const clipCatInput = $('#clipCatInput');
    if (clipCatInput) {
      const commitClipCat = async () => {
        const name = clipCatInput.value.trim();
        state.clipCatAdding = false;
        if (name) {
          const res = await rpc('add_clipboard_category', { name });
          if (res.ok && res.data) {
            state.data.clipboard_categories = res.data.categories || [];
          }
        }
        render();
      };
      clipCatInput.onkeydown = (e) => {
        if (e.key === 'Enter') { e.preventDefault(); commitClipCat(); }
        else if (e.key === 'Escape') { e.preventDefault(); state.clipCatAdding = false; render(); }
      };
      clipCatInput.onblur = () => { commitClipCat(); };
    }
    root.querySelectorAll('[data-del-clip-cat]').forEach(btn => {
      btn.onclick = async () => {
        const name = btn.dataset.delClipCat;
        const res = await rpc('remove_clipboard_category', { name });
        if (res.ok && res.data) {
          state.data.clipboard_categories = res.data.categories || [];
          render();
          showToast(`已移除分类「${name}」`);
        }
      };
    });

    // 输入板与剪贴板：毛玻璃通透度 / 默认打开页 / Emoji 默认肤色
    root.querySelectorAll('[data-panel-backdrop]').forEach(btn => {
      btn.onclick = () => {
        const val = btn.dataset.panelBackdrop;
        if ((state.data.prefs.panel_backdrop || 'standard') !== val) {
          const label = { translucent: '通透', standard: '标准', solid: '实底' }[val] || val;
          savePrefs(p => { p.panel_backdrop = val; }, `面板通透度已设为「${label}」`);
        }
      };
    });
    root.querySelectorAll('[data-panel-deftab]').forEach(btn => {
      btn.onclick = () => {
        const val = btn.dataset.panelDeftab;
        if ((state.data.prefs.panel_default_tab || 'last') !== val) {
          const item = PANEL_DEFAULT_TABS.find(t => t.key === val);
          savePrefs(p => { p.panel_default_tab = val; }, item ? `默认打开页已设为「${item.label}」` : undefined);
        }
      };
    });
    root.querySelectorAll('[data-panel-skin]').forEach(btn => {
      btn.onclick = () => {
        const val = btn.dataset.panelSkin || '';
        if ((state.data.prefs.panel_emoji_skin || '') !== val) {
          const item = PANEL_SKIN_TONES.find(s => s.id === val);
          savePrefs(p => { p.panel_emoji_skin = val; }, item ? `默认肤色已设为「${item.label}」` : undefined);
        }
      };
    });

    // 个人中心：时间维度切换 / 隐私模糊 / 场景词频切换 / 趋势 Tooltip / 环形图联动 / 生成分享卡片 / 重置统计
    root.querySelectorAll('[data-stats-range]').forEach(btn => {
      btn.onclick = () => {
        const next = btn.dataset.statsRange;
        if (state.statsRange !== next) {
          state.statsRange = next;
          render();
        }
      };
    });
    const btnPrivacy = $('#btnStatsPrivacy');
    if (btnPrivacy) {
      btnPrivacy.onclick = () => {
        state.statsPrivacy = !state.statsPrivacy;
        render();
      };
    }
    root.querySelectorAll('[data-stats-scene]').forEach(btn => {
      btn.onclick = () => {
        const next = btn.dataset.statsScene;
        if (state.statsSceneTab !== next) {
          state.statsSceneTab = next;
          render();
        }
      };
    });

    // 堆叠趋势柱图悬停深色浮窗
    const trendWrap = $('#trendChartWrap');
    const trendTt = $('#trendTooltip');
    if (trendWrap && trendTt) {
      const cols = root.querySelectorAll('[data-trend-idx]');
      cols.forEach(col => {
        col.onmouseenter = () => {
          cols.forEach(c => c.classList.remove('is-active'));
          col.classList.add('is-active');
          const kb = Number(col.dataset.kb || 0);
          const vc = Number(col.dataset.vc || 0);
          const tot = Number(col.dataset.total || 0);
          const lbl = col.dataset.label || '';
          trendTt.innerHTML = `
            <div class="trend-tt-title">${escapeHtml(lbl)}</div>
            <div class="trend-tt-row"><span>键盘打字</span><strong>${state.statsPrivacy ? '•••' : kb.toLocaleString('zh-CN')} 字</strong></div>
            <div class="trend-tt-row voice"><span>语音输入</span><strong>${state.statsPrivacy ? '•••' : vc.toLocaleString('zh-CN')} 字</strong></div>
            <div class="trend-tt-total"><span>总计</span><span>${state.statsPrivacy ? '•••' : tot.toLocaleString('zh-CN')} 字</span></div>
          `;
          const plotRect = trendWrap.querySelector('.trend-plot').getBoundingClientRect();
          const colRect = col.getBoundingClientRect();
          const relX = colRect.left - plotRect.left + colRect.width / 2;
          const leftPx = relX > plotRect.width * 0.58 ? Math.max(8, relX - 172) : Math.min(plotRect.width - 168, relX + 12);
          trendTt.style.left = `${leftPx}px`;
          trendTt.style.top = '18px';
          trendTt.classList.add('show');
        };
      });
      trendWrap.onmouseleave = () => {
        cols.forEach(c => c.classList.remove('is-active'));
        trendTt.classList.remove('show');
      };
    }

    // 环形图扇区 & 图例联动悬停
    const donutLabelEl = $('#donutCenterLabel');
    const donutValEl = $('#donutCenterVal');
    if (donutLabelEl && donutValEl) {
      const defLabel = donutLabelEl.textContent;
      const defVal = donutValEl.textContent;
      const arcs = root.querySelectorAll('[data-donut-idx]');
      const legs = root.querySelectorAll('[data-donut-leg]');
      const setDonutHover = (idx) => {
        arcs.forEach(a => {
          const hit = Number(a.dataset.donutIdx) === idx;
          a.style.opacity = idx < 0 ? '1' : (hit ? '1' : '0.32');
          a.style.strokeWidth = hit ? '18' : '15';
        });
        legs.forEach(l => l.classList.toggle('active', Number(l.dataset.donutLeg) === idx));
        if (idx < 0) {
          donutLabelEl.textContent = defLabel;
          donutValEl.textContent = defVal;
        } else {
          const leg = root.querySelector(`[data-donut-leg="${idx}"]`);
          if (leg) {
            donutLabelEl.textContent = leg.dataset.label || defLabel;
            donutValEl.textContent = leg.dataset.pct || defVal;
          }
        }
      };
      arcs.forEach(a => {
        a.onmouseenter = () => setDonutHover(Number(a.dataset.donutIdx));
        a.onmouseleave = () => setDonutHover(-1);
      });
      legs.forEach(l => {
        l.onmouseenter = () => setDonutHover(Number(l.dataset.donutLeg));
        l.onmouseleave = () => setDonutHover(-1);
      });
    }

    // 个人中心：词库与迁移
    const btnImportDict = $('#btnImportDict');
    if (btnImportDict) {
      btnImportDict.onclick = async () => {
        const res = await fileDialog('import_external_dict');
        if (res.cancelled) return;
        if (res.ok) showToast(`导入成功：新增 ${res.data.imported} 条词项`);
        else showToast(res.error || '词库导入失败');
      };
    }

    bindBackupActions(root);

    const btnOpenDir = $('#btnOpenConfigDir');
    if (btnOpenDir) btnOpenDir.onclick = () => rpc('open_config_folder');

    const openUserWordsModal = async () => {
      state.userWordQuery = '';
      state.activeModal = 'userwords';
      renderSheetModal();
      const res = await rpc('list_user_words', { query: '', limit: 80 });
      if (res.ok && res.data && state.activeModal === 'userwords') {
        state.data.user_words_total = res.data.total;
        state.data.user_words = res.data.items || [];
        renderSheetModal();
      }
    };
    const rowUW = $('#rowOpenUserWordsModal');
    if (rowUW) rowUW.onclick = openUserWordsModal;
    const btnUW = $('#btnOpenUserWordsModal');
    if (btnUW) btnUW.onclick = (e) => { e.stopPropagation(); openUserWordsModal(); };

    const openPersonalModal = async () => {
      state.personalFilter = '';
      state.personalCatAdding = false;
      state.activeModal = 'personal';
      renderSheetModal();
      const res = await rpc('list_personal_entities');
      if (res.ok && res.data && state.activeModal === 'personal') {
        state.data.personal_entities_total = res.data.total;
        state.data.personal_entities = res.data.items || [];
        if (Array.isArray(res.data.categories)) {
          state.data.personal_categories = res.data.categories;
        }
        renderSheetModal();
      }
    };
    const rowPE = $('#rowOpenPersonalModal');
    if (rowPE) rowPE.onclick = openPersonalModal;
    const btnPE = $('#btnOpenPersonalModal');
    if (btnPE) btnPE.onclick = (e) => { e.stopPropagation(); openPersonalModal(); };

    const openBlockedModal = () => {
      state.activeModal = 'blocked';
      renderSheetModal();
    };
    const rowBlk = $('#rowOpenBlockedModal');
    if (rowBlk) rowBlk.onclick = openBlockedModal;
    const btnBlk = $('#btnOpenBlockedModal');
    if (btnBlk) btnBlk.onclick = (e) => { e.stopPropagation(); openBlockedModal(); };

    // 更新和反馈页按钮
    const checkUpdates = $('#btnCheckUpdates');
    if (checkUpdates) {
      checkUpdates.onclick = () => checkRelease(false);
      syncUpdateButton();
    }
    const btnOpenShuangpinMap = $('#btnOpenShuangpinMap');
    if (btnOpenShuangpinMap) {
      btnOpenShuangpinMap.onclick = (e) => {
        e.stopPropagation();
        const cur = state.data.prefs.shuangpin || 'xiaohe';
        state.spMapScheme = (cur === 'xiaohe_yinxing' || cur === 'xiaohe' || cur === 'ziranma' || cur === 'microsoft' || cur === 'shoudao' || cur === 'zhineng_abc' || cur === 'pinyin_jiajia')
          ? cur
          : (state.lastShuangpin || 'xiaohe');
        state.activeModal = 'shuangpin_map';
        renderSheetModal();
      };
    }
    root.querySelectorAll('[data-shift-toggle-mode]').forEach(btn => {
      btn.onclick = () => {
        const mode = btn.dataset.shiftToggleMode || 'both';
        const labels = { both: '左右 Shift', left: '仅左 Shift', right: '仅右 Shift', off: '已关闭 Shift 切换' };
        savePrefs(p => { p.shift_toggle_mode = mode; }, `中英切换：${labels[mode] || '左右 Shift'}`);
      };
    });
    root.querySelectorAll('[data-shift-commit-raw]').forEach(btn => {
      btn.onclick = () => {
        const commitRaw = btn.dataset.shiftCommitRaw !== '0';
        savePrefs(p => { p.shift_commit_raw = commitRaw; }, commitRaw ? 'Shift 切英文时上屏原拼音' : 'Shift 切英文时清空未上屏拼音');
      };
    });
    root.querySelectorAll('[data-enter-commits]').forEach(btn => {
      btn.onclick = () => {
        const commitsCand = btn.dataset.enterCommits === '1';
        savePrefs(p => { p.enter_commits_candidate = commitsCand; }, commitsCand ? '组词回车将上屏首选中文' : '组词回车将上屏原字母');
      };
    });
    root.querySelectorAll('[data-update-channel]').forEach(btn => {
      btn.onclick = () => {
        const ch = btn.dataset.updateChannel === 'beta' ? 'beta' : 'stable';
        availableRelease = null;
        savePrefs(p => { p.update_channel = ch; }, ch === 'beta' ? '已切换至测试版更新通道' : '已切换至稳定版更新通道');
      };
    });
    const btnRepairIme = $('#btnRepairIme');
    if (btnRepairIme) {
      btnRepairIme.onclick = async () => {
        const res = await rpc('repair_ime', {});
        if (res && res.ok) {
          showToast(res.data && res.data.tsf_present === false
            ? '服务状态已刷新（未检测到 TSF 模块，建议重新运行安装器）'
            : '输入法状态与热键已修复刷新');
        } else {
          showToast((res && res.error) || '修复失败，请重试');
        }
      };
    }
    const btnRestartSvc = $('#btnRestartSvc');
    if (btnRestartSvc) {
      btnRestartSvc.onclick = () => {
        openConfirm('重启核心服务？', '将无感重启后台输入法服务，个人词库与设置不会丢失。', '重启', async () => {
          const res = await rpc('restart_service', {});
          if (res && res.ok) showToast('正在重启核心服务…');
          else showToast((res && res.error) || '重启失败');
        });
      };
    }
    const btnOpenOnboarding = $('#btnOpenOnboarding');
    if (btnOpenOnboarding) {
      btnOpenOnboarding.onclick = () => {
        state.onboardingStep = 0;
        state.activeModal = 'onboarding';
        renderSheetModal();
      };
    }
    const btnExportDiag = $('#btnExportDiag');
    if (btnExportDiag) {
      btnExportDiag.onclick = async () => {
        const res = await fileDialog('export_diagnostic_log');
        if (res.cancelled) return;
        if (res.ok) showToast('已导出脱敏诊断报告');
        else showToast(res.error || '导出诊断日志失败');
      };
    }
    const btnOpenFeedbackDir = $('#btnOpenFeedbackDir');
    if (btnOpenFeedbackDir) {
      btnOpenFeedbackDir.onclick = () => rpc('open_config_folder');
    }
    const btnOpenFeedbackModal = $('#btnOpenFeedbackModal');
    if (btnOpenFeedbackModal) {
      btnOpenFeedbackModal.onclick = () => {
        state.activeModal = 'feedback';
        renderSheetModal();
      };
    }
    const btnOpenTerms = $('#btnOpenTerms');
    if (btnOpenTerms) {
      btnOpenTerms.onclick = () => {
        state.activeModal = 'terms';
        renderSheetModal();
      };
    }
    const btnOpenPrivacy = $('#btnOpenPrivacy');
    if (btnOpenPrivacy) {
      btnOpenPrivacy.onclick = () => {
        state.activeModal = 'privacy';
        renderSheetModal();
      };
    }
    const btnOpenCredits = $('#btnOpenCredits');
    if (btnOpenCredits) {
      btnOpenCredits.onclick = () => {
        state.activeModal = 'credits';
        renderSheetModal();
      };
    }

    // 搜索结果跳转
    if (state.search.trim()) {
      root.querySelectorAll('[data-search-idx]').forEach(row => {
        if (!row.classList.contains('clickable')) return;
        row.onclick = () => {
          const title = row.querySelector('.row-title').textContent;
          state.search = '';
          $('#searchInput').value = '';
          $('#searchClear').classList.remove('show');
          if (title.includes('模糊')) {
            state.tab = 'input';
            state.activeModal = 'fuzzy';
          } else if (title.includes('表情')) {
            state.tab = 'input';
            state.activeModal = 'emoji';
          } else if (title.includes('常用语')) {
            state.tab = 'snippets';
          } else if (title.includes('外观')) {
            state.tab = 'appearance';
          } else if (title.includes('词库')) {
            state.tab = 'dict';
          } else if (title.includes('快捷键')) {
            state.tab = 'shortcuts';
          } else if (title.includes('更新')) {
            state.tab = 'updates';
          } else {
            state.tab = 'input';
          }
          render();
        };
      });
    }
  }

