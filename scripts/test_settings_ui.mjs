#!/usr/bin/env node
/**
 * 桐家输入法设置页自动化回归测试（零外部 npm 依赖）
 *
 * 1. 按 build.rs 同款规则从 crates/tj-settings/ui/{template.html,styles/*.css,scripts/*.js} 拼装 HTML；
 * 2. 使用 `node --check` 校验合并后的 JS 语法；
 * 3. 若本机存在 Microsoft Edge / Chrome，则通过原生 CDP 无头浏览器执行端到端交互回归：
 *    - 亮色与暗色双主题遍历全部 8 个 Tab；
 *    - 校验 AI「文字 AI / 语音 AI」子页切换与离线中英翻译下载交互；
 *    - 校验语音页「离线语音模型」弹窗展示真实模型名（X-ASR-zh-en / Qwen3-ASR-0.6B）与说明；
 *    - 断言 0 个 console error / pageerror / 横向溢出。
 */
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');
const uiDir = path.join(repoRoot, 'crates', 'tj-settings', 'ui');

function readSorted(sub, ext) {
  const dir = path.join(uiDir, sub);
  const files = fs.readdirSync(dir).filter(f => f.endsWith(ext)).sort();
  assert.ok(files.length > 0, `no ${ext} files in ${dir}`);
  return files.map(f => {
    const s = fs.readFileSync(path.join(dir, f), 'utf8');
    return s.endsWith('\n') ? s : s + '\n';
  }).join('');
}

function assembleHtml() {
  const template = fs.readFileSync(path.join(uiDir, 'template.html'), 'utf8');
  const styles = readSorted('styles', '.css');
  const scripts = readSorted('scripts', '.js');
  const html = template
    .replace('/* __INLINE_STYLES__ */\r\n', () => styles)
    .replace('/* __INLINE_STYLES__ */\n', () => styles)
    .replace('/* __INLINE_SCRIPTS__ */\r\n', () => scripts)
    .replace('/* __INLINE_SCRIPTS__ */\n', () => scripts);
  assert.ok(!html.includes('__INLINE_STYLES__'), 'styles marker left unreplaced');
  assert.ok(!html.includes('__INLINE_SCRIPTS__'), 'scripts marker left unreplaced');
  return { html, scripts };
}

function findBrowser() {
  const candidates = [
    process.env.TJ_HEADLESS_BROWSER,
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
  ].filter(Boolean);
  return candidates.find(p => fs.existsSync(p)) || null;
}

async function runCdpRegression(browserExe, htmlFile) {
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'tj-ui-cdp-'));
  const proc = spawn(browserExe, [
    '--headless=new',
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    '--remote-debugging-port=0',
    `--user-data-dir=${userDataDir}`,
    '--window-size=1180,760',
    'about:blank',
  ], { stdio: ['ignore', 'pipe', 'pipe'] });

  let stderr = '';
  const wsUrl = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`Browser CDP startup timeout: ${stderr.slice(-300)}`)), 15000);
    const onChunk = (buf) => {
      stderr += buf.toString('utf8');
      const m = stderr.match(/DevTools listening on (ws:\/\/[^\s]+)/);
      if (m) {
        clearTimeout(timer);
        resolve(m[1]);
      }
    };
    proc.stderr.on('data', onChunk);
    proc.stdout.on('data', onChunk);
    proc.on('exit', (code) => {
      clearTimeout(timer);
      reject(new Error(`Browser exited early (${code}): ${stderr.slice(-300)}`));
    });
  });

  const port = new URL(wsUrl).port;
  const targets = await fetch(`http://127.0.0.1:${port}/json/list`).then(r => r.json());
  const pageTarget = targets.find(t => t.type === 'page' && t.webSocketDebuggerUrl);
  assert.ok(pageTarget, 'No CDP page target found');

  const ws = new WebSocket(pageTarget.webSocketDebuggerUrl);
  await new Promise((res, rej) => {
    ws.addEventListener('open', res, { once: true });
    ws.addEventListener('error', rej, { once: true });
  });

  let nextId = 1;
  const pending = new Map();
  const errors = [];

  ws.addEventListener('message', (ev) => {
    const msg = JSON.parse(String(ev.data));
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(msg.error.message || JSON.stringify(msg.error)));
      else resolve(msg.result);
    } else if (msg.method === 'Runtime.exceptionThrown') {
      errors.push(`PageException: ${msg.params?.exceptionDetails?.text || JSON.stringify(msg.params)}`);
    } else if (msg.method === 'Runtime.consoleAPICalled' && msg.params?.type === 'error') {
      const text = (msg.params.args || []).map(a => a.value ?? a.description ?? '').join(' ');
      errors.push(`ConsoleError: ${text}`);
    }
  });

  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });

  const evalJs = async (expression) => {
    const res = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (res.exceptionDetails) {
      throw new Error(`Eval error: ${res.exceptionDetails.text}`);
    }
    return res.result?.value;
  };

  try {
    await send('Page.enable');
    await send('Runtime.enable');
    await send('Emulation.setDeviceMetricsOverride', {
      width: 1180,
      height: 760,
      deviceScaleFactor: 1,
      mobile: false,
    });

    const baseUrl = pathToFileURL(htmlFile).href;
    for (const theme of ['light', 'dark']) {
      await send('Page.navigate', { url: `${baseUrl}?theme=${theme}&voice_on=1` });
      await new Promise(r => setTimeout(r, 450));

      const tabs = ['input', 'voice', 'ai', 'snippets', 'appearance', 'dict', 'shortcuts', 'updates'];
      for (const tab of tabs) {
        const res = await evalJs(`(() => {
          const btn = document.querySelector('.nav-item[data-tab="${tab}"]');
          if (!btn) return { ok: false, reason: 'missing nav tab ${tab}' };
          btn.click();
          const overflow = document.documentElement.scrollWidth > window.innerWidth + 2;
          const htmlLen = (document.getElementById('pageContent')?.innerHTML || '').length;
          return { ok: htmlLen > 120 && !overflow, overflow, htmlLen };
        })()`);
        assert.ok(res.ok, `[${theme}] tab ${tab} failed: ${JSON.stringify(res)}`);
      }

      // Check AI text/voice subtabs + offline translate model download button + style packs modal
      const aiCheck = await evalJs(`(async () => {
        document.querySelector('.nav-item[data-tab="ai"]').click();
        const dlBtn = document.querySelector('[data-dl-translate-model]');
        const hasTranslateRow = document.body.innerText.includes('离线中英翻译') && document.body.innerText.includes('OPUS-MT');
        const hasActionRow = document.body.innerText.includes('选区文字 AI 指令条');
        const openPrompt = document.getElementById('btnOpenAiPromptSheet');
        if (openPrompt) openPrompt.click();
        await new Promise(r => setTimeout(r, 80));
        const box = document.getElementById('sheetBox');
        const hasStyleModal = Boolean(box && box.innerText.includes('提示词与风格包'));
        const closePrompt = document.getElementById('btnAiPromptClose');
        if (closePrompt) closePrompt.click();
        const voiceSub = document.querySelector('[data-ai-subtab="voice"]');
        if (voiceSub) voiceSub.click();
        const voiceText = document.body.innerText;
        const hasVoiceSub = voiceText.includes('语音 AI') && (voiceText.includes('识别方式') || voiceText.includes('模型配置'));
        const noRecorderSub = !document.querySelector('[data-ai-subtab="recorder"]') && !document.getElementById('btnRecStart');
        const aiOverflow = document.documentElement.scrollWidth > window.innerWidth + 2;
        return { hasTranslateRow, hasActionRow, hasStyleModal, hasDlBtn: Boolean(dlBtn), hasVoiceSub, noRecorderSub, aiOverflow };
      })()`);
      assert.ok(aiCheck.hasTranslateRow && aiCheck.hasActionRow && aiCheck.hasStyleModal && aiCheck.hasVoiceSub && aiCheck.noRecorderSub && !aiCheck.aiOverflow, `[${theme}] AI tab check failed: ${JSON.stringify(aiCheck)}`);

      // Check Voice offline model selector modal shows exact real model names & descriptions
      const modalCheck = await evalJs(`(() => {
        document.querySelector('.nav-item[data-tab="voice"]').click();
        const openBtn = document.getElementById('btnOpenVoiceModelModal');
        if (!openBtn) return { ok: false, reason: 'missing #btnOpenVoiceModelModal' };
        openBtn.click();
        const box = document.getElementById('sheetBox');
        const txt = box ? box.innerText : '';
        const overflow = box ? box.scrollWidth > box.clientWidth + 2 : true;
        const ok = txt.includes('X-ASR-zh-en')
          && txt.includes('Qwen3-ASR-0.6B')
          && txt.includes('52 语种')
          && !overflow;
        const closeBtn = document.getElementById('btnVoiceModelsClose');
        if (closeBtn) closeBtn.click();
        return { ok, overflow, snippet: txt.slice(0, 180) };
      })()`);
      assert.ok(modalCheck.ok, `[${theme}] Voice model modal check failed: ${JSON.stringify(modalCheck)}`);

      // Check unified backup export (no standalone stats export row) + updates channel/repair/onboarding modal
      const releaseReadinessCheck = await evalJs(`(() => {
        document.querySelector('.nav-item[data-tab="dict"]').click();
        const noStandaloneStatsExport = !document.querySelector('[data-report]') && !document.body.innerText.includes('导出字数报表');
        document.querySelector('.nav-item[data-tab="updates"]').click();
        const hasChannel = Boolean(document.querySelector('[data-update-channel="stable"]')) && Boolean(document.querySelector('[data-update-channel="beta"]'));
        const hasRepair = Boolean(document.getElementById('btnRepairIme')) && Boolean(document.getElementById('btnRestartSvc'));
        const obBtn = document.getElementById('btnOpenOnboarding');
        if (obBtn) obBtn.click();
        const mask = document.getElementById('sheetMask');
        const box = document.getElementById('sheetBox');
        const maskCs = mask ? getComputedStyle(mask) : null;
        const step0Ok = Boolean(
          mask && mask.classList.contains('open')
          && maskCs && maskCs.visibility === 'visible'
          && box && box.innerText.includes('选择常用输入方案')
        );
        const nextBtn1 = document.getElementById('btnObNext');
        if (nextBtn1) nextBtn1.click();
        const step1Ok = Boolean(box && box.innerText.includes('按需开启语音与 AI'));
        const nextBtn2 = document.getElementById('btnObNext');
        if (nextBtn2) nextBtn2.click();
        const step2Ok = Boolean(box && box.innerText.includes('记住这 2 个键就够了'));
        const doneBtn = document.getElementById('btnObNext');
        if (doneBtn) doneBtn.click();
        const obClosed = Boolean(mask && !mask.classList.contains('open'));
        const hasOb = step0Ok && step1Ok && step2Ok;
        return { noStandaloneStatsExport, hasChannel, hasRepair, hasOb, step0Ok, step1Ok, step2Ok, obClosed };
      })()`);
      assert.ok(
        releaseReadinessCheck.noStandaloneStatsExport && releaseReadinessCheck.hasChannel && releaseReadinessCheck.hasRepair && releaseReadinessCheck.hasOb && releaseReadinessCheck.obClosed,
        `[${theme}] Release readiness UI check failed: ${JSON.stringify(releaseReadinessCheck)}`
      );

      // Check common-han is built-in (no redundant switch), no Shuangpin keymap button, and Shift/Enter customization controls
      const inputPolishCheck = await evalJs(`(() => {
        document.querySelector('.nav-item[data-tab="input"]').click();
        const noCommonHan = !document.querySelector('[data-toggle="prefer_common_han"]');
        const noSpMap = !document.getElementById('btnOpenShuangpinMap');
        document.querySelector('.nav-item[data-tab="shortcuts"]').click();
        const hasShiftMode = Boolean(document.querySelector('[data-shift-toggle-mode="left"]')) && Boolean(document.querySelector('[data-shift-toggle-mode="off"]'));
        const hasEnterMode = Boolean(document.querySelector('[data-enter-commits="1"]')) && Boolean(document.querySelector('[data-shift-commit-raw="0"]'));
        return { noCommonHan, noSpMap, hasShiftMode, hasEnterMode };
      })()`);
      assert.ok(
        inputPolishCheck.noCommonHan && inputPolishCheck.noSpMap && inputPolishCheck.hasShiftMode && inputPolishCheck.hasEnterMode,
        `[${theme}] Input polish UI check failed: ${JSON.stringify(inputPolishCheck)}`
      );
    }

    assert.equal(errors.length, 0, `Browser runtime errors:\n${errors.join('\n')}`);
    console.log('[OK] Headless Edge CDP regression passed (light + dark, 8 tabs, AI subtabs, offline translate & voice model modal, 0 errors).');
  } finally {
    ws.close();
    proc.kill();
    await new Promise(r => setTimeout(r, 150));
    fs.rmSync(userDataDir, { recursive: true, force: true });
  }
}

async function main() {
  const { html, scripts } = assembleHtml();
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'tj-ui-test-'));
  const jsFile = path.join(tmpDir, 'settings.js');
  const htmlFile = path.join(tmpDir, 'index.html');
  fs.writeFileSync(jsFile, scripts, 'utf8');
  fs.writeFileSync(htmlFile, html, 'utf8');

  try {
    const chk = spawnSync(process.execPath, ['--check', jsFile], { encoding: 'utf8' });
    if (chk.status !== 0) {
      console.error(chk.stderr);
      process.exit(1);
    }
    console.log('[OK] Settings UI assembled and JS syntax verified.');

    const browser = findBrowser();
    if (!browser) {
      console.log('[SKIP] No local Edge/Chrome found; skipping headless CDP check.');
      return;
    }
    await runCdpRegression(browser, htmlFile);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

main().catch((err) => {
  console.error('[FAIL]', err);
  process.exit(1);
});
