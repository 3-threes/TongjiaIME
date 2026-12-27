(() => {
  /* ==================== 常量与元数据 ==================== */
  const NAV_ITEMS = [
    {
      id: 'input',
      label: '键盘输入',
      icon: '<svg class="ico-svg ico-input" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="2.2" y="4.8" width="19.6" height="14.4" rx="3.2"/><rect class="p-k1" x="5.4" y="8.2" width="2.5" height="2.5" rx="0.7" fill="currentColor" stroke="none"/><rect class="p-k2" x="9.3" y="8.2" width="2.5" height="2.5" rx="0.7" fill="currentColor" stroke="none"/><rect class="p-k3" x="13.2" y="8.2" width="2.5" height="2.5" rx="0.7" fill="currentColor" stroke="none"/><rect class="p-k4" x="17.1" y="8.2" width="1.7" height="2.5" rx="0.6" fill="currentColor" stroke="none"/><line class="p-space" x1="7.2" y1="14.5" x2="16.8" y2="14.5" stroke-width="2.1"/></svg>'
    },
    {
      id: 'voice',
      label: '语音输入',
      icon: '<svg class="ico-svg ico-voice" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><g class="p-mic"><rect x="8.8" y="3.2" width="6.4" height="10.2" rx="3.2"/><path d="M5.8 11.2a6.2 6.2 0 0 0 12.4 0"/><line x1="12" y1="17.4" x2="12" y2="20.6"/><line x1="9.2" y1="20.6" x2="14.8" y2="20.6"/></g><path class="p-wave-l" d="M3.2 8.2a6.5 6.5 0 0 0 0 5.6"/><path class="p-wave-r" d="M20.8 8.2a6.5 6.5 0 0 1 0 5.6"/></svg>'
    },
    {
      id: 'ai',
      label: 'AI',
      icon: '<svg class="ico-svg ico-ai" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path class="p-star-main" d="M11 3.2c.6 3.9 2.4 5.7 6.3 6.3-3.9.6-5.7 2.4-6.3 6.3-.6-3.9-2.4-5.7-6.3-6.3 3.9-.6 5.7-2.4 6.3-6.3z"/><path class="p-star-s1" d="M18.6 14.4c.3 1.7 1.1 2.5 2.8 2.8-1.7.3-2.5 1.1-2.8 2.8-.3-1.7-1.1-2.5-2.8-2.8 1.7-.3 2.5-1.1 2.8-2.8z" fill="currentColor" stroke="none"/><circle class="p-star-s2" cx="18.2" cy="5.6" r="1.25" fill="currentColor" stroke="none"/></svg>'
    },
    {
      id: 'snippets',
      label: '输入板',
      icon: '<svg class="ico-svg ico-snippets" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="3.2"/><line class="p-line1" x1="7" y1="9.2" x2="17" y2="9.2"/><line class="p-line2" x1="7" y1="14.2" x2="12.6" y2="14.2"/><rect class="p-chip" x="15" y="12.7" width="3" height="3" rx="0.9" fill="currentColor" stroke="none"/></svg>'
    },
    {
      id: 'appearance',
      label: '外观',
      icon: '<svg class="ico-svg ico-appearance" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle class="p-sun-core" cx="12" cy="12" r="4"/><g class="p-sun-rays"><line x1="12" y1="2.8" x2="12" y2="4.9"/><line x1="12" y1="19.1" x2="12" y2="21.2"/><line x1="2.8" y1="12" x2="4.9" y2="12"/><line x1="19.1" y1="12" x2="21.2" y2="12"/><line x1="5.5" y1="5.5" x2="7.0" y2="7.0"/><line x1="17.0" y1="17.0" x2="18.5" y2="18.5"/><line x1="18.5" y1="5.5" x2="17.0" y2="7.0"/><line x1="7.0" y1="17.0" x2="5.5" y2="18.5"/></g></svg>'
    },
    {
      id: 'dict',
      label: '个人中心',
      icon: '<svg class="ico-svg ico-dict" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle class="p-head" cx="12" cy="8.2" r="3.7"/><path class="p-body" d="M4.8 19.8c.9-3.6 3.7-5.5 7.2-5.5s6.3 1.9 7.2 5.5"/></svg>'
    },
    {
      id: 'shortcuts',
      label: '快捷键',
      icon: '<svg class="ico-svg ico-shortcuts" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><g class="p-cap-back"><path d="M11.2 8.4V5.9a2.4 2.4 0 0 1 2.4-2.4h4.5a2.4 2.4 0 0 1 2.4 2.4v4.5a2.4 2.4 0 0 1-2.4 2.4h-2.1"/><line x1="14.5" y1="7.8" x2="17.3" y2="7.8"/></g><g class="p-cap-front"><rect x="3.5" y="10.8" width="10.2" height="9.7" rx="2.5"/><path d="M6.8 15.6h3.6M8.6 13.8v3.6"/></g></svg>'
    },
    {
      id: 'updates',
      label: '更新和反馈',
      icon: '<svg class="ico-svg ico-updates" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><g class="p-sync-ring"><path d="M20.2 11.4a8.2 8.2 0 0 0-14.4-4.9"/><polyline points="5.4 3.6 5.6 6.8 8.8 6.6"/><path d="M3.8 12.6a8.2 8.2 0 0 0 14.4 4.9"/><polyline points="18.6 20.4 18.4 17.2 15.2 17.4"/></g><circle class="p-sync-dot" cx="12" cy="12" r="1.6" fill="currentColor" stroke="none"/></svg>'
    }
  ];

  const SHUANGPIN_SCHEMES = [
    { key: 'xiaohe', name: '小鹤双拼' },
    { key: 'xiaohe_yinxing', name: '小鹤音形' },
    { key: 'ziranma', name: '自然码' },
    { key: 'microsoft', name: '微软双拼' },
    { key: 'shoudao', name: '首道双拼' },
    { key: 'zhineng_abc', name: '智能 ABC' },
    { key: 'pinyin_jiajia', name: '拼音加加' }
  ];

  const WUBI_SCHEMES = [
    { key: 'wubi86', name: '五笔 86', short: '86 版' },
    { key: 'wubi98', name: '五笔 98', short: '98 版' },
    { key: 'wubi06', name: '新世纪五笔', short: '新世纪' }
  ];

  const CANGJIE_SCHEMES = [
    { key: 'cangjie3', name: '仓颉三代', short: '三代' },
    { key: 'cangjie5', name: '仓颉五代', short: '五代' },
    { key: 'cangjie6', name: '仓颉六代', short: '六代' }
  ];

  const TONGJIA_LOGO_SVG = (size = 44) => `
    <svg width="${size}" height="${size}" viewBox="0 0 128 128" fill="none" aria-hidden="true">
      <path d="M21 33 H62 C71.5 33 78 39.5 78 49 V95 C78 100.8 73.3 105.5 67.5 105.5 C61.7 105.5 57 100.8 57 95 V60 C57 55.6 53.8 53 49.5 53 H21 C15.2 53 10.5 48.3 10.5 42.5 C10.5 36.7 15.2 33 21 33 Z" fill="currentColor"/>
      <path d="M83 68 C78 58 83.5 39 102 31 C111 27.5 116.5 29 116.8 34.5 C117.5 48.5 110.5 65 95.5 70 C89 72 85.2 71.5 83 68 Z" fill="currentColor"/>
    </svg>
  `;

  function isWubiScheme(key) {
    return key === 'wubi86' || key === 'wubi98' || key === 'wubi06';
  }

  function wubiSchemeName(key) {
    const found = WUBI_SCHEMES.find(s => s.key === key);
    return found ? found.name : '五笔 86';
  }

  function isCangjieScheme(key) {
    return key === 'cangjie3' || key === 'cangjie5' || key === 'cangjie6';
  }

  function cangjieSchemeName(key) {
    const found = CANGJIE_SCHEMES.find(s => s.key === key);
    return found ? found.name : '仓颉五代';
  }

  function schemeDisplayName(key) {
    if (key === 'full') return '全拼';
    if (isWubiScheme(key)) return wubiSchemeName(key);
    if (isCangjieScheme(key)) return cangjieSchemeName(key);
    return shuangpinName(key);
  }

  const ACCENTS = [
    { id: 0, name: '桐家紫', color: '#A187E2' },
    { id: 1, name: '浅粉', color: '#F2A2BC' },
    { id: 2, name: '玫红', color: '#D0547A' },
    { id: 3, name: '青色', color: '#1FA89A' },
    { id: 4, name: '曜石灰', color: '#2E3240' }
  ];

  const PANEL_SKIN_TONES = [
    { id: '', label: '默认', color: '#F7C948', sample: '👋' },
    { id: '\u{1F3FB}', label: '较浅', color: '#FADCBC', sample: '👋🏻' },
    { id: '\u{1F3FC}', label: '中浅', color: '#E0BB95', sample: '👋🏼' },
    { id: '\u{1F3FD}', label: '中等', color: '#BF8F68', sample: '👋🏽' },
    { id: '\u{1F3FE}', label: '中深', color: '#9B643D', sample: '👋🏾' },
    { id: '\u{1F3FF}', label: '较深', color: '#594539', sample: '👋🏿' }
  ];

  const PANEL_DEFAULT_TABS = [
    { key: 'last', label: '记住上次' },
    { key: 'clipboard', label: '剪贴板' },
    { key: 'snippets', label: '常用语' },
    { key: 'emoji', label: 'Emoji' },
    { key: 'kaomoji', label: '颜文字' },
    { key: 'symbols', label: '符号' }
  ];

  const FONT_SIZE_STEPS = [15, 17, 19, 21, 23, 25, 27];
  const FONT_SIZE_PREVIEW_PX = [13, 14, 15.5, 17, 18.5, 20, 21.5];

  const THEME_MODES = [
    { key: 'auto', name: '跟随系统' },
    { key: 'light', name: '浅色' },
    { key: 'dark', name: '深色' }
  ];

  const FUZZY_INITIALS = [
    { key: 'z_zh', label: 'z = zh', l: ['', 'z', 'ishi'], r: ['', 'zh', 'ishi'], words: ['只是', '姿势', '自是'] },
    { key: 'c_ch', label: 'c = ch', l: ['', 'c', 'a'], r: ['', 'ch', 'a'], words: ['擦', '差', '查'] },
    { key: 's_sh', label: 's = sh', l: ['', 's', 'i'], r: ['', 'sh', 'i'], words: ['是', '四', '事'] },
    { key: 'k_g', label: 'g = k', l: ['', 'g', 'e'], r: ['', 'k', 'e'], words: ['个', '可', '各'] },
    { key: 'f_h', label: 'h = f', l: ['', 'h', 'ua'], r: ['', 'f', 'a'], words: ['花', '发', '化'] },
    { key: 'l_n', label: 'n = l', l: ['', 'n', 'an'], r: ['', 'l', 'an'], words: ['南', '蓝', '难'] },
    { key: 'r_l', label: 'r = l', l: ['', 'r', 'e'], r: ['', 'l', 'e'], words: ['热', '乐', '惹'] }
  ];

  const FUZZY_FINALS = [
    { key: 'an_ang', label: 'an = ang', l: ['f', 'an', ''], r: ['f', 'ang', ''], words: ['反', '放', '翻'] },
    { key: 'en_eng', label: 'en = eng', l: ['f', 'en', ''], r: ['f', 'eng', ''], words: ['分', '风', '封'] },
    { key: 'in_ing', label: 'in = ing', l: ['x', 'in', ''], r: ['x', 'ing', ''], words: ['心', '星', '新'] },
    { key: 'an_ai', label: 'an = ai', l: ['k', 'an', ''], r: ['k', 'ai', ''], words: ['看', '开', '堪'] },
    { key: 'eng_ong', label: 'eng = ong', l: ['f', 'eng', ''], r: ['f', 'ong', ''], words: ['风', '红', '同'] },
    { key: 'ian_iang', label: 'ian = iang', l: ['l', 'ian', ''], r: ['l', 'iang', ''], words: ['连', '亮', '脸'] },
    { key: 'on_ong', label: 'on = ong', l: ['z', 'on', ''], r: ['z', 'ong', ''], words: ['总', '从', '宗'] },
    { key: 'uan_uang', label: 'uan = uang', l: ['g', 'uan', ''], r: ['g', 'uang', ''], words: ['关', '光', '广'] },
    { key: 'un_ong', label: 'un = ong', l: ['c', 'un', ''], r: ['c', 'ong', ''], words: ['村', '从', '存'] },
    { key: 'un_iong', label: 'un = iong', l: ['x', 'un', ''], r: ['x', 'iong', ''], words: ['寻', '熊', '讯'] }
  ];

  const FUZZY_WHOLE = [
    { key: 'hui_fei', label: 'hui = fei', l: ['', 'hui', ''], r: ['', 'fei', ''], words: ['会', '飞', '回'] },
    { key: 'huang_wang', label: 'huang = wang', l: ['', 'huang', ''], r: ['', 'wang', ''], words: ['黄', '王', '网'] }
  ];

  const FUZZY_ITEMS = [...FUZZY_INITIALS, ...FUZZY_FINALS, ...FUZZY_WHOLE];

  const SHORTCUTS = [
    { title: '语音输入', keys: ['右 Alt'] },
    { title: '选区文字 AI（连按两次原地润色）', keys: ['Alt', 'Q'] },
    { title: '中英切换', keys: ['Shift'] },
    { title: '游戏 / 全局切中英', keys: ['Ctrl', 'Space'] },
    { title: '延迟转换', deferred: true, keys: ['Shift', '空格'] },
    { title: '上屏重选', keys: ['Ctrl', 'Shift', '空格'] },
    { title: '延迟转换还原原文', keys: ['Esc'] },
    { title: '展开 / 收起候选词板', keys: ['↓', '↑'] },
    { title: '上下文联想', keys: ['Tab'] },
    { title: '符号面板', keys: ['Shift', 'Tab'] },
    { title: '中英标点', keys: ['Ctrl', '.'] },
    { title: '简繁切换', keys: ['Ctrl', 'Shift', 'F'] },
    { title: '独立剪贴板', prefKey: 'clipboard_hotkey', fallback: 'Alt+W' },
    { title: '综合输入板', prefKey: 'panel_hotkey', fallback: 'Alt+V' },
    { title: '快捷工具 / 计算', keys: ['v'] },
    { title: '拆字反查', keys: ['u'] },
    { title: '置顶 / 屏蔽词', keys: ['右键候选'] }
  ];

  const PREVIEW_SAMPLE_CANDS = [
    '桐家', '同价', '通假', '铜价', '通家', '痛加', '童佳', '同加', '彤佳'
  ];

  /* ==================== Bridge（支持真 WebView2 与浏览器预览 Mock） ==================== */
  const isHost = Boolean(window.chrome && window.chrome.webview);
  let reqSeq = 1;
  const pending = new Map();

  window.__tjResolve = (id, res) => {
    const item = pending.get(id);
    if (!item) return;
    pending.delete(id);
    item.resolve(res);
  };

  function postWindowCmd(action, payload = {}) {
    if (isHost) {
      window.chrome.webview.postMessage(JSON.stringify({ id: 0, type: 'window', action, payload }));
    }
  }

  function invokeHost(type, action, payload = {}) {
    if (!isHost) return mockInvoke(type, action, payload);
    return new Promise((resolve) => {
      const id = reqSeq++;
      pending.set(id, { resolve });
      window.chrome.webview.postMessage(JSON.stringify({ id, type, action, payload }));
    });
  }

  const rpc = (action, payload = {}) => invokeHost('rpc', action, payload);
  const fileDialog = (action) => invokeHost('file_dialog', action, {});

  const urlParams = new URLSearchParams(location.search);
  const urlTab = urlParams.get('tab');

  /* 本地浏览器独立预览 Mock（仅非 WebView2 环境启用） */
  const mockDb = {
    prefs: {
      traditional_mode: false,
      auto_space: true,
      page_size: 9,
      auto_pair_punctuation: true,
      slash_to_dunhao: false,
      auto_number_punct: true,
      corner_quotes: false,
      quick_select_semicolon: false,
      page_key_minus_eq: true,
      page_key_brackets: false,
      page_key_comma_period: false,
      vertical_candidates: urlParams.get('vertical') === '1',
      show_pinyin_row: urlParams.get('pinyin_row') === '1',
      app_aware_mode: true,
      game_mode_guard: true,
      deferred_mode: false,
      deferred_trigger_key: 'shift_space',
      enable_en_gloss: false,
      enable_emoji_hint: true,
      enable_kaomoji_hint: true,
      enable_datetime_shortcut: false,
      enable_offline_translate: false,
      enable_v_mode: true,
      enable_u_mode: true,
      enable_smart_format: true,
      enable_mixed_english: true,
      enable_backspace_revert: true,
      enable_auto_adapt: true,
      enable_local_learning: false,
      enable_neural_rerank: true,
      show_correction_pinyin: false,
      accent_theme: Number(new URLSearchParams(location.search).get('accent') || 0),
      theme_mode: new URLSearchParams(location.search).get('theme') === 'dark' ? 'dark' : 'auto',
      candidate_font_size: 19,
      candidate_material: 'solid',
      candidate_motion: 'on',
      panel_backdrop: 'standard',
      panel_default_tab: 'last',
      panel_auto_focus_search: false,
      panel_emoji_skin: '',
      panel_hotkey: 'Alt+V',
      clipboard_hotkey: 'Alt+W',
      typo_level: 'standard',
      shuangpin: 'full',
      wubi_pinyin_mix: true,
      wubi_auto_commit_unique: true,
      fuzzy_enabled: urlParams.get('fuzzy_on') === '1' || Boolean(urlParams.get('confirm')),
      fuzzy: {
        z_zh: false, c_ch: false, s_sh: false, k_g: false, l_n: false, f_h: false, r_l: false,
        an_ang: false, en_eng: false, in_ing: false, an_ai: false, eng_ong: false,
        ian_iang: false, on_ong: false, uan_uang: false, un_ong: false, un_iong: false,
        hui_fei: false, huang_wang: false
      },
      voice_enabled: urlParams.get('voice_on') === '1',
      voice_engine: 'auto',
      voice_local_model: 'standard',
      voice_language: 'auto',
      voice_punctuate: true,
      voice_live_preview: false,
      voice_floating_bar: true,
      voice_bar_mode: 'always',
      voice_quick_phrases: false,
      voice_mic_id: 'default',
      voice_other_ime_enabled: false,
      voice_cloud_base_url: 'https://api.openai.com/v1',
      voice_cloud_model: 'whisper-1',
      voice_cloud_fallback_local: true,
      voice_trigger_mode: 'smart',
      voice_ai_polish: false,
      voice_ai_style: 'auto',
      voice_ai_base_url: 'https://api.deepseek.com/v1',
      voice_ai_model: 'deepseek-chat',
      voice_ai_custom_prompt: '',
      voice_translate_target: 'en',
      voice_lookup_enabled: false,
      voice_lookup_target: 'zh',
      voice_selection_rewrite: false,
      auto_update: true,
      show_toolbar: false,
      clipboard_history_enabled: false
    },
    system_light: new URLSearchParams(location.search).get('theme') !== 'dark',
    build_version: '1.0.1-beta.6',
    dict_entries: 2452750,
    lm_name: 'wanxiang-lts-zh-hans.gram',
    lm_size_mb: 364.5,
    neural_loaded: true,
    neural_name: 'rerank-8x448',
    wubi86_loaded: true,
    wubi98_loaded: true,
    config_dir: '%APPDATA%\\Tongjia',
    snippets: [],
    custom_phrases: [],
    blocked: [],
    user_words_total: 4,
    user_words: [
      { word: '桐家输入法', pinyin: 'tongjiashurufa', segmented_pinyin: "tong'jia'shu'ru'fa", count: 12, last_used_sec: 1796560000 },
      { word: '万象模型', pinyin: 'wanxiangmoxing', segmented_pinyin: "wan'xiang'mo'xing", count: 6, last_used_sec: 1796559000 },
      { word: '防误触', pinyin: 'fangwuchu', segmented_pinyin: "fang'wu'chu", count: 4, last_used_sec: 1796558000 },
      { word: '收没收到', pinyin: 'shoumeishoudao', segmented_pinyin: "shou'mei'shou'dao", count: 3, last_used_sec: 1796557000 }
    ],
    personal_entities_total: 3,
    personal_entities: [
      { kind: 'email', label: '邮箱', value: 'wotrix@foxmail.com', count: 5, last_used_sec: 1796560000 },
      { kind: 'url', label: '网址', value: 'https://86ai.one', count: 3, last_used_sec: 1796559000 },
      { kind: 'long_number', label: '号码', value: '2017149420', count: 2, last_used_sec: 1796558000 }
    ],
    personal_categories: ['工作'],
    clipboard_count: 14,
    clipboard_categories: ['工作', '常用链接'],
    typing_stats: {
      today_chars: 6420,
      today_commits: 1280,
      total_chars: 684200,
      total_commits: 142800,
      voice_chars: 2324,
      top1_rate: 93.4,
      active_days: 128,
      peak_day_chars: 11240,
      today_label: '12月09日',
      streak_days: 128,
      level_num: 6,
      level_title: '疾风手',
      ranges: {
        today: {
          subtitle: '今日数据 · 实时统计中（12月09日）',
          total_chars: 6420,
          total_commits: 1280,
          delta_pct: 12.1,
          avg_cpm: 82,
          peak_cpm: 143,
          voice_chars: 2324,
          voice_ratio: 36.2,
          saved_minutes: 22,
          top1_rate: 93.4,
          trend: [
            { label: '08:00', full_label: '08:00 - 10:00', keyboard: 310, voice: 190, total: 500 },
            { label: '10:00', full_label: '10:00 - 12:00', keyboard: 960, voice: 540, total: 1500 },
            { label: '12:00', full_label: '12:00 - 14:00', keyboard: 390, voice: 280, total: 670 },
            { label: '14:00', full_label: '14:00 - 16:00', keyboard: 1120, voice: 680, total: 1800 },
            { label: '16:00', full_label: '16:00 - 18:00', keyboard: 910, voice: 470, total: 1380 },
            { label: '18:00', full_label: '18:00 - 20:00', keyboard: 380, voice: 190, total: 570 }
          ],
          methods: [
            { key: 'keyboard', label: '拼音打字', chars: 3595, pct: 56 },
            { key: 'voice', label: '语音输入', chars: 2311, pct: 36 },
            { key: 'clipboard', label: '剪贴板 / 短语', chars: 385, pct: 6 },
            { key: 'symbol', label: '表情符号', chars: 129, pct: 2 }
          ],
          apps: [
            { app: 'VS Code', chars: 2340, pct: 36 },
            { app: '微信', chars: 1780, pct: 28 },
            { app: 'Chrome', chars: 1210, pct: 19 },
            { app: '飞书文档', chars: 1090, pct: 17 }
          ]
        }
      },
      heatmap_18w: Array.from({ length: 126 }, (_, i) => ({
        date: `2026-12-${String((i % 28) + 1).padStart(2, '0')}`,
        chars: ((i * 37) % 5) * 420,
        level: (i * 37) % 5,
        is_today: i === 125
      })),
      top_words: [
        { word: '桐家输入法', count: 48, pct: 100 },
        { word: '剪贴板', count: 36, pct: 75 },
        { word: '快捷键', count: 29, pct: 60 },
        { word: '候选窗', count: 24, pct: 50 },
        { word: '语音输入', count: 19, pct: 40 }
      ],
      achievements: [
        { id: 'daily_10k', title: '键盘侠客', desc: '单日破万字', unlocked: true, progress_pct: 100 },
        { id: 'voice_pioneer', title: '语音先锋', desc: '语音占比 30%+', unlocked: true, progress_pct: 100 },
        { id: 'efficiency_pro', title: '高效能手', desc: '峰值 143 字/分', unlocked: true, progress_pct: 100 },
        { id: 'million_master', title: '百万字宗师', desc: '进度 68%', unlocked: false, progress_pct: 68 }
      ]
    },
    voice: {
      model_installed: urlParams.get('voice_model') === '1',
      model_dir: 'data\\asr\\x-asr',
      model_size_mb: 167.5,
      installed_models: urlParams.get('voice_model') === '1' ? ['standard'] : [],
      installed_model_sizes_mb: urlParams.get('voice_model') === '1' ? { standard: 167.5 } : {},
      active_local_model: 'standard',
      has_cloud_api_key: false,
      has_llm_api_key: true,
      conflict_with_deferred: false,
      other_ime_supported: true
    },
    neural_avg_ms: 1.4,
    ai_usage: {
      today: {
        text_calls: 28,
        prompt_tokens: 9420,
        completion_tokens: 4180,
        total_tokens: 13600,
        estimated_calls: 0,
        text_avg_ms: 480,
        polish_calls: 9,
        translate_calls: 14,
        lookup_calls: 4,
        rewrite_calls: 1,
        voice_local_calls: 11,
        voice_cloud_calls: 3,
        voice_total_calls: 14,
        voice_audio_ms: 146000,
        voice_avg_ms: 260,
        voice_cloud_audio_ms: 42000,
        voice_cloud_avg_ms: 340
      },
      month: {
        text_calls: 342,
        prompt_tokens: 118400,
        completion_tokens: 52600,
        total_tokens: 171000,
        estimated_calls: 0,
        text_avg_ms: 510,
        polish_calls: 120,
        translate_calls: 168,
        lookup_calls: 41,
        rewrite_calls: 13,
        voice_local_calls: 164,
        voice_cloud_calls: 28,
        voice_total_calls: 192,
        voice_audio_ms: 1840000,
        voice_avg_ms: 245,
        voice_cloud_audio_ms: 318000,
        voice_cloud_avg_ms: 355
      },
      total: {
        text_calls: 1280,
        prompt_tokens: 462000,
        completion_tokens: 198000,
        total_tokens: 660000,
        estimated_calls: 0,
        text_avg_ms: 495,
        polish_calls: 450,
        translate_calls: 610,
        lookup_calls: 162,
        rewrite_calls: 58,
        voice_local_calls: 580,
        voice_cloud_calls: 94,
        voice_total_calls: 674,
        voice_audio_ms: 6420000,
        voice_avg_ms: 252,
        voice_cloud_audio_ms: 1120000,
        voice_cloud_avg_ms: 348
      }
    }
  };

  const mockDefaults = {
    ...structuredClone(mockDb.prefs), accent_theme: 0, theme_mode: 'auto',
    vertical_candidates: false, show_pinyin_row: false, fuzzy_enabled: false
  };

  async function mockInvoke(type, action, payload) {
    if (action === 'backup_history') return { ok: true, data: { files: [] } };
    if (action === 'set_auto_backup') {
      mockDb.auto_backup = payload.enabled;
      return { ok: true, data: { enabled: payload.enabled } };
    }
    if (type === 'rpc' && action === 'check_for_updates') return {ok: true, status: 'empty'};
    if (type === 'file_dialog') return { ok: true, cancelled: true };
    if (action === 'get_state') return { ok: true, data: structuredClone(mockDb) };
    if (action === 'update_prefs') {
      mockDb.prefs = structuredClone(payload);
      return { ok: true, data: structuredClone(mockDb.prefs) };
    }
    if (action === 'reset_defaults') {
      mockDb.prefs = structuredClone(mockDefaults);
      mockDb.voice.conflict_with_deferred = false;
      return { ok: true, data: structuredClone(mockDb.prefs) };
    }
    if (action === 'preview_query') {
      const q = (payload.raw || '').toLowerCase();
      if (q.includes('chanp')) {
        return { ok: true, data: [
          { word: '产品名', pinyin: "chan'pin'ming", comment: 'chan pin ming' },
          { word: '产品吗', pinyin: "chan'pin'ma", comment: 'chan pin ma' }
        ]};
      }
      return { ok: true, data: [
        { word: '桐家', pinyin: "tong'jia", comment: '' },
        { word: '同价', pinyin: "tong'jia", comment: '' },
        { word: '通假', pinyin: "tong'jia", comment: '' }
      ]};
    }
    if (action === 'save_snippets') {
      mockDb.snippets = payload;
      return { ok: true, data: structuredClone(mockDb.snippets) };
    }
    if (action === 'save_custom_phrases') {
      mockDb.custom_phrases = payload;
      return { ok: true, data: structuredClone(mockDb.custom_phrases) };
    }
    if (action === 'unblock_word') {
      mockDb.blocked = mockDb.blocked.filter(b => !(b.pinyin === payload.pinyin && b.word === payload.word));
      return { ok: true, data: { blocked: structuredClone(mockDb.blocked) } };
    }
    if (action === 'list_personal_entities') {
      return { ok: true, data: { total: mockDb.personal_entities.length, items: structuredClone(mockDb.personal_entities), categories: structuredClone(mockDb.personal_categories) } };
    }
    if (action === 'add_personal_category') {
      const n = String(payload.name || '').trim();
      if (n && !mockDb.personal_categories.includes(n)) mockDb.personal_categories.push(n);
      return { ok: true, data: { added: true, categories: structuredClone(mockDb.personal_categories) } };
    }
    if (action === 'remove_personal_category') {
      const n = String(payload.name || '').trim();
      mockDb.personal_categories = mockDb.personal_categories.filter(c => c !== n);
      mockDb.personal_entities = mockDb.personal_entities.map(e => e.kind === `custom:${n}` ? { ...e, kind: 'long_number', label: '号码' } : e);
      return { ok: true, data: { total: mockDb.personal_entities.length, items: structuredClone(mockDb.personal_entities), categories: structuredClone(mockDb.personal_categories) } };
    }
    if (action === 'add_personal_entity') {
      const v = String(payload.value || '').trim();
      const k = String(payload.kind || '');
      const label = k.startsWith('custom:') ? k.slice(7) : (k === 'email' ? '邮箱' : k === 'phone' ? '手机' : '号码');
      if (v) mockDb.personal_entities.unshift({ kind: k || 'long_number', label, value: v, count: 1, last_used_sec: Date.now() });
      return { ok: true, data: { added: 1, total: mockDb.personal_entities.length, items: structuredClone(mockDb.personal_entities), categories: structuredClone(mockDb.personal_categories) } };
    }
    if (action === 'remove_personal_entity') {
      mockDb.personal_entities = mockDb.personal_entities.filter(e => e.value !== payload.value);
      return { ok: true, data: { removed: true, total: mockDb.personal_entities.length, items: structuredClone(mockDb.personal_entities) } };
    }
    if (action === 'voice_status') {
      const tier = mockDb.prefs.voice_local_model === 'large' && (mockDb.voice.installed_models || []).includes('large')
        ? 'large'
        : ((mockDb.voice.installed_models || []).includes('standard') ? 'standard' : (mockDb.voice.active_local_model || 'standard'));
      mockDb.voice.active_local_model = tier;
      mockDb.voice.model_size_mb = (mockDb.voice.installed_model_sizes_mb && mockDb.voice.installed_model_sizes_mb[tier]) || (tier === 'large' ? 937.0 : 167.5);
      mockDb.voice.conflict_with_deferred = Boolean(mockDb.prefs.voice_enabled && mockDb.prefs.deferred_mode && mockDb.prefs.deferred_trigger_key === 'right_alt');
      return { ok: true, data: structuredClone(mockDb.voice) };
    }
    if (action === 'ai_usage_get') {
      return { ok: true, data: structuredClone(mockDb.ai_usage) };
    }
    if (action === 'voice_model_catalog') {
      return {
        ok: true,
        data: {
          models: [
            { tier: 'standard', name: 'X-ASR-zh-en', available: true, size_mb: 131 },
            { tier: 'large', name: 'Qwen3-ASR-0.6B', available: true, size_mb: 803 }
          ]
        }
      };
    }
    if (action === 'download_voice_model') {
      const tier = (payload && payload.tier === 'large') ? 'large' : 'standard';
      mockDb.voice.model_installed = true;
      mockDb.voice.active_local_model = tier;
      if (!Array.isArray(mockDb.voice.installed_models)) mockDb.voice.installed_models = [];
      if (!mockDb.voice.installed_models.includes(tier)) mockDb.voice.installed_models.push(tier);
      if (!mockDb.voice.installed_model_sizes_mb) mockDb.voice.installed_model_sizes_mb = {};
      mockDb.voice.installed_model_sizes_mb[tier] = tier === 'large' ? 937.0 : 167.5;
      mockDb.voice.model_size_mb = mockDb.voice.installed_model_sizes_mb[tier];
      return { ok: true, tier };
    }
    if (action === 'translate_model_status') {
      return {
        ok: true,
        data: {
          installed: Boolean(mockDb.translateInstalled),
          available: true,
          name: 'OPUS-MT zh-en',
          size_mb: 151
        }
      };
    }
    if (action === 'download_translate_model') {
      mockDb.translateInstalled = true;
      return { ok: true };
    }
    if (action === 'ai_styles_list') {
      return {
        ok: true,
        data: {
          items: structuredClone(mockDb.aiStyles || [
            { id: 'pr-en', name: '英文 PR', prompt: '改写为简洁地道的技术英文，保留代码标识', apps: ['Code.exe', 'Cursor.exe'] }
          ])
        }
      };
    }
    if (action === 'ai_styles_save') {
      mockDb.aiStyles = Array.isArray(payload?.items) ? structuredClone(payload.items) : [];
      return { ok: true, data: { items: structuredClone(mockDb.aiStyles) } };
    }
    if (action === 'voice_retry_audio') {
      return { ok: true, data: { text: '已使用高精度引擎重新转写', engine: 'Qwen3-ASR-0.6B', copied: true } };
    }
    if (action === 'ai_usage_reset') {
      const zero = {
        text_calls: 0, prompt_tokens: 0, completion_tokens: 0, total_tokens: 0, estimated_calls: 0,
        text_avg_ms: 0, polish_calls: 0, translate_calls: 0, lookup_calls: 0, rewrite_calls: 0,
        voice_local_calls: 0, voice_cloud_calls: 0, voice_total_calls: 0, voice_audio_ms: 0, voice_avg_ms: 0,
        voice_cloud_audio_ms: 0, voice_cloud_avg_ms: 0
      };
      mockDb.ai_usage = { today: { ...zero }, month: { ...zero }, total: { ...zero } };
      return { ok: true, data: structuredClone(mockDb.ai_usage) };
    }
    if (action === 'voice_list_mics') {
      return {
        ok: true,
        data: {
          devices: [
            { id: 'mock-mic-1', name: '麦克风 (Senary Audio)', is_default: true },
            { id: 'mock-mic-2', name: '蓝牙耳机麦克风', is_default: false }
          ]
        }
      };
    }
    if (action === 'voice_mic_test_start') {
      mockDb._micTestActive = true;
      return { ok: true, data: true };
    }
    if (action === 'voice_mic_test_stop') {
      mockDb._micTestActive = false;
      return { ok: true, data: true };
    }
    if (action === 'voice_mic_test_poll') {
      if (!mockDb._micTestActive) return { ok: true, data: { active: false, level: 0, bands: [0, 0, 0, 0, 0] } };
      const t = Date.now() / 160;
      const lvl = Math.round((0.45 + 0.4 * Math.abs(Math.sin(t))) * 1000);
      return { ok: true, data: { active: true, level: lvl, bands: [lvl * 0.6, lvl * 0.85, lvl, lvl * 0.8, lvl * 0.55].map(Math.round) } };
    }
    if (action === 'voice_save_api_key') {
      mockDb.voice.has_cloud_api_key = Boolean((payload.api_key || '').trim());
      return { ok: true, data: structuredClone(mockDb.voice) };
    }
    if (action === 'voice_save_llm_key') {
      mockDb.voice.has_llm_api_key = Boolean((payload.api_key || '').trim());
      return { ok: true, data: { voice: structuredClone(mockDb.voice) } };
    }
    if (action === 'voice_test_llm') {
      const isLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((payload.base_url || '').trim());
      if (!isLocal && !payload.api_key && !mockDb.voice.has_llm_api_key) {
        return { ok: false, error: '请先输入或保存 API Key' };
      }
      return { ok: true, data: { message: '连接正常', latency_ms: 286 } };
    }
    if (action === 'voice_test_cloud') {
      if (!payload.api_key && !mockDb.voice.has_cloud_api_key) {
        return { ok: false, error: '请先输入或保存 API Key' };
      }
      return { ok: true, data: { message: `连接正常`, latency_ms: 312 } };
    }
    if (action === 'voice_fix_conflict') {
      mockDb.prefs.deferred_trigger_key = 'shift_space';
      mockDb.voice.conflict_with_deferred = false;
      return { ok: true, data: { prefs: structuredClone(mockDb.prefs), voice: structuredClone(mockDb.voice) } };
    }
    if (action === 'clear_personal_entities') {
      const n = mockDb.personal_entities.length;
      mockDb.personal_entities = [];
      return { ok: true, data: { cleared: n, total: 0, items: [] } };
    }
    if (action === 'add_clipboard_category') {
      const n = String(payload.name || '').trim();
      if (n && !mockDb.clipboard_categories.includes(n)) mockDb.clipboard_categories.push(n);
      return { ok: true, data: { categories: structuredClone(mockDb.clipboard_categories) } };
    }
    if (action === 'remove_clipboard_category') {
      const n = String(payload.name || '').trim();
      mockDb.clipboard_categories = mockDb.clipboard_categories.filter(c => c !== n);
      return { ok: true, data: { categories: structuredClone(mockDb.clipboard_categories) } };
    }
    if (action === 'clear_blocked') {
      const n = mockDb.blocked.length;
      mockDb.blocked = [];
      return { ok: true, data: { cleared: n } };
    }
    if (action === 'local_learning_status' || action === 'reset_personal_reranker') {
      return {ok:true, data:{available:true,total:0,active:false,shadow:false}};
    }
    if (action === 'reset_auto_adapt') {
      return { ok: true, data: { cleared: 0 } };
    }
    if (action === 'list_user_words') {
      const q = (payload.query || '').trim().toLowerCase();
      const lim = payload.limit || 80;
      const items = mockDb.user_words.filter(e =>
        !q || e.word.toLowerCase().includes(q) || e.pinyin.includes(q) || e.segmented_pinyin.includes(q)
      ).slice(0, lim);
      return { ok: true, data: { total: mockDb.user_words.length, items: structuredClone(items) } };
    }
    if (action === 'delete_user_word') {
      mockDb.user_words = mockDb.user_words.filter(e => !(e.pinyin === payload.pinyin && e.word === payload.word));
      mockDb.user_words_total = mockDb.user_words.length;
      return { ok: true, data: { removed: true, total: mockDb.user_words.length } };
    }
    if (action === 'list_personal_entities') {
      const items = mockDb.personal_entities || [];
      return { ok: true, data: { total: items.length, items: structuredClone(items) } };
    }
    if (action === 'add_personal_entity') {
      const val = (payload.value || '').trim();
      mockDb.personal_entities = mockDb.personal_entities || [];
      if (val && !mockDb.personal_entities.some(e => e.value === val)) {
        const labelMap = { phone: '手机', id_card: '身份证', email: '邮箱', ip: 'IP', url: '网址', long_number: '号码', address: '地址' };
        const kind = payload.kind && labelMap[payload.kind] ? payload.kind : (val.includes('@') ? 'email' : /^1[3-9]\d{9}$/.test(val) ? 'phone' : 'address');
        mockDb.personal_entities.unshift({ kind, label: labelMap[kind] || '记忆', value: val, count: 1, last_used_sec: Date.now() / 1000 });
      }
      return { ok: true, data: { added: 1, total: mockDb.personal_entities.length, items: structuredClone(mockDb.personal_entities) } };
    }
    if (action === 'remove_personal_entity') {
      mockDb.personal_entities = (mockDb.personal_entities || []).filter(e => e.value !== payload.value);
      return { ok: true, data: { removed: true, total: mockDb.personal_entities.length, items: structuredClone(mockDb.personal_entities) } };
    }
    if (action === 'voice_status') {
      const tier = mockDb.prefs.voice_local_model === 'large' && (mockDb.voice.installed_models || []).includes('large')
        ? 'large'
        : ((mockDb.voice.installed_models || []).includes('standard') ? 'standard' : (mockDb.voice.active_local_model || 'standard'));
      mockDb.voice.active_local_model = tier;
      mockDb.voice.model_size_mb = (mockDb.voice.installed_model_sizes_mb && mockDb.voice.installed_model_sizes_mb[tier]) || (tier === 'large' ? 937.0 : 167.5);
      mockDb.voice.conflict_with_deferred = Boolean(mockDb.prefs.voice_enabled && mockDb.prefs.deferred_mode && mockDb.prefs.deferred_trigger_key === 'right_alt');
      return { ok: true, data: structuredClone(mockDb.voice) };
    }
    if (action === 'ai_usage_get') {
      return { ok: true, data: structuredClone(mockDb.ai_usage) };
    }
    if (action === 'voice_model_catalog') {
      return {
        ok: true,
        data: {
          models: [
            { tier: 'standard', name: 'X-ASR-zh-en', available: true, size_mb: 131 },
            { tier: 'large', name: 'Qwen3-ASR-0.6B', available: true, size_mb: 803 }
          ]
        }
      };
    }
    if (action === 'download_voice_model') {
      const tier = (payload && payload.tier === 'large') ? 'large' : 'standard';
      mockDb.voice.model_installed = true;
      mockDb.voice.active_local_model = tier;
      if (!Array.isArray(mockDb.voice.installed_models)) mockDb.voice.installed_models = [];
      if (!mockDb.voice.installed_models.includes(tier)) mockDb.voice.installed_models.push(tier);
      if (!mockDb.voice.installed_model_sizes_mb) mockDb.voice.installed_model_sizes_mb = {};
      mockDb.voice.installed_model_sizes_mb[tier] = tier === 'large' ? 937.0 : 167.5;
      mockDb.voice.model_size_mb = mockDb.voice.installed_model_sizes_mb[tier];
      return { ok: true, tier };
    }
    if (action === 'translate_model_status') {
      return {
        ok: true,
        data: {
          installed: Boolean(mockDb.translateInstalled),
          available: true,
          name: 'OPUS-MT zh-en',
          size_mb: 151
        }
      };
    }
    if (action === 'download_translate_model') {
      mockDb.translateInstalled = true;
      return { ok: true };
    }
    if (action === 'ai_styles_list') {
      return {
        ok: true,
        data: {
          items: structuredClone(mockDb.aiStyles || [
            { id: 'pr-en', name: '英文 PR', prompt: '改写为简洁地道的技术英文，保留代码标识', apps: ['Code.exe', 'Cursor.exe'] }
          ])
        }
      };
    }
    if (action === 'ai_styles_save') {
      mockDb.aiStyles = Array.isArray(payload?.items) ? structuredClone(payload.items) : [];
      return { ok: true, data: { items: structuredClone(mockDb.aiStyles) } };
    }
    if (action === 'voice_retry_audio') {
      return { ok: true, data: { text: '已使用高精度引擎重新转写', engine: 'Qwen3-ASR-0.6B', copied: true } };
    }
    if (action === 'ai_usage_reset') {
      const zero = {
        text_calls: 0, prompt_tokens: 0, completion_tokens: 0, total_tokens: 0, estimated_calls: 0,
        text_avg_ms: 0, polish_calls: 0, translate_calls: 0, lookup_calls: 0, rewrite_calls: 0,
        voice_local_calls: 0, voice_cloud_calls: 0, voice_total_calls: 0, voice_audio_ms: 0, voice_avg_ms: 0,
        voice_cloud_audio_ms: 0, voice_cloud_avg_ms: 0
      };
      mockDb.ai_usage = { today: { ...zero }, month: { ...zero }, total: { ...zero } };
      return { ok: true, data: structuredClone(mockDb.ai_usage) };
    }
    if (action === 'voice_list_mics') {
      return {
        ok: true,
        data: {
          devices: [
            { id: 'mock-mic-1', name: '麦克风 (Senary Audio)', is_default: true },
            { id: 'mock-mic-2', name: '蓝牙耳机麦克风', is_default: false }
          ]
        }
      };
    }
    if (action === 'voice_mic_test_start') {
      mockDb._micTestActive = true;
      return { ok: true, data: true };
    }
    if (action === 'voice_mic_test_stop') {
      mockDb._micTestActive = false;
      return { ok: true, data: true };
    }
    if (action === 'voice_mic_test_poll') {
      if (!mockDb._micTestActive) return { ok: true, data: { active: false, level: 0, bands: [0, 0, 0, 0, 0] } };
      const t = Date.now() / 160;
      const lvl = Math.round((0.45 + 0.4 * Math.abs(Math.sin(t))) * 1000);
      return { ok: true, data: { active: true, level: lvl, bands: [lvl * 0.6, lvl * 0.85, lvl, lvl * 0.8, lvl * 0.55].map(Math.round) } };
    }
    if (action === 'voice_save_api_key') {
      mockDb.voice.has_cloud_api_key = Boolean((payload.api_key || '').trim());
      return { ok: true, data: structuredClone(mockDb.voice) };
    }
    if (action === 'voice_save_llm_key') {
      mockDb.voice.has_llm_api_key = Boolean((payload.api_key || '').trim());
      return { ok: true, data: { voice: structuredClone(mockDb.voice) } };
    }
    if (action === 'voice_test_llm') {
      const isLocal = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])/i.test((payload.base_url || '').trim());
      if (!isLocal && !payload.api_key && !mockDb.voice.has_llm_api_key) {
        return { ok: false, error: '请先输入或保存 API Key' };
      }
      return { ok: true, data: { message: '连接正常', latency_ms: 286 } };
    }
    if (action === 'voice_test_cloud') {
      if (!payload.api_key && !mockDb.voice.has_cloud_api_key) {
        return { ok: false, error: '请先输入或保存 API Key' };
      }
      return { ok: true, data: { message: `连接正常`, latency_ms: 312 } };
    }
    if (action === 'voice_fix_conflict') {
      mockDb.prefs.deferred_trigger_key = 'shift_space';
      mockDb.voice.conflict_with_deferred = false;
      return { ok: true, data: { prefs: structuredClone(mockDb.prefs), voice: structuredClone(mockDb.voice) } };
    }
    if (action === 'clear_personal_entities') {
      const n = (mockDb.personal_entities || []).length;
      mockDb.personal_entities = [];
      return { ok: true, data: { cleared: n, total: 0, items: [] } };
    }
    if (action === 'update_hotkeys') {
      const pKey = String(payload?.panel_hotkey || '').trim();
      const cKey = String(payload?.clipboard_hotkey || '').trim();
      if (pKey && cKey && pKey.toLowerCase() === cKey.toLowerCase()) {
        return { ok: false, error: '「综合输入板」与「独立剪贴板」不能使用相同的快捷键' };
      }
      const blocked = { 'ctrl+c': '系统复制', 'ctrl+v': '系统粘贴', 'ctrl+space': '桐家切中英', 'alt+f4': '关闭窗口' };
      for (const k of [pKey, cKey]) {
        const hit = blocked[k.toLowerCase()];
        if (hit) return { ok: false, error: `快捷键 ${k} 与「${hit}」冲突，请更换组合` };
      }
      mockDb.prefs.panel_hotkey = pKey;
      mockDb.prefs.clipboard_hotkey = cKey;
      return { ok: true, data: { prefs: structuredClone(mockDb.prefs), panel_hotkey: pKey, clipboard_hotkey: cKey } };
    }
    if (action === 'open_clipboard_panel') {
      return { ok: true, data: true };
    }
    if (action === 'reset_typing_stats') {
      mockDb.typing_stats = {
        today_chars: 0,
        today_commits: 0,
        total_chars: 0,
        total_commits: 0,
        voice_chars: 0,
        top1_rate: 0,
        active_days: 0,
        peak_day_chars: 0,
        recent_7_days: (mockDb.typing_stats.recent_7_days || []).map(d => ({ ...d, chars: 0 }))
      };
      return { ok: true, data: structuredClone(mockDb.typing_stats) };
    }
    return { ok: true, data: true };
  }

  /* ==================== 应用状态 ==================== */
  const urlModal = urlParams.get('modal');
  const urlConfirmFuzzy = urlParams.get('confirm');
  const initTabCandidate = window.__TJ_INIT_TAB || urlTab;
  const urlSubtab = urlParams.get('subtab');
  const state = {
    tab: NAV_ITEMS.some(n => n.id === initTabCandidate) ? initTabCandidate : 'input',
    snippetsSubtab: ['snippets', 'clipboard', 'panel'].includes(urlSubtab) ? urlSubtab : 'snippets',
    activeModal: (['emoji', 'fuzzy', 'snippet', 'userwords', 'personal', 'blocked', 'terms', 'privacy', 'credits', 'feedback'].includes(urlModal)) ? urlModal : null,
    editingSnippetIdx: null,
    pendingFuzzyKey: FUZZY_ITEMS.some(it => it.key === urlConfirmFuzzy) ? urlConfirmFuzzy : null,
    fuzzyScrollTop: 0,
    userWordQuery: '',
    userWordView: (() => { try { return localStorage.getItem('tj_uw_view') === 'grid' ? 'grid' : 'list'; } catch { return 'list'; } })(),
    personalFilter: '',
    personalCatAdding: false,
    clipCatAdding: false,
    search: '',
    lastShuangpin: 'xiaohe',
    lastWubi: 'wubi86',
    lastCangjie: 'cangjie5',
    dropdownOpen: null,
    sandboxOpen: false,
    sandboxRaw: '',
    sandboxCands: [],
    voiceTestState: null,
    voiceTesting: false,
    voicePreviewMode: 'listening',
    voiceLangOpen: false,
    recordingHotkey: null,
    hotkeyError: null,
    statsRange: 'today',
    aiSubTab: 'text',
    aiUsageRange: 'today',
    aiProviderDropOpen: false,
    aiModelDropOpen: false,
    aiKeyVisible: false,
    voiceKeyVisible: false,
    aiTextDraft: null,
    aiVoiceDraft: null,
    aiCustomMemory: { text: { url: '', model: '' }, voice: { url: '', model: '' } },
    aiCloudExpandedInLocal: false,
    voiceCatalog: null,
    voiceDownloadTier: '',
    voiceDownloadPercent: 0,
    statsPrivacy: false,
    statsSceneTab: 'auto',
    data: null
  };

  /* ==================== 工具函数 ==================== */
  const $ = (sel) => document.querySelector(sel);
  let toastTimer = null;
  function showToast(msg) {
    const el = $('#toast');
    el.textContent = msg;
    el.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove('show'), 2200);
  }

  function openConfirm(title, desc, confirmLabel, onConfirm) {
    $('#modalTitle').textContent = title;
    $('#modalDesc').textContent = desc;
    $('#modalConfirm').textContent = confirmLabel || '确定';
    const mask = $('#modalMask');
    mask.classList.add('open');
    const close = () => mask.classList.remove('open');
    $('#modalCancel').onclick = close;
    mask.onclick = (e) => { if (e.target === mask) close(); };
    $('#modalConfirm').onclick = async () => {
      close();
      await onConfirm();
    };
  }

  function escapeHtml(s) {
    return String(s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function fuzzyEnabledCount() {
    if (!state.data) return 0;
    const f = state.data.prefs.fuzzy;
    return FUZZY_ITEMS.reduce((acc, it) => acc + (f[it.key] ? 1 : 0), 0);
  }

  function shuangpinName(key) {
    const found = SHUANGPIN_SCHEMES.find(s => s.key === key);
    return found ? found.name : '小鹤双拼';
  }

  function fontSizeStepIndex(sz) {
    const val = Number(sz || 19);
    let best = 2;
    let bestDiff = 999;
    FONT_SIZE_STEPS.forEach((s, i) => {
      const d = Math.abs(s - val);
      if (d < bestDiff) { bestDiff = d; best = i; }
    });
    return best;
  }

  function resolveLightMode() {
    if (!state.data) return true;
    const mode = state.data.prefs.theme_mode || 'auto';
    if (mode === 'light') return true;
    if (mode === 'dark') return false;
    return Boolean(state.data.system_light);
  }

  function applyThemeTokens() {
    if (!state.data) return;
    const isLight = resolveLightMode();
    document.documentElement.dataset.theme = isLight ? 'light' : 'dark';
    document.documentElement.dataset.accent = String(state.data.prefs.accent_theme ?? 0);
    postWindowCmd('set_theme', { light: isLight });
  }

  function resolveHotkeyStr(prefs, key, fallback) {
    if (!prefs || typeof prefs[key] !== 'string') return fallback;
    return prefs[key].trim();
  }

  function splitHotkeyTokens(spec) {
    const s = String(spec || '').trim();
    if (!s) return [];
    return s.split('+').map(t => t.trim()).filter(Boolean);
  }

  function renderHotkeyKbd(spec, emptyText = '未启用') {
    const tokens = splitHotkeyTokens(spec);
    if (!tokens.length) {
      return `<span style="color:var(--text-muted);font-size:12px;">${escapeHtml(emptyText)}</span>`;
    }
    return tokens.map((k, idx) => `${idx > 0 ? '<span class="kbd-plus">+</span>' : ''}<kbd>${escapeHtml(k)}</kbd>`).join('');
  }

  function keyboardEventToHotkeySpec(e) {
    const code = e.code || '';
    const modifierCodes = new Set([
      'ControlLeft', 'ControlRight', 'AltLeft', 'AltRight',
      'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight'
    ]);
    if (modifierCodes.has(code)) return { kind: 'modifier_only' };

    let keyToken = null;
    if (/^Key([A-Z])$/.test(code)) {
      keyToken = code.slice(3);
    } else if (/^Digit([0-9])$/.test(code)) {
      keyToken = code.slice(5);
    } else if (/^F([1-9]|1[0-2])$/.test(code)) {
      keyToken = code;
    } else {
      const codeMap = {
        Space: 'Space',
        Tab: 'Tab',
        Insert: 'Insert',
        Delete: 'Delete',
        Home: 'Home',
        End: 'End',
        PageUp: 'PageUp',
        PageDown: 'PageDown',
        Backquote: 'Backquote',
        Minus: 'Minus',
        Equal: 'Equal',
        BracketLeft: '[',
        BracketRight: ']',
        Backslash: '\\',
        Semicolon: 'Semicolon',
        Quote: "'",
        Comma: 'Comma',
        Period: 'Period',
        Slash: 'Slash'
      };
      keyToken = codeMap[code] || null;
    }

    if (!keyToken) {
      return { kind: 'invalid', error: '暂不支持将该按键设为全局快捷键，请使用字母、数字、符号或 F1–F12' };
    }

    const parts = [];
    if (e.ctrlKey) parts.push('Ctrl');
    if (e.altKey) parts.push('Alt');
    if (e.shiftKey) parts.push('Shift');
    if (e.metaKey) parts.push('Win');

    if (!parts.length) {
      return { kind: 'invalid', error: '全局快捷键需搭配 Ctrl、Alt、Shift 或 Win 修饰键一起按下' };
    }
    if (parts.length === 1 && parts[0] === 'Shift' && !/^F([1-9]|1[0-2])$/.test(keyToken)) {
      return { kind: 'invalid', error: '不能仅用 Shift + 常规字符，否则会影响正常输入大写与标点' };
    }
    parts.push(keyToken);
    return { kind: 'ok', spec: parts.join('+') };
  }

  async function commitHotkeyUpdate(field, nextPanelHotkey, nextClipboardHotkey, toastMsg) {
    const res = await rpc('update_hotkeys', {
      panel_hotkey: nextPanelHotkey,
      clipboard_hotkey: nextClipboardHotkey
    });
    if (!res.ok) {
      state.hotkeyError = { field, message: res.error || '快捷键存在冲突或已被其他软件占用' };
      render();
      return false;
    }
    state.hotkeyError = null;
    state.recordingHotkey = null;
    if (res.data && res.data.prefs) {
      state.data.prefs = res.data.prefs;
    } else {
      state.data.prefs.panel_hotkey = res.data?.panel_hotkey ?? nextPanelHotkey;
      state.data.prefs.clipboard_hotkey = res.data?.clipboard_hotkey ?? nextClipboardHotkey;
    }
    const normVal = field === 'clipboard_hotkey'
      ? (res.data?.clipboard_hotkey ?? nextClipboardHotkey)
      : (res.data?.panel_hotkey ?? nextPanelHotkey);
    render();
    showToast(typeof toastMsg === 'function' ? toastMsg(normVal) : (toastMsg || '全局快捷键已生效'));
    return true;
  }

  async function savePrefs(patchFn, toastText) {
    if (!state.data) return false;
    patchFn(state.data.prefs);
    applyThemeTokens();
    render();
    const res = await rpc('update_prefs', state.data.prefs);
    if (!res.ok) {
      showToast(res.error || '配置保存失败');
      return false;
    }
    state.data.prefs = res.data;
    if (toastText) showToast(toastText);
    if (state.sandboxOpen && state.sandboxRaw) {
      await runSandboxQuery();
    }
    return true;
  }

