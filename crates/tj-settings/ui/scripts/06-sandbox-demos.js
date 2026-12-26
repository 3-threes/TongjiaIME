  /* ==================== 实时试打 ==================== */
  async function runSandboxQuery() {
    const raw = ($('#sandboxInput').value || '').trim();
    state.sandboxRaw = raw;
    const box = $('#sandboxCands');
    if (!raw) {
      box.innerHTML = '<span class="sandbox-empty">输入拼音字母后立即返回真实引擎候选排序</span>';
      return;
    }
    const res = await rpc('preview_query', { raw });
    if (!res.ok || !Array.isArray(res.data) || res.data.length === 0) {
      box.innerHTML = '<span class="sandbox-empty">暂无匹配候选</span>';
      return;
    }
    box.innerHTML = res.data.map((c, idx) => `
      <span class="cand-chip ${idx === 0 ? 'first' : ''}">
        <span class="idx">${idx + 1}</span>
        <span>${escapeHtml(c.word)}</span>
        ${c.comment ? `<span class="comment">${escapeHtml(c.comment)}</span>` : ''}
      </span>
    `).join('');
  }

  /* ==================== 全局事件与初始化 ==================== */
  document.addEventListener('mousedown', (e) => {
    // 窗口拖拽区：只在空白处或标题文字按下左键触发，绝不拦截按钮和输入框
    if (e.button === 0 && e.target.closest('[data-drag="true"]') && !e.target.closest('button, input, textarea')) {
      postWindowCmd('drag');
    }
    if (state.dropdownOpen && !e.target.closest('[data-scheme-drop]')) {
      state.dropdownOpen = null;
      document.querySelectorAll('[data-scheme-menu]').forEach(m => m.classList.remove('open'));
    }
    if (state.voiceLangOpen && !e.target.closest('#voiceLangDropWrap')) {
      state.voiceLangOpen = false;
      const menu = $('#voiceLangMenu');
      if (menu) menu.classList.remove('open');
    }
    if (state.voiceStyleOpen && !e.target.closest('#voiceStyleDropWrap')) {
      state.voiceStyleOpen = false;
      const menu = $('#voiceStyleMenu');
      if (menu) menu.classList.remove('open');
    }
    if (state.voiceTransOpen && !e.target.closest('#voiceTransDropWrap')) {
      state.voiceTransOpen = false;
      const menu = $('#voiceTransMenu');
      if (menu) menu.classList.remove('open');
    }
    if (state.aiProviderDropOpen && !e.target.closest('#aiProviderDropWrap')) {
      state.aiProviderDropOpen = false;
      const menu = $('#aiProviderMenu');
      if (menu) menu.classList.remove('open');
    }
    if (state.aiModelDropOpen && !e.target.closest('#aiModelDropWrap')) {
      state.aiModelDropOpen = false;
      const menu = $('#aiModelMenu');
      if (menu) menu.classList.remove('open');
    }
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && (state.aiProviderDropOpen || state.aiModelDropOpen)) {
      state.aiProviderDropOpen = false;
      state.aiModelDropOpen = false;
      const pm = $('#aiProviderMenu');
      if (pm) pm.classList.remove('open');
      const mm = $('#aiModelMenu');
      if (mm) mm.classList.remove('open');
    }
  });

  $('#btnMin').onclick = () => postWindowCmd('minimize');
  $('#btnClose').onclick = () => {
    if (state.data && (isAiDraftDirty('text') || isAiDraftDirty('voice'))) {
      openConfirm('有未保存的 AI 接口更改', '关闭窗口将放弃尚未保存的接口地址、模型或密钥草稿。', '仍要关闭', () => {
        postWindowCmd('close');
      });
      return;
    }
    postWindowCmd('close');
  };
  $('#backBtn').onclick = () => {
    state.fuzzySubpage = false;
    $('#scrollBody').scrollTop = 0;
    render();
  };

  const searchInput = $('#searchInput');
  const searchClear = $('#searchClear');
  searchInput.oninput = () => {
    state.search = searchInput.value;
    searchClear.classList.toggle('show', state.search.length > 0);
    render();
  };
  searchClear.onclick = () => {
    state.search = '';
    searchInput.value = '';
    searchClear.classList.remove('show');
    render();
  };

  $('#sandboxToggle').onclick = () => {
    state.sandboxOpen = !state.sandboxOpen;
    $('#sandboxToggle').classList.toggle('active', state.sandboxOpen);
    $('#sandboxDrawer').classList.toggle('open', state.sandboxOpen);
    if (state.sandboxOpen) {
      $('#sandboxInput').focus();
    }
  };
  $('#sandboxInput').oninput = runSandboxQuery;
  $('#sandboxClear').onclick = () => {
    $('#sandboxInput').value = '';
    runSandboxQuery();
    $('#sandboxInput').focus();
  };

  /* ==================== 功能行悬浮动态演示引擎 ==================== */
  const demoPopoverEl = $('#demoPopover');
  const demoReducedMotion = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  function todayDateStrings() {
    const d = new Date();
    const y = d.getFullYear();
    const m = d.getMonth() + 1;
    const day = d.getDate();
    const pad = (n) => String(n).padStart(2, '0');
    const hh = pad(d.getHours());
    const mm = pad(d.getMinutes());
    const ss = pad(d.getSeconds());
    const zhDigits = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    const zhYear = String(y).split('').map(c => zhDigits[Number(c)] || c).join('');
    const zhNum = (n) => {
      if (n <= 9) return ['', '一', '二', '三', '四', '五', '六', '七', '八', '九'][n];
      if (n === 10) return '十';
      if (n < 20) return '十' + zhDigits[n - 10];
      if (n === 20) return '二十';
      if (n < 30) return '二十' + zhDigits[n - 20];
      if (n === 30) return '三十';
      return '三十一';
    };
    const wdZh = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'][d.getDay()];
    const wdShort = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'][d.getDay()];
    const wdEn = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'][d.getDay()];
    const wdEnShort = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'][d.getDay()];
    return {
      dateMenu: [
        `${y}年${m}月${day}日`,
        `${y}-${pad(m)}-${pad(day)}`,
        `${y}/${pad(m)}/${pad(day)}`,
        `${y}.${pad(m)}.${pad(day)}`,
        `${y}${pad(m)}${pad(day)}`,
        `${zhYear}年${zhNum(m)}月${zhNum(day)}日`,
      ],
      timeMenu: [
        `${y}年${m}月${day}日${hh}:${mm}:${ss}`,
        `${y}-${pad(m)}-${pad(day)} ${hh}:${mm}:${ss}`,
        `${y}${pad(m)}${pad(day)}${hh}${mm}${ss}`,
        `${hh}:${mm}:${ss}`,
        `${hh}:${mm}`,
      ],
      weekdayMenu: [
        wdZh,
        wdShort,
        wdEn,
        wdEnShort,
        `${y}年${m}月${day}日 ${wdZh}`,
      ],
    };
  }

  const DEMO_ICON_SVG = {
    calendar: '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="16" rx="3"/><path d="M8 3v4M16 3v4M3 10h18"/></svg>',
    clock: '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/></svg>',
  };

  function makeTypingSteps(seq, finalHoldMs = 1500) {
    const out = [];
    for (let i = 0; i < seq.length; i++) {
      const s = seq[i];
      out.push({
        committed: s.committed || '',
        strike: Boolean(s.strike),
        preedit: s.preedit || '',
        tail: s.tail || '',
        keycap: s.keycap || '',
        cands: s.cands || null,
        qmenu: s.qmenu || null,
        active: s.active ?? 0,
        apps: s.apps || null,
        ms: s.ms || (i === seq.length - 1 ? finalHoldMs : 120),
      });
    }
    return out;
  }

  function getFeatureDemo(key) {
    const td = todayDateStrings();
    switch (key) {
      case 'typo':
        return {
          tag: '实时纠错',
          caption: '少打、错键或邻键误触自动纠正为高置信词',
          frames: makeTypingSteps([
            { preedit: 'c', cands: [{ t: '从' }, { t: '才' }], ms: 130 },
            { preedit: 'chan', cands: [{ t: '产' }, { t: '禅' }], ms: 130 },
            { preedit: 'chan\'p', cands: [{ t: '产品' }, { t: '唱片' }], ms: 140 },
            { preedit: 'chan\'pn\'m', cands: [{ t: '产品名' }, { t: '产品吗' }, { t: '产品么' }], ms: 950 },
            { preedit: 'chan\'pn\'m', keycap: 'Space', cands: [{ t: '产品名' }, { t: '产品吗' }, { t: '产品么' }], ms: 340 },
            { committed: '产品名', cands: null, ms: 1250 },
          ]),
        };
      case 'correction_pinyin':
        return {
          tag: '纠错标注',
          caption: '发生拼写纠正时在词尾显示正确拼音，一眼核对',
          frames: makeTypingSteps([
            { preedit: 'ni', cands: [{ t: '你' }, { t: '呢' }], ms: 140 },
            { preedit: 'ni\'h', cands: [{ t: '你好' }, { t: '你和' }], ms: 130 },
            { preedit: 'ni\'ha', cands: [{ t: '你好' }, { t: '你哈' }], ms: 130 },
            { preedit: 'ni\'hap', cands: [{ t: '你好', cmt: 'ni hao' }, { t: '泥嚎', cmt: 'ni hao' }], ms: 1700 },
          ]),
        };
      case 'mixed_english':
        return {
          tag: '中英直出',
          caption: '无需切换英文模式，直接输入常用英文词与中英混搭词',
          frames: makeTypingSteps([
            { preedit: 'b\'zh', cands: [{ t: '保证' }, { t: '不知' }], ms: 140 },
            { preedit: 'b\'zhan', cands: [{ t: 'B站' }, { t: '爆炸呢' }, { t: '不' }], ms: 1200 },
            { preedit: 'vsc', cands: [{ t: 'VSCode' }], ms: 150 },
            { preedit: 'vscode', cands: [{ t: 'VSCode' }, { t: 'vscode' }], ms: 1300 },
          ]),
        };
      case 'emoji_kaomoji':
        return {
          tag: '表情联想',
          caption: '输入情绪或日常词汇，在第 3 位温和浮现颜文字与 Emoji',
          frames: makeTypingSteps([
            { preedit: 'kai', cands: [{ t: '开' }, { t: '凯' }], ms: 140 },
            { preedit: 'kai\'x', cands: [{ t: '开心' }, { t: '开学' }], ms: 140 },
            { preedit: 'kai\'xin', cands: [{ t: '开心' }, { t: '开新' }, { t: '~\\(≥▽≤)/~' }, { t: '😊' }], ms: 1050 },
            { preedit: 'kai\'xin', active: 3, keycap: '4', cands: [{ t: '开心' }, { t: '开新' }, { t: '~\\(≥▽≤)/~' }, { t: '😊' }], ms: 420 },
            { committed: '开心 😊', cands: null, ms: 1250 },
          ]),
        };
      case 'fuzzy':
        return {
          tag: '平翘舌 / 前后鼻',
          caption: '允许常见近音互容，例如平翘舌 s↔sh、前后鼻 n↔ng',
          frames: makeTypingSteps([
            { preedit: 'si', cands: [{ t: '四' }, { t: '是' }, { t: '思' }], ms: 190 },
            { preedit: 'si\'sh', cands: [{ t: '事实' }, { t: '四十' }], ms: 170 },
            { preedit: 'si\'shi', cands: [{ t: '事实' }, { t: '四十' }, { t: '时事', cmt: 'shi shi' }], ms: 1650 },
          ]),
        };
      case 'en_gloss':
        return {
          tag: '36.5 万词典',
          caption: '候选英文词旁附带离线简明中文释义，边打边确认词义',
          frames: makeTypingSteps([
            { preedit: 'app', cands: [{ t: 'app', cmt: 'n. 应用' }, { t: 'Apple' }], ms: 180 },
            { preedit: 'appl', cands: [{ t: 'Apple', cmt: 'n. 苹果' }], ms: 160 },
            { preedit: 'apple', cands: [{ t: 'Apple', cmt: 'n. 苹果' }, { t: 'apples' }], ms: 1700 },
          ]),
        };
      case 'backspace_revert':
        return {
          tag: '防误学自愈',
          caption: '刚选错词立刻退格删除，自动撤回刚才误增的词频权重',
          frames: makeTypingSteps([
            { committed: '文金', cands: null, ms: 650 },
            { committed: '文金', strike: true, keycap: '⌫ 退格', cands: null, ms: 600 },
            { preedit: 'wen\'jin', cands: [{ t: '文件', cmt: '已回撤降权' }, { t: '文金' }], ms: 1550 },
          ]),
        };
      case 'auto_adapt':
        return {
          tag: '越打越顺手',
          caption: '常选靠后候选或跳过旧词时，离线自动调高常用词排序',
          frames: makeTypingSteps([
            { preedit: 'tong\'jia', active: 0, cands: [{ t: '同价' }, { t: '桐家' }, { t: '通假' }], ms: 700 },
            { preedit: 'tong\'jia', active: 1, keycap: '2 选词', cands: [{ t: '同价' }, { t: '桐家' }, { t: '通假' }], ms: 580 },
            { committed: '桐家', cands: null, ms: 520 },
            { preedit: 'tong\'jia', active: 0, keycap: '下次输入', cands: [{ t: '桐家', cmt: '↑ 升至首位' }, { t: '同价' }, { t: '通假' }], ms: 1650 },
          ]),
        };
      case 'local_learning':
        return {
          tag: 'Beta · 本机离线',
          caption: '仅在本机记录选词特征，闲时轻量训练个人重排模型',
          frames: makeTypingSteps([
            { preedit: 'kai\'hui', active: 0, cands: [{ t: '开会' }, { t: '开会同步' }, { t: '开回' }], ms: 680 },
            { preedit: 'kai\'hui', active: 1, keycap: '个人习惯', cands: [{ t: '开会' }, { t: '开会同步' }, { t: '开回' }], ms: 560 },
            { preedit: 'kai\'hui', active: 0, keycap: '本机重排', cands: [{ t: '开会同步', cmt: '个人首选' }, { t: '开会' }, { t: '开回' }], ms: 1650 },
          ]),
        };
      case 'shape_mix':
        return {
          tag: '形音混输',
          caption: '忘了字根时直接打拼音，形码与拼音候选同栏无缝补位',
          frames: makeTypingSteps([
            { preedit: 'ggtt', active: 0, cands: [{ t: '五笔', cmt: '形码' }], ms: 780 },
            { preedit: 'wubi', active: 0, keycap: '直打拼音', cands: [{ t: '五笔', cmt: 'ggtt' }, { t: '无比' }], ms: 1550 },
          ]),
        };
      case 'shape_auto_commit':
        return {
          tag: '唯一码直出',
          caption: '打满码长且仅有一个候选时自动上屏，省去空格确认',
          frames: makeTypingSteps([
            { preedit: 'ggtt', active: 0, cands: [{ t: '五笔', cmt: '唯一' }], ms: 560 },
            { committed: '五笔', keycap: '自动上屏', cands: null, ms: 1450 },
          ]),
        };
      case 'game_guard':
        return {
          tag: '全屏防误触',
          caption: '全屏游戏锁定英文且禁单按 Shift 误切，按 Ctrl+Space 随时切中英',
          frames: [
            { apps: [{ name: '全屏游戏', mode: '英 · 锁定', active: true }, { name: '微信', mode: '中' }], ms: 1100 },
            { apps: [{ name: '全屏游戏', mode: 'Shift 忽略', active: true }, { name: '微信', mode: '中' }], ms: 950 },
            { apps: [{ name: '全屏游戏', mode: 'Ctrl+Space → 中', active: true }, { name: '微信', mode: '中' }], ms: 1350 },
          ],
        };
      case 'app_aware':
        return {
          tag: '切窗自动恢复',
          caption: '按应用记住中英文状态，切换窗口无需手动反复按 Shift',
          frames: [
            { apps: [{ name: 'VS Code', mode: '英', active: true }, { name: '微信', mode: '中' }, { name: '终端', mode: '英' }], ms: 1100 },
            { apps: [{ name: 'VS Code', mode: '英' }, { name: '微信', mode: '中', active: true }, { name: '终端', mode: '英' }], ms: 1100 },
            { apps: [{ name: 'VS Code', mode: '英' }, { name: '微信', mode: '中' }, { name: '终端', mode: '英', active: true }], ms: 1100 },
          ],
        };
      case 'pinyin_row':
        return {
          tag: '歧义高亮',
          caption: '候选词上方显示切分拼音，歧义音节与混输英文段自动标亮',
          frames: makeTypingSteps([
            { preedit: 'tong\'jia\'fang\'an', active: 0, cands: [{ t: '桐家方案' }, { t: '桐家反感' }], ms: 1050 },
            { preedit: 'shu\'r\'f\'logo', active: 0, cands: [{ t: '输入法logo' }, { t: '输入法' }], ms: 1450 },
          ]),
        };
      case 'floating_toolbar':
        return {
          tag: '桌面浮条',
          caption: '可自由拖动的迷你状态胶囊，一键切中英、语音、输入板与剪贴板',
          frames: [
            { apps: [{ name: '语音', mode: 'Alt' }, { name: '输入板', mode: 'Alt+V', active: true }, { name: '剪贴板', mode: 'Alt+W' }, { name: '中', mode: '切' }], ms: 1100 },
            { apps: [{ name: '语音', mode: 'Alt' }, { name: '输入板', mode: 'Alt+V' }, { name: '剪贴板', mode: 'Alt+W', active: true }, { name: '中', mode: '切' }], ms: 1100 },
            { apps: [{ name: '语音', mode: 'Alt' }, { name: '输入板', mode: 'Alt+V' }, { name: '剪贴板', mode: 'Alt+W' }, { name: '英', mode: '切', active: true }], ms: 1100 },
          ],
        };
      case 'neural_rerank':
        return {
          tag: '离线语义重排',
          caption: '结合整句上下文语义重排候选，长句表达更自然准确',
          frames: makeTypingSteps([
            { preedit: 'ta\'shuo\'de\'hen\'you\'dao\'li', active: 1, cands: [{ t: '她说的很有倒立' }, { t: '她说的很有道理' }], ms: 760 },
            { preedit: 'ta\'shuo\'de\'hen\'you\'dao\'li', active: 0, keycap: '语义重排', cands: [{ t: '她说的很有道理', cmt: '首选' }, { t: '她说的很有倒立' }], ms: 1600 },
          ]),
        };
      case 'datetime':
        return {
          tag: '二级多格式菜单',
          caption: '输入 rq / sj / xq 选第 2 位，展开竖向多格式日期/时间/星期菜单',
          frames: makeTypingSteps([
            { preedit: 'r\'q', cands: [{ t: '人群' }, { t: '日期', icon: 'calendar' }, { t: '热情' }], ms: 720 },
            { preedit: 'r\'q', active: 1, keycap: '2', cands: [{ t: '人群' }, { t: '日期', icon: 'calendar' }, { t: '热情' }], ms: 380 },
            { preedit: 'r\'q', qmenu: td.dateMenu, active: 0, ms: 1650 },
            { preedit: 's\'j', cands: [{ t: '时间' }, { t: '时间', icon: 'clock' }, { t: '数据' }], ms: 620 },
            { preedit: 's\'j', active: 1, keycap: '2', cands: [{ t: '时间' }, { t: '时间', icon: 'clock' }, { t: '数据' }], ms: 360 },
            { preedit: 's\'j', qmenu: td.timeMenu, active: 0, ms: 1550 },
            { preedit: 'x\'q', active: 1, keycap: '2', cands: [{ t: '需求' }, { t: '星期', icon: 'calendar' }, { t: '心情' }], ms: 460 },
            { preedit: 'x\'q', qmenu: td.weekdayMenu, active: 0, ms: 1450 },
          ]),
        };
      case 'translate':
        return {
          tag: '纯离线互译',
          caption: '输入 fy + 英文或中文拼音，无需联网直接双语互译',
          frames: makeTypingSteps([
            { preedit: 'fy', cands: [{ t: '翻译' }, { t: '反映' }], ms: 160 },
            { preedit: 'fyxigua', cands: [{ t: 'watermelon', cmt: '译 · 西瓜' }, { t: '西瓜', cmt: '原词' }], ms: 1300 },
            { preedit: 'fyapple', cands: [{ t: '苹果', cmt: '译 · apple' }, { t: 'apple' }], ms: 1400 },
          ]),
        };
      case 'vmode':
        return {
          tag: 'V 快捷算盘',
          caption: '以 v 开头支持四则运算、人民币大写、日期格式与单位换算',
          frames: makeTypingSteps([
            { preedit: 'v12', cands: [{ t: '12' }, { t: '壹拾贰元整', cmt: '人民币大写' }], ms: 200 },
            { preedit: 'v12*3', cands: [{ t: '36', cmt: '计算结果' }, { t: '12*3=36' }, { t: '叁拾陆元整' }], ms: 1450 },
            { preedit: 'v10km', cands: [{ t: '10000m', cmt: '米' }, { t: '6.21mi', cmt: '英里' }, { t: '20里' }], ms: 1350 },
          ]),
        };
      case 'umode':
        return {
          tag: '生僻字救星',
          caption: '不认识字怎么读？用 u + 部件拼音拼出字形并附带读音',
          frames: makeTypingSteps([
            { preedit: 'umumu', cands: [{ t: '林', cmt: 'lín · 木木' }, { t: '相' }], ms: 900 },
            { preedit: 'umumumu', cands: [{ t: '森', cmt: 'sēn · 木木木' }], ms: 1200 },
            { preedit: 'uniuniuniu', cands: [{ t: '犇', cmt: 'bēn · 牛牛牛' }], ms: 1350 },
          ]),
        };
      case 'smart_format':
        return {
          tag: '智能补全',
          caption: '输入 @ / https: / 扩展名时自动联想常用邮箱后缀与域名',
          frames: makeTypingSteps([
            { preedit: 'me@f', cands: [{ t: 'me@foxmail.com', cmt: '邮箱' }, { t: 'me@f' }], ms: 1300 },
            { preedit: 'github.', cands: [{ t: 'github.com', cmt: '网址' }, { t: 'github.cn' }, { t: 'github.io' }], ms: 1350 },
          ]),
        };
      case 'slash_dunhao':
        return {
          tag: '中文排版',
          caption: '中文状态下按 / 直接输出顿号「、」，列举更顺手',
          frames: makeTypingSteps([
            { committed: '苹果', cands: null, ms: 380 },
            { committed: '苹果、', keycap: '/', cands: null, ms: 600 },
            { committed: '苹果、香蕉、橘子', cands: null, ms: 1400 },
          ]),
        };
      case 'number_punct':
        return {
          tag: '智能半角',
          caption: '数字后输入小数点或冒号自动保持半角，避免打出 3。14',
          frames: makeTypingSteps([
            { committed: '3', cands: null, ms: 200 },
            { committed: '3.', keycap: '.', cands: null, ms: 300 },
            { committed: '3.14  12:30', cands: null, ms: 1550 },
          ]),
        };
      case 'semicolon_select':
        return {
          tag: '单手快选',
          caption: '右手小指按 ; 直接选第 2 词、按 \' 选第 3 词，不用抬手按数字',
          frames: makeTypingSteps([
            { preedit: 'gong\'shi', active: 0, cands: [{ t: '公式' }, { t: '攻势' }, { t: '公示' }], ms: 740 },
            { preedit: 'gong\'shi', active: 1, keycap: '; 选第 2 位', cands: [{ t: '公式' }, { t: '攻势' }, { t: '公示' }], ms: 580 },
            { committed: '攻势', cands: null, ms: 1300 },
          ]),
        };
      case 'auto_pair':
        return {
          tag: '自动回移光标',
          caption: '打出左引号或左括号时自动补全右半边，光标落入正中',
          frames: makeTypingSteps([
            { committed: '“', tail: '”', keycap: '“', cands: null, ms: 620 },
            { committed: '“桐', tail: '”', cands: null, ms: 220 },
            { committed: '“桐家', tail: '”', cands: null, ms: 1500 },
          ]),
        };
      case 'corner_quotes':
        return {
          tag: '出版级排版',
          caption: '用清朗的直角引号 「」 / 『』 替代弯引号 “”',
          frames: makeTypingSteps([
            { committed: '「', keycap: '"', cands: null, ms: 380 },
            { committed: '「桐家输入法」', cands: null, ms: 1550 },
          ]),
        };
      case 'auto_space':
        return {
          tag: '盘古之白',
          caption: '在汉字与英文或数字之间自动补充恰到好处的半角空格',
          frames: makeTypingSteps([
            { committed: '使用', cands: null, ms: 280 },
            { committed: '使用 Tongjia', cands: null, ms: 480 },
            { committed: '使用 Tongjia 输入法 2026', cands: null, ms: 1550 },
          ]),
        };
      case 'traditional':
        return {
          tag: '词组级繁简',
          caption: '内置 OpenCC 词组级转换（如 軟體 / 頭髮），不机械逐字替换',
          frames: makeTypingSteps([
            { preedit: 'ruan\'jian', cands: [{ t: '軟體' }, { t: '軟件' }], ms: 1150 },
            { preedit: 'tou\'fa', cands: [{ t: '頭髮' }, { t: '頭發' }], ms: 1350 },
          ]),
        };
      case 'cand_motion':
        return {
          tag: '零震动动效',
          caption: '弹出柔光淡入 + 切词高亮胶囊贴轨滑行，文字全程稳固不闪不抖',
          frames: [
            { kind: 'cand_motion', vis: 0, active: 0, keycap: 'tong', ms: 340 },
            { kind: 'cand_motion', vis: 1, active: 0, keycap: '柔光淡入', ms: 820 },
            { kind: 'cand_motion', vis: 1, active: 1, keycap: '↓ / →', ms: 720 },
            { kind: 'cand_motion', vis: 1, active: 2, keycap: '↓ / →', ms: 780 },
            { kind: 'cand_motion', vis: 1, active: 0, keycap: '↑ / ←', ms: 900 },
          ],
        };
      case 'deferred_mode':
        return {
          tag: '免切换直通',
          caption: '',
          frames: makeTypingSteps([
            { committed: 'wo jintian yao gei github.com ti PR', cands: null, ms: 900 },
            { committed: 'wo jintian yao gei github.com ti PR', keycap: state.data?.prefs?.deferred_trigger_key === 'right_alt' ? '右 Alt' : 'Shift + 空格', cands: null, ms: 460 },
            { committed: '我今天要给 github.com 提 PR', cands: [{ t: '1/3 再按切词 · Esc 还原' }], ms: 1650 },
          ]),
        };
      case 'voice_floating_bar':
        return {
          tag: '桌面微浮岛',
          caption: '待机收拢为极简微点，悬停舒展、轻点即展开免提口述，说完自动收拢',
          frames: [
            { kind: 'voice_demo', pill: 'idle', keycap: '常驻底栏', ms: 900 },
            { kind: 'voice_demo', pill: 'hover', keycap: '悬停舒展', ms: 620 },
            { kind: 'voice_demo', pill: 'dictate', bubble: '点击即可免提说话', caret: true, keycap: '轻点开始', ms: 1450 },
            { kind: 'voice_demo', pill: 'think', bubble: '点击即可免提说话', keycap: '点击 ✓', ms: 820 },
            { kind: 'voice_demo', pill: 'done', bubble: '点击即可免提说话。', keycap: '已上屏', ms: 1200 },
          ],
        };
      case 'voice_trigger':
        return {
          tag: '按住 / 点按',
          caption: '长按右 Alt 说话松手即上屏；短按进入免提口述，随时可取消或确认',
          frames: [
            { kind: 'voice_demo', pill: 'idle', keycap: '按住右 Alt', ms: 720 },
            { kind: 'voice_demo', pill: 'hold', bubble: '长按说话松手即出', caret: true, keycap: '按住说话', ms: 1350 },
            { kind: 'voice_demo', pill: 'think', bubble: '长按说话松手即出', keycap: '松手识别', ms: 760 },
            { kind: 'voice_demo', pill: 'idle', keycap: '轻按右 Alt', ms: 620 },
            { kind: 'voice_demo', pill: 'dictate', bubble: '免提长段口述中', caret: true, keycap: '免提口述', ms: 1450 },
            { kind: 'voice_demo', pill: 'done', bubble: '免提长段口述中。', keycap: '完成上屏', ms: 1150 },
          ],
        };
      case 'voice_other_ime':
        return {
          tag: '跨输入法可用',
          caption: '即使当前切在英文或微软拼音，按住右 Alt 仍可直接呼出桐家语音输入',
          frames: [
            { kind: 'voice_demo', apps: [{ name: '微软拼音', mode: 'EN', active: true }, { name: '桐家语音', mode: '待命', active: false }], pill: 'idle', ms: 850 },
            { kind: 'voice_demo', apps: [{ name: '微软拼音', mode: 'EN', active: false }, { name: '桐家语音', mode: '收音', active: true }], pill: 'hold', bubble: '随时按右 Alt 直接说话', caret: true, ms: 1450 },
            { kind: 'voice_demo', apps: [{ name: '微软拼音', mode: 'EN', active: false }, { name: '桐家语音', mode: '上屏', active: true }], pill: 'done', bubble: '随时按右 Alt 直接说话。', ms: 1300 },
          ],
        };
      case 'voice_engine':
        return {
          tag: '本地 / 云端',
          caption: '本地纯离线毫秒出字，云端 API 兼顾长句与专业语境识别',
          frames: [
            { kind: 'voice_demo', pill: 'hold', bubble: '离线本地识别，隐私不离机', caret: true, keycap: '本地离线', ms: 1350 },
            { kind: 'voice_demo', pill: 'done', bubble: '离线本地识别，隐私不离机。', keycap: '秒级上屏', ms: 1150 },
            { kind: 'voice_demo', pill: 'hold', bubble: '云端高精度适配专业长句', caret: true, keycap: '云端 API', ms: 1350 },
            { kind: 'voice_demo', pill: 'done', bubble: '云端高精度适配专业长句。', keycap: '精准上屏', ms: 1200 },
          ],
        };
      case 'voice_punctuate':
        return {
          tag: '智能断句',
          caption: '根据语调停顿自动补全逗号、句号与问号，省去手动改标点',
          frames: [
            { kind: 'voice_demo', pill: 'hold', textHtml: '<span class="v-muted">今天天气真不错 下午一起去散步吗</span>', keycap: '口述中', ms: 1250 },
            { kind: 'voice_demo', pill: 'think', textHtml: '<span class="v-muted">今天天气真不错 下午一起去散步吗</span>', keycap: '补全标点', ms: 760 },
            { kind: 'voice_demo', pill: 'done', textHtml: '今天天气真不错<span class="v-hl">，</span>下午一起去散步吗<span class="v-hl">？</span>', keycap: '已上屏', ms: 1550 },
          ],
        };
      case 'voice_live_preview':
        return {
          tag: '悬浮预览',
          caption: '边说边在浮岛上方轻显识别文字，停顿定稿后一次上屏',
          frames: [
            { kind: 'voice_demo', pill: 'idle', bubble: '', keycap: '开始说话', ms: 650 },
            { kind: 'voice_demo', pill: 'hold', bubble: '明天上午', caret: true, keycap: '实时上浮', ms: 760 },
            { kind: 'voice_demo', pill: 'hold', bubble: '明天上午十点开会', caret: true, keycap: '持续更新', ms: 960 },
            { kind: 'voice_demo', pill: 'think', bubble: '明天上午十点开会', keycap: '识别定稿', ms: 740 },
            { kind: 'voice_demo', pill: 'done', bubble: '明天上午十点开会。', keycap: '已上屏', ms: 1200 },
          ],
        };
      case 'voice_quick_phrases':
        return {
          tag: '口令秒展开',
          caption: '说出预设触发口令，自动展开为完整常用语、邮箱或模板',
          frames: [
            { kind: 'voice_demo', pill: 'hold', textHtml: '<span class="v-muted">“我的邮箱”</span>', keycap: '说出触发词', ms: 1150 },
            { kind: 'voice_demo', pill: 'think', textHtml: '<span class="v-hl">命中口令</span> → 常用语', keycap: '展开中', ms: 740 },
            { kind: 'voice_demo', pill: 'done', textHtml: '<span class="v-hl">wotrix@foxmail.com</span>', keycap: '已上屏', ms: 1550 },
          ],
        };
      case 'voice_vocab':
        return {
          tag: '专名纠偏',
          caption: '人名、产品名与外文缩写自动按自定义词典精准替换',
          frames: [
            { kind: 'voice_demo', pill: 'hold', textHtml: '正在用 <span class="v-strike">统家</span> 写 <span class="v-strike">塔斯克</span> 代码', keycap: '口述识别', ms: 1200 },
            { kind: 'voice_demo', pill: 'think', textHtml: '匹配术语纠错词典…', keycap: '自动纠偏', ms: 720 },
            { kind: 'voice_demo', pill: 'done', textHtml: '正在用 <span class="v-hl">桐家</span> 写 <span class="v-hl">Rust</span> 代码', keycap: '已修正', ms: 1550 },
          ],
        };
      case 'voice_ai_polish':
        return {
          tag: '口语变书面',
          caption: '自动去除「嗯、那个」等口癖与重复停顿，顺滑输出清晰语句',
          frames: [
            { kind: 'voice_demo', pill: 'hold', textHtml: '<span class="v-strike">嗯那个</span> 明天三点 <span class="v-strike">呃</span> 记得评审', keycap: '口述原文', ms: 1350 },
            { kind: 'voice_demo', pill: 'think', textHtml: '<span class="v-muted">去除口癖与冗余停顿…</span>', keycap: 'AI 整理', ms: 820 },
            { kind: 'voice_demo', pill: 'done', textHtml: '<span class="v-hl">明天三点记得评审。</span>', keycap: '已整理', ms: 1550 },
          ],
        };
      case 'voice_selection_rewrite':
        return {
          tag: '选区改写',
          caption: '选中任意文字后按住右 Alt 说出指令，AI 原地替换改写结果',
          frames: [
            { kind: 'voice_demo', pill: 'idle', textHtml: '<span class="v-sel">帮我把这事赶紧弄一下</span>', keycap: '选中文字', ms: 960 },
            { kind: 'voice_demo', pill: 'hold', textHtml: '<span class="v-sel">帮我把这事赶紧弄一下</span>', bubble: '“改得正式礼貌一点”', caret: true, keycap: '语音指令', ms: 1350 },
            { kind: 'voice_demo', pill: 'think', textHtml: '<span class="v-muted">正在改写选中段落…</span>', keycap: 'AI 改写', ms: 780 },
            { kind: 'voice_demo', pill: 'done', textHtml: '<span class="v-hl">麻烦您尽快协助推进此事，感谢。</span>', keycap: '已替换', ms: 1550 },
          ],
        };
      case 'voice_lookup':
        return {
          tag: '划词即译',
          caption: '选中外文词句按右 Alt + 回车，就地弹出简明释义与译文',
          frames: [
            { kind: 'voice_demo', textHtml: 'A stroke of <span class="v-sel">serendipity</span>.', keycap: '选中词句', ms: 980 },
            { kind: 'voice_demo', textHtml: 'A stroke of <span class="v-sel">serendipity</span>.', keycap: '右 Alt + 回车', lookup: { word: 'serendipity', def: 'n. 意外发现美好事物的机缘巧合' }, ms: 1850 },
          ],
        };
      case 'voice_translate':
        return {
          tag: '口述直译',
          caption: '按住右 Alt + 空格说中文，松手直接上屏目标语言译文',
          frames: [
            { kind: 'voice_demo', pill: 'hold', bubble: '明天下午三点会议室见', caret: true, keycap: '右 Alt + 空格', ms: 1350 },
            { kind: 'voice_demo', pill: 'think', bubble: '正在翻译为英语…', keycap: '语音翻译', ms: 820 },
            { kind: 'voice_demo', pill: 'done', textHtml: '<span class="v-hl">See you in the meeting room at 3 PM tomorrow.</span>', keycap: '译文上屏', ms: 1650 },
          ],
        };
      default:
        return null;
    }
  }

  const demoCtrl = {
    activeKey: null,
    activeRow: null,
    showTimer: null,
    hideTimer: null,
    frameTimer: null,
    frameIdx: 0,
    demoObj: null,
    mouseX: 0,
    mouseY: 0,
    anchorX: 0,

    clearTimers() {
      if (this.showTimer) { clearTimeout(this.showTimer); this.showTimer = null; }
      if (this.hideTimer) { clearTimeout(this.hideTimer); this.hideTimer = null; }
      if (this.frameTimer) { clearTimeout(this.frameTimer); this.frameTimer = null; }
    },

    renderFrame(frame) {
      if (!this.demoObj) return;
      if (frame.kind === 'voice_demo') {
        let stage = demoPopoverEl.querySelector('.demo-v-stage');
        if (!stage) {
          demoPopoverEl.innerHTML = `
            <div class="demo-stage">
              <div class="demo-v-stage">
                <div class="demo-v-top" data-role="top" style="display:none">
                  <div class="demo-v-text" data-role="text"></div>
                  <span class="demo-keycap" data-role="keycap"></span>
                </div>
                <div class="demo-app-pills" data-role="apps" style="display:none;width:100%"></div>
                <div class="demo-v-bubble" data-role="bubble" style="display:none">
                  <span data-role="bubble-text"></span>
                  <i class="voice-preview-caret" data-role="bubble-caret"></i>
                </div>
                <div class="voice-cf-pill" data-role="pill" data-stage="idle" style="display:none">
                  ${renderVoicePillInner()}
                </div>
                <div class="demo-v-lookup" data-role="lookup" style="display:none">
                  <div class="demo-v-lookup-word" data-role="lookup-word"></div>
                  <div class="demo-v-lookup-def" data-role="lookup-def"></div>
                </div>
              </div>
            </div>
            <div class="demo-caption">
              <span data-role="caption">${escapeHtml(this.demoObj.caption)}</span>
              <span class="demo-caption-tag" data-role="tag">${escapeHtml(this.demoObj.tag)}</span>
            </div>
          `;
          stage = demoPopoverEl.querySelector('.demo-v-stage');
        } else {
          const capEl = demoPopoverEl.querySelector('[data-role="caption"]');
          const tagEl = demoPopoverEl.querySelector('[data-role="tag"]');
          if (capEl) capEl.textContent = this.demoObj.caption;
          if (tagEl) tagEl.textContent = this.demoObj.tag;
        }
        const topEl = stage.querySelector('[data-role="top"]');
        const textEl = stage.querySelector('[data-role="text"]');
        const keycapEl = stage.querySelector('[data-role="keycap"]');
        const appsEl = stage.querySelector('[data-role="apps"]');
        const bubbleEl = stage.querySelector('[data-role="bubble"]');
        const bubbleTextEl = stage.querySelector('[data-role="bubble-text"]');
        const bubbleCaretEl = stage.querySelector('[data-role="bubble-caret"]');
        const pillEl = stage.querySelector('[data-role="pill"]');
        const lookupEl = stage.querySelector('[data-role="lookup"]');
        const lookupWordEl = stage.querySelector('[data-role="lookup-word"]');
        const lookupDefEl = stage.querySelector('[data-role="lookup-def"]');

        const hasTop = Boolean(frame.textHtml || frame.keycap);
        topEl.style.display = hasTop ? 'flex' : 'none';
        textEl.innerHTML = frame.textHtml || '';
        if (frame.keycap) {
          keycapEl.style.display = '';
          keycapEl.textContent = frame.keycap;
        } else {
          keycapEl.style.display = 'none';
        }

        if (frame.apps && frame.apps.length) {
          appsEl.style.display = 'flex';
          appsEl.innerHTML = frame.apps.map(a => `
            <div class="demo-app-pill ${a.active ? 'active' : ''}">
              <span>${escapeHtml(a.name)}</span>
              <span class="demo-mode-badge">${escapeHtml(a.mode)}</span>
            </div>
          `).join('');
        } else {
          appsEl.style.display = 'none';
        }

        const hasAnyBubble = this.demoObj.frames.some(f => Boolean(f.bubble));
        if (hasAnyBubble) {
          bubbleEl.style.display = 'inline-flex';
          if (frame.bubble) {
            bubbleTextEl.textContent = frame.bubble;
            bubbleCaretEl.style.display = frame.caret ? '' : 'none';
            bubbleEl.classList.add('show');
          } else {
            bubbleEl.classList.remove('show');
          }
        } else {
          bubbleEl.style.display = 'none';
        }

        if (frame.pill) {
          pillEl.style.display = 'block';
          pillEl.dataset.stage = frame.pill;
        } else {
          pillEl.style.display = 'none';
        }

        const hasAnyLookup = this.demoObj.frames.some(f => Boolean(f.lookup));
        if (hasAnyLookup) {
          lookupEl.style.display = 'flex';
          if (frame.lookup) {
            lookupWordEl.textContent = frame.lookup.word;
            lookupDefEl.textContent = frame.lookup.def;
            lookupEl.classList.add('show');
          } else {
            lookupEl.classList.remove('show');
          }
        } else {
          lookupEl.style.display = 'none';
        }
        return;
      }
      if (frame.kind === 'cand_motion') {
        let bar = demoPopoverEl.querySelector('.demo-motion-bar');
        let keycapEl = demoPopoverEl.querySelector('.demo-motion-keycap');
        if (!bar) {
          demoPopoverEl.innerHTML = `
            <div class="demo-stage">
              <div class="demo-input-row">
                <div class="demo-input-line"><span class="demo-preedit">tong'jia</span><span class="demo-caret"></span></div>
                <span class="demo-keycap demo-motion-keycap">${escapeHtml(frame.keycap || '')}</span>
              </div>
              <div class="demo-motion-bar" data-vis="${frame.vis ? '1' : '0'}">
                <div class="demo-pill-slider" aria-hidden="true"></div>
                <span class="demo-cand ${frame.active === 0 ? 'active' : ''}" data-mi="0"><span class="demo-cand-num">1</span><span>桐家</span></span>
                <span class="demo-cand ${frame.active === 1 ? 'active' : ''}" data-mi="1"><span class="demo-cand-num">2</span><span>桐家输入法</span></span>
                <span class="demo-cand ${frame.active === 2 ? 'active' : ''}" data-mi="2"><span class="demo-cand-num">3</span><span>通假</span></span>
              </div>
            </div>
            <div class="demo-caption">
              <span>${escapeHtml(this.demoObj.caption)}</span>
              <span class="demo-caption-tag">${escapeHtml(this.demoObj.tag)}</span>
            </div>
          `;
          bar = demoPopoverEl.querySelector('.demo-motion-bar');
        } else {
          if (keycapEl) keycapEl.textContent = frame.keycap || '';
          bar.dataset.vis = frame.vis ? '1' : '0';
          bar.querySelectorAll('.demo-cand').forEach((el, idx) => {
            el.classList.toggle('active', idx === frame.active);
          });
        }
        const slider = bar.querySelector('.demo-pill-slider');
        const targetCand = bar.querySelector(`.demo-cand[data-mi="${frame.active}"]`);
        if (slider && targetCand) {
          slider.style.width = `${targetCand.offsetWidth}px`;
          slider.style.transform = `translateX(${targetCand.offsetLeft}px)`;
        }
        return;
      }
      let stageInner = '';
      if (frame.apps) {
        stageInner = `
          <div class="demo-app-pills">
            ${frame.apps.map(a => `
              <div class="demo-app-pill ${a.active ? 'active' : ''}">
                <span>${escapeHtml(a.name)}</span>
                <span class="demo-mode-badge">${escapeHtml(a.mode)}</span>
              </div>
            `).join('')}
          </div>
        `;
      } else {
        const committedHtml = frame.committed
          ? `<span class="demo-committed ${frame.strike ? 'strike' : ''}">${escapeHtml(frame.committed)}</span>`
          : '';
        const preeditHtml = frame.preedit
          ? `<span class="demo-preedit">${escapeHtml(frame.preedit)}</span>`
          : '';
        const tailHtml = frame.tail
          ? `<span class="demo-tail">${escapeHtml(frame.tail)}</span>`
          : '';
        const keycapHtml = frame.keycap
          ? `<span class="demo-keycap">${escapeHtml(frame.keycap)}</span>`
          : '';
        let bodyHtml = '';
        if (frame.qmenu && frame.qmenu.length) {
          bodyHtml = `
            <div class="demo-qmenu">
              ${frame.qmenu.map((item, idx) => `
                <div class="demo-qmenu-row ${idx === frame.active ? 'active' : ''}">
                  <span class="demo-qmenu-num">${idx + 1}</span>
                  <span>${escapeHtml(item)}</span>
                </div>
              `).join('')}
            </div>
          `;
        } else if (frame.cands && frame.cands.length) {
          bodyHtml = `
            <div class="demo-cand-bar">
              ${frame.cands.map((c, idx) => `
                <span class="demo-cand ${idx === frame.active ? 'active' : ''}">
                  <span class="demo-cand-num">${idx + 1}</span>
                  ${c.icon && DEMO_ICON_SVG[c.icon] ? `<span class="demo-cand-icon">${DEMO_ICON_SVG[c.icon]}</span>` : ''}
                  <span>${escapeHtml(c.t)}</span>
                  ${c.cmt ? `<span class="demo-cand-cmt">${escapeHtml(c.cmt)}</span>` : ''}
                </span>
              `).join('')}
            </div>
          `;
        } else {
          bodyHtml = `<div class="demo-cand-bar hidden" aria-hidden="true"></div>`;
        }
        stageInner = `
          <div class="demo-input-row">
            <div class="demo-input-line">${committedHtml}${preeditHtml}<span class="demo-caret"></span>${tailHtml}</div>
            ${keycapHtml}
          </div>
          ${bodyHtml}
        `;
      }
      demoPopoverEl.innerHTML = `
        <div class="demo-stage">${stageInner}</div>
        <div class="demo-caption">
          <span>${escapeHtml(this.demoObj.caption)}</span>
          <span class="demo-caption-tag">${escapeHtml(this.demoObj.tag)}</span>
        </div>
      `;
    },

    positionFor(row, instant = false) {
      if (!row || !row.isConnected) return;
      const rect = row.getBoundingClientRect();
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const popW = demoPopoverEl.offsetWidth || 344;
      const popH = demoPopoverEl.offsetHeight || 136;
      const margin = 14;
      const gap = 12;

      // 优先贴在当前行正上方（留 12px 呼吸距，绝不遮挡当前行与指针）；上方空间不足则自动翻到正下方
      let placeBelow = rect.top - popH - gap < 56;
      let top = placeBelow ? rect.bottom + gap : rect.top - popH - gap;
      if (placeBelow && top + popH > vh - margin) {
        top = Math.max(margin, rect.top - popH - gap);
        placeBelow = false;
      }
      // 根据当前鼠标水平位置居中定位，并安全钳制在窗口左右留白之内（不贴死最左，也不掉出屏幕）
      const cursorX = this.mouseX > 0 ? this.mouseX : (rect.left + rect.width * 0.4);
      const left = Math.max(margin, Math.min(vw - popW - margin, cursorX - popW * 0.45));

      if (instant) {
        demoPopoverEl.classList.add('no-pos-anim');
      } else {
        demoPopoverEl.classList.remove('no-pos-anim');
      }
      demoPopoverEl.classList.toggle('below', placeBelow);
      demoPopoverEl.style.left = `${Math.round(left)}px`;
      demoPopoverEl.style.top = `${Math.round(top)}px`;
      this.anchorX = cursorX;
      if (instant) {
        // 强制回流使初始落点生效，后续移动再启用柔和阻尼跟随
        void demoPopoverEl.offsetWidth;
        demoPopoverEl.classList.remove('no-pos-anim');
      }
    },

    scheduleNext() {
      if (!this.demoObj || !this.demoObj.frames.length) return;
      if (demoReducedMotion) {
        const last = this.demoObj.frames[this.demoObj.frames.length - 1];
        this.renderFrame(last);
        this.positionFor(this.activeRow, true);
        return;
      }
      const frame = this.demoObj.frames[this.frameIdx];
      this.renderFrame(frame);
      // 当帧高度变化（如横排展开为竖向日期菜单）时动态重新校准位置，保证始终紧贴不压行
      this.positionFor(this.activeRow, this.frameIdx === 0 && !demoPopoverEl.classList.contains('open'));
      this.frameTimer = setTimeout(() => {
        if (!this.activeKey) return;
        this.frameIdx = (this.frameIdx + 1) % this.demoObj.frames.length;
        this.scheduleNext();
      }, frame.ms);
    },

    open(row, key) {
      const obj = getFeatureDemo(key);
      if (!obj) return;
      const wasOpen = demoPopoverEl.classList.contains('open');
      if (this.hideTimer) { clearTimeout(this.hideTimer); this.hideTimer = null; }
      if (this.frameTimer) { clearTimeout(this.frameTimer); this.frameTimer = null; }
      this.activeKey = key;
      this.activeRow = row;
      this.demoObj = obj;
      this.frameIdx = 0;
      this.scheduleNext();
      this.positionFor(row, !wasOpen);
      demoPopoverEl.classList.add('open');
    },

    hideImmediate() {
      this.clearTimers();
      this.activeKey = null;
      this.activeRow = null;
      this.demoObj = null;
      demoPopoverEl.classList.remove('open');
    },

    scheduleHide() {
      if (this.showTimer) { clearTimeout(this.showTimer); this.showTimer = null; }
      if (this.hideTimer) clearTimeout(this.hideTimer);
      this.hideTimer = setTimeout(() => this.hideImmediate(), 130);
    },
  };

  const pageContentEl = $('#pageContent');
  const scrollBodyEl = $('#scrollBody');

  pageContentEl.addEventListener('mousemove', (e) => {
    demoCtrl.mouseX = e.clientX;
    demoCtrl.mouseY = e.clientY;
    // 浮层已打开且指针在当前行内明显横向移动（>36px）时，柔和阻尼跟随指针，不微抖
    if (demoCtrl.activeKey && demoCtrl.activeRow && Math.abs(e.clientX - demoCtrl.anchorX) > 36) {
      demoCtrl.positionFor(demoCtrl.activeRow, false);
    }
  }, { passive: true });

  pageContentEl.addEventListener('mouseover', (e) => {
    demoCtrl.mouseX = e.clientX;
    demoCtrl.mouseY = e.clientY;
    const editingAiForm = Boolean(
      document.activeElement &&
      document.activeElement.closest &&
      document.activeElement.closest('.ai-config-card input')
    );
    if (
      state.activeModal ||
      $('#modalMask').classList.contains('open') ||
      state.aiProviderDropOpen ||
      state.aiModelDropOpen ||
      editingAiForm
    ) {
      demoCtrl.hideImmediate();
      return;
    }
    const row = e.target.closest('.setting-row[data-demo]');
    if (!row) return;
    const key = row.dataset.demo;
    // 若浮层尚未打开且鼠标直接落到右侧开关/按钮上，不打扰直奔开关的操作；
    // 若浮层已在当前行打开，移向右侧开关时保持展示，方便边看演示边切换。
    const overControl = Boolean(e.target.closest('.row-right, button, .switch, select'));
    if (overControl && demoCtrl.activeKey !== key) return;

    if (demoCtrl.hideTimer) { clearTimeout(demoCtrl.hideTimer); demoCtrl.hideTimer = null; }
    if (demoCtrl.activeKey === key) {
      demoCtrl.activeRow = row;
      return;
    }
    if (demoCtrl.showTimer) clearTimeout(demoCtrl.showTimer);
    // 恰到好处的停顿节奏：首次刻意停顿 450ms 才从容浮出（滑过绝不乱闪），已打开状态切邻行 200ms 丝滑衔接
    const delay = demoCtrl.activeKey ? 200 : 450;
    demoCtrl.showTimer = setTimeout(() => {
      demoCtrl.showTimer = null;
      if (row.isConnected && !state.activeModal) {
        demoCtrl.open(row, key);
      }
    }, delay);
  });

  pageContentEl.addEventListener('mouseout', (e) => {
    const fromRow = e.target.closest('.setting-row[data-demo]');
    if (!fromRow) return;
    const toRow = e.relatedTarget && e.relatedTarget.closest
      ? e.relatedTarget.closest('.setting-row[data-demo]')
      : null;
    if (toRow === fromRow) return;
    demoCtrl.scheduleHide();
  });

  scrollBodyEl.addEventListener('scroll', () => demoCtrl.hideImmediate(), { passive: true });
  window.addEventListener('blur', () => demoCtrl.hideImmediate());
  window.addEventListener('resize', () => {
    if (demoCtrl.activeRow && demoCtrl.activeKey) {
      demoCtrl.positionFor(demoCtrl.activeRow, true);
    }
  });

  // 录制全局快捷键：在捕获阶段优先拦截所有按键，自动检测冲突并提交生效
  window.addEventListener('keydown', (e) => {
    if (!state.recordingHotkey || !state.data) return;
    e.preventDefault();
    e.stopImmediatePropagation();

    const field = state.recordingHotkey;
    if (e.key === 'Escape') {
      state.recordingHotkey = null;
      state.hotkeyError = null;
      render();
      return;
    }
    if ((e.key === 'Backspace' || e.key === 'Delete') && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      const p = state.data.prefs;
      const nextPanel = field === 'panel_hotkey' ? '' : resolveHotkeyStr(p, 'panel_hotkey', 'Alt+V');
      const nextClip = field === 'clipboard_hotkey' ? '' : resolveHotkeyStr(p, 'clipboard_hotkey', 'Alt+W');
      commitHotkeyUpdate(field, nextPanel, nextClip, '已清空并禁用该全局快捷键');
      return;
    }

    const parsed = keyboardEventToHotkeySpec(e);
    if (parsed.kind === 'modifier_only') return;
    if (parsed.kind === 'invalid') {
      state.hotkeyError = { field, message: parsed.error };
      render();
      return;
    }

    const p = state.data.prefs;
    const nextPanel = field === 'panel_hotkey' ? parsed.spec : resolveHotkeyStr(p, 'panel_hotkey', 'Alt+V');
    const nextClip = field === 'clipboard_hotkey' ? parsed.spec : resolveHotkeyStr(p, 'clipboard_hotkey', 'Alt+W');
    commitHotkeyUpdate(
      field,
      nextPanel,
      nextClip,
      (norm) => `${field === 'clipboard_hotkey' ? '独立剪贴板' : '综合输入板'}快捷键已设为 ${norm || parsed.spec}`
    );
  }, true);

  document.addEventListener('click', (e) => {
    if (state.recordingHotkey && !e.target.closest('[data-hotkey-record]')) {
      state.recordingHotkey = null;
      render();
    }
  });

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      if ($('#updateDialog').open) return;
      demoCtrl.hideImmediate();
      if ($('#modalMask').classList.contains('open')) {
        $('#modalMask').classList.remove('open');
      } else if (state.pendingFuzzyKey) {
        state.pendingFuzzyKey = null;
        renderSheetModal();
      } else if (state.activeModal) {
        closeSheetModal();
      } else if (state.dropdownOpen) {
        state.dropdownOpen = null;
        document.querySelectorAll('[data-scheme-menu]').forEach(m => m.classList.remove('open'));
      } else if (state.search) {
        state.search = '';
        searchInput.value = '';
        searchClear.classList.remove('show');
        render();
      } else {
        postWindowCmd('close');
      }
    }
  });

