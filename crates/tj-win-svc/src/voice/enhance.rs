//! 语音前端音频增强与零延迟本地文本净化：
//! - 二阶 85 Hz Butterworth 高通滤波（切掉直流偏移、电源交流声与风扇低频嗡鸣）；
//! - 自适应底噪估计 + 软门控抑制 + 动态 AGC 自动增益（把小声/耳语安全拉升至 -16.8 dBFS，最高 +24 dB）；
//! - 平滑软限幅防削波 + 首尾 100ms 静音缓冲防吞首尾字；
//! - 零延迟静音幻觉过滤、口述换行指令、中英混排自动留白与云端热词 Prompt 拼装。

use std::collections::HashSet;

const SAMPLE_RATE: f32 = 16_000.0;
const HPF_CUTOFF_HZ: f32 = 85.0;
const FRAME_SAMPLES: usize = 320; // 20 ms @ 16 kHz
const TARGET_SPEECH_RMS: f32 = 0.145; // 约 -16.8 dBFS（VAD / ASR 最佳清晰区间）
const MAX_SAFE_GAIN: f32 = 16.0; // +24 dB，覆盖耳语与远距轻声说话
const MIN_SAFE_GAIN: f32 = 0.85;

#[derive(Debug, Clone)]
pub struct EnhanceResult {
    pub pcm: Vec<f32>,
    #[allow(dead_code)]
    pub gain_applied: f32,
    pub snr_ratio: f32,
    pub likely_noise_only: bool,
}

/// 对 16 kHz 单声道 PCM 执行「85 Hz 高通去低频底噪 + 轻声自动增益 AGC + 软限幅」。
/// 耗时通常 < 1.5 ms（10 秒音频），可安全用于最终识别和流式实时预览。
pub fn enhance_speech_16k(pcm_16k: &[f32]) -> EnhanceResult {
    if pcm_16k.is_empty() {
        return EnhanceResult {
            pcm: Vec::new(),
            gain_applied: 1.0,
            snr_ratio: 0.0,
            likely_noise_only: true,
        };
    }

    // 1. 二阶 85 Hz Butterworth 高通滤波（同时去除直流偏移）
    let mut filtered = apply_highpass_85hz(pcm_16k);

    // 2. 分帧计算能量分布，估计环境底噪与有效人声响度
    let mut frame_rms = Vec::with_capacity(filtered.len() / FRAME_SAMPLES + 1);
    let mut peak = 0.0f32;
    for chunk in filtered.chunks(FRAME_SAMPLES) {
        let mut sq = 0.0f32;
        for &s in chunk {
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            sq += s * s;
        }
        frame_rms.push((sq / chunk.len() as f32).sqrt());
    }

    let mut sorted = frame_rms.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let noise_floor = sorted[n * 15 / 100].clamp(0.00025, 0.040);
    let speech_rms = sorted[(n * 90 / 100).min(n - 1)];
    let snr_ratio = speech_rms / noise_floor.max(0.00025);

    // 纯数字静音或极低信噪比平稳底噪：绝不盲目放大，避免把空调/风扇声放成 ASR 幻觉
    let likely_noise_only = peak < 0.0012 || (snr_ratio < 1.42 && peak < 0.0045);
    if likely_noise_only {
        return EnhanceResult {
            pcm: filtered,
            gain_applied: 1.0,
            snr_ratio,
            likely_noise_only: true,
        };
    }

    // 3. 计算安全动态增益：把轻声/耳语平滑拉升到目标响度，同时压住底噪不过放大
    let mut gain = (TARGET_SPEECH_RMS / speech_rms.max(0.0018)).clamp(MIN_SAFE_GAIN, MAX_SAFE_GAIN);
    let max_noise_gain = (0.055 / noise_floor.max(0.0005)).max(1.0);
    gain = gain.min(max_noise_gain);

    // 4. 逐帧平滑底噪软门控 + 增益 + 平滑软限幅
    let gate_low = noise_floor * 1.25;
    let gate_high = (noise_floor * 2.15).max(gate_low + 0.001);
    let mut env = 1.0f32;
    for (f_idx, chunk) in filtered.chunks_mut(FRAME_SAMPLES).enumerate() {
        let r = frame_rms[f_idx];
        let target_gate = if r <= gate_low {
            0.42
        } else if r >= gate_high {
            1.0
        } else {
            let t = (r - gate_low) / (gate_high - gate_low);
            0.42 + 0.58 * t
        };
        let alpha = if target_gate > env { 0.65 } else { 0.25 };
        env = env + (target_gate - env) * alpha;
        let frame_gain = gain * env;
        for s in chunk.iter_mut() {
            *s = soft_limit(*s * frame_gain);
        }
    }

    EnhanceResult {
        pcm: filtered,
        gain_applied: gain,
        snr_ratio,
        likely_noise_only: false,
    }
}

/// 在有效语音首尾补充干净静音缓冲（带 8ms 微淡入淡出），避免贴边截断导致 ASR 吞首尾字。
pub fn pad_speech_edges_16k(pcm_16k: &[f32], pad_ms: usize) -> Vec<f32> {
    if pcm_16k.is_empty() || pad_ms == 0 {
        return pcm_16k.to_vec();
    }
    let pad = (16 * pad_ms).min(4800);
    let mut out = vec![0.0f32; pad + pcm_16k.len() + pad];
    out[pad..pad + pcm_16k.len()].copy_from_slice(pcm_16k);
    let fade = 128usize.min(pcm_16k.len() / 2);
    for i in 0..fade {
        let k = (i as f32 + 1.0) / (fade as f32 + 1.0);
        out[pad + i] *= k;
        out[pad + pcm_16k.len() - 1 - i] *= k;
    }
    out
}

fn apply_highpass_85hz(samples: &[f32]) -> Vec<f32> {
    let w0 = 2.0 * std::f32::consts::PI * HPF_CUTOFF_HZ / SAMPLE_RATE;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / std::f32::consts::SQRT_2;
    let a0 = 1.0 + alpha;
    let b0 = ((1.0 + cos_w0) * 0.5) / a0;
    let b1 = -(1.0 + cos_w0) / a0;
    let b2 = ((1.0 + cos_w0) * 0.5) / a0;
    let a1 = (-2.0 * cos_w0) / a0;
    let a2 = (1.0 - alpha) / a0;

    let mut out = Vec::with_capacity(samples.len());
    let mut z1 = 0.0f32;
    let mut z2 = 0.0f32;
    for &x in samples {
        let y = b0 * x + z1;
        z1 = b1 * x - a1 * y + z2;
        z2 = b2 * x - a2 * y;
        out.push(y);
    }
    out
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    const KNEE: f32 = 0.72;
    const CEIL: f32 = 0.94;
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        let excess = (a - KNEE) / (CEIL - KNEE);
        let compressed = KNEE + (CEIL - KNEE) * excess.tanh();
        compressed.copysign(x)
    }
}

/// 检测静音/低信噪比下的典型 ASR 幻觉输出。
pub fn is_likely_hallucination(text: &str, low_snr: bool) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let stripped: String = trimmed
        .chars()
        .filter(|c| !c.is_whitespace() && !is_punct(*c))
        .collect();
    if stripped.is_empty() {
        return true;
    }
    let lower = stripped.to_lowercase();
    const ALWAYS_HALLUCINATIONS: &[&str] = &[
        "谢谢观看",
        "感谢观看",
        "感谢收看",
        "谢谢收看",
        "请不吝点赞",
        "点赞订阅",
        "字幕由",
        "字幕制作",
        "thanksforwatching",
        "thankyouforwatching",
        "pleasesubscribe",
        "subtitlesby",
        "amaraorg",
    ];
    if ALWAYS_HALLUCINATIONS.iter().any(|p| lower.contains(p)) {
        return true;
    }
    if low_snr {
        const LOW_SNR_NOISE: &[&str] = &["嗯", "啊", "哦", "呃", "唉", "喂", "嗯嗯", "谢谢", "谢谢大家"];
        if LOW_SNR_NOISE.iter().any(|&w| lower == w) {
            return true;
        }
    }
    false
}

/// 零延迟本地口述后处理：口述换行/分段口令 + 多序号自动分条 + 可选中英文自动留白。
pub fn polish_local_fast(text: &str, auto_space: bool) -> String {
    let with_newlines = apply_voice_newline_commands(text);
    let with_lists = apply_local_auto_list(&with_newlines);
    if auto_space {
        apply_cjk_latin_spacing(&with_lists)
    } else {
        with_lists
    }
}

fn apply_voice_newline_commands(text: &str) -> String {
    let mut s = text.trim().to_string();
    if s.is_empty() {
        return s;
    }
    for token in [
        "，下一段，",
        "。下一段。",
        "。下一段，",
        "，下一段。",
        "下一段。",
        "下一段，",
        "下一段",
        "，另起一段，",
        "。另起一段。",
        "。另起一段，",
        "，另起一段。",
        "另起一段。",
        "另起一段，",
        "另起一段",
        "，空一行，",
        "。空一行。",
        "。空一行，",
        "，空一行。",
        "空一行。",
        "空一行，",
        "空一行",
    ] {
        if s.contains(token) {
            s = s.replace(token, "\n\n");
        }
    }
    for token in [
        "，另起一行，",
        "。另起一行。",
        "。另起一行，",
        "，另起一行。",
        "另起一行。",
        "另起一行，",
        "另起一行",
        "，换行，",
        "。换行。",
        "。换行，",
        "，换行。",
        "换行。",
        "换行，",
    ] {
        if s.contains(token) {
            s = s.replace(token, "\n");
        }
    }
    let mut out_lines: Vec<&str> = Vec::new();
    let mut prev_empty = false;
    for line in s.split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !out_lines.is_empty() && !prev_empty {
                out_lines.push("");
                prev_empty = true;
            }
        } else {
            out_lines.push(trimmed);
            prev_empty = false;
        }
    }
    while out_lines.last().is_some_and(|l| l.is_empty()) {
        out_lines.pop();
    }
    out_lines.join("\n")
}

/// 纯本地零延迟有序分条：
/// 仅当同一段落中按序出现 >= 2 个明确分条引导词（第一/第二...、首先/其次/最后、一是/二是...）时，
/// 自动将引导语与各条目排成 `1. ...\n2. ...`，单个出现绝不误拆。
fn apply_local_auto_list(text: &str) -> String {
    if text.contains('\n') || text.chars().count() < 10 {
        return text.to_string();
    }
    let groups: &[&[&[&str]]] = &[
        &[
            &["第一点", "第一个", "第一步", "第一条", "第一"],
            &["第二点", "第二个", "第二步", "第二条", "第二"],
            &["第三点", "第三个", "第三步", "第三条", "第三"],
            &["第四点", "第四个", "第四步", "第四条", "第四"],
            &["第五点", "第五个", "第五步", "第五条", "第五"],
        ],
        &[&["首先"], &["其次"], &["再次", "第三", "然后"], &["最后"]],
        &[&["一是"], &["二是"], &["三是"], &["四是"], &["五是"]],
    ];
    for pattern in groups {
        if let Some(formatted) = try_split_ordered_group(text, pattern) {
            return formatted;
        }
    }
    text.to_string()
}

fn is_list_boundary_before(prefix: &str) -> bool {
    let trimmed = prefix.trim_end();
    if trimmed.is_empty() {
        return true;
    }
    matches!(
        trimmed.chars().last(),
        Some('，' | '。' | '；' | '：' | '！' | '？' | ',' | '.' | ';' | ':' | '!' | '?')
    )
}

fn try_split_ordered_group(text: &str, slots: &[&[&str]]) -> Option<String> {
    let mut hits: Vec<(usize, usize)> = Vec::new();
    let mut cursor = 0usize;

    for (slot_idx, variants) in slots.iter().enumerate() {
        let mut found: Option<(usize, usize)> = None;
        for &tok in *variants {
            let mut search_from = cursor;
            while let Some(rel) = text[search_from..].find(tok) {
                let abs = search_from + rel;
                let end = abs + tok.len();
                let before = &text[..abs];
                let after = &text[end..];
                let ok_before = is_list_boundary_before(before);
                let bad_after = tok == "第一"
                    && matches!(
                        after.chars().next(),
                        Some('名' | '天' | '次' | '年' | '周' | '月' | '季' | '代' | '位' | '版' | '章')
                    );
                if ok_before && !bad_after {
                    found = Some((abs, end));
                    break;
                }
                search_from = end;
            }
            if found.is_some() {
                break;
            }
        }
        if let Some((s, e)) = found {
            hits.push((s, e));
            cursor = e;
        } else if slot_idx < 2 {
            return None;
        }
    }

    if hits.len() < 2 {
        return None;
    }

    let mut lines: Vec<String> = Vec::with_capacity(hits.len() + 1);
    let lead = text[..hits[0].0]
        .trim()
        .trim_end_matches(|c| matches!(c, '，' | '。' | '；' | ',' | '.' | ';'));
    if !lead.is_empty() {
        let lead_str = if lead.ends_with('：') || lead.ends_with(':') {
            lead.to_string()
        } else {
            format!("{lead}：")
        };
        lines.push(lead_str);
    }

    for i in 0..hits.len() {
        let body_start = hits[i].1;
        let body_end = if i + 1 < hits.len() {
            hits[i + 1].0
        } else {
            text.len()
        };
        let body = text[body_start..body_end]
            .trim()
            .trim_start_matches(|c| matches!(c, '，' | '、' | '：' | ',' | ':' | ' '))
            .trim_end_matches(|c| matches!(c, '，' | '；' | ',' | ';'));
        if body.is_empty() {
            return None;
        }
        lines.push(format!("{}. {body}", i + 1));
    }

    Some(lines.join("\n"))
}

fn apply_cjk_latin_spacing(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut prev: Option<char> = None;
    for ch in text.chars() {
        if let Some(p) = prev {
            let need_space = (is_cjk(p) && is_latin_or_digit(ch))
                || (is_latin_or_digit(p) && is_cjk(ch));
            if need_space {
                out.push(' ');
            }
        }
        out.push(ch);
        prev = Some(ch);
    }
    out
}

/// 为云端 OpenAI/Whisper 兼容语音接口拼装热词 `prompt`（控长在 220 字符内）。
pub fn build_cloud_hotword_prompt(terms: &[String]) -> Option<String> {
    let mut seen = HashSet::new();
    let mut picked = Vec::new();
    let mut char_budget = 210usize;
    for raw in terms {
        let t = raw.trim();
        if t.is_empty() || t.chars().count() > 24 {
            continue;
        }
        let key = t.to_lowercase();
        if !seen.insert(key) {
            continue;
        }
        let len = t.chars().count() + 1;
        if len > char_budget {
            break;
        }
        char_budget -= len;
        picked.push(t);
        if picked.len() >= 24 {
            break;
        }
    }
    if picked.is_empty() {
        None
    } else {
        Some(format!("常用专有名词：{}", picked.join("、")))
    }
}

#[inline]
fn is_punct(c: char) -> bool {
    matches!(
        c,
        ',' | '.' | '!' | '?' | ';' | ':' | '"' | '\'' | '-' | '_' | '(' | ')' | '[' | ']'
            | '，' | '。' | '！' | '？' | '；' | '：' | '、' | '“' | '”' | '‘' | '’' | '（' | '）'
            | '…' | '—'
    )
}

#[inline]
fn is_cjk(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{F900}'..='\u{FAFF}').contains(&c)
}

#[inline]
fn is_latin_or_digit(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whisper_speech_is_boosted_while_pure_silence_stays_quiet() {
        // 合成一段 1 秒的极小声人声（800 Hz + 280 Hz，幅度 0.008 ≈ -42 dBFS）加 50 Hz 电流嗡鸣
        let mut whisper = Vec::with_capacity(16_000);
        for i in 0..16_000 {
            let t = i as f32 / 16_000.0;
            let hum_50hz = 0.012 * (2.0 * std::f32::consts::PI * 50.0 * t).sin();
            let speech = if (3200..12_800).contains(&i) {
                0.008 * (2.0 * std::f32::consts::PI * 620.0 * t).sin()
                    + 0.004 * (2.0 * std::f32::consts::PI * 260.0 * t).sin()
            } else {
                0.0
            };
            whisper.push(hum_50hz + speech);
        }
        let enhanced = enhance_speech_16k(&whisper);
        assert!(!enhanced.likely_noise_only);
        assert!(enhanced.gain_applied > 4.0, "whisper should be boosted strongly: {}", enhanced.gain_applied);
        let speech_peak = enhanced.pcm[4000..12_000]
            .iter()
            .fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(
            speech_peak > 0.12 && speech_peak <= 0.95,
            "boosted whisper peak should sit in clear ASR range: {speech_peak}"
        );

        // 纯底噪静音不应被强行放大
        let silent = vec![0.0003f32; 8000];
        let sil_res = enhance_speech_16k(&silent);
        assert!(sil_res.likely_noise_only);
        assert_eq!(sil_res.gain_applied, 1.0);
    }

    #[test]
    fn loud_speech_does_not_clip() {
        let loud: Vec<f32> = (0..8000)
            .map(|i| 0.85 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 16_000.0).sin())
            .collect();
        let res = enhance_speech_16k(&loud);
        let peak = res.pcm.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak <= 0.945, "soft limiter must prevent hard clipping: {peak}");
    }

    #[test]
    fn hallucination_newline_and_spacing_work() {
        assert!(is_likely_hallucination("谢谢观看！", false));
        assert!(is_likely_hallucination("Thanks for watching.", false));
        assert!(is_likely_hallucination("嗯。", true));
        assert!(!is_likely_hallucination("嗯。", false));
        assert!(!is_likely_hallucination("明天见", false));

        assert_eq!(
            polish_local_fast("第一段。换行，第二段用Rust写demo", true),
            "第一段\n第二段用 Rust 写 demo"
        );
        let prompt = build_cloud_hotword_prompt(&[
            "桐家".into(),
            "Rust".into(),
            "rust".into(),
            "SenseVoice".into(),
        ])
        .unwrap();
        assert_eq!(prompt, "常用专有名词：桐家、Rust、SenseVoice");
    }

    #[test]
    fn local_auto_list_and_paragraph_formatting_work_without_false_positives() {
        let listed = polish_local_fast(
            "今天有三件事，第一点检查日志，第二点修复缓存，第三点发布测试版。",
            false,
        );
        assert_eq!(
            listed,
            "今天有三件事：\n1. 检查日志\n2. 修复缓存\n3. 发布测试版。"
        );

        let seq = polish_local_fast("首先打开设置，其次选择语音模型，最后点击下载。", false);
        assert_eq!(seq, "1. 打开设置\n2. 选择语音模型\n3. 点击下载。");

        let para = polish_local_fast("第一段内容。下一段，第二段内容。", false);
        assert_eq!(para, "第一段内容\n\n第二段内容。");

        // 单次出现「第一」或日常用语绝不可误拆
        let safe = polish_local_fast("我今天第一天上班，拿了第一名。", false);
        assert_eq!(safe, "我今天第一天上班，拿了第一名。");
    }
}
