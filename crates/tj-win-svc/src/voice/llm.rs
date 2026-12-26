//! 语音 AI 润色、语音翻译、选区改写与划词翻译（OpenAI 兼容 `/chat/completions`）。
//!
//! 特点：
//! - 复用 `voice::cloud::winhttp_post`，零新增网络依赖；
//! - 支持 DeepSeek / 阿里云百炼 / 火山方舟豆包 / SiliconFlow / OpenAI / Groq / 本地 Ollama；
//! - 结合当前前台应用名自动匹配润色风格（编程 Prompt / 即时聊天 / 正式书面），并注入个人词典热词；
//! - 任何网络异常都返回明确错误，由上层无损回落到原始 ASR 转写，绝不丢失用户说出的内容。

use crate::voice::cloud::winhttp_post;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub custom_prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VocabEntry {
    pub term: String,
    /// 可选精确纠错源词（格式：`错词=>正词`）
    pub replace_from: Option<String>,
}

/// 解析用户自定义术语词典（每行一词，或 `错词=>正词` / `错词->正词` 替换规则）。
pub fn parse_vocab_lines(raw: &str) -> Vec<VocabEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let s = line.trim();
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        if let Some((from, to)) = s.split_once("=>").or_else(|| s.split_once("->")) {
            let f = from.trim();
            let t = to.trim();
            if !f.is_empty() && !t.is_empty() {
                out.push(VocabEntry {
                    term: t.to_string(),
                    replace_from: Some(f.to_string()),
                });
            }
        } else {
            out.push(VocabEntry {
                term: s.to_string(),
                replace_from: None,
            });
        }
    }
    out
}

/// 对任意 ASR 输出（包括纯离线模式）应用 `错词=>正词` 精确替换规则。
pub fn apply_vocab_replacements(text: &str, entries: &[VocabEntry]) -> String {
    let mut s = text.to_string();
    for e in entries {
        if let Some(ref from) = e.replace_from {
            if !from.is_empty() && from != &e.term {
                s = s.replace(from, &e.term);
            }
        }
    }
    s
}

/// 根据前台进程名判断应用场景（返回 `(场景键, 中文风格说明)`）。
/// 细分 5 类：编程与 AI 终端、即时聊天、邮件、Markdown 笔记文档、通用清晰。
pub fn classify_app_scene(exe_name: Option<&str>) -> (&'static str, &'static str) {
    let lower = exe_name.unwrap_or("").to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    match stem {
        "code" | "code-insiders" | "cursor" | "windsurf" | "trae" | "idea64" | "pycharm64"
        | "clion64" | "rustrover64" | "goland64" | "webstorm64" | "devenv" | "zed"
        | "windowsterminal" | "wt" | "powershell" | "pwsh" | "cmd" | "alacritty" | "wezterm-gui" => {
            ("prompt", "编程 / AI 指令（保留英文大小写与代码标识，多点需求自动编号）")
        }
        "wechat" | "weixin" | "qq" | "tim" | "feishu" | "lark" | "dingtalk" | "wework"
        | "wxwork" | "slack" | "discord" | "telegram" => {
            ("chat", "即时聊天（去口癖改口、自然口语、禁 Markdown 星号、短句不强加句号）")
        }
        "outlook" | "olk" | "foxmail" | "thunderbird" | "hxmail" => {
            ("email", "邮件（称呼换行、正文按逻辑分段、落款起行、禁用 Markdown 源码）")
        }
        "notion" | "obsidian" | "typora" | "logseq" => {
            ("markdown", "笔记文档（自动分条与按主题归类，支持简洁 Markdown 列表）")
        }
        "winword" | "wps" | "onenote" | "excel" | "powerpnt" => {
            ("formal", "文档办公（清晰得体、长内容自动分段与有序分条）")
        }
        _ => ("clean", "通用清晰（去语气词、合并改口、智能分段与分条）"),
    }
}

/// 目标翻译语言显示名
pub fn target_lang_label(code: &str) -> &'static str {
    match code.trim().to_ascii_lowercase().as_str() {
        "en" => "英语",
        "zh" => "简体中文",
        "ja" => "日语",
        "ko" => "韩语",
        "fr" => "法语",
        "de" => "德语",
        "es" => "西班牙语",
        "ru" => "俄语",
        "zh-tw" => "繁体中文",
        _ => "英语",
    }
}

/// 判断一段文本是否主要为中文（供划词翻译自动双向互译）。
pub fn is_mostly_chinese(text: &str) -> bool {
    let mut cjk = 0usize;
    let mut latin = 0usize;
    for ch in text.chars() {
        if ('\u{4E00}'..='\u{9FFF}').contains(&ch) {
            cjk += 1;
        } else if ch.is_ascii_alphabetic() {
            latin += 1;
        }
    }
    cjk > 0 && cjk * 2 >= latin
}

/// 拼出 `/chat/completions` 端点地址。
pub fn resolve_chat_url(base_url: &str) -> Result<String, String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("请先填写 AI 模型接口地址（Base URL）".into());
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err("AI 接口地址必须以 https:// 或 http:// 开头".into());
    }
    if trimmed.ends_with("/chat/completions") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}/chat/completions"))
    }
}

fn is_local_url(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    low.starts_with("http://127.0.0.1")
        || low.starts_with("http://localhost")
        || low.starts_with("http://[::1]")
}

fn format_vocab_hint(terms: &[String]) -> String {
    if terms.is_empty() {
        return String::new();
    }
    let joined: Vec<&str> = terms.iter().take(60).map(|s| s.as_str()).collect();
    format!("\n常用专有名词与术语（请严格按此拼写）：{}", joined.join("、"))
}

/// 1. 语音口述智能润色（去语气词/改口/重复/自动分条 + 应用场景风格或绑定风格包 + 热词保护）
#[allow(dead_code)]
pub fn polish_dictation(
    cfg: &LlmConfig,
    raw_text: &str,
    style: &str,
    app_exe: Option<&str>,
    vocab_terms: &[String],
) -> Result<String, String> {
    polish_dictation_with_pack(cfg, raw_text, style, app_exe, vocab_terms, None)
}

pub fn polish_dictation_with_pack(
    cfg: &LlmConfig,
    raw_text: &str,
    style: &str,
    app_exe: Option<&str>,
    vocab_terms: &[String],
    matched_pack: Option<(&str, &str)>,
) -> Result<String, String> {
    let effective_style = if style == "auto" || style.is_empty() {
        classify_app_scene(app_exe).0
    } else {
        style
    };
    let style_rule = match effective_style {
        "chat" => "【即时聊天】保持自然轻松的口语感，不要过度书面或官腔；短句结尾不必强加句号；包含多事项时用紧凑单换行列表；严禁输出 **加粗**、### 标题等 Markdown 源码符号。",
        "email" => "【邮件】语言礼貌清晰、结构规范；若有称呼，称呼后换行空行；正文超过 3 句或换话题时自动空行分段；结尾致谢/落款单独起行；严禁输出 Markdown 源码符号。",
        "markdown" => "【笔记文档】结构清晰、可读性强；多事项自动排为标准 Markdown 列表（1. 或 - ）；若口述涵盖多个明显主题/分类，自动用简洁小标题或分组归类排版。",
        "formal" => "【正式文档】整理为清晰、得体的书面表达；长内容按逻辑自然分段，多事项用 1. 2. 3. 编号列点；不输出多余 Markdown 星号。",
        "prompt" => "【编程 / AI 对话】准确保留英文大小写、驼峰/蛇形代码标识符、路径与命令参数；若包含多个要求或步骤，自动整理为清晰的编号或条目列表。",
        _ => "【通用清晰】忠实原意，输出干净自然、可直接发送的文字；多事项自动分条，多主题自然分段或分组，不输出多余 Markdown 星号。",
    };
    let pack_block = match matched_pack {
        Some((name, prompt)) if !prompt.trim().is_empty() => format!(
            "\n当前应用已绑定专属风格「{name}」（优先级高于默认风格）：{}",
            prompt.trim()
        ),
        _ => String::new(),
    };
    let custom = cfg.custom_prompt.trim();
    let custom_block = if custom.is_empty() {
        String::new()
    } else {
        format!("\n用户补充要求：{custom}")
    };
    let vocab_block = format_vocab_hint(vocab_terms);

    let system = format!(
        "你是桐家输入法的智能语音排版与文字整理助手。请将用户的语音转写草稿整理为最终可直接发送的成稿：\n\
         1. 删除口癖、语气词（如嗯、啊、那个、就是说）、无意义重复与卡顿。\n\
         2. 识别中途改口与自我纠正（如「明天三点，不对四点」只保留「明天 4:00」）。\n\
         3. 自动智能排版：\n\
            - 若包含多个步骤、要点或清单（如第一/第二、首先/其次、并列事项），引导句加冒号换行并排为清晰列表（1. / 2. / 3. 或 - ）。\n\
            - 若内容较长（超过 3 句）或包含多个明确主题/分类，按主题逻辑自动分段或简洁分组归类，不糊成一整段。\n\
            - 规范标点、时间（如 3:30）、百分比（如 15%）、金额与中英文混排留白，修正明显同音错字。\n\
         4. 忠实保留原意，严禁回答、解释、扩写或捏造原话没有的内容，只输出最终文本。\n\
         场景与格式要求：{style_rule}{pack_block}{vocab_block}{custom_block}"
    );
    call_chat_completion(cfg, "polish", &system, raw_text, 0.2, 10_000)
}

/// 3b. 静音选区文字 AI 快捷指令（`Alt + Q` 触发：内置 5 种常用动作或任意自定义风格包）
pub fn run_text_ai_action(
    cfg: &LlmConfig,
    selected_text: &str,
    action_key: &str,
    custom_instruction: Option<&str>,
    vocab_terms: &[String],
) -> Result<String, String> {
    let instruction = if let Some(inst) = custom_instruction.filter(|s| !s.trim().is_empty()) {
        inst.trim().to_string()
    } else {
        match action_key {
            "polish" => "润色这段文字：修正错别字与语病，让表达更流畅自然，忠实保留原意与格式。".into(),
            "concise" => "精简这段文字：删除冗余修饰与重复信息，压缩成清晰紧凑、信息不丢的核心表达。".into(),
            "formal" => "改写为正式得体的书面或商务沟通语气，逻辑清楚、礼貌专业。".into(),
            "translate" => {
                if is_mostly_chinese(selected_text) {
                    "将这段中文自然地道地翻译为英文，保留专有名词与原有结构。".into()
                } else {
                    "将这段英文自然准确地翻译为简体中文，保留专有名词与原有结构。".into()
                }
            }
            "bullets" => "提炼这段文字的关键要点并整理为清晰的条目列表（- 开头）；若原文涵盖多个不同主题或类别，请先按主题简洁分组归类再列点。".into(),
            "reply" => "把这段文字当作对方发来的消息，直接提供 3 条可直接发送的中文回复建议，分别对应：\n1. 礼貌专业：\n2. 轻松自然：\n3. 委婉缓冲：\n每条控制在 1~2 句，自然真实、不油腻、不输出多余解释。".into(),
            "email" => "将这段口述内容整理为一封可直接发送的规范邮件（包含合适的称呼、清晰分段正文与礼貌落款，严禁输出 Markdown 星号或代码块）。".into(),
            "todos" => "从这段文字中提取所有事项或安排，整理为清晰的待办清单（每行以 `- [ ] ` 开头，保留时间、负责人与关键细节）。".into(),
            _ => "润色并优化这段文字，使其更清晰自然。".into(),
        }
    };
    let vocab_block = format_vocab_hint(vocab_terms);
    let system = format!(
        "你是桐家输入法的文字 AI 快捷处理助手。\n\
         请严格按要求处理用户选中的文本，只输出最终可直接替换原文或复制的结果，不要输出解释、前缀引号或 Markdown 代码围栏。{vocab_block}\n\
         处理要求：{instruction}"
    );
    let op = if action_key == "translate" {
        "lookup"
    } else {
        "rewrite"
    };
    call_chat_completion(cfg, op, &system, selected_text, 0.22, 14_000)
}

/// 口述句首快捷口令意图（对标 Superwhisper / 豆包自然口令，无需手动切换模式）
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceCommandIntent {
    Translate { target_code: &'static str, body: String },
    Email { body: String },
    Todos { body: String },
    Reply { body: String },
}

/// 严格匹配句首自然口令（需后接至少 2 个有效字符），绝不误伤普通对话。
pub fn detect_voice_command(raw: &str) -> Option<VoiceCommandIntent> {
    let trimmed = raw.trim();
    if trimmed.chars().count() < 5 {
        return None;
    }
    let clean_body = |rest: &str| -> Option<String> {
        let mut s = rest.trim();
        if let Some(after) = s.strip_prefix("一下") {
            s = after;
        }
        let b = s
            .trim_start_matches(|c: char| {
                matches!(c, '：' | ':' | '，' | ',' | '。' | ' ' | '\t' | '说')
            })
            .trim();
        (b.chars().count() >= 2).then(|| b.to_string())
    };
    const TRANS_PREFIXES: &[(&str, &str)] = &[
        ("帮我翻译成英文", "en"),
        ("帮我翻译成英语", "en"),
        ("翻译成英文", "en"),
        ("翻译成英语", "en"),
        ("翻译为英文", "en"),
        ("帮我翻译成中文", "zh"),
        ("翻译成中文", "zh"),
        ("帮我翻译成日语", "ja"),
        ("帮我翻译成日文", "ja"),
        ("翻译成日语", "ja"),
        ("翻译成日文", "ja"),
        ("帮我翻译成韩语", "ko"),
        ("翻译成韩语", "ko"),
        ("翻译成法语", "fr"),
        ("翻译成德语", "de"),
    ];
    for &(prefix, code) in TRANS_PREFIXES {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if let Some(body) = clean_body(rest) {
                return Some(VoiceCommandIntent::Translate {
                    target_code: code,
                    body,
                });
            }
        }
    }
    for prefix in ["帮我写一封邮件", "帮我写邮件", "写一封邮件", "写邮件", "发邮件"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if let Some(body) = clean_body(rest) {
                return Some(VoiceCommandIntent::Email { body });
            }
        }
    }
    for prefix in ["帮我列待办", "列待办", "记待办", "记个待办", "列清单", "列个清单"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if let Some(body) = clean_body(rest) {
                return Some(VoiceCommandIntent::Todos { body });
            }
        }
    }
    for prefix in ["帮我回复", "回复一下"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if let Some(body) = clean_body(rest) {
                return Some(VoiceCommandIntent::Reply { body });
            }
        }
    }
    None
}

/// 2. 语音翻译（先去口癖与改口，再直接输出地道目标语言）
pub fn translate_speech(
    cfg: &LlmConfig,
    raw_text: &str,
    target_lang: &str,
    vocab_terms: &[String],
) -> Result<String, String> {
    let lang_name = target_lang_label(target_lang);
    let vocab_block = format_vocab_hint(vocab_terms);
    let system = format!(
        "你是桐家输入法的实时语音翻译助手。请先清理语音草稿中的语气词、重复与中途改口，再将其直接翻译为自然、地道的{lang_name}。\n\
         要求：只输出最终译文，不要包含原文、解释、引号或任何额外说明。{vocab_block}"
    );
    call_chat_completion(cfg, "voice_translate", &system, raw_text, 0.2, 12_000)
}

/// 3. 选区语音改写（选中任意文本 + 语音指令 → 原地改写/润色/翻译/摘要）
pub fn rewrite_selection(
    cfg: &LlmConfig,
    selected_text: &str,
    voice_instruction: &str,
    vocab_terms: &[String],
) -> Result<String, String> {
    let vocab_block = format_vocab_hint(vocab_terms);
    let system = format!(
        "你是桐家输入法的选区文本改写助手。用户选中了一段原文，并用语音给出了修改指令。\n\
         请严格按指令处理原文，只输出最终可直接替换原文的文本，不要输出任何解释、标题或代码块围栏。{vocab_block}"
    );
    let user = format!("【选中原文】\n{selected_text}\n\n【语音指令】\n{voice_instruction}");
    call_chat_completion(cfg, "rewrite", &system, &user, 0.25, 14_000)
}

/// 4. 划词翻译（自动双向互译：原文已是目标语时自动互译中/英），返回 `(译文, 实际目标语言标签)`。
pub fn lookup_translate(
    cfg: &LlmConfig,
    selected_text: &str,
    preferred_target: &str,
) -> Result<(String, &'static str), String> {
    let pref = preferred_target.trim().to_ascii_lowercase();
    let src_is_zh = is_mostly_chinese(selected_text);
    let actual_code = if pref == "zh" || pref.is_empty() {
        if src_is_zh { "en" } else { "zh" }
    } else if pref == "en" {
        if src_is_zh { "en" } else { "zh" }
    } else {
        pref.as_str()
    };
    let lang_name = target_lang_label(actual_code);
    let system = format!(
        "你是精准简洁的划词翻译助手。请将用户选中的内容准确、自然地翻译为{lang_name}。\n\
         若是单个词或短语，给出核心释义即可；若是句子或段落，保留原有格式与术语。只输出译文，不加任何前缀。"
    );
    let translated = call_chat_completion(cfg, "lookup", &system, selected_text, 0.15, 12_000)?;
    Ok((translated, lang_name))
}

/// 目标翻译语言短标签（供紧凑候选条/语种胶囊显示）
pub fn short_lang_label(code: &str) -> &'static str {
    match code.trim().to_ascii_lowercase().as_str() {
        "auto" | "" => "自动",
        "en" => "英",
        "zh" => "中",
        "ja" => "日",
        "ko" => "韩",
        "fr" => "法",
        "de" => "德",
        "es" => "西",
        "ru" => "俄",
        "zh-tw" => "繁",
        _ => "英",
    }
}

/// 根据原文与用户选择的目标语解析实际目标语代码（`auto` 时自动中↔英双向互译）
pub fn resolve_inline_target_code<'a>(text: &str, preferred_target: &'a str) -> &'a str {
    let pref = preferred_target.trim();
    if pref.is_empty() || pref.eq_ignore_ascii_case("auto") {
        if is_mostly_chinese(text) {
            "en"
        } else {
            "zh"
        }
    } else {
        pref
    }
}

/// 5. 输入法内「边打边译」（单句/多语种轻量直译，仅返回可直接上屏的译文与目标语短标签）。
pub fn inline_translate(
    cfg: &LlmConfig,
    text: &str,
    preferred_target: &str,
) -> Result<(String, &'static str), String> {
    let actual_code = resolve_inline_target_code(text, preferred_target);
    let lang_name = target_lang_label(actual_code);
    let system = format!(
        "你是输入法实时边打边译助手。请将用户输入准确、自然地翻译为{lang_name}。\n\
         要求：只输出最终可直接发送的译文，不要包含原文、解释、引号或任何前后缀；保持原句口语或书面语气与末尾标点风格。"
    );
    let translated = call_chat_completion(cfg, "inline_translate", &system, text, 0.15, 10_000)?;
    Ok((translated, short_lang_label(actual_code)))
}

/// 设置页「测试 AI 连接」
pub fn test_llm_connection(cfg: &LlmConfig) -> Result<String, String> {
    let out = call_chat_completion(
        cfg,
        "test",
        "Reply with OK only.",
        "ping",
        0.0,
        12_000,
    )?;
    let preview: String = out.chars().take(24).collect();
    Ok(format!("连接成功，模型 {} 响应正常（{}）", cfg.model.trim(), preview))
}

#[derive(Serialize)]
struct ChatMsg<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct ChatReq<'a> {
    model: &'a str,
    messages: [ChatMsg<'a>; 2],
    temperature: f32,
    stream: bool,
}

#[derive(Deserialize)]
struct ChatResp {
    choices: Option<Vec<ChatChoice>>,
    error: Option<ChatErr>,
    usage: Option<ChatUsage>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct ChatUsage {
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub total_tokens: u64,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: Option<ChatRespMsg>,
}

#[derive(Deserialize)]
struct ChatRespMsg {
    content: Option<String>,
}

#[derive(Deserialize)]
struct ChatErr {
    message: Option<String>,
}

/// 录音笔 AI 纪要生成：支持 4 套高实用模板（吸收微信输入法结构化会议纪要 + 待办 + 分类框架体验）。
/// 返回 `(建议标题, Markdown 纪要正文)`。
pub fn summarize_recording(
    cfg: &LlmConfig,
    kind: &str,
    transcript: &str,
) -> Result<(Option<String>, String), String> {
    let trimmed = transcript.trim();
    if trimmed.is_empty() {
        return Err("当前录音尚无转写文字，无法生成纪要".into());
    }
    let clipped: String = trimmed.chars().take(18_000).collect();
    let template_rule = match kind.trim() {
        "todos" => "请严格聚焦【行动待办（Action Items）】提取：\n\
            1. 第一行输出 `TITLE: <12字以内的精炼标题>`；\n\
            2. 空一行后按优先级或负责人分组，使用 `### 分组名` 和 `- [ ] 事项（如有截止时间或负责人一并标出）`；\n\
            3. 如逐字稿中带 ★ 重点标记，务必优先纳入并重点提炼。",
        "topics" => "请按【主题自动归类整理】重构全文：\n\
            1. 第一行输出 `TITLE: <12字以内的精炼标题>`；\n\
            2. 空一行后自动识别讨论的各个主题，每个主题用 `### 主题名称` 归类，下面用简洁要点列出核心观点、数据与结论；\n\
            3. 合并重复口语，保留关键数字、专有名词与时间节点。",
        "brief" => "请输出【极简摘要】：\n\
            1. 第一行输出 `TITLE: <12字以内的精炼标题>`；\n\
            2. 空一行后先用 2~3 句话概括核心结论，再列出 3~5 条最关键的要点（`- 要点`）；\n\
            3. 全文克制精炼，控制在 250 字以内。",
        _ => "请输出【结构化会议纪要】（对齐高水准职场纪要标准）：\n\
            1. 第一行输出 `TITLE: <12字以内的精炼标题>`；\n\
            2. 空一行后依次输出以下板块（若某板块确实无信息可省略）：\n\
               - `### 核心结论`（1~3 条最重要决策或结论）\n\
               - `### 重点摘要`（按主题分条梳理背景、讨论要点与关键数据）\n\
               - `### 行动待办`（`- [ ] 事项 · 负责人/时间`）\n\
            3. 逐字稿中标注了 `★` 的重点片段务必优先覆盖；如有「我 / 对方」区分，准确还原立场与分工。",
    };
    let system = format!(
        "你是桐家 AI 录音笔的专业纪要助手。\n\
         规则：\n\
         - 严格忠于录音逐字稿事实，绝不编造未提及的人名、数字或结论。\n\
         - 自动忽略口语废话与识别微瑕，保持中文表达专业清晰。\n\
         - 不要输出开场白或客套语。\n\
         {template_rule}"
    );
    let raw = call_chat_completion(cfg, "recorder_summary", &system, &clipped, 0.25, 35_000)?;
    let (title, body) = split_suggested_title(&raw);
    if body.is_empty() {
        return Err("AI 未返回有效纪要内容".into());
    }
    Ok((title, body))
}

/// 针对单条录音的完整逐字稿进行自由追问（例如「对方提到了哪几个预算数字？」「帮我写成发给老板的汇报邮件」）。
pub fn answer_recording_question(
    cfg: &LlmConfig,
    transcript: &str,
    question: &str,
) -> Result<String, String> {
    let t = transcript.trim();
    let q = question.trim();
    if t.is_empty() {
        return Err("当前录音尚无逐字稿内容".into());
    }
    if q.is_empty() {
        return Err("请输入想追问的内容".into());
    }
    let clipped: String = t.chars().take(16_000).collect();
    let system = "你是桐家 AI 录音笔的随身问答助手。请严格依据用户提供的录音逐字稿回答问题或完成改写整理。\n\
        - 回答简洁直给、条理清楚，必要时引用对应的 `[mm:ss]` 时间戳方便用户回听定位；\n\
        - 若录音中未提及相关信息，直接说明未提及，绝不编造。";
    let user = format!("【录音逐字稿】\n{clipped}\n\n【用户提问】\n{q}");
    call_chat_completion(cfg, "recorder_qa", system, &user, 0.25, 30_000)
}

fn split_suggested_title(raw: &str) -> (Option<String>, String) {
    let trimmed = raw.trim();
    let mut lines = trimmed.lines();
    if let Some(first) = lines.next() {
        let f = first.trim();
        let extracted = f
            .strip_prefix("TITLE:")
            .or_else(|| f.strip_prefix("TITLE："))
            .or_else(|| f.strip_prefix("标题:"))
            .or_else(|| f.strip_prefix("标题："))
            .map(|s| {
                s.trim()
                    .trim_matches(|c| matches!(c, '《' | '》' | '"' | '\'' | '*' | '#' | ' '))
                    .chars()
                    .take(40)
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty());
        if let Some(title) = extracted {
            let rest = lines.collect::<Vec<_>>().join("\n").trim().to_string();
            return (Some(title), rest);
        }
    }
    (None, trimmed.to_string())
}

fn estimate_tokens(text: &str) -> u64 {
    let mut cjk = 0u64;
    let mut other = 0u64;
    for ch in text.chars() {
        if ('\u{4E00}'..='\u{9FFF}').contains(&ch) || ('\u{3000}'..='\u{30FF}').contains(&ch) {
            cjk += 1;
        } else if !ch.is_whitespace() {
            other += 1;
        }
    }
    ((cjk * 3).div_ceil(2) + other.div_ceil(4)).max(1)
}

fn call_chat_completion(
    cfg: &LlmConfig,
    scene: &'static str,
    system_prompt: &str,
    user_text: &str,
    temperature: f32,
    timeout_ms: i32,
) -> Result<String, String> {
    let url = resolve_chat_url(&cfg.base_url)?;
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err("请先填写 AI 模型名称".into());
    }
    let key = cfg.api_key.trim();
    if key.is_empty() && !is_local_url(&url) {
        return Err("请先配置 AI 模型 API Key".into());
    }

    let payload = ChatReq {
        model,
        messages: [
            ChatMsg {
                role: "system",
                content: system_prompt,
            },
            ChatMsg {
                role: "user",
                content: user_text,
            },
        ],
        temperature,
        stream: false,
    };
    let body = serde_json::to_vec(&payload).map_err(|e| format!("构造 AI 请求失败：{e}"))?;
    let mut headers = String::from("Content-Type: application/json\r\nAccept: application/json\r\n");
    if !key.is_empty() {
        headers.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }

    let started = std::time::Instant::now();
    let (status, resp_bytes) = winhttp_post(&url, &headers, &body, timeout_ms)?;
    let (text, usage_opt) = parse_chat_response_with_usage(status, &resp_bytes)?;
    if scene != "test" {
        let elapsed_ms = started.elapsed().as_millis() as u64;
        let (prompt_tok, comp_tok, estimated) = match usage_opt {
            Some(u) if u.prompt_tokens > 0 || u.completion_tokens > 0 || u.total_tokens > 0 => {
                let p = u.prompt_tokens;
                let c = if u.completion_tokens > 0 {
                    u.completion_tokens
                } else {
                    u.total_tokens.saturating_sub(p)
                };
                (p, c, false)
            }
            _ => (
                estimate_tokens(system_prompt) + estimate_tokens(user_text),
                estimate_tokens(&text),
                true,
            ),
        };
        crate::record_text_ai_usage(scene, prompt_tok, comp_tok, estimated, elapsed_ms);
    }
    Ok(text)
}

/// 解析 OpenAI 兼容响应并剥离推理模型可能附带的 `<think>...</think>` 思考块。
#[cfg(test)]
pub fn parse_chat_response(status: u32, body: &[u8]) -> Result<String, String> {
    parse_chat_response_with_usage(status, body).map(|(text, _)| text)
}

/// 解析 OpenAI 兼容响应正文及可选 Token 用量（`usage`）。
pub fn parse_chat_response_with_usage(
    status: u32,
    body: &[u8],
) -> Result<(String, Option<ChatUsage>), String> {
    let raw = String::from_utf8_lossy(body);
    let parsed: Result<ChatResp, _> = serde_json::from_slice(body);
    if !(200..300).contains(&status) {
        if let Ok(resp) = parsed {
            if let Some(msg) = resp.error.and_then(|e| e.message) {
                return Err(format!("AI 接口错误（HTTP {status}）：{msg}"));
            }
        }
        let snippet: String = raw.chars().take(120).collect();
        return Err(format!("AI 接口返回 HTTP {status}：{snippet}"));
    }
    let resp = parsed.map_err(|e| format!("解析 AI 返回失败：{e}"))?;
    let usage = resp.usage;
    let content = resp
        .choices
        .and_then(|mut c| c.drain(..).next())
        .and_then(|c| c.message)
        .and_then(|m| m.content)
        .unwrap_or_default();
    Ok((strip_think_tags(&content).trim().to_string(), usage))
}

fn strip_think_tags(s: &str) -> String {
    let mut rest = s;
    let mut out = String::with_capacity(s.len());
    while let Some(start) = rest.find("<think>") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "<think>".len()..];
        if let Some(end) = after.find("</think>") {
            rest = &after[end + "</think>".len()..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vocab_and_applies_replacements() {
        let entries = parse_vocab_lines(
            "# comment\n通家=>桐家\n库尔索 -> Cursor\nTypeScript\n",
        );
        assert_eq!(entries.len(), 3);
        let out = apply_vocab_replacements("我用通家输入法在库尔索里写代码", &entries);
        assert_eq!(out, "我用桐家输入法在Cursor里写代码");
    }

    #[test]
    fn classifies_app_scenes_accurately() {
        assert_eq!(classify_app_scene(Some("Cursor.exe")).0, "prompt");
        assert_eq!(classify_app_scene(Some("WeChat.exe")).0, "chat");
        assert_eq!(classify_app_scene(Some("OUTLOOK.EXE")).0, "email");
        assert_eq!(classify_app_scene(Some("Notion.exe")).0, "markdown");
        assert_eq!(classify_app_scene(Some("WINWORD.EXE")).0, "formal");
        assert_eq!(classify_app_scene(Some("notepad.exe")).0, "clean");
    }

    #[test]
    fn strips_think_tags_from_chat_response() {
        let json = r#"{"choices":[{"message":{"content":"<think>reasoning</think>\n明天下午4点开会。"}}]}"#.as_bytes();
        let out = parse_chat_response(200, json).unwrap();
        assert_eq!(out, "明天下午4点开会。");
    }

    #[test]
    fn detects_chinese_majority_for_bidirectional_lookup() {
        assert!(is_mostly_chinese("这是一个测试句子"));
        assert!(!is_mostly_chinese("This is an English paragraph with API"));
    }

    #[test]
    fn resolves_inline_target_lang_and_short_labels() {
        assert_eq!(resolve_inline_target_code("明天下午开会", "auto"), "en");
        assert_eq!(resolve_inline_target_code("see you tomorrow", "auto"), "zh");
        assert_eq!(resolve_inline_target_code("明天见", "ja"), "ja");
        assert_eq!(short_lang_label("auto"), "自动");
        assert_eq!(short_lang_label("en"), "英");
        assert_eq!(short_lang_label("zh"), "中");
        assert_eq!(short_lang_label("ja"), "日");
        assert_eq!(short_lang_label("zh-tw"), "繁");
    }

    #[test]
    fn detects_voice_commands_without_false_positives() {
        assert_eq!(
            detect_voice_command("翻译成英文：明天下午三点开会"),
            Some(VoiceCommandIntent::Translate {
                target_code: "en",
                body: "明天下午三点开会".into()
            })
        );
        assert_eq!(
            detect_voice_command("写邮件，明天家里有事请假一天"),
            Some(VoiceCommandIntent::Email {
                body: "明天家里有事请假一天".into()
            })
        );
        assert_eq!(
            detect_voice_command("列待办 买牛奶和回复客户"),
            Some(VoiceCommandIntent::Todos {
                body: "买牛奶和回复客户".into()
            })
        );
        assert_eq!(
            detect_voice_command("帮我回复：这周实在排不开了"),
            Some(VoiceCommandIntent::Reply {
                body: "这周实在排不开了".into()
            })
        );
        assert_eq!(detect_voice_command("我今天学习怎么写邮件"), None);
        assert_eq!(detect_voice_command("翻译成英文"), None);
    }

    #[test]
    fn parses_usage_tokens_from_chat_response() {
        let json = r#"{"choices":[{"message":{"content":"Hello"}}],"usage":{"prompt_tokens":42,"completion_tokens":8,"total_tokens":50}}"#.as_bytes();
        let (text, usage) = parse_chat_response_with_usage(200, json).unwrap();
        assert_eq!(text, "Hello");
        let u = usage.unwrap();
        assert_eq!(u.prompt_tokens, 42);
        assert_eq!(u.completion_tokens, 8);
        assert_eq!(u.total_tokens, 50);
    }
}
