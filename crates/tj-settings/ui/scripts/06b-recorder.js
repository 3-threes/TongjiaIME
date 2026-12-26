  /* ==================== AI 录音笔模块 ==================== */
  let _recorderPollTimer = null;
  let _recorderAudioBlobUrl = null;

  function recFormatMs(ms) {
    const total = Math.max(0, Math.floor((Number(ms) || 0) / 1000));
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = total % 60;
    const pad = (n) => String(n).padStart(2, '0');
    return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
  }

  function recSourceLabel(src) {
    if (src === 'both') return '双路会议';
    if (src === 'system') return '系统声音';
    if (src === 'import') return '导入音频';
    return '麦克风';
  }

  function recRenderMarkdown(md) {
    const lines = String(md || '').split(/\r?\n/);
    const out = [];
    let inUl = false;
    const inline = (s) => escapeHtml(s).replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    for (const raw of lines) {
      const line = raw.trim();
      if (!line) {
        if (inUl) { out.push('</ul>'); inUl = false; }
        continue;
      }
      if (/^#{1,3}\s+/.test(line)) {
        if (inUl) { out.push('</ul>'); inUl = false; }
        out.push(`<h3>${inline(line.replace(/^#{1,3}\s+/, ''))}</h3>`);
      } else if (/^[-*•]\s+/.test(line)) {
        if (!inUl) { out.push('<ul>'); inUl = true; }
        out.push(`<li>${inline(line.replace(/^[-*•]\s+/, ''))}</li>`);
      } else {
        if (inUl) { out.push('</ul>'); inUl = false; }
        out.push(`<p>${inline(line)}</p>`);
      }
    }
    if (inUl) out.push('</ul>');
    return out.join('');
  }

  function stopRecorderPoll() {
    if (_recorderPollTimer) {
      clearInterval(_recorderPollTimer);
      _recorderPollTimer = null;
    }
  }

  async function refreshRecorderData(loadList) {
    const stRes = await rpc('recorder_status', {}).catch(() => null);
    if (stRes && stRes.ok && stRes.data) {
      state.recorder.status = stRes.data;
    }
    if (loadList) {
      const listRes = await rpc('recorder_list', { query: state.recorder.query || '' }).catch(() => null);
      if (listRes && listRes.ok && listRes.data) {
        state.recorder.items = Array.isArray(listRes.data.items) ? listRes.data.items : [];
        state.recorder.retryEngines = Array.isArray(listRes.data.retry_engines) ? listRes.data.retry_engines : [];
      }
    }
    if (state.tab === 'ai' && state.aiSubTab === 'recorder') {
      render();
    }
  }

  function ensureRecorderPoll() {
    if (_recorderPollTimer) return;
    _recorderPollTimer = setInterval(async () => {
      if (state.tab !== 'ai' || state.aiSubTab !== 'recorder') {
        stopRecorderPoll();
        return;
      }
      const stRes = await rpc('recorder_status', {}).catch(() => null);
      if (!stRes || !stRes.ok || !stRes.data) return;
      const prev = state.recorder.status || {};
      const next = stRes.data;
      state.recorder.status = next;
      if (next.active) {
        const timerEl = $('#recLiveTimer');
        if (timerEl) timerEl.textContent = recFormatMs(next.elapsed_ms);
        const bars = document.querySelectorAll('#recLiveBars i');
        if (bars.length === 5 && Array.isArray(next.bands)) {
          bars.forEach((el, idx) => {
            const v = Math.max(12, Math.min(100, Math.round((next.bands[idx] || 0) / 10)));
            el.style.height = `${Math.round(v * 0.22)}px`;
          });
        }
        if ((prev.segment_count || 0) !== (next.segment_count || 0)
            || Boolean(prev.paused) !== Boolean(next.paused)
            || !prev.active) {
          render();
        }
      } else if (prev.active && !next.active) {
        await refreshRecorderData(true);
      }
    }, 600);
  }

  async function openRecorderDoc(id) {
    state.recorder.loadingDoc = true;
    render();
    const res = await rpc('recorder_get', { id }).catch(() => null);
    state.recorder.loadingDoc = false;
    if (res && res.ok && res.data) {
      state.recorder.activeDoc = res.data;
      state.recorder.audioDocId = '';
      if (_recorderAudioBlobUrl) {
        URL.revokeObjectURL(_recorderAudioBlobUrl);
        _recorderAudioBlobUrl = null;
      }
      state.recorder.starOnly = false;
    } else {
      showToast((res && res.error) || '加载录音详情失败');
    }
    render();
  }

  async function ensureRecorderAudioLoaded(docId, seekSec) {
    const audioEl = $('#recAudioPlayer');
    if (!audioEl) return;
    if (state.recorder.audioDocId === docId && _recorderAudioBlobUrl) {
      if (typeof seekSec === 'number') {
        audioEl.currentTime = Math.max(0, seekSec);
        audioEl.play().catch(() => {});
      }
      return;
    }
    state.recorder.loadingAudio = true;
    const btn = $('#btnRecLoadAudio');
    if (btn) { btn.disabled = true; btn.textContent = '加载原音…'; }
    const res = await rpc('recorder_audio', { id: docId }).catch(() => null);
    state.recorder.loadingAudio = false;
    if (res && res.ok && res.data && res.data.base64) {
      const bin = atob(res.data.base64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      if (_recorderAudioBlobUrl) URL.revokeObjectURL(_recorderAudioBlobUrl);
      _recorderAudioBlobUrl = URL.createObjectURL(new Blob([bytes], { type: 'audio/wav' }));
      state.recorder.audioDocId = docId;
      audioEl.src = _recorderAudioBlobUrl;
      audioEl.style.display = '';
      if (btn) btn.style.display = 'none';
      if (typeof seekSec === 'number') {
        audioEl.onloadedmetadata = () => {
          audioEl.currentTime = Math.max(0, seekSec);
          audioEl.play().catch(() => {});
        };
      } else {
        audioEl.play().catch(() => {});
      }
    } else {
      if (btn) { btn.disabled = false; btn.textContent = '加载原音播放'; }
      showToast((res && res.error) || '原音文件不可用');
    }
  }

  async function importAudioFileToRecorder(file) {
    if (!file) return;
    state.recorder.importing = true;
    render();
    try {
      const arrayBuf = await file.arrayBuffer();
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      const ctx = new AudioCtx();
      const decoded = await ctx.decodeAudioData(arrayBuf.slice(0));
      const targetSr = 16000;
      const targetLen = Math.max(1, Math.ceil(decoded.duration * targetSr));
      const offline = new OfflineAudioContext(1, targetLen, targetSr);
      const src = offline.createBufferSource();
      src.buffer = decoded;
      src.connect(offline.destination);
      src.start(0);
      const rendered = await offline.startRendering();
      await ctx.close();
      const f32 = rendered.getChannelData(0);
      const i16Bytes = new Uint8Array(f32.length * 2);
      const view = new DataView(i16Bytes.buffer);
      for (let i = 0; i < f32.length; i++) {
        const clamped = Math.max(-1, Math.min(1, f32[i]));
        view.setInt16(i * 2, Math.round(clamped * 32767), true);
      }
      let bin = '';
      const step = 0x8000;
      for (let i = 0; i < i16Bytes.length; i += step) {
        bin += String.fromCharCode.apply(null, i16Bytes.subarray(i, i + step));
      }
      const b64 = btoa(bin);
      const cleanName = (file.name || '').replace(/\.[^.]+$/, '') || '导入音频';
      const res = await rpc('recorder_import_pcm', {
        title: cleanName,
        pcm_b64: b64,
        engine: 'auto'
      });
      if (res && res.ok && res.data) {
        state.recorder.activeDoc = res.data;
        showToast('音频导入转写完成');
        await refreshRecorderData(true);
      } else {
        showToast((res && res.error) || '导入转写失败');
      }
    } catch (e) {
      showToast('解码该音视频文件失败，请换用 WAV / MP3 / M4A');
    } finally {
      state.recorder.importing = false;
      render();
    }
  }

  function renderRecorderPane() {
    const rec = state.recorder;
    const st = rec.status || {};
    const active = Boolean(st.active);
    const src = rec.source || 'both';
    const doc = rec.activeDoc;

    const heroCard = active ? `
      <div class="rec-hero-card">
        <div class="rec-hero-row">
          <div class="rec-hero-left">
            <span class="rec-dot ${st.paused ? 'paused' : ''}"></span>
            <span class="rec-timer" id="recLiveTimer">${recFormatMs(st.elapsed_ms)}</span>
            <div class="rec-bars" id="recLiveBars" aria-hidden="true">
              ${(st.bands || [0,0,0,0,0]).map(b => `<i style="height:${Math.max(4, Math.round(Math.min(100, b / 10) * 0.22))}px"></i>`).join('')}
            </div>
            <span class="rec-pill accent">${recSourceLabel(st.source)}</span>
            ${st.pending_chunks > 0 ? `<span class="rec-pill">转写中 ${st.pending_chunks}</span>` : ''}
          </div>
          <div class="rec-hero-right">
            <button type="button" class="btn" id="btnRecMarker">★ 标重点${(st.markers && st.markers.length) ? ` (${st.markers.length})` : ''}</button>
            <button type="button" class="btn" id="btnRecPause">${st.paused ? '继续' : '暂停'}</button>
            <button type="button" class="btn btn-primary" id="btnRecStop" ${rec.stopping ? 'disabled' : ''}>${rec.stopping ? '收尾中…' : '结束并保存'}</button>
          </div>
        </div>
        <div class="rec-live-feed">
          ${(st.recent_segments && st.recent_segments.length)
            ? st.recent_segments.map(seg => `
                <div class="rec-seg ${seg.starred ? 'starred' : ''}">
                  <span class="rec-seg-ts">${recFormatMs(seg.start_ms)}</span>
                  ${seg.speaker ? `<span class="rec-pill ${seg.speaker === '对方' ? 'other' : 'accent'}">${escapeHtml(seg.speaker)}</span>` : ''}
                  <div class="rec-seg-body">${escapeHtml(seg.text)}</div>
                </div>
              `).join('')
            : `<div class="rec-live-empty">${st.last_error ? escapeHtml(st.last_error) : '正在收音，停顿后实时出字…'}</div>`}
        </div>
      </div>
    ` : `
      <div class="rec-hero-card">
        <div class="rec-hero-row">
          <div class="rec-hero-left">
            <div class="segmented" role="radiogroup" aria-label="录音音源">
              <button type="button" class="seg-btn ${src === 'both' ? 'active' : ''}" data-rec-source="both">双路会议</button>
              <button type="button" class="seg-btn ${src === 'mic' ? 'active' : ''}" data-rec-source="mic">仅麦克风</button>
              <button type="button" class="seg-btn ${src === 'system' ? 'active' : ''}" data-rec-source="system">系统声音</button>
            </div>
            <span class="kbd-group" aria-hidden="true"><kbd>Alt</kbd><span class="kbd-plus">+</span><kbd>N</kbd></span>
          </div>
          <div class="rec-hero-right">
            <input type="file" id="recImportInput" accept="audio/*,video/mp4,video/webm" style="display:none" />
            <button type="button" class="btn" id="btnRecImport" ${rec.importing ? 'disabled' : ''}>${rec.importing ? '导入转写中…' : '导入音视频'}</button>
            <button type="button" class="btn btn-primary" id="btnRecStart">开始录音</button>
          </div>
        </div>
      </div>
    `;

    if (doc) {
      const segs = Array.isArray(doc.segments) ? doc.segments : [];
      const shownSegs = rec.starOnly ? segs.filter(s => s.starred) : segs;
      const summaryKind = doc.summary_kind || 'meeting';
      const engines = rec.retryEngines || [];
      return `
        <div class="panel-subtab-pane" data-ai-pane="recorder">
          <div class="section-group">${heroCard}</div>
          <div class="section-group">
            <div class="rec-detail-bar">
              <div class="rec-detail-title-wrap">
                <button type="button" class="btn" id="btnRecBack">返回列表</button>
                <input type="text" class="rec-title-input" id="recTitleInput" value="${escapeHtml(doc.meta.title || '')}" />
              </div>
              <div class="rec-hero-right">
                <button type="button" class="btn" id="btnRecExportHtml">导出网页</button>
                <button type="button" class="btn" id="btnRecExportMd">导出 MD</button>
                ${engines.length ? `
                  <select class="select-trigger" id="recRetryEngine" aria-label="换引擎重转" style="height:30px;padding:0 8px;">
                    <option value="">换引擎重转…</option>
                    ${engines.map(e => `<option value="${escapeHtml(e.key)}">${escapeHtml(e.label)}</option>`).join('')}
                  </select>
                ` : ''}
                <button type="button" class="btn" id="btnRecDeleteDoc">删除</button>
              </div>
            </div>

            <div class="rec-audio-bar">
              <button type="button" class="btn" id="btnRecLoadAudio" style="${rec.audioDocId === doc.meta.id && _recorderAudioBlobUrl ? 'display:none' : ''}">加载原音播放</button>
              <audio class="rec-audio-el" id="recAudioPlayer" controls style="${rec.audioDocId === doc.meta.id && _recorderAudioBlobUrl ? '' : 'display:none'}" src="${rec.audioDocId === doc.meta.id && _recorderAudioBlobUrl ? _recorderAudioBlobUrl : ''}"></audio>
              <span class="rec-pill">${recFormatMs(doc.meta.duration_ms)}</span>
              <span class="rec-pill">${recSourceLabel(doc.meta.source)}</span>
              ${doc.meta.engine_label ? `<span class="rec-pill">${escapeHtml(doc.meta.engine_label)}</span>` : ''}
            </div>

            <div class="rec-card" style="margin-bottom:14px;">
              <div class="rec-card-head">
                <span class="rec-card-title">AI 纪要</span>
                <div class="rec-tpl-row">
                  <button type="button" class="btn ${summaryKind === 'meeting' && doc.summary_md ? 'btn-primary' : ''}" data-rec-sum="meeting" ${rec.summarizing ? 'disabled' : ''}>会议纪要</button>
                  <button type="button" class="btn ${summaryKind === 'todos' && doc.summary_md ? 'btn-primary' : ''}" data-rec-sum="todos" ${rec.summarizing ? 'disabled' : ''}>行动待办</button>
                  <button type="button" class="btn ${summaryKind === 'topics' && doc.summary_md ? 'btn-primary' : ''}" data-rec-sum="topics" ${rec.summarizing ? 'disabled' : ''}>按主题归类</button>
                  <button type="button" class="btn ${summaryKind === 'brief' && doc.summary_md ? 'btn-primary' : ''}" data-rec-sum="brief" ${rec.summarizing ? 'disabled' : ''}>极简摘要</button>
                  ${doc.summary_md ? `<button type="button" class="btn" id="btnRecCopySummary">复制纪要</button>` : ''}
                </div>
              </div>
              ${rec.summarizing
                ? `<div class="rec-live-empty">正在提炼纪要…</div>`
                : (doc.summary_md
                    ? `<div class="rec-summary-body">${recRenderMarkdown(doc.summary_md)}</div>`
                    : `<div class="rec-live-empty">点击上方模板一键生成结构化纪要</div>`)}
              <form class="rec-qa-form" id="recQaForm">
                <input type="text" class="rec-qa-input" id="recQaInput" placeholder="追问这份录音（如：提到了哪些截止时间？帮我改成周报）" ${rec.asking ? 'disabled' : ''} />
                <button type="submit" class="btn" ${rec.asking ? 'disabled' : ''}>${rec.asking ? '思考中…' : '提问'}</button>
              </form>
              ${(doc.qa_history && doc.qa_history.length) ? `
                <div class="rec-qa-list">
                  ${doc.qa_history.slice().reverse().map(qa => `
                    <div class="rec-qa-item">
                      <div class="rec-qa-q">${escapeHtml(qa.question)}</div>
                      <div class="rec-qa-a">${escapeHtml(qa.answer)}</div>
                    </div>
                  `).join('')}
                </div>
              ` : ''}
            </div>

            <div class="rec-card">
              <div class="rec-card-head">
                <span class="rec-card-title">逐字稿（${shownSegs.length} 段）</span>
                <div class="rec-tpl-row">
                  <button type="button" class="btn ${rec.starOnly ? 'btn-primary' : ''}" id="btnRecFilterStar">★ 仅重点 (${doc.meta.starred_count || 0})</button>
                  <button type="button" class="btn" id="btnRecCopyTranscript">复制全文</button>
                </div>
              </div>
              ${shownSegs.length ? shownSegs.map(seg => `
                <div class="rec-seg ${seg.starred ? 'starred' : ''}">
                  <button type="button" class="rec-seg-ts" data-rec-seek="${(seg.start_ms / 1000).toFixed(2)}" title="从此处播放">${recFormatMs(seg.start_ms)}</button>
                  ${seg.speaker ? `<span class="rec-pill ${seg.speaker === '对方' ? 'other' : 'accent'}">${escapeHtml(seg.speaker)}</span>` : ''}
                  <div class="rec-seg-body">${escapeHtml(seg.text)}</div>
                  <button type="button" class="rec-seg-star ${seg.starred ? 'on' : ''}" data-rec-star="${seg.id}" title="标记重点">★</button>
                </div>
              `).join('') : `<div class="rec-empty">暂无片段</div>`}
            </div>
          </div>
        </div>
      `;
    }

    const items = Array.isArray(rec.items) ? rec.items : [];
    return `
      <div class="panel-subtab-pane" data-ai-pane="recorder">
        <div class="section-group">${heroCard}</div>
        <div class="section-group">
          <div class="rec-list-head">
            <span class="section-label" style="margin:0;"><span>录音归档（${items.length}）</span></span>
            <input type="text" class="rec-search-input" id="recSearchInput" value="${escapeHtml(rec.query || '')}" placeholder="搜索标题或内容…" />
          </div>
          <div class="card">
            ${items.length ? items.map(it => `
              <div class="rec-item-row" data-rec-open="${escapeHtml(it.id)}">
                <div class="rec-item-main">
                  <div class="rec-item-title-line">
                    <span class="rec-item-title">${escapeHtml(it.title)}</span>
                    <span class="rec-pill">${recSourceLabel(it.source)}</span>
                    ${it.summary_ready ? `<span class="rec-pill accent">已有纪要</span>` : ''}
                  </div>
                  <div class="rec-item-meta">
                    <span>${recFormatMs(it.duration_ms)}</span>
                    <span>${it.segment_count || 0} 段</span>
                    ${it.starred_count ? `<span>★ ${it.starred_count}</span>` : ''}
                  </div>
                  ${it.preview ? `<div class="rec-item-preview">${escapeHtml(it.preview)}</div>` : ''}
                </div>
                <button type="button" class="btn" data-rec-del="${escapeHtml(it.id)}">删除</button>
              </div>
            `).join('') : `<div class="rec-empty">暂无录音记录</div>`}
          </div>
        </div>
      </div>
    `;
  }

  function bindRecorderEvents(root) {
    if (state.tab !== 'ai' || state.aiSubTab !== 'recorder') {
      stopRecorderPoll();
      return;
    }
    if (!state.recorder.loadedOnce) {
      state.recorder.loadedOnce = true;
      refreshRecorderData(true);
    }
    ensureRecorderPoll();

    root.querySelectorAll('[data-rec-source]').forEach(btn => {
      btn.onclick = () => {
        state.recorder.source = btn.dataset.recSource || 'both';
        render();
      };
    });

    const btnStart = $('#btnRecStart');
    if (btnStart) {
      btnStart.onclick = async () => {
        const res = await rpc('recorder_start', { source: state.recorder.source || 'both' });
        if (res && res.ok && res.data) {
          state.recorder.status = res.data;
          state.recorder.activeDoc = null;
          showToast('AI 录音笔已开始');
          render();
        } else {
          showToast((res && res.error) || '启动录音失败');
        }
      };
    }

    const btnPause = $('#btnRecPause');
    if (btnPause) {
      btnPause.onclick = async () => {
        const res = await rpc('recorder_pause', {});
        if (res && res.ok && res.data) {
          state.recorder.status = res.data;
          render();
        }
      };
    }

    const btnMarker = $('#btnRecMarker');
    if (btnMarker) {
      btnMarker.onclick = async () => {
        const res = await rpc('recorder_marker', {});
        if (res && res.ok && res.data) {
          state.recorder.status = res.data;
          showToast('已标记重点');
          render();
        }
      };
    }

    const btnStop = $('#btnRecStop');
    if (btnStop) {
      btnStop.onclick = async () => {
        state.recorder.stopping = true;
        render();
        const res = await rpc('recorder_stop', {});
        state.recorder.stopping = false;
        if (res && res.ok && res.data) {
          state.recorder.status = { active: false };
          state.recorder.activeDoc = res.data;
          showToast('录音已保存');
          await refreshRecorderData(true);
        } else {
          showToast((res && res.error) || '停止录音失败');
          render();
        }
      };
    }

    const btnImport = $('#btnRecImport');
    const importInput = $('#recImportInput');
    if (btnImport && importInput) {
      btnImport.onclick = () => importInput.click();
      importInput.onchange = () => {
        const f = importInput.files && importInput.files[0];
        if (f) importAudioFileToRecorder(f);
        importInput.value = '';
      };
    }

    const searchInput = $('#recSearchInput');
    if (searchInput) {
      let t = null;
      searchInput.oninput = () => {
        state.recorder.query = searchInput.value;
        clearTimeout(t);
        t = setTimeout(() => refreshRecorderData(true), 220);
      };
    }

    root.querySelectorAll('[data-rec-open]').forEach(row => {
      row.onclick = (e) => {
        if (e.target && e.target.closest('[data-rec-del]')) return;
        openRecorderDoc(row.dataset.recOpen);
      };
    });

    root.querySelectorAll('[data-rec-del]').forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const id = btn.dataset.recDel;
        openConfirm('删除录音', '删除后音频文件与逐字稿将一并移除，无法恢复。', '删除', async () => {
          await rpc('recorder_delete', { id });
          if (state.recorder.activeDoc && state.recorder.activeDoc.meta.id === id) {
            state.recorder.activeDoc = null;
          }
          showToast('已删除');
          await refreshRecorderData(true);
        });
      };
    });

    const doc = state.recorder.activeDoc;
    if (!doc) return;
    const docId = doc.meta.id;

    const btnBack = $('#btnRecBack');
    if (btnBack) {
      btnBack.onclick = () => {
        state.recorder.activeDoc = null;
        render();
      };
    }

    const titleInput = $('#recTitleInput');
    if (titleInput) {
      titleInput.onblur = async () => {
        const v = titleInput.value.trim();
        if (!v || v === doc.meta.title) return;
        const res = await rpc('recorder_rename', { id: docId, title: v });
        if (res && res.ok && res.data) {
          state.recorder.activeDoc = res.data;
          await refreshRecorderData(true);
          showToast('标题已更新');
        }
      };
      titleInput.onkeydown = (e) => { if (e.key === 'Enter') titleInput.blur(); };
    }

    const btnLoadAudio = $('#btnRecLoadAudio');
    if (btnLoadAudio) {
      btnLoadAudio.onclick = () => ensureRecorderAudioLoaded(docId, null);
    }

    root.querySelectorAll('[data-rec-seek]').forEach(btn => {
      btn.onclick = () => ensureRecorderAudioLoaded(docId, parseFloat(btn.dataset.recSeek) || 0);
    });

    root.querySelectorAll('[data-rec-star]').forEach(btn => {
      btn.onclick = async () => {
        const segId = Number(btn.dataset.recStar);
        const res = await rpc('recorder_toggle_star', { id: docId, seg_id: segId });
        if (res && res.ok && res.data) {
          state.recorder.activeDoc = res.data;
          render();
        }
      };
    });

    const btnFilterStar = $('#btnRecFilterStar');
    if (btnFilterStar) {
      btnFilterStar.onclick = () => {
        state.recorder.starOnly = !state.recorder.starOnly;
        render();
      };
    }

    root.querySelectorAll('[data-rec-sum]').forEach(btn => {
      btn.onclick = async () => {
        const kind = btn.dataset.recSum || 'meeting';
        state.recorder.summarizing = true;
        render();
        const res = await rpc('recorder_summary', { id: docId, kind });
        state.recorder.summarizing = false;
        if (res && res.ok && res.data) {
          state.recorder.activeDoc = res.data;
          showToast('AI 纪要已生成');
          await refreshRecorderData(true);
        } else {
          showToast((res && res.error) || '生成纪要失败');
          render();
        }
      };
    });

    const qaForm = $('#recQaForm');
    if (qaForm) {
      qaForm.onsubmit = async (e) => {
        e.preventDefault();
        const input = $('#recQaInput');
        const q = (input && input.value || '').trim();
        if (!q) return;
        state.recorder.asking = true;
        render();
        const res = await rpc('recorder_ask', { id: docId, question: q });
        state.recorder.asking = false;
        if (res && res.ok && res.data) {
          state.recorder.activeDoc = res.data;
        } else {
          showToast((res && res.error) || '追问失败');
        }
        render();
      };
    }

    const btnCopySum = $('#btnRecCopySummary');
    if (btnCopySum) {
      btnCopySum.onclick = async () => {
        await rpc('voice_history_copy', { text: doc.summary_md || '' });
        showToast('纪要已复制');
      };
    }

    const btnCopyAll = $('#btnRecCopyTranscript');
    if (btnCopyAll) {
      btnCopyAll.onclick = async () => {
        const lines = (doc.segments || []).map(s => `[${recFormatMs(s.start_ms)}] ${s.speaker ? s.speaker + '：' : ''}${s.text}`);
        await rpc('voice_history_copy', { text: lines.join('\n') });
        showToast('完整逐字稿已复制');
      };
    }

    const btnExpHtml = $('#btnRecExportHtml');
    if (btnExpHtml) {
      btnExpHtml.onclick = async () => {
        const res = await rpc('recorder_export', { id: docId, format: 'html' });
        if (res && res.ok && res.data) {
          showToast(`已导出网页到桌面`);
        } else {
          showToast((res && res.error) || '导出失败');
        }
      };
    }

    const btnExpMd = $('#btnRecExportMd');
    if (btnExpMd) {
      btnExpMd.onclick = async () => {
        const res = await rpc('recorder_export', { id: docId, format: 'md' });
        if (res && res.ok && res.data) {
          showToast('已导出 Markdown 到桌面');
        } else {
          showToast((res && res.error) || '导出失败');
        }
      };
    }

    const retrySel = $('#recRetryEngine');
    if (retrySel) {
      retrySel.onchange = async () => {
        const eng = retrySel.value;
        if (!eng) return;
        retrySel.disabled = true;
        showToast('正在用所选引擎重新转写…');
        const res = await rpc('recorder_retranscribe', { id: docId, engine: eng });
        retrySel.disabled = false;
        retrySel.value = '';
        if (res && res.ok && res.data) {
          state.recorder.activeDoc = res.data;
          showToast('换引擎重转完成');
          await refreshRecorderData(true);
        } else {
          showToast((res && res.error) || '重转失败');
        }
      };
    }

    const btnDelDoc = $('#btnRecDeleteDoc');
    if (btnDelDoc) {
      btnDelDoc.onclick = () => {
        openConfirm('删除录音', '删除后音频文件与逐字稿将一并移除，无法恢复。', '删除', async () => {
          await rpc('recorder_delete', { id: docId });
          state.recorder.activeDoc = null;
          showToast('已删除');
          await refreshRecorderData(true);
        });
      };
    }
  }
