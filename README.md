<div align="center">
  <img src="docs/assets/logo.png" width="72" alt="" />
  <h1>桐家输入法　Tongjia&nbsp;IME</h1>
  <p>适用于 Windows 10 / 11 x64 的开源中文输入法</p>
  <p><a href="#功能">功能</a> · <a href="#下载">下载</a> · <a href="#参与贡献">参与贡献</a> · <a href="CHANGELOG.md">更新日志</a> · <a href="DEVELOPMENT.md">开发指南</a></p>
</div>

<p align="center">
  <img src="docs/assets/demo-typing.gif" width="49%" alt="整句输入与候选词演示" />
  <img src="docs/assets/demo-themes.gif" width="49%" alt="主题切换与符号面板演示" />
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/settings-input-dark.png" />
    <img width="49%" src="docs/assets/settings-input-light.png" alt="键盘输入" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/settings-ai-dark.png" />
    <img width="49%" src="docs/assets/settings-ai-light.png" alt="AI 工作台（文字 AI 与语音 AI）" />
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/settings-voice-dark.png" />
    <img width="49%" src="docs/assets/settings-voice-light.png" alt="语音输入与离线模型" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/settings-appearance-dark.png" />
    <img width="49%" src="docs/assets/settings-appearance-light.png" alt="主题与候选窗" />
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/settings-stats-dark.png" />
    <img width="49%" src="docs/assets/settings-stats-light.png" alt="个人词库与输入统计" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/input-panel-dark.png" />
    <img width="49%" src="docs/assets/input-panel-light.png" alt="符号与常用语" />
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/clipboard-panel-dark.png" />
    <img width="49%" src="docs/assets/clipboard-panel-light.png" alt="剪贴板历史" />
  </picture>
</p>

## 功能

- **中文输入**　全拼、六种双拼、小鹤音形、五笔和仓颉，共 14 套方案。支持简繁切换、拆字和拼音纠错。打 `wdyx` 选「我等一下」，打 `beijingtq` 选「北京天气」。
- **中英混输**　默认开启。打 `zhegewentiyouyigebug` 选「这个问题有一个bug」。新应用默认中文，自动记住每个应用的语言。
- **上下文联想**　同样打 `ys`，「要下雨了记得带」后推荐「雨伞」，「出门记得带」后推荐「钥匙」。候选数量按可信度调整，按 `Tab` 展开查看更多。
- **个人词库**　智能调频、自定义短语、候选置顶与屏蔽。[个性化重排](docs/architecture/local-learning.md)（Beta）在本机运行，默认关闭。
- **个人中心**　查看字数和打字趋势。个人备份导出统一打包设置、词库、短语与字数统计，支持分项恢复或开启每日自动备份。
- **语音输入与口述口令**　开启后按住右 `Alt` 说话，松开上屏；选中文字时说话自动变为选区语音改写。支持双离线语音模型按需下载与随时切换：**`X-ASR-zh-en`**（131 MB，轻量极速中英混排）与 **`Qwen3-ASR-0.6B`**（803 MB，通义千问 52 语种与 22 种中文方言），并支持「智能 / 本地 / 云端」三档路由、实时预览、本地零延迟自动分条分段及自然口令（如「翻译成英文…」「写邮件…」「列待办…」「帮我回复…」）。
- **AI 工作台、录音笔与实时字幕**　文字 AI 与语音 AI 独立配置（支持 OpenAI 兼容接口 / 本地 Ollama，密钥由 Windows DPAPI 本机加密存储）：
  - **`Alt + Q` 选区文字 AI**：按 1 下弹出指令条（润色 / 精简 / 帮回复 / 英↔中 / 分条 / 语音指令 / 自定义应用风格包），**连按 2 下直接静默原地润色替换**（`Ctrl + Z` 随时撤回）。
  - **桌面 AI 录音笔**：支持双路会议收音（麦克风「我」+ Windows 原生系统内录「对方」）、不限时边录边转、原音回放、外部音视频导入转写、AI 会议纪要/行动待办/主题归类、逐字稿自由追问与单页 HTML 纪要导出。
  - **实时双语字幕条**：从托盘或设置页一键开启，捕获系统声音或麦克风实时滚动双语字幕，断网时自动回落至本地 151 MB **`OPUS-MT`** 离线中英翻译包。
  - **边打边译与划词翻译**：`v` 键边打边译（离线/云端无缝衔接）、`右 Alt + 回车` 划词翻译。
- **常用工具**　成对标点补全、计算与换算。`Alt + V` 打开符号和常用语，`Alt + W` 查看剪贴板历史。
- **外观**　浅色与深色主题、毛玻璃效果。候选窗动效默认开启，支持横排、竖排和字号调整。设置窗口在任务栏独立显示。

<details>
<summary>常用快捷键</summary>

| 按键 | 操作 |
| --- | --- |
| `Shift` 或 `Ctrl + 空格` | 切换中英文 |
| `Ctrl + Shift + F` | 切换简繁 |
| `-` / `=` | 候选翻页 |
| `Tab` | 组词时展开候选板，再按选下一项，`Shift + Tab` 选上一项，空格确认，`Esc` 收起 |
| `Ctrl + Shift + 空格` | 上屏后 10 秒内重新选词 |
| `Shift + 空格` | 开启免切换后，在英文模式下转换已输入的拼音 |
| `Alt + V` | 打开符号、表情和常用语面板 |
| `Alt + W` | 打开剪贴板历史 |
| `Alt + Q` | 选区文字 AI 指令条（连按两次直接原地润色替换） |
| 右 `Alt` | 短按免提口述，长按说话，松开上屏（选中文字时自动切为选区语音改写） |

</details>

<details>
<summary>常见问题（FAQ）</summary>

- **Windows 提示「Windows 已保护你的电脑」（SmartScreen）？**
  当前开源测试包尚未购买商业 EV 代码签名证书，点击「更多信息 → 仍要运行」即可；安装包与更新清单均附带 SHA-256 校验与数字签名校验。
- **不买 API Key 能免费用哪些 AI 能力？**
  离线拼音/重排、本地双语音模型（`X-ASR-zh-en` / `Qwen3-ASR-0.6B`）、本地离线中英翻译（`OPUS-MT`）、AI 录音笔转写、实时双语字幕条和本地自动分条分段全部免费离线可用；文字润色与会议纪要也可直接填入本地 `Ollama` 地址（免密钥）。
- **系统休眠或更新后输入法偶发卡住怎么办？**
  打开「设置 → 更新和反馈」，点击「修复输入法状态」或「重启核心服务」即可一键恢复，词库与设置不会丢失。

</details>

## 下载

[Windows x64 在线安装器](https://cnb.cool/NTZ-333/TongjiaIME/-/releases/tag/v1.0.1-beta.6) · 1.0.1 Beta 6，测试包未做 Windows 代码签名。源码见 [GitHub](https://github.com/3-threes/TongjiaIME) 和 [CNB](https://cnb.cool/NTZ-333/TongjiaIME)。

在线安装器从 CNB 下载[词典和语言模型](https://cnb.cool/NTZ-333/TongjiaIME/-/releases/tag/online-data-1.0.1-beta.1-9f9bfed68823)。已发布的 Beta 2 默认勾选语音和长上下文，可在「自定义安装」中取消。

Beta 1 在「更新和反馈」手动检查，下载后运行一次。Beta 2 起打开设置可自动检查。Beta 5 点击「立即更新」后自动下载、校验并启动安装，按 Windows 提示确认。升级保留个人设置和词库。缺少 WebView2 时，安装程序会联网补装。无网络环境请用离线安装包。

本地测试版 Beta 5 在线安装默认只选长上下文。离线语音可在「自定义安装」中勾选，或之后从设置下载。键盘版无需这两个模型即可打字。首次安装默认勾选「设为默认输入法」和「桌面快捷方式」，升级保留原选择。语音输入和剪贴板历史默认关闭。

开发用模型可从 [CNB](https://cnb.cool/NTZ-333/TongjiaIME-Models/-/releases/tag/models-v1) 或 [GitHub](https://github.com/3-threes/TongjiaIME-Models/releases/tag/models-v1) 分包下载。模型包不含主词库和运行库，所需资源见[开发指南](DEVELOPMENT.md#模型)。

## 参与贡献

[反馈候选排序](https://github.com/3-threes/TongjiaIME/issues/new?template=ranking.yml) · [报告其他问题](https://github.com/3-threes/TongjiaIME/issues/new?template=bug.yml) · [功能建议](https://github.com/3-threes/TongjiaIME/issues/new?template=feature.yml)

欢迎补充输入样例、改进词库和提交代码。提交前请阅读[贡献指南](CONTRIBUTING.md)和[贡献协议](CLA.md)。请用虚构的例句复现问题，截图先遮住私人信息。

---

[GPL-3.0-only](LICENSE) · [第三方声明](NOTICE.md) · [隐私政策](PRIVACY.md) · [用户协议](TERMS.md)
