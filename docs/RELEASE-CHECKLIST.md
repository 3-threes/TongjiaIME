# 桐家输入法（Tongjia IME）公开发布与兼容性验收清单

本清单用于对外发布新 Beta / RC / 正式版前的最终核验，区分**自动化门禁**与**需在干净 Windows 环境人工实测的项目**。

---

## 一、自动化门禁（发版前必须全绿）

1. **核心引擎与排序门禁**：`.\scripts\verify_gates.ps1`
2. **设置页前端回归**：
   - `node scripts/test_settings_ui.mjs`（模块化拼装 + JS 语法 + 无头 Edge CDP 双主题 8 Tab + 离线语音/翻译弹窗）
   - `node scripts/installer/test-update-ui.cjs`
3. **模型与安装器测试**：
   - `cargo test -p tj-asr -p tj-settings -p tj-win-svc --locked --offline`
   - `python scripts/test_fetch_models.py`
   - `python scripts/installer/test-audit.py`
4. **模型仓库双端同步核验（`models-v1`）**：
   - CNB：`https://cnb.cool/NTZ-333/TongjiaIME-Models/-/releases/tag/models-v1`
   - GitHub：`https://github.com/3-threes/TongjiaIME-Models/releases/tag/models-v1`
   - 两端均须完整包含 5 个经过 SHA-256 校验的模型包：`tongjia-keyboard-v1.zip`、`tongjia-tons-v1.zip`、`tongjia-voice-v1.zip`、`tongjia-qwen3-asr-0.6b-v1.zip`、`tongjia-translate-zh-en-v1.zip`。

---

## 二、Windows 代码签名准备（SignPath Foundation 免费开源计划）

1. **开源合规前置条件**（本项目已满足）：
   - OSI 开源许可证：`GPL-3.0-only`（见 `LICENSE`）；
   - 完整第三方版权与模型署名（见 `NOTICE.md`）；
   - GitHub 仓库维护者开启 2FA，且由公开 GitHub Actions（`.github/workflows/release-windows.yml`）可复现构建。
2. **申请与接入步骤（需仓库所有者操作）**：
   - 前往 <https://signpath.org/open-source> 提交 `https://github.com/3-threes/TongjiaIME`；
   - 审核通过后，在 GitHub 仓库 Settings → Secrets 中配置 `SIGNPATH_API_TOKEN` 与 `SIGNPATH_ORGANIZATION_ID`；
   - 在 SignPath 控制台创建项目 `tongjia-ime` 及签名策略 `release-signing`（绑定本仓库 `main` 分支工作流）；
   - 在 GitHub Actions 手动运行 **Windows Release & SignPath Code Signing**（勾选 `sign=true`），核验 `Get-AuthenticodeSignature` 返回 `Valid`。

---

## 三、干净 Windows 虚拟机人工实测矩阵

### 1. 安装、升级与卸载闭环
- [ ] **干净 Windows 10 x64 & Windows 11 x64（普通非管理员账户 + 标准管理员账户）**：首次安装、设为默认输入法、取消勾选默认输入法、系统重启后状态保持。
- [ ] **无 WebView2 环境**：在线补装 WebView2 Evergreen、断网后原窗口重试、离线内置运行时安装。
- [ ] **升级与回退**：从上一版（如 `beta.5`）通过「设置 → 更新和反馈」在线升级，验证个人词库、偏好、已下载的 `X-ASR` / `Qwen3-ASR-0.6B` / `OPUS-MT` 模型完整保留。
- [ ] **卸载恢复**：卸载后系统默认输入法正常恢复，无残留异常 TSF 注册项。

### 2. 显示缩放与深浅色主题
- [ ] **单屏与多屏混合 DPI（100% / 125% / 150% / 200%）**：候选窗、翻译栏、悬浮工具栏、语音悬浮胶囊在主副屏跨屏移动时坐标紧贴光标、字体清晰无裁切。
- [ ] **深浅色系统切换**：候选窗与设置窗口在亮/暗模式切换时首帧无白闪/暗闪。

### 3. 高频宿主软件与核心场景
- [ ] **聊天通讯（微信 / QQ / 飞书 / 钉钉）**：高速连打、长句上屏、表情/颜文字插入、切窗口自动记忆中英文。
- [ ] **代码编辑器与终端（VS Code / Cursor / Windows Terminal）**：免切换英文直输、`Shift+空格` 延迟转换、中英混输专名大小写。
- [ ] **浏览器与办公（Edge / Chrome / Word / WPS / Excel）**：焦点切换、密码框隐私熔断（不记录个人词库）、`v` 键离线整句中英翻译（不配 API Key 与已配 API Key 双场景）。
- [ ] **全屏/无边框游戏**：TSF 自绘模式与快捷键不抢焦点、无崩溃。
- [ ] **语音输入实测**：
  - [ ] 仅装 `X-ASR-zh-en`：按住右 Alt 实时预览流畅、松手极速上屏；
  - [ ] 双装 `X-ASR-zh-en` + `Qwen3-ASR-0.6B`：说话过程由 `X-ASR` 实时预览、松手 `Qwen3` 终稿零争锁；
  - [ ] 「智能」模式下 `Qwen3` 识别粤语/日语短句优先走本地离线，长句（≥ 6s）正常切云端且断网兜底本地。
