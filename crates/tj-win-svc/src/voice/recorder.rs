//! 桐家桌面 AI 录音笔核心模块：
//! - 吸收微信输入法 AI 录音笔（不限时边录边转、去口水话自动分段、结构化会议纪要与待办、精美单页 HTML 纪要导出）
//!   与豆包输入法（离线可用、低声抗干扰、术语词表纠偏、极简零打扰）核心体验；
//! - 增加桌面专属能力：Windows 原生双路采集（麦克风「我」+ 系统内录「对方」）、流式 WAV 落盘回放、
//!   外部音视频零依赖导入转写与一键换引擎重转。

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const RECORDER_SAMPLE_RATE: u32 = 16_000;

/// 录音笔音源模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecorderSource {
    /// 仅麦克风（自述 / 线下会议）
    Mic,
    /// 仅系统声音（网课 / 视频 / 播客）
    System,
    /// 麦克风 + 系统内录双路（线上会议，自动区分「我」与「对方」）
    Both,
}

impl RecorderSource {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "system" | "loopback" => Self::System,
            "both" | "dual" | "meeting" => Self::Both,
            _ => Self::Mic,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mic => "mic",
            Self::System => "system",
            Self::Both => "both",
        }
    }
}

/// 单条带时间戳与说话人标记的转写片段
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub id: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    #[serde(default)]
    pub speaker: String,
    pub text: String,
    #[serde(default)]
    pub raw_text: String,
    #[serde(default)]
    pub starred: bool,
}

/// 针对单条录音的 AI 追问记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecorderQaTurn {
    pub question: String,
    pub answer: String,
    pub ts_ms: u64,
}

/// 录音归档列表轻量索引条目（存放在 `recordings/index.json`）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingMeta {
    pub id: String,
    pub title: String,
    pub created_at_ms: u64,
    pub duration_ms: u64,
    pub source: String,
    #[serde(default)]
    pub audio_file: String,
    #[serde(default)]
    pub segment_count: usize,
    #[serde(default)]
    pub starred_count: usize,
    #[serde(default)]
    pub summary_ready: bool,
    #[serde(default)]
    pub summary_kind: String,
    #[serde(default)]
    pub engine_label: String,
    #[serde(default)]
    pub preview: String,
}

/// 单条录音完整文档（存放在 `recordings/<id>.json`）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingDoc {
    pub meta: RecordingMeta,
    #[serde(default)]
    pub segments: Vec<TranscriptSegment>,
    #[serde(default)]
    pub markers: Vec<u64>,
    #[serde(default)]
    pub summary_md: String,
    #[serde(default)]
    pub summary_kind: String,
    #[serde(default)]
    pub qa_history: Vec<RecorderQaTurn>,
}

/// 录音笔实时运行态快照（供设置页与悬浮胶囊渲染）
#[derive(Debug, Clone, Serialize)]
pub struct RecorderStatusDto {
    pub active: bool,
    pub paused: bool,
    pub finalizing: bool,
    pub session_id: String,
    pub title: String,
    pub source: String,
    pub elapsed_ms: u64,
    pub level: u32,
    pub bands: [u32; 5],
    pub segment_count: usize,
    pub pending_chunks: usize,
    pub markers: Vec<u64>,
    pub recent_segments: Vec<TranscriptSegment>,
    pub last_error: String,
}

impl Default for RecorderStatusDto {
    fn default() -> Self {
        Self {
            active: false,
            paused: false,
            finalizing: false,
            session_id: String::new(),
            title: String::new(),
            source: "both".into(),
            elapsed_ms: 0,
            level: 0,
            bands: [0; 5],
            segment_count: 0,
            pending_chunks: 0,
            markers: Vec::new(),
            recent_segments: Vec::new(),
            last_error: String::new(),
        }
    }
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 生成默认友好标题，例如 `录音 12-27 04:12` 或 `会议录音 12-27 04:12`
pub fn default_recording_title(prefix: &str) -> String {
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        format!(
            "{prefix} {:02}-{:02} {:02}:{:02}",
            st.wMonth, st.wDay, st.wHour, st.wMinute
        )
    }
}

/// 格式化毫秒为 `mm:ss` 或 `hh:mm:ss`
pub fn format_timestamp_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// 实时流式 16 kHz / 16-bit / 单声道 WAV 写入器（恒定低内存，断电也不丢已写音频）
pub struct StreamingWavWriter {
    file: File,
    data_bytes: u32,
}

impl StreamingWavWriter {
    pub fn create(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut file = File::create(path).map_err(|e| format!("创建录音文件失败：{e}"))?;
        let header = build_wav_header(0, RECORDER_SAMPLE_RATE);
        file.write_all(&header)
            .map_err(|e| format!("写入 WAV 头失败：{e}"))?;
        Ok(Self {
            file,
            data_bytes: 0,
        })
    }

    pub fn append_f32(&mut self, samples: &[f32]) -> Result<(), String> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for &s in samples {
            let clamped = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            bytes.extend_from_slice(&clamped.to_le_bytes());
        }
        self.file
            .write_all(&bytes)
            .map_err(|e| format!("写入音频数据失败：{e}"))?;
        self.data_bytes = self.data_bytes.saturating_add(bytes.len() as u32);
        Ok(())
    }

    pub fn finalize(&mut self) -> Result<u64, String> {
        let header = build_wav_header(self.data_bytes, RECORDER_SAMPLE_RATE);
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|e| format!("定位 WAV 头失败：{e}"))?;
        self.file
            .write_all(&header)
            .map_err(|e| format!("回填 WAV 头失败：{e}"))?;
        let _ = self.file.flush();
        let samples = (self.data_bytes as u64) / 2;
        Ok(samples * 1000 / RECORDER_SAMPLE_RATE as u64)
    }
}

pub fn build_wav_header(data_bytes: u32, sample_rate: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    let byte_rate = sample_rate * 2;
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&data_bytes.saturating_add(36).to_le_bytes());
    h[8..12].copy_from_slice(b"WAVE");
    h[12..16].copy_from_slice(b"fmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // Mono
    h[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    h[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes()); // block align
    h[34..36].copy_from_slice(&16u16.to_le_bytes()); // bits per sample
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    h
}

/// 将 16kHz 单声道 f32 PCM 直接落盘为标准 WAV
pub fn write_wav_16k_mono(path: &Path, samples: &[f32]) -> Result<u64, String> {
    let mut w = StreamingWavWriter::create(path)?;
    w.append_f32(samples)?;
    w.finalize()
}

/// 读取由录音笔保存的 16-bit PCM WAV 为 16 kHz 单声道 f32
pub fn read_wav_16k_mono(path: &Path) -> Result<Vec<f32>, String> {
    let mut f = File::open(path).map_err(|e| format!("打开录音文件失败：{e}"))?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)
        .map_err(|e| format!("读取录音文件失败：{e}"))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("录音文件不是有效的 WAV 格式".into());
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut sample_rate = RECORDER_SAMPLE_RATE;
    let mut bits = 16u16;
    let mut audio_format = 1u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(size).min(bytes.len());
        if id == b"fmt " && payload_end - payload_start >= 16 {
            audio_format = u16::from_le_bytes([bytes[payload_start], bytes[payload_start + 1]]);
            channels =
                u16::from_le_bytes([bytes[payload_start + 2], bytes[payload_start + 3]]).max(1);
            sample_rate = u32::from_le_bytes([
                bytes[payload_start + 4],
                bytes[payload_start + 5],
                bytes[payload_start + 6],
                bytes[payload_start + 7],
            ])
            .max(8_000);
            bits = u16::from_le_bytes([bytes[payload_start + 14], bytes[payload_start + 15]]);
        } else if id == b"data" {
            data_slice = Some(&bytes[payload_start..payload_end]);
            break;
        }
        pos = payload_start.saturating_add(size + (size & 1));
    }

    let raw = data_slice.ok_or_else(|| "WAV 文件缺少音频数据段".to_string())?;
    let ch = channels as usize;
    let mut mono = Vec::new();
    if audio_format == 3 && bits == 32 {
        let frames = raw.len() / (4 * ch);
        mono.reserve(frames);
        for f_idx in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..ch {
                let o = (f_idx * ch + c) * 4;
                sum += f32::from_le_bytes([raw[o], raw[o + 1], raw[o + 2], raw[o + 3]]);
            }
            mono.push((sum / ch as f32).clamp(-1.0, 1.0));
        }
    } else if bits == 16 {
        let frames = raw.len() / (2 * ch);
        mono.reserve(frames);
        for f_idx in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..ch {
                let o = (f_idx * ch + c) * 2;
                let v = i16::from_le_bytes([raw[o], raw[o + 1]]);
                sum += v as f32 / 32768.0;
            }
            mono.push((sum / ch as f32).clamp(-1.0, 1.0));
        }
    } else {
        return Err(format!("暂不支持 {bits}-bit (format={audio_format}) WAV"));
    }

    if sample_rate == RECORDER_SAMPLE_RATE {
        Ok(mono)
    } else {
        Ok(tj_asr::wav::resample_to_16k(&mono, sample_rate))
    }
}

/// 切分出的待转写语音片段
#[derive(Debug, Clone)]
pub struct PendingSpeechChunk {
    pub speaker: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub pcm_16k: Vec<f32>,
}

/// 实时静音/时长自动切分器：
/// - 保留 240ms 前导缓冲防止吞首字；
/// - 有效发言 >= 600ms 后遇连续静音 >= 950ms 自动切段；
/// - 单段 >= 15s 遇短停顿（>= 300ms）主动切段；硬上限 22s 强制切段，兼顾实时性与断句完整度。
pub struct SegmentSplitter {
    speaker: String,
    pre_roll: Vec<f32>,
    buf: Vec<f32>,
    speaking: bool,
    seg_start_ms: u64,
    speech_ms: u64,
    silence_ms: u64,
    noise_floor: f32,
    min_speech_ms: u64,
    silence_cut_ms: u64,
    soft_max_ms: u64,
    hard_max_ms: u64,
}

impl SegmentSplitter {
    const PRE_ROLL_SAMPLES: usize = (RECORDER_SAMPLE_RATE as usize) * 240 / 1000;
    const SOFT_PAUSE_MS: u64 = 260;

    pub fn new(speaker: impl Into<String>) -> Self {
        Self {
            speaker: speaker.into(),
            pre_roll: Vec::with_capacity(Self::PRE_ROLL_SAMPLES * 2),
            buf: Vec::with_capacity(RECORDER_SAMPLE_RATE as usize * 12),
            speaking: false,
            seg_start_ms: 0,
            speech_ms: 0,
            silence_ms: 0,
            noise_floor: 0.006,
            min_speech_ms: 520,
            silence_cut_ms: 950,
            soft_max_ms: 15_000,
            hard_max_ms: 22_000,
        }
    }

    /// 实时双语字幕条专用低延迟切分器：停顿 580ms 或持续 6.5 秒即出字，兼顾实时滚动与翻译完整度。
    pub fn new_subtitle(speaker: impl Into<String>) -> Self {
        Self {
            min_speech_ms: 340,
            silence_cut_ms: 580,
            soft_max_ms: 5_000,
            hard_max_ms: 7_500,
            ..Self::new(speaker)
        }
    }

    pub fn push(&mut self, pcm_16k: &[f32], rms: f32, now_ms: u64) -> Option<PendingSpeechChunk> {
        if pcm_16k.is_empty() {
            return None;
        }
        let chunk_ms = ((pcm_16k.len() as u64) * 1000 / RECORDER_SAMPLE_RATE as u64).max(1);
        let gate = (self.noise_floor * 2.2).clamp(0.0075, 0.032);
        let is_voice = rms >= gate;

        if !self.speaking {
            // 自适应跟踪环境底噪
            if rms < gate {
                self.noise_floor = (self.noise_floor * 0.92 + rms * 0.08).clamp(0.0025, 0.025);
            }
            if is_voice {
                self.speaking = true;
                let pre_ms = (self.pre_roll.len() as u64) * 1000 / RECORDER_SAMPLE_RATE as u64;
                self.seg_start_ms = now_ms.saturating_sub(chunk_ms + pre_ms);
                self.buf.clear();
                self.buf.extend_from_slice(&self.pre_roll);
                self.buf.extend_from_slice(pcm_16k);
                self.pre_roll.clear();
                self.speech_ms = chunk_ms;
                self.silence_ms = 0;
            } else {
                self.pre_roll.extend_from_slice(pcm_16k);
                if self.pre_roll.len() > Self::PRE_ROLL_SAMPLES {
                    let drop_n = self.pre_roll.len() - Self::PRE_ROLL_SAMPLES;
                    self.pre_roll.drain(..drop_n);
                }
            }
            return None;
        }

        // 发言中
        self.buf.extend_from_slice(pcm_16k);
        if is_voice {
            self.speech_ms = self.speech_ms.saturating_add(chunk_ms);
            self.silence_ms = 0;
        } else {
            self.silence_ms = self.silence_ms.saturating_add(chunk_ms);
        }

        let total_ms = (self.buf.len() as u64) * 1000 / RECORDER_SAMPLE_RATE as u64;
        let should_cut = (self.speech_ms >= self.min_speech_ms
            && self.silence_ms >= self.silence_cut_ms)
            || (total_ms >= self.soft_max_ms && self.silence_ms >= Self::SOFT_PAUSE_MS)
            || total_ms >= self.hard_max_ms;

        if should_cut {
            return self.take_chunk(now_ms);
        }

        // 仅短噪声脉冲随后又静默超过 1.2 秒，直接丢弃防误触发
        if self.speech_ms < self.min_speech_ms && self.silence_ms >= 1_200 {
            self.reset_state();
        }
        None
    }

    pub fn flush(&mut self, now_ms: u64) -> Option<PendingSpeechChunk> {
        if !self.speaking || self.speech_ms < 260 || self.buf.len() < 3_200 {
            self.reset_state();
            return None;
        }
        self.take_chunk(now_ms)
    }

    fn take_chunk(&mut self, now_ms: u64) -> Option<PendingSpeechChunk> {
        let pcm = std::mem::take(&mut self.buf);
        let start_ms = self.seg_start_ms;
        let end_ms = now_ms.max(start_ms + 300);
        self.reset_state();
        if pcm.len() < 3_200 {
            return None;
        }
        Some(PendingSpeechChunk {
            speaker: self.speaker.clone(),
            start_ms,
            end_ms,
            pcm_16k: pcm,
        })
    }

    fn reset_state(&mut self) {
        self.buf.clear();
        self.speaking = false;
        self.speech_ms = 0;
        self.silence_ms = 0;
    }
}

/// 将整段 16 kHz PCM 按静音与最大时长切成片段（供外部音视频导入和换引擎重转复用）
pub fn split_pcm_for_offline(pcm_16k: &[f32], speaker: &str) -> Vec<PendingSpeechChunk> {
    if pcm_16k.is_empty() {
        return Vec::new();
    }
    let step = (RECORDER_SAMPLE_RATE as usize) * 80 / 1000; // 80ms 步进
    let mut splitter = SegmentSplitter::new(speaker);
    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset < pcm_16k.len() {
        let end = (offset + step).min(pcm_16k.len());
        let slice = &pcm_16k[offset..end];
        let sq: f32 = slice.iter().map(|v| v * v).sum();
        let rms = (sq / slice.len() as f32).sqrt();
        let now_ms = (end as u64) * 1000 / RECORDER_SAMPLE_RATE as u64;
        if let Some(chunk) = splitter.push(slice, rms, now_ms) {
            out.push(chunk);
        }
        offset = end;
    }
    let end_ms = (pcm_16k.len() as u64) * 1000 / RECORDER_SAMPLE_RATE as u64;
    if let Some(chunk) = splitter.flush(end_ms) {
        out.push(chunk);
    }
    // 若整段音频音量过低未切出任何片段但总时长 >= 0.4s，按 18 秒等长兜底切分，绝不吞掉低声录音
    if out.is_empty() && pcm_16k.len() >= (RECORDER_SAMPLE_RATE as usize) * 4 / 10 {
        let max_len = (RECORDER_SAMPLE_RATE as usize) * 18;
        let mut pos = 0usize;
        while pos < pcm_16k.len() {
            let end = (pos + max_len).min(pcm_16k.len());
            out.push(PendingSpeechChunk {
                speaker: speaker.to_string(),
                start_ms: (pos as u64) * 1000 / RECORDER_SAMPLE_RATE as u64,
                end_ms: (end as u64) * 1000 / RECORDER_SAMPLE_RATE as u64,
                pcm_16k: pcm_16k[pos..end].to_vec(),
            });
            pos = end;
        }
    }
    out
}

/// 录音笔本地持久化存储（`%APPDATA%\Tongjia\recordings\`）
pub struct RecorderStore {
    root: PathBuf,
    index_lock: Mutex<()>,
}

impl RecorderStore {
    pub fn open(root: PathBuf) -> Self {
        let _ = fs::create_dir_all(&root);
        Self {
            root,
            index_lock: Mutex::new(()),
        }
    }

    pub fn root_dir(&self) -> &Path {
        &self.root
    }

    fn index_path(&self) -> PathBuf {
        self.root.join("index.json")
    }

    pub fn doc_path(&self, id: &str) -> PathBuf {
        self.root.join(format!("{}.json", sanitize_id(id)))
    }

    pub fn audio_path(&self, id: &str) -> PathBuf {
        self.root.join(format!("{}.wav", sanitize_id(id)))
    }

    pub fn new_id() -> String {
        format!("rec-{}", now_epoch_ms())
    }

    fn read_index_unlocked(&self) -> Vec<RecordingMeta> {
        let Ok(raw) = fs::read_to_string(self.index_path()) else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<RecordingMeta>>(&raw).unwrap_or_default()
    }

    fn write_index_unlocked(&self, list: &[RecordingMeta]) -> Result<(), String> {
        let _ = fs::create_dir_all(&self.root);
        let tmp = self.root.join("index.json.tmp");
        let body = serde_json::to_string_pretty(list)
            .map_err(|e| format!("序列化录音索引失败：{e}"))?;
        fs::write(&tmp, body).map_err(|e| format!("写入录音索引失败：{e}"))?;
        let _ = fs::rename(&tmp, self.index_path()).or_else(|_| fs::copy(&tmp, self.index_path()).map(|_| ()));
        let _ = fs::remove_file(&tmp);
        Ok(())
    }

    pub fn list(&self, query: &str) -> Vec<RecordingMeta> {
        let _guard = self.index_lock.lock().unwrap();
        let mut items = self.read_index_unlocked();
        items.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return items;
        }
        items
            .into_iter()
            .filter(|m| {
                m.title.to_ascii_lowercase().contains(&q)
                    || m.preview.to_ascii_lowercase().contains(&q)
                    || m.source.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn load_doc(&self, id: &str) -> Option<RecordingDoc> {
        let raw = fs::read_to_string(self.doc_path(id)).ok()?;
        serde_json::from_str::<RecordingDoc>(&raw).ok()
    }

    pub fn save_doc(&self, doc: &RecordingDoc) -> Result<(), String> {
        let _guard = self.index_lock.lock().unwrap();
        let _ = fs::create_dir_all(&self.root);
        let path = self.doc_path(&doc.meta.id);
        let tmp = self.root.join(format!("{}.json.tmp", sanitize_id(&doc.meta.id)));
        let body = serde_json::to_string_pretty(doc)
            .map_err(|e| format!("序列化录音文档失败：{e}"))?;
        fs::write(&tmp, body).map_err(|e| format!("写入录音文档失败：{e}"))?;
        let _ = fs::rename(&tmp, &path).or_else(|_| fs::copy(&tmp, &path).map(|_| ()));
        let _ = fs::remove_file(&tmp);

        let mut list = self.read_index_unlocked();
        if let Some(slot) = list.iter_mut().find(|m| m.id == doc.meta.id) {
            *slot = doc.meta.clone();
        } else {
            list.insert(0, doc.meta.clone());
        }
        list.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        self.write_index_unlocked(&list)
    }

    pub fn delete(&self, id: &str) -> bool {
        let _guard = self.index_lock.lock().unwrap();
        let mut list = self.read_index_unlocked();
        let before = list.len();
        list.retain(|m| m.id != id);
        let _ = fs::remove_file(self.doc_path(id));
        let _ = fs::remove_file(self.audio_path(id));
        let _ = self.write_index_unlocked(&list);
        list.len() < before
    }

    pub fn rename(&self, id: &str, new_title: &str) -> Result<RecordingDoc, String> {
        let title = new_title.trim();
        if title.is_empty() {
            return Err("标题不能为空".into());
        }
        let mut doc = self
            .load_doc(id)
            .ok_or_else(|| "未找到该录音记录".to_string())?;
        doc.meta.title = title.chars().take(60).collect();
        self.save_doc(&doc)?;
        Ok(doc)
    }

    pub fn toggle_segment_star(&self, id: &str, seg_id: u64) -> Result<RecordingDoc, String> {
        let mut doc = self
            .load_doc(id)
            .ok_or_else(|| "未找到该录音记录".to_string())?;
        let mut found = false;
        for seg in &mut doc.segments {
            if seg.id == seg_id {
                seg.starred = !seg.starred;
                found = true;
                break;
            }
        }
        if !found {
            return Err("未找到对应片段".into());
        }
        refresh_meta_stats(&mut doc);
        self.save_doc(&doc)?;
        Ok(doc)
    }
}

pub fn refresh_meta_stats(doc: &mut RecordingDoc) {
    doc.meta.segment_count = doc.segments.len();
    doc.meta.starred_count = doc.segments.iter().filter(|s| s.starred).count();
    doc.meta.summary_ready = !doc.summary_md.trim().is_empty();
    doc.meta.summary_kind = doc.summary_kind.clone();
    let preview: String = doc
        .segments
        .iter()
        .map(|s| s.text.trim())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(90)
        .collect();
    doc.meta.preview = preview;
}

/// 将完整录音逐字稿拼接为带时间戳和说话人的纯文本（供 AI 纪要与复制使用）
pub fn render_transcript_plain(doc: &RecordingDoc) -> String {
    let mut lines = Vec::with_capacity(doc.segments.len());
    for seg in &doc.segments {
        let ts = format_timestamp_ms(seg.start_ms);
        let star = if seg.starred { "★ " } else { "" };
        if seg.speaker.is_empty() {
            lines.push(format!("[{ts}] {star}{}", seg.text.trim()));
        } else {
            lines.push(format!("[{ts}] {star}{}：{}", seg.speaker, seg.text.trim()));
        }
    }
    lines.join("\n")
}

/// 导出为结构化 Markdown 文档（包含元信息、AI 纪要与完整逐字稿）
pub fn render_recording_markdown(doc: &RecordingDoc) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", doc.meta.title));
    out.push_str(&format!(
        "- 时长：{}\n- 片段数：{}（重点 {} 条）\n- 引擎：{}\n\n",
        format_timestamp_ms(doc.meta.duration_ms),
        doc.segments.len(),
        doc.meta.starred_count,
        if doc.meta.engine_label.is_empty() {
            "本地离线"
        } else {
            &doc.meta.engine_label
        }
    ));
    if !doc.summary_md.trim().is_empty() {
        out.push_str("## AI 纪要\n\n");
        out.push_str(doc.summary_md.trim());
        out.push_str("\n\n");
    }
    if !doc.qa_history.is_empty() {
        out.push_str("## AI 追问\n\n");
        for qa in &doc.qa_history {
            out.push_str(&format!("**问**：{}\n\n{}\n\n", qa.question.trim(), qa.answer.trim()));
        }
    }
    out.push_str("## 完整逐字稿\n\n");
    for seg in &doc.segments {
        let ts = format_timestamp_ms(seg.start_ms);
        let star = if seg.starred { " ⭐" } else { "" };
        if seg.speaker.is_empty() {
            out.push_str(&format!("- `[{ts}]`{star} {}\n", seg.text.trim()));
        } else {
            out.push_str(&format!(
                "- `[{ts}]` **{}**{star}：{}\n",
                seg.speaker,
                seg.text.trim()
            ));
        }
    }
    out
}

/// 导出为可离线直接分享打开的精美单页 HTML 纪要报告（吸收微信输入法交互式网页总结体验）
pub fn render_recording_html(doc: &RecordingDoc) -> String {
    let title = escape_html(&doc.meta.title);
    let dur = format_timestamp_ms(doc.meta.duration_ms);
    let summary_block = if doc.summary_md.trim().is_empty() {
        String::new()
    } else {
        format!(
            r#"<section class="card"><h2>AI 纪要</h2><div class="summary">{}</div></section>"#,
            markdown_to_simple_html(doc.summary_md.trim())
        )
    };
    let mut seg_rows = String::new();
    for seg in &doc.segments {
        let ts = format_timestamp_ms(seg.start_ms);
        let spk = if seg.speaker.is_empty() {
            String::new()
        } else {
            let cls = if seg.speaker == "对方" { "spk other" } else { "spk me" };
            format!(r#"<span class="{cls}">{}</span>"#, escape_html(&seg.speaker))
        };
        let star = if seg.starred {
            r#"<span class="star">★ 重点</span>"#
        } else {
            ""
        };
        seg_rows.push_str(&format!(
            r#"<div class="seg{}"><div class="seg-meta"><span class="ts">{}</span>{}{}</div><div class="seg-text">{}</div></div>"#,
            if seg.starred { " starred" } else { "" },
            ts,
            spk,
            star,
            escape_html(seg.text.trim()).replace('\n', "<br/>")
        ));
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>{title} · 桐家 AI 录音纪要</title>
<style>
  :root {{ --bg:#f7f7f9; --card:#fff; --text:#18181b; --muted:#6b7280; --border:#e5e7eb; --accent:#6d5ef6; --star:#f59e0b; }}
  @media (prefers-color-scheme: dark) {{
    :root {{ --bg:#121317; --card:#1b1d23; --text:#f4f4f5; --muted:#9ca3af; --border:#2b2e37; --accent:#8b7cff; }}
  }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; padding:32px 18px 64px; background:var(--bg); color:var(--text); font:15px/1.7 -apple-system,BlinkMacSystemFont,"Segoe UI","Microsoft YaHei UI",sans-serif; }}
  .wrap {{ max-width:820px; margin:0 auto; display:flex; flex-direction:column; gap:18px; }}
  header h1 {{ margin:0 0 8px; font-size:24px; font-weight:700; letter-spacing:-0.02em; }}
  .meta {{ color:var(--muted); font-size:13px; display:flex; gap:14px; flex-wrap:wrap; }}
  .card {{ background:var(--card); border:1px solid var(--border); border-radius:14px; padding:22px 24px; }}
  .card h2 {{ margin:0 0 14px; font-size:16px; font-weight:600; }}
  .summary h3 {{ margin:14px 0 6px; font-size:15px; }}
  .summary ul {{ margin:6px 0 10px; padding-left:20px; }}
  .summary li {{ margin:4px 0; }}
  .seg {{ padding:10px 12px; border-radius:10px; border:1px solid transparent; }}
  .seg + .seg {{ border-top:1px solid var(--border); border-top-left-radius:0; border-top-right-radius:0; }}
  .seg.starred {{ background:rgba(245,158,11,0.08); border-color:rgba(245,158,11,0.3); border-radius:10px; }}
  .seg-meta {{ display:flex; align-items:center; gap:8px; margin-bottom:4px; font-size:12px; color:var(--muted); }}
  .ts {{ font-family:ui-monospace,Consolas,monospace; }}
  .spk {{ padding:1px 7px; border-radius:999px; font-weight:600; font-size:11px; }}
  .spk.me {{ background:rgba(109,94,246,0.14); color:var(--accent); }}
  .spk.other {{ background:rgba(16,185,129,0.14); color:#10b981; }}
  .star {{ color:var(--star); font-weight:600; }}
  .seg-text {{ white-space:pre-wrap; }}
</style>
</head>
<body>
  <main class="wrap">
    <header>
      <h1>{title}</h1>
      <div class="meta">
        <span>时长 {dur}</span>
        <span>共 {} 段</span>
        <span>重点 {} 条</span>
      </div>
    </header>
    {summary_block}
    <section class="card">
      <h2>完整逐字稿</h2>
      {seg_rows}
    </section>
  </main>
</body>
</html>"#,
        doc.segments.len(),
        doc.meta.starred_count
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn markdown_to_simple_html(md: &str) -> String {
    let mut out = String::new();
    let mut in_ul = false;
    for raw in md.lines() {
        let line = raw.trim();
        if line.is_empty() {
            if in_ul {
                out.push_str("</ul>");
                in_ul = false;
            }
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("### ")
            .or_else(|| line.strip_prefix("## "))
            .or_else(|| line.strip_prefix("# "))
        {
            if in_ul {
                out.push_str("</ul>");
                in_ul = false;
            }
            out.push_str(&format!("<h3>{}</h3>", format_inline_bold(rest)));
        } else if let Some(rest) = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("• "))
        {
            if !in_ul {
                out.push_str("<ul>");
                in_ul = true;
            }
            out.push_str(&format!("<li>{}</li>", format_inline_bold(rest)));
        } else {
            if in_ul {
                out.push_str("</ul>");
                in_ul = false;
            }
            out.push_str(&format!("<p>{}</p>", format_inline_bold(line)));
        }
    }
    if in_ul {
        out.push_str("</ul>");
    }
    out
}

fn format_inline_bold(s: &str) -> String {
    let escaped = escape_html(s);
    let mut out = String::with_capacity(escaped.len());
    let mut rest = escaped.as_str();
    let mut bold = false;
    while let Some(idx) = rest.find("**") {
        out.push_str(&rest[..idx]);
        out.push_str(if bold { "</strong>" } else { "<strong>" });
        bold = !bold;
        rest = &rest[idx + 2..];
    }
    out.push_str(rest);
    if bold {
        out.push_str("</strong>");
    }
    out
}

fn sanitize_id(id: &str) -> String {
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

/// 简易标准 Base64 编解码（零外部 crate 依赖，供音频回放与外部导入 PCM 传输）
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.len() % 4 != 0 {
        return Err("Base64 长度无效".into());
    }
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks_exact(4) {
        let v0 = val(chunk[0]).ok_or_else(|| "Base64 字符无效".to_string())?;
        let v1 = val(chunk[1]).ok_or_else(|| "Base64 字符无效".to_string())?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        let v2 = if pad2 {
            0
        } else {
            val(chunk[2]).ok_or_else(|| "Base64 字符无效".to_string())?
        };
        let v3 = if pad3 {
            0
        } else {
            val(chunk[3]).ok_or_else(|| "Base64 字符无效".to_string())?
        };
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xFF) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if !pad3 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

/// 线程安全共享录音笔实时状态（供采集回调、转写线程与 UI 轮询共同读写）
pub struct ActiveRecorderState {
    pub doc: RecordingDoc,
    pub source: RecorderSource,
    pub paused: bool,
    pub finalizing: bool,
    pub pending_chunks: usize,
    pub next_seg_id: u64,
    pub last_error: String,
    pub accumulated_ms: u64,
    pub resumed_at_epoch_ms: u64,
}

impl ActiveRecorderState {
    pub fn elapsed_ms(&self) -> u64 {
        if self.paused || self.finalizing {
            self.accumulated_ms
        } else {
            self.accumulated_ms
                .saturating_add(now_epoch_ms().saturating_sub(self.resumed_at_epoch_ms))
        }
    }
}

pub type SharedRecorderState = Arc<Mutex<ActiveRecorderState>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_wav_roundtrip_preserves_samples_and_header() {
        let dir = std::env::temp_dir().join(format!("tj-rec-wav-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("sample.wav");
        let pcm: Vec<f32> = (0..3200)
            .map(|i| ((i as f32) * 0.05).sin() * 0.5)
            .collect();
        let dur_ms = write_wav_16k_mono(&path, &pcm).unwrap();
        assert_eq!(dur_ms, 200);
        let loaded = read_wav_16k_mono(&path).unwrap();
        assert_eq!(loaded.len(), pcm.len());
        let max_err = loaded
            .iter()
            .zip(&pcm)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(max_err < 0.001, "quantization error too large: {max_err}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn segment_splitter_cuts_on_silence_and_max_duration() {
        let mut splitter = SegmentSplitter::new("我");
        let chunk_len = 1600; // 100ms
        let voice = vec![0.12f32; chunk_len];
        let silence = vec![0.001f32; chunk_len];
        let mut now = 0u64;
        let mut cuts = Vec::new();
        for _ in 0..10 {
            now += 100;
            if let Some(c) = splitter.push(&voice, 0.12, now) {
                cuts.push(c);
            }
        }
        assert!(cuts.is_empty(), "should keep accumulating while speaking");
        for _ in 0..12 {
            now += 100;
            if let Some(c) = splitter.push(&silence, 0.001, now) {
                cuts.push(c);
            }
        }
        assert_eq!(cuts.len(), 1, "should cut once after ~1s silence");
        assert_eq!(cuts[0].speaker, "我");
        assert!(cuts[0].pcm_16k.len() >= 16_000);
    }

    #[test]
    fn recorder_store_persists_updates_exports_html_and_deletes() {
        let dir = std::env::temp_dir().join(format!("tj-rec-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = RecorderStore::open(dir.clone());
        let mut doc = RecordingDoc {
            meta: RecordingMeta {
                id: "rec-test-1".into(),
                title: "产品周会".into(),
                created_at_ms: 1700000000000,
                duration_ms: 65_000,
                source: "both".into(),
                audio_file: "rec-test-1.wav".into(),
                segment_count: 0,
                starred_count: 0,
                summary_ready: false,
                summary_kind: String::new(),
                engine_label: "本地离线".into(),
                preview: String::new(),
            },
            segments: vec![
                TranscriptSegment {
                    id: 1,
                    start_ms: 1_000,
                    end_ms: 8_000,
                    speaker: "我".into(),
                    text: "今天同步两件事。".into(),
                    raw_text: "今天同步两件事".into(),
                    starred: false,
                },
                TranscriptSegment {
                    id: 2,
                    start_ms: 9_000,
                    end_ms: 16_000,
                    speaker: "对方".into(),
                    text: "好的，先看上线节奏。".into(),
                    raw_text: "好的先看上线节奏".into(),
                    starred: true,
                },
            ],
            markers: vec![9_000],
            summary_md: "### 核心结论\n- 本周完成 AI 录音笔上线".into(),
            summary_kind: "meeting".into(),
            qa_history: Vec::new(),
        };
        refresh_meta_stats(&mut doc);
        store.save_doc(&doc).unwrap();
        assert_eq!(store.list("周会").len(), 1);
        let toggled = store.toggle_segment_star("rec-test-1", 1).unwrap();
        assert_eq!(toggled.meta.starred_count, 2);
        let html = render_recording_html(&toggled);
        assert!(html.contains("产品周会") && html.contains("核心结论") && html.contains("对方"));
        let md = render_recording_markdown(&toggled);
        assert!(md.contains("## AI 纪要") && md.contains("**对方**"));
        assert!(store.delete("rec-test-1"));
        assert!(store.list("").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn base64_roundtrip_works() {
        let raw = b"Tongjia-IME-Recorder-Audio-Payload-12345";
        let enc = base64_encode(raw);
        let dec = base64_decode(&enc).unwrap();
        assert_eq!(dec, raw);
    }
}
