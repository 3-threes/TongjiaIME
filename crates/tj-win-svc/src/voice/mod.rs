//! 桐家语音输入总控制器：
//! - 录音与转写分开，允许上一句识别时开始下一句。
//! - 支持三合一快捷家族（均围绕右 Alt）：
//!   - `右 Alt`：语音输入（支持智能短按锁定长口述 / 长按松手上屏；若有选中文字且开启 AI，自动进入选区语音改写）
//!   - `右 Alt + 空格`：语音翻译（悬浮条徽章可临时切换目标语）
//!   - `右 Alt + 回车`：划词翻译（不抢焦点白瓷卡片，支持双向互译、切语种、复制与固定）
//!   - `右 Alt + V`：一键重贴上次语音结果
//! - 本地离线（X-ASR 中英 + Silero VAD + 轻量 ITN）与云端 ASR 并列可选；
//! - 支持可选 AI 混合润色（去语气词/吃掉改口/分条/前台 App 自动场景风格/融合个人词库与术语词典）；
//! - 全部语音历史与术语仅保存于本机。

pub mod capture;
pub mod clipboard;
pub mod cloud;
mod ducking;
pub mod enhance;
pub mod history;
pub mod hook;
pub mod llm;
pub(crate) mod model_cache;
pub mod overlay;
pub mod phrases;
pub mod recorder;
pub mod styles;
mod target;
use target::inspect_foreground_tsf;
#[cfg(test)]
mod tests;

use crate::{post_tsf_sync, PendingAsyncSync, ServiceCore, UserPrefs};
use capture::CaptureSession;
use cloud::CloudConfig;
use history::{VoiceHistoryItem, VoiceHistoryStore};
use llm::LlmConfig;
use model_cache::IdleCache;
use overlay::{NoticeTone, OverlayAnchor, OverlayKind, OverlayShowReq};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use styles::{AiStylePack, AiStyleStore};
use tj_asr::{
    qwen3_asr_files_present, qwen3_asr_total_bytes, vad_model_present, x_asr_files_present,
    Qwen3Asr, SileroVad, XAsr, VAD_MODEL_FILE,
};

enum LocalAsr {
    XAsr(XAsr),
    Qwen3(Qwen3Asr),
}

impl LocalAsr {
    fn model_dir(&self) -> &Path {
        match self {
            Self::XAsr(m) => m.model_dir(),
            Self::Qwen3(m) => m.model_dir(),
        }
    }

    #[cfg(test)]
    fn is_mapped(&self) -> bool {
        match self {
            Self::XAsr(m) => m.is_mapped(),
            Self::Qwen3(m) => m.is_mapped(),
        }
    }

    fn transcribe(
        &self,
        pcm_16k: &[f32],
        punctuate: bool,
        language: &str,
        hotwords: &[String],
    ) -> Result<String, tj_asr::AsrError> {
        match self {
            Self::XAsr(m) => m.transcribe(pcm_16k, punctuate),
            Self::Qwen3(m) => m.transcribe(pcm_16k, punctuate, language, hotwords),
        }
    }
}
use tj_core::DeferredTriggerKey;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL, VK_RMENU,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, PostMessageW,
};

const MIN_HOLD_MS: u128 = 260;
const VOICE_MODEL_IDLE: Duration = Duration::from_secs(120);
const SMART_TAP_LOCK_MS: u128 = 380;
const TRANSLATE_LANG_CYCLE: &[&str] = &["en", "ja", "ko", "zh", "fr", "de"];
const LOOKUP_LANG_CYCLE: &[&str] = &["zh", "en", "ja", "ko", "fr", "de"];

#[derive(Debug, Clone, serde::Serialize)]
pub struct VoiceStatusDto {
    pub model_installed: bool,
    pub model_dir: String,
    pub model_size_mb: f64,
    pub installed_models: Vec<String>,
    pub active_local_model: String,
    pub has_cloud_api_key: bool,
    pub has_llm_api_key: bool,
    pub conflict_with_deferred: bool,
    pub other_ime_supported: bool,
    pub history_count: usize,
    pub vocab_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VoiceRoute {
    Local,
    Cloud { fallback_local: bool },
    Unavailable,
}

const AUTO_CLOUD_MIN_AUDIO_MS: u64 = 6_000;

/// 实时预览使用的本地模型策略：
/// - 主引擎就是轻量 `X-ASR-zh-en` 时直接复用，零额外内存；
/// - 主引擎为重型 `Qwen3-ASR-0.6B` 或云端模式，且本机同时装有 `X-ASR-zh-en` 时，
///   使用独立的轻量 `X-ASR` 承担实时预览，彻底避免与松手终稿抢占推理锁；
/// - 仅安装了 `Qwen3-ASR-0.6B` 时跳过高频实时预览，保证松手终稿即时响应。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewStrategy {
    ReuseMain,
    DedicatedXAsr,
    Disabled,
}

pub(crate) fn choose_preview_strategy(
    engine: &str,
    active_local_tier: Option<&str>,
    x_asr_installed: bool,
) -> PreviewStrategy {
    if engine == "cloud" {
        return if x_asr_installed {
            PreviewStrategy::DedicatedXAsr
        } else {
            PreviewStrategy::Disabled
        };
    }
    match active_local_tier {
        Some("standard") => PreviewStrategy::ReuseMain,
        Some("large") if x_asr_installed => PreviewStrategy::DedicatedXAsr,
        _ => PreviewStrategy::Disabled,
    }
}

/// 根据引擎模式、音频时长、目标语言、本地模型多语种能力与双引擎就绪情况决定识别路由。
pub(crate) fn select_voice_route(
    engine: &str,
    audio_ms: u64,
    language: &str,
    local_ready: bool,
    local_multilingual: bool,
    cloud_ready: bool,
    fallback_local: bool,
) -> VoiceRoute {
    match engine {
        "cloud" => {
            if cloud_ready {
                VoiceRoute::Cloud {
                    fallback_local: fallback_local && local_ready,
                }
            } else if fallback_local && local_ready {
                VoiceRoute::Local
            } else {
                VoiceRoute::Unavailable
            }
        }
        "auto" => match (local_ready, cloud_ready) {
            (true, true) => {
                let prefer_cloud_lang =
                    !local_multilingual && matches!(language, "ja" | "ko" | "yue");
                if audio_ms >= AUTO_CLOUD_MIN_AUDIO_MS || prefer_cloud_lang {
                    VoiceRoute::Cloud {
                        fallback_local: true,
                    }
                } else {
                    VoiceRoute::Local
                }
            }
            (true, false) => VoiceRoute::Local,
            (false, true) => VoiceRoute::Cloud {
                fallback_local: false,
            },
            (false, false) => VoiceRoute::Unavailable,
        },
        _ => {
            if local_ready {
                VoiceRoute::Local
            } else {
                VoiceRoute::Unavailable
            }
        }
    }
}

fn is_local_http_endpoint(url: &str) -> bool {
    let trimmed = url.trim().to_ascii_lowercase();
    trimmed.starts_with("http://127.0.0.1")
        || trimmed.starts_with("http://localhost")
        || trimmed.starts_with("http://[::1]")
}

#[derive(Clone)]
enum VoiceSessionMode {
    Dictate,
    Translate { target_lang: String },
    Rewrite { selected: String },
}

enum VoiceStage {
    Idle,
    Recording {
        session: CaptureSession,
        duck_guard: Option<ducking::AudioDuckGuard>,
        preview_stop: Arc<AtomicBool>,
        started_at: Instant,
        target_hwnd: isize,
        tsf_session_id: Option<u64>,
        voice_focus: Option<Arc<()>>,
        other_ime: bool,
        anchor: OverlayAnchor,
        mode: VoiceSessionMode,
        hands_free: bool,
        app_exe: Option<String>,
        app_name: String,
    },
}

type VoiceJob = Box<dyn FnOnce() + Send>;

/// 收音与恢复音量不能等待上一条转写。只有接收端排队，按原顺序取走已截止的音频。
fn finish_capture(
    session: CaptureSession,
    mut duck_guard: Option<ducking::AudioDuckGuard>,
    tail_ms: u64,
) -> std::sync::mpsc::Receiver<Result<Vec<f32>, String>> {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    let deadline = Instant::now() + Duration::from_millis(tail_ms);
    // 建线程失败会 drop 捕获的 session 和音量保护，接收端得到断开错误。
    let _ = thread::Builder::new().name("tj-voice-stop".into()).spawn(move || {
        let remaining = deadline.saturating_duration_since(Instant::now()).as_millis() as u64;
        let pcm = session.finish_with_tail(remaining);
        if let Some(g) = duck_guard.as_mut() {
            g.restore();
        }
        let _ = send.send(pcm);
    });
    receive
}

/// 同一时刻只进行一次最终识别，按录音顺序上屏。最多暂存两条，避免长时间
/// 云端请求期间积累无限音频。发送端随控制器释放，工作线程随即退出。
#[derive(Default)]
struct VoiceJobs(Mutex<Option<std::sync::mpsc::SyncSender<VoiceJob>>>);

impl VoiceJobs {
    fn submit(&self, job: impl FnOnce() + Send + 'static) -> Result<(), ()> {
        let mut tx = self.0.lock().map_err(|_| ())?;
        if tx.is_none() {
            let (sender, rx) = std::sync::mpsc::sync_channel::<VoiceJob>(2);
            thread::Builder::new().name("tj-voice-transcribe".into()).spawn(move || {
                for work in rx {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
                }
            }).map_err(|_| ())?;
            *tx = Some(sender);
        }
        tx.as_ref().unwrap().try_send(Box::new(job)).map_err(|_| ())
    }
}

#[derive(Clone)]
struct LookupCardState {
    source_text: String,
    target_code: String,
    lang_label: String,
    translated: String,
    loading: bool,
    pinned: bool,
    copied: bool,
    anchor: OverlayAnchor,
}

#[derive(Clone)]
struct AiActionItem {
    key: String,
    label: String,
    custom_prompt: Option<String>,
}

#[derive(Clone)]
struct AiActionCardState {
    source_text: String,
    target_hwnd: isize,
    actions: Vec<AiActionItem>,
    active_action: Option<usize>,
    result_text: String,
    has_result: bool,
    loading: bool,
    copied: bool,
    anchor: OverlayAnchor,
}

const MAX_RECENT_AUDIO_CLIPS: usize = 3;
const RECENT_AUDIO_TTL: Duration = Duration::from_secs(300);

#[derive(Clone)]
struct CachedVoiceClip {
    clip_id: u64,
    history_id: Option<u64>,
    pcm_16k: Vec<f32>,
    created_at: Instant,
    app_exe: Option<String>,
    app_name: String,
    last_engine: String,
}

struct ActiveRecorderHandle {
    state: recorder::SharedRecorderState,
    paused: Arc<AtomicBool>,
    meter: Arc<capture::LiveMeter>,
    mic_capture: Option<capture::StreamCaptureHandle>,
    sys_capture: Option<capture::StreamCaptureHandle>,
    mic_splitter: Arc<Mutex<recorder::SegmentSplitter>>,
    sys_splitter: Arc<Mutex<recorder::SegmentSplitter>>,
    wav_writer: Arc<Mutex<Option<recorder::StreamingWavWriter>>>,
    chunk_tx: Option<std::sync::mpsc::Sender<recorder::PendingSpeechChunk>>,
    worker: Option<thread::JoinHandle<()>>,
}

struct ActiveSubtitleHandle {
    source_is_mic: bool,
    target_lang: String,
    original: String,
    translated: String,
    capture: Option<capture::StreamCaptureHandle>,
    chunk_tx: Option<std::sync::mpsc::Sender<recorder::PendingSpeechChunk>>,
    worker: Option<thread::JoinHandle<()>>,
}

pub struct VoiceController {
    data_dir: PathBuf,
    api_key_path: PathBuf,
    llm_key_path: PathBuf,
    vocab_path: PathBuf,
    history: VoiceHistoryStore,
    styles: AiStyleStore,
    recorder_store: Arc<recorder::RecorderStore>,
    active_recorder: Mutex<Option<ActiveRecorderHandle>>,
    active_subtitle: Mutex<Option<ActiveSubtitleHandle>>,
    offline_nmt: crate::translate::OfflineNmtBackend,
    recent_audio: Mutex<VecDeque<CachedVoiceClip>>,
    next_clip_id: AtomicUsize,
    notify_hwnd: isize,
    stage: Mutex<VoiceStage>,
    generation: AtomicUsize,
    jobs: VoiceJobs,
    lookup_state: Mutex<Option<LookupCardState>>,
    ai_action_state: Mutex<Option<AiActionCardState>>,
    mic_test: Mutex<Option<capture::MicTestMonitor>>,
    ai_cooldown_until: Mutex<Option<Instant>>,
    ai_unconfigured_hint_until: Mutex<Option<Instant>>,
    // 检测人声不必等待大模型加载；双模型并存时由独立轻量 X-ASR 承担实时预览，不与 Qwen3 终稿抢锁。
    vad: IdleCache<SileroVad>,
    recognizer: IdleCache<LocalAsr>,
    preview_recognizer: IdleCache<XAsr>,
}

impl VoiceController {
    pub fn new(data_dir: PathBuf, api_key_path: PathBuf, notify_hwnd: isize) -> Self {
        let prefs_dir = api_key_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let llm_key_path = prefs_dir.join("voice_llm_api_key.bin");
        let vocab_path = prefs_dir.join("voice_vocab.txt");
        let history_path = prefs_dir.join("voice_history.jsonl");
        let styles_path = prefs_dir.join("ai_styles.json");
        let recordings_dir = prefs_dir.join("recordings");
        let offline_nmt = crate::translate::OfflineNmtBackend::new(data_dir.clone());
        Self {
            data_dir,
            api_key_path,
            llm_key_path,
            vocab_path,
            history: VoiceHistoryStore::open(history_path),
            styles: AiStyleStore::open(styles_path),
            recorder_store: Arc::new(recorder::RecorderStore::open(recordings_dir)),
            active_recorder: Mutex::new(None),
            active_subtitle: Mutex::new(None),
            offline_nmt,
            recent_audio: Mutex::new(VecDeque::with_capacity(MAX_RECENT_AUDIO_CLIPS)),
            next_clip_id: AtomicUsize::new(1),
            notify_hwnd,
            stage: Mutex::new(VoiceStage::Idle),
            generation: AtomicUsize::new(0),
            jobs: VoiceJobs::default(),
            lookup_state: Mutex::new(None),
            ai_action_state: Mutex::new(None),
            mic_test: Mutex::new(None),
            ai_cooldown_until: Mutex::new(None),
            ai_unconfigured_hint_until: Mutex::new(None),
            vad: IdleCache::new(VOICE_MODEL_IDLE),
            recognizer: IdleCache::new(VOICE_MODEL_IDLE),
            preview_recognizer: IdleCache::new(VOICE_MODEL_IDLE),
        }
    }

    fn tier_files_present(tier: &str, dir: &Path) -> bool {
        if tier == "large" {
            qwen3_asr_files_present(dir)
        } else {
            x_asr_files_present(dir)
        }
    }

    pub fn x_asr_dir_for_tier(&self, tier: &str) -> PathBuf {
        let folder = if tier == "large" { "qwen3-asr" } else { "x-asr" };
        let mut candidates: Vec<PathBuf> = Vec::new();
        if tier != "large" {
            if let Some(env_dir) = std::env::var_os("TJ_XASR_DIR") {
                candidates.push(PathBuf::from(env_dir));
            }
            if let Some(env_dir) = std::env::var_os("TJ_ASR_DIR") {
                candidates.push(PathBuf::from(env_dir));
            }
        }
        candidates.push(self.data_dir.join("asr").join(folder));
        if let Some(dir) = tj_ipc::voice_package_dir() {
            candidates.push(dir.join(folder));
        }
        if let Some(parent) = self.data_dir.parent() {
            candidates.push(parent.join("data").join("asr").join(folder));
            if let Some(grand) = parent.parent() {
                candidates.push(grand.join("data").join("asr").join(folder));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for anc in exe.ancestors().skip(1).take(4) {
                candidates.push(anc.join("data").join("asr").join(folder));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("data").join("asr").join(folder));
        }
        if let Some(found) = candidates
            .into_iter()
            .find(|p| Self::tier_files_present(tier, p))
        {
            return found;
        }
        self.data_dir.join("asr").join(folder)
    }

    pub fn x_asr_dir(&self) -> PathBuf {
        self.x_asr_dir_for_tier("standard")
    }

    fn resolve_active_local_dir(&self, preferred_tier: &str) -> Option<(String, PathBuf)> {
        let primary = if preferred_tier == "large" {
            "large"
        } else {
            "standard"
        };
        let p_dir = self.x_asr_dir_for_tier(primary);
        if Self::tier_files_present(primary, &p_dir) {
            return Some((primary.to_string(), p_dir));
        }
        let fallback = if primary == "large" {
            "standard"
        } else {
            "large"
        };
        let f_dir = self.x_asr_dir_for_tier(fallback);
        if Self::tier_files_present(fallback, &f_dir) {
            return Some((fallback.to_string(), f_dir));
        }
        None
    }

    fn installed_local_tiers(&self) -> Vec<String> {
        let mut out = Vec::new();
        if Self::tier_files_present("standard", &self.x_asr_dir_for_tier("standard")) {
            out.push("standard".to_string());
        }
        if Self::tier_files_present("large", &self.x_asr_dir_for_tier("large")) {
            out.push("large".to_string());
        }
        out
    }

    fn has_usable_cloud(&self, prefs: &UserPrefs) -> bool {
        cloud::has_saved_api_key(&self.api_key_path)
            || is_local_http_endpoint(&prefs.voice_cloud_base_url)
    }

    pub fn vad_model_path(&self) -> PathBuf {
        let mut candidates: Vec<PathBuf> = Vec::new();
        candidates.push(self.data_dir.join("asr").join("vad").join(VAD_MODEL_FILE));
        if let Some(parent) = self.data_dir.parent() {
            candidates.push(
                parent
                    .join("data")
                    .join("asr")
                    .join("vad")
                    .join(VAD_MODEL_FILE),
            );
            if let Some(grand) = parent.parent() {
                candidates.push(
                    grand
                        .join("data")
                        .join("asr")
                        .join("vad")
                        .join(VAD_MODEL_FILE),
                );
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for anc in exe.ancestors().skip(1).take(4) {
                candidates.push(anc.join("data").join("asr").join("vad").join(VAD_MODEL_FILE));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("data").join("asr").join("vad").join(VAD_MODEL_FILE));
        }
        if let Some(found) = candidates.into_iter().find(|p| vad_model_present(p)) {
            return found;
        }
        self.data_dir.join("asr").join("vad").join(VAD_MODEL_FILE)
    }

    pub fn ort_hint_dir(&self) -> PathBuf {
        self.data_dir.join("neural")
    }

    pub fn api_key_path(&self) -> &Path {
        &self.api_key_path
    }

    pub fn llm_key_path(&self) -> &Path {
        &self.llm_key_path
    }

    pub fn read_vocab_raw(&self) -> String {
        std::fs::read_to_string(&self.vocab_path).unwrap_or_default()
    }

    pub fn save_vocab_raw(&self, content: &str) -> Result<usize, String> {
        if let Some(parent) = self.vocab_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&self.vocab_path, content).map_err(|e| format!("保存词典失败：{e}"))?;
        Ok(llm::parse_vocab_lines(content).len())
    }

    pub fn list_history(&self, mode: &str, query: &str, limit: usize) -> Vec<VoiceHistoryItem> {
        self.history.list(mode, query, limit)
    }

    pub fn delete_history(&self, id: u64) -> bool {
        self.history.delete(id)
    }

    pub fn clear_history(&self) {
        self.history.clear();
    }

    pub fn list_style_packs(&self) -> Vec<AiStylePack> {
        self.styles.list()
    }

    pub fn save_style_packs(&self, items: Vec<AiStylePack>) -> Result<Vec<AiStylePack>, String> {
        self.styles.save_all(items)
    }

    fn prune_recent_audio(queue: &mut VecDeque<CachedVoiceClip>) {
        let now = Instant::now();
        queue.retain(|c| now.duration_since(c.created_at) <= RECENT_AUDIO_TTL);
        while queue.len() > MAX_RECENT_AUDIO_CLIPS {
            queue.pop_back();
        }
    }

    fn cache_recent_audio(
        &self,
        pcm_16k: Vec<f32>,
        app_exe: Option<String>,
        app_name: String,
        last_engine: String,
    ) -> u64 {
        let clip_id = self.next_clip_id.fetch_add(1, Ordering::Relaxed) as u64;
        if let Ok(mut q) = self.recent_audio.lock() {
            Self::prune_recent_audio(&mut q);
            q.push_front(CachedVoiceClip {
                clip_id,
                history_id: None,
                pcm_16k,
                created_at: Instant::now(),
                app_exe,
                app_name,
                last_engine,
            });
            while q.len() > MAX_RECENT_AUDIO_CLIPS {
                q.pop_back();
            }
        }
        clip_id
    }

    fn attach_history_to_clip(&self, clip_id: u64, history_id: u64, engine: &str) {
        if let Ok(mut q) = self.recent_audio.lock() {
            if let Some(c) = q.iter_mut().find(|c| c.clip_id == clip_id) {
                c.history_id = Some(history_id);
                c.last_engine = engine.to_string();
            }
        }
    }

    pub fn has_cached_audio_for_history(&self, history_id: u64) -> bool {
        let Ok(mut q) = self.recent_audio.lock() else {
            return false;
        };
        Self::prune_recent_audio(&mut q);
        q.iter().any(|c| c.history_id == Some(history_id))
    }

    pub fn available_retry_engines(&self, prefs: &UserPrefs) -> Vec<(&'static str, &'static str)> {
        let mut out = Vec::new();
        if Self::tier_files_present("standard", &self.x_asr_dir_for_tier("standard")) {
            out.push(("standard", "X-ASR-zh-en"));
        }
        if Self::tier_files_present("large", &self.x_asr_dir_for_tier("large")) {
            out.push(("large", "Qwen3-ASR-0.6B"));
        }
        if self.has_usable_cloud(prefs) {
            out.push(("cloud", "云端语音 AI"));
        }
        out
    }

    /// 供设置页历史面板或 `Alt + R` 重转指定内存缓存音频。
    /// `engine`: `"standard"` | `"large"` | `"cloud"` | `"auto"`（自动挑备选高精度引擎）。
    pub fn retranscribe_cached(
        self: &Arc<Self>,
        core: &Arc<ServiceCore>,
        history_id: Option<u64>,
        engine: &str,
    ) -> Result<(String, String), String> {
        let clip = {
            let mut q = self
                .recent_audio
                .lock()
                .map_err(|_| "音频缓存锁异常".to_string())?;
            Self::prune_recent_audio(&mut q);
            match history_id {
                Some(hid) => q.iter().find(|c| c.history_id == Some(hid)).cloned(),
                None => q.front().cloned(),
            }
        }
        .ok_or_else(|| "最近 5 分钟内无可重转的录音缓存".to_string())?;

        let prefs = core.snapshot_prefs();
        let (vocab_entries, vocab_terms) = self.collect_vocab_terms(core);
        let cloud_prompt = enhance::build_cloud_hotword_prompt(&vocab_terms);
        let chosen = self.pick_retry_engine(&prefs, engine, &clip.last_engine)?;

        let (raw_asr, base_engine) = match chosen {
            "cloud" => {
                let api_key = cloud::load_encrypted_api_key(&self.api_key_path);
                let cfg = CloudConfig {
                    base_url: prefs.voice_cloud_base_url.clone(),
                    api_key,
                    model: prefs.voice_cloud_model.clone(),
                    language: prefs.voice_language.clone(),
                };
                let t0 = Instant::now();
                let txt = cloud::transcribe_cloud_with_prompt(
                    &cfg,
                    &clip.pcm_16k,
                    cloud_prompt.as_deref(),
                )?;
                crate::record_voice_ai_usage(
                    true,
                    (clip.pcm_16k.len() as u64) / 16,
                    t0.elapsed().as_millis() as u64,
                );
                (txt, prefs.voice_cloud_model.clone())
            }
            tier => {
                let model = self.get_or_load_recognizer_for(tier)?;
                let t0 = Instant::now();
                let txt = model
                    .transcribe(
                        &clip.pcm_16k,
                        prefs.voice_punctuate,
                        &prefs.voice_language,
                        &vocab_terms,
                    )
                    .map_err(|e| e.to_string())?;
                let _ = self.recognizer.try_cached();
                crate::record_voice_ai_usage(
                    false,
                    (clip.pcm_16k.len() as u64) / 16,
                    t0.elapsed().as_millis() as u64,
                );
                let label = if tier == "large" {
                    "Qwen3-ASR-0.6B".to_string()
                } else {
                    "X-ASR-zh-en".to_string()
                };
                (txt, label)
            }
        };

        let vocab_applied = llm::apply_vocab_replacements(raw_asr.trim(), &vocab_entries);
        let raw_clean = enhance::polish_local_fast(&vocab_applied, prefs.auto_space);
        if raw_clean.is_empty() {
            return Err("重转未识别到有效内容".into());
        }

        let llm_ready = self.has_usable_llm(&prefs);
        let (final_text, engine_label) = if prefs.voice_ai_polish && llm_ready {
            let llm_cfg = self.build_llm_config(&prefs);
            let matched = self.styles.match_for_app(clip.app_exe.as_deref());
            let pack_ref = matched
                .as_ref()
                .map(|p| (p.name.as_str(), p.prompt.as_str()));
            match llm::polish_dictation_with_pack(
                &llm_cfg,
                &raw_clean,
                &prefs.voice_ai_style,
                clip.app_exe.as_deref(),
                &vocab_terms,
                pack_ref,
            ) {
                Ok(p) if !p.trim().is_empty() => (
                    llm::apply_vocab_replacements(p.trim(), &vocab_entries),
                    format!("{base_engine} + {}", prefs.voice_ai_model.trim()),
                ),
                _ => (raw_clean.clone(), base_engine),
            }
        } else {
            (raw_clean.clone(), base_engine)
        };

        let final_out = if prefs.traditional_mode {
            tj_filter::s2t::global().convert(&final_text)
        } else {
            final_text
        };
        let duration_ms = ((clip.pcm_16k.len() as u64) / 16).min(u32::MAX as u64) as u32;
        let rec = self.history.record(
            "dictate",
            raw_clean,
            final_out.clone(),
            clip.app_name,
            format!("{engine_label} · 重转"),
            duration_ms,
        );
        self.attach_history_to_clip(clip.clip_id, rec.id, &engine_label);
        Ok((final_out, engine_label))
    }

    fn pick_retry_engine(
        &self,
        prefs: &UserPrefs,
        requested: &str,
        last_engine: &str,
    ) -> Result<&'static str, String> {
        let has_std = Self::tier_files_present("standard", &self.x_asr_dir_for_tier("standard"));
        let has_large = Self::tier_files_present("large", &self.x_asr_dir_for_tier("large"));
        let has_cloud = self.has_usable_cloud(prefs);
        match requested {
            "standard" if has_std => Ok("standard"),
            "large" if has_large => Ok("large"),
            "cloud" if has_cloud => Ok("cloud"),
            "auto" | "" => {
                // 优先切到与上次不同的更高精度引擎
                let last_low = last_engine.to_ascii_lowercase();
                if last_low.contains("x-asr") {
                    if has_large {
                        return Ok("large");
                    }
                    if has_cloud {
                        return Ok("cloud");
                    }
                } else if last_low.contains("qwen3") {
                    if has_cloud {
                        return Ok("cloud");
                    }
                    if has_std {
                        return Ok("standard");
                    }
                } else if has_large {
                    return Ok("large");
                }
                if has_large {
                    Ok("large")
                } else if has_cloud {
                    Ok("cloud")
                } else if has_std {
                    Ok("standard")
                } else {
                    Err("当前没有可用的语音识别引擎".into())
                }
            }
            _ => Err("所选语音引擎尚未安装或未配置".into()),
        }
    }

    /// 全局热键 `Alt + R`：零碰右 Alt，自动换备选高精度引擎重转最近一次语音并上屏。
    pub fn on_retry_last_hotkey(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let (sid, anchor, suppressed) = inspect_foreground_tsf(core, fg_hwnd);
        if suppressed {
            return;
        }
        let has_clip = self
            .recent_audio
            .lock()
            .ok()
            .map(|mut q| {
                Self::prune_recent_audio(&mut q);
                !q.is_empty()
            })
            .unwrap_or(false);
        if !has_clip {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "暂无可重转的近期录音".into(),
                    sub: Some("仅在内存中保留最近 5 分钟内的录音".into()),
                    tone: NoticeTone::Info,
                    auto_hide_ms: 1600,
                },
                anchor,
                accent,
                light,
                material,
            });
            return;
        }

        overlay::show(OverlayShowReq {
            kind: OverlayKind::Recognizing {
                badge: Some("换引擎重转中…".into()),
            },
            anchor,
            accent,
            light,
            material: material.clone(),
        });

        let this = Arc::clone(self);
        let core_c = Arc::clone(core);
        let _ = thread::Builder::new()
            .name("tj-voice-retry".into())
            .spawn(move || match this.retranscribe_cached(&core_c, None, "auto") {
                Ok((text, eng)) => {
                    let ok = commit_voice_text(&core_c, sid, fg_hwnd, text.clone(), None);
                    overlay::show(OverlayShowReq {
                        kind: OverlayKind::Notice {
                            text: if ok {
                                format!("已用 {eng} 重转并上屏")
                            } else {
                                format!("已用 {eng} 重转并复制到剪贴板")
                            },
                            sub: Some(text.chars().take(36).collect()),
                            tone: NoticeTone::Success,
                            auto_hide_ms: 2000,
                        },
                        anchor,
                        accent,
                        light,
                        material,
                    });
                    if !ok {
                        unsafe {
                            let _ = crate::write_clipboard_text_raw(&text);
                        }
                    }
                }
                Err(e) => {
                    overlay::show(OverlayShowReq {
                        kind: OverlayKind::Notice {
                            text: "语音重转失败".into(),
                            sub: Some(e),
                            tone: NoticeTone::Warn,
                            auto_hide_ms: 2400,
                        },
                        anchor,
                        accent,
                        light,
                        material,
                    });
                }
            });
    }

    /// 全局热键 `Alt + P`：不说话、不弹窗，选中文字一键静默润色并原地替换（自动适配当前应用风格与风格包）。
    pub fn on_quick_polish_hotkey(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let (_, anchor, suppressed) = inspect_foreground_tsf(core, fg_hwnd);
        if suppressed {
            return;
        }
        if !self.has_usable_llm(&prefs) {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "一键润色需先配置文字 AI 接口".into(),
                    sub: Some("请在「设置 → AI → 文字 AI」配置 API 或本地 Ollama".into()),
                    tone: NoticeTone::Warn,
                    auto_hide_ms: 2800,
                },
                anchor,
                accent,
                light,
                material,
            });
            return;
        }
        let app_exe = crate::foreground_process_exe();
        let app_name = app_exe
            .as_deref()
            .map(crate::friendly_app_name)
            .unwrap_or_default();

        let this = Arc::clone(self);
        let core_c = Arc::clone(core);
        let _ = thread::Builder::new()
            .name("tj-quick-polish".into())
            .spawn(move || {
                thread::sleep(Duration::from_millis(55));
                let Some(selected) = capture_selected_text_safely() else {
                    overlay::show(OverlayShowReq {
                        kind: OverlayKind::Notice {
                            text: "请先选中要润色的文字".into(),
                            sub: Some("选中文字（或 Ctrl+A）后按 Alt + P 即可直接原地润色".into()),
                            tone: NoticeTone::Info,
                            auto_hide_ms: 2000,
                        },
                        anchor,
                        accent,
                        light,
                        material,
                    });
                    return;
                };
                let prefs_now = core_c.snapshot_prefs();
                let (accent, light, material) = resolve_theme_flags(&prefs_now);
                let matched_pack = this.styles.match_for_app(app_exe.as_deref());
                let scene_hint = matched_pack
                    .as_ref()
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| {
                        if prefs_now.voice_ai_style == "auto" || prefs_now.voice_ai_style.is_empty() {
                            llm::classify_app_scene(app_exe.as_deref()).1.to_string()
                        } else {
                            prefs_now.voice_ai_style.clone()
                        }
                    });
                overlay::show(OverlayShowReq {
                    kind: OverlayKind::Notice {
                        text: format!("正在润色（{scene_hint}）…"),
                        sub: None,
                        tone: NoticeTone::Info,
                        auto_hide_ms: 12_000,
                    },
                    anchor,
                    accent,
                    light,
                    material: material.clone(),
                });

                let started = Instant::now();
                let cfg = this.build_llm_config(&prefs_now);
                let (vocab_entries, vocab_terms) = this.collect_vocab_terms(&core_c);
                let pack_ref = matched_pack
                    .as_ref()
                    .map(|p| (p.name.as_str(), p.prompt.as_str()));
                match llm::polish_dictation_with_pack(
                    &cfg,
                    &selected,
                    &prefs_now.voice_ai_style,
                    app_exe.as_deref(),
                    &vocab_terms,
                    pack_ref,
                ) {
                    Ok(polished) if !polished.trim().is_empty() => {
                        let fixed = llm::apply_vocab_replacements(polished.trim(), &vocab_entries);
                        let duration_ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
                        let _ = this.history.record(
                            "polish",
                            selected,
                            fixed.clone(),
                            app_name,
                            format!("快捷键润色 · {}", prefs_now.voice_ai_model.trim()),
                            duration_ms,
                        );
                        let now_fg = unsafe { GetForegroundWindow() as isize };
                        if now_fg == fg_hwnd {
                            overlay::hide();
                            let _ = commit_voice_text(&core_c, None, fg_hwnd, fixed, None);
                            overlay::show(OverlayShowReq {
                                kind: OverlayKind::Notice {
                                    text: "已原地润色替换".into(),
                                    sub: Some("Ctrl + Z 可撤回，原稿已留存于历史".into()),
                                    tone: NoticeTone::Success,
                                    auto_hide_ms: 1600,
                                },
                                anchor,
                                accent,
                                light,
                                material,
                            });
                        } else {
                            unsafe {
                                let _ = crate::write_clipboard_text_raw(&fixed);
                            }
                            overlay::show(OverlayShowReq {
                                kind: OverlayKind::Notice {
                                    text: "润色完成，已复制到剪贴板".into(),
                                    sub: Some("检测到前台窗口已切换，未直接覆盖".into()),
                                    tone: NoticeTone::Success,
                                    auto_hide_ms: 2200,
                                },
                                anchor,
                                accent,
                                light,
                                material,
                            });
                        }
                    }
                    Ok(_) => {
                        overlay::show(OverlayShowReq {
                            kind: OverlayKind::Notice {
                                text: "AI 未返回润色结果".into(),
                                sub: None,
                                tone: NoticeTone::Warn,
                                auto_hide_ms: 2000,
                            },
                            anchor,
                            accent,
                            light,
                            material,
                        });
                    }
                    Err(e) => {
                        overlay::show(OverlayShowReq {
                            kind: OverlayKind::Notice {
                                text: "一键润色失败".into(),
                                sub: Some(e),
                                tone: NoticeTone::Error,
                                auto_hide_ms: 2800,
                            },
                            anchor,
                            accent,
                            light,
                            material,
                        });
                    }
                }
            });
    }

    /// 全局热键 `Alt + Q`：静音选区文字 AI 快捷指令条（无需开启语音，绝不触发右 Alt 录音）。
    pub fn on_ai_action_hotkey(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let (_, anchor, suppressed) = inspect_foreground_tsf(core, fg_hwnd);
        if suppressed {
            return;
        }
        if !self.has_usable_llm(&prefs) {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "选区文字 AI 需先配置文字 AI 接口".into(),
                    sub: Some("请在「设置 → AI → 文字 AI」配置 API 或本地 Ollama".into()),
                    tone: NoticeTone::Warn,
                    auto_hide_ms: 3000,
                },
                anchor,
                accent,
                light,
                material,
            });
            return;
        }

        let this = Arc::clone(self);
        let core_c = Arc::clone(core);
        let _ = thread::Builder::new()
            .name("tj-ai-action-open".into())
            .spawn(move || {
                thread::sleep(Duration::from_millis(55));
                let Some(selected) = capture_selected_text_safely() else {
                    overlay::show(OverlayShowReq {
                        kind: OverlayKind::Notice {
                            text: "请先选中要处理的文字".into(),
                            sub: Some("选中任意文字后按 Alt + Q 即可一键润色、精简或翻译".into()),
                            tone: NoticeTone::Info,
                            auto_hide_ms: 1800,
                        },
                        anchor,
                        accent,
                        light,
                        material,
                    });
                    return;
                };
                let mut actions = vec![
                    AiActionItem { key: "polish".into(), label: "润色".into(), custom_prompt: None },
                    AiActionItem { key: "concise".into(), label: "精简".into(), custom_prompt: None },
                    AiActionItem { key: "reply".into(), label: "帮回复".into(), custom_prompt: None },
                    AiActionItem { key: "translate".into(), label: "英↔中".into(), custom_prompt: None },
                    AiActionItem { key: "bullets".into(), label: "分条".into(), custom_prompt: None },
                    AiActionItem { key: "voice_cmd".into(), label: "语音指令".into(), custom_prompt: None },
                ];
                for pack in this.styles.list().into_iter().take(2) {
                    actions.push(AiActionItem {
                        key: format!("pack:{}", pack.id),
                        label: pack.name,
                        custom_prompt: Some(pack.prompt),
                    });
                }
                let char_cnt = selected.chars().count();
                let st = AiActionCardState {
                    source_text: selected,
                    target_hwnd: fg_hwnd,
                    actions,
                    active_action: None,
                    result_text: format!("已选中 {char_cnt} 字，点击上方指令开始处理（Esc 关闭）"),
                    has_result: false,
                    loading: false,
                    copied: false,
                    anchor,
                };
                if let Ok(mut g) = this.ai_action_state.lock() {
                    *g = Some(st);
                }
                this.render_ai_action_card(&core_c);
            });
    }

    fn render_ai_action_card(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let snap = self.ai_action_state.lock().ok().and_then(|g| g.clone());
        let Some(st) = snap else { return };

        let labels: Vec<String> = st.actions.iter().map(|a| a.label.clone()).collect();

        let this_act = Arc::clone(self);
        let core_act = Arc::clone(core);
        let on_action: Arc<dyn Fn(usize) + Send + Sync> = Arc::new(move |idx| {
            let req = {
                let Ok(mut g) = this_act.ai_action_state.lock() else {
                    return;
                };
                let Some(s) = g.as_mut() else { return };
                let Some(act) = s.actions.get(idx).cloned() else {
                    return;
                };
                if act.key == "voice_cmd" {
                    let selected = s.source_text.clone();
                    drop(g);
                    if let Ok(mut st_clear) = this_act.ai_action_state.lock() {
                        *st_clear = None;
                    }
                    hook::set_overlay_escape_active(false);
                    overlay::hide();
                    this_act.start_recording_with_mode(
                        &core_act,
                        VoiceSessionMode::Rewrite { selected },
                        true,
                        false,
                    );
                    return;
                }
                s.active_action = Some(idx);
                s.loading = true;
                s.copied = false;
                (s.source_text.clone(), act)
            };
            this_act.render_ai_action_card(&core_act);

            let t2 = Arc::clone(&this_act);
            let c2 = Arc::clone(&core_act);
            let _ = thread::Builder::new()
                .name("tj-ai-action-run".into())
                .spawn(move || {
                    let prefs = c2.snapshot_prefs();
                    let cfg = t2.build_llm_config(&prefs);
                    let (_, vocab_terms) = t2.collect_vocab_terms(&c2);
                    let res = llm::run_text_ai_action(
                        &cfg,
                        &req.0,
                        &req.1.key,
                        req.1.custom_prompt.as_deref(),
                        &vocab_terms,
                    );
                    if let Ok(mut g) = t2.ai_action_state.lock() {
                        if let Some(s) = g.as_mut() {
                            s.loading = false;
                            match res {
                                Ok(out) if !out.trim().is_empty() => {
                                    s.result_text = out.trim().to_string();
                                    s.has_result = true;
                                }
                                Ok(_) => {
                                    s.result_text = "AI 未返回内容，请重试".into();
                                    s.has_result = false;
                                }
                                Err(e) => {
                                    s.result_text = format!("处理失败：{e}");
                                    s.has_result = false;
                                }
                            }
                        }
                    }
                    t2.render_ai_action_card(&c2);
                });
        });

        let this_copy = Arc::clone(self);
        let core_copy = Arc::clone(core);
        let on_copy: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let txt = {
                let Ok(mut g) = this_copy.ai_action_state.lock() else {
                    return;
                };
                if let Some(s) = g.as_mut() {
                    if s.has_result && !s.result_text.is_empty() {
                        s.copied = true;
                        Some(s.result_text.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(t) = txt {
                unsafe {
                    let _ = crate::write_clipboard_text_raw(&t);
                }
                this_copy.render_ai_action_card(&core_copy);
            }
        });

        let this_rep = Arc::clone(self);
        let core_rep = Arc::clone(core);
        let on_replace: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let payload = this_rep
                .ai_action_state
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|s| (s.has_result, s.result_text.clone(), s.target_hwnd)));
            if let Some((true, txt, hwnd)) = payload {
                if !txt.is_empty() {
                    let _ = commit_voice_text(&core_rep, None, hwnd, txt, None);
                }
            }
        });

        overlay::show(OverlayShowReq {
            kind: OverlayKind::AiActionCard {
                actions: labels,
                active_action: st.active_action,
                text: st.result_text,
                has_result: st.has_result,
                loading: st.loading,
                copied: st.copied,
                on_action,
                on_replace,
                on_copy,
            },
            anchor: st.anchor,
            accent,
            light,
            material,
        });
    }

    pub fn list_microphones(&self) -> Vec<capture::AudioInputDevice> {
        capture::list_input_devices()
    }

    pub fn start_mic_test(&self, device_id: Option<String>) {
        self.stop_mic_test();
        if let Ok(mut g) = self.mic_test.lock() {
            *g = Some(capture::MicTestMonitor::start(device_id));
        }
    }

    pub fn stop_mic_test(&self) {
        let prev = self.mic_test.lock().ok().and_then(|mut g| g.take());
        if let Some(m) = prev {
            m.stop();
        }
    }

    pub fn poll_mic_test(&self) -> (bool, u32, [u32; 5]) {
        if let Ok(g) = self.mic_test.lock() {
            if let Some(ref m) = *g {
                let (lvl, bands) = m.snapshot();
                return (true, lvl, bands);
            }
        }
        (false, 0, [0; 5])
    }

    fn ai_in_cooldown(&self) -> bool {
        self.ai_cooldown_until
            .lock()
            .ok()
            .and_then(|g| *g)
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
    }

    fn mark_ai_failed(&self) {
        if let Ok(mut g) = self.ai_cooldown_until.lock() {
            *g = Some(Instant::now() + Duration::from_secs(180));
        }
    }

    pub fn reset_ai_cooldown(&self) {
        if let Ok(mut g) = self.ai_cooldown_until.lock() {
            *g = None;
        }
    }

    fn should_emit_unconfigured_ai_hint(&self) -> bool {
        let now = Instant::now();
        if let Ok(mut g) = self.ai_unconfigured_hint_until.lock() {
            if g.map(|until| now < until).unwrap_or(false) {
                return false;
            }
            *g = Some(now + Duration::from_secs(120));
            return true;
        }
        false
    }

    fn is_llm_configured(&self, prefs: &UserPrefs) -> bool {
        if prefs.voice_ai_base_url.trim().is_empty() || prefs.voice_ai_model.trim().is_empty() {
            return false;
        }
        let low = prefs.voice_ai_base_url.trim().to_ascii_lowercase();
        let is_local = low.starts_with("http://127.0.0.1")
            || low.starts_with("http://localhost")
            || low.starts_with("http://[::1]");
        is_local || cloud::has_saved_api_key(&self.llm_key_path)
    }

    fn has_usable_llm(&self, prefs: &UserPrefs) -> bool {
        !self.ai_in_cooldown() && self.is_llm_configured(prefs)
    }

    fn build_llm_config(&self, prefs: &UserPrefs) -> LlmConfig {
        LlmConfig {
            base_url: prefs.voice_ai_base_url.clone(),
            api_key: cloud::load_encrypted_api_key(&self.llm_key_path),
            model: prefs.voice_ai_model.clone(),
            custom_prompt: prefs.voice_ai_custom_prompt.clone(),
        }
    }

    /// 融合用户「语音术语词典」与桐家 `userdb` 高频个人词条，供 AI 润色/翻译保护专有名词。
    fn collect_vocab_terms(&self, core: &ServiceCore) -> (Vec<llm::VocabEntry>, Vec<String>) {
        let entries = llm::parse_vocab_lines(&self.read_vocab_raw());
        let mut terms: Vec<String> = entries.iter().map(|e| e.term.clone()).collect();
        if let Ok(udb) = core.userdb.read() {
            for w in udb.list_user_words("", 40) {
                if w.word.chars().count() >= 2 && !terms.contains(&w.word) {
                    terms.push(w.word);
                }
            }
        }
        (entries, terms)
    }

    pub fn status(&self, prefs: &UserPrefs) -> VoiceStatusDto {
        let installed_models = self.installed_local_tiers();
        let active = self.resolve_active_local_dir(&prefs.voice_local_model);
        let installed = active.is_some();
        let (active_local_model, x_dir) = active
            .unwrap_or_else(|| (prefs.voice_local_model.clone(), self.x_asr_dir()));
        // 只统计当前激活本地规格的 ONNX 文件大小，不启动识别器。
        let bytes: u64 = if !installed {
            0
        } else if active_local_model == "large" {
            qwen3_asr_total_bytes(&x_dir)
        } else {
            use tj_asr::x_asr::{DECODER_FILE, ENCODER_FILE, JOINER_FILE};
            [ENCODER_FILE, DECODER_FILE, JOINER_FILE]
                .iter()
                .filter_map(|file| std::fs::metadata(x_dir.join(file)).ok())
                .map(|meta| meta.len())
                .sum()
        };
        let size_mb = (bytes as f64 * 10.0 / (1024.0 * 1024.0)).round() / 10.0;
        let vocab_count = llm::parse_vocab_lines(&self.read_vocab_raw()).len();
        let history_count = self.history.count();
        VoiceStatusDto {
            model_installed: installed,
            model_dir: x_dir.display().to_string(),
            model_size_mb: size_mb,
            installed_models,
            active_local_model,
            has_cloud_api_key: cloud::has_saved_api_key(&self.api_key_path),
            has_llm_api_key: cloud::has_saved_api_key(&self.llm_key_path),
            conflict_with_deferred: is_right_alt_conflict(prefs),
            other_ime_supported: true,
            history_count,
            vocab_count,
        }
    }

    /// 将当前偏好同步给全局低级键盘钩子。
    pub fn sync_hook_from_prefs(&self, prefs: &UserPrefs) {
        hook::set_voice_enabled(prefs.voice_enabled);
        hook::set_deferred_conflict(is_right_alt_conflict(prefs));
    }

    /// 同步常驻悬浮语音条（常驻底部 / 晃鼠呼出 / 关闭）的开关、品牌色与单击/长按手势回调。
    pub fn sync_floating_bar(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, _) = resolve_theme_flags(&prefs);
        let mode = resolve_dock_mode(&prefs);

        let this_start = Arc::clone(self);
        let core_start = Arc::clone(core);
        let on_start: Arc<dyn Fn(bool) + Send + Sync> = Arc::new(move |is_hold| {
            this_start.on_bar_start(&core_start, is_hold);
        });

        let this_stop = Arc::clone(self);
        let core_stop = Arc::clone(core);
        let on_stop: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            this_stop.on_bar_stop(&core_stop);
        });

        overlay::configure_dock(overlay::DockConfig {
            mode,
            accent,
            light,
            on_start: Some(on_start),
            on_stop: Some(on_stop),
        });
    }

    /// 偏好变更后轻量同步悬浮条模式与品牌主题色（保留已绑定回调）。
    pub fn sync_floating_bar_prefs(&self, prefs: &UserPrefs) {
        let (accent, light, _) = resolve_theme_flags(prefs);
        overlay::update_dock_state(resolve_dock_mode(prefs), accent, light);
    }

    /// 悬浮语音条直接单击（is_hold=false，锁定持续录音）或长按（is_hold=true，松手结束）启动录音。
    pub fn on_bar_start(self: &Arc<Self>, core: &Arc<ServiceCore>, is_hold: bool) {
        let prefs = core.snapshot_prefs();
        if !prefs.voice_enabled {
            return;
        }
        let before = self.generation.load(Ordering::Acquire);
        self.start_recording_with_mode(core, VoiceSessionMode::Dictate, !is_hold, false);
        let generation = self.generation.load(Ordering::Acquire);
        if generation == before {
            return;
        }
        self.spawn_selection_rewrite_probe(core, &prefs, generation);
    }

    /// 悬浮语音条再点一下 / 长按松开：立即结束录音并进入识别上屏。
    pub fn on_bar_stop(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        self.on_key_up(core, true);
    }

    /// 悬浮工具栏 / 托盘菜单点击语音入口：录音中则结束上屏，未开启则跳转语音设置，否则启动免提口述。
    pub fn toggle_dictation(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        if hook::is_recording_flag() {
            self.on_bar_stop(core);
            return;
        }
        let prefs = core.snapshot_prefs();
        if !prefs.voice_enabled {
            crate::settings_ui::open_settings_window_tab(Arc::clone(core), Some("voice"));
            return;
        }
        self.on_bar_start(core, false);
    }

    fn show_listening_overlay(
        self: &Arc<Self>,
        core: &Arc<ServiceCore>,
        meter: Arc<capture::LiveMeter>,
        mode: &VoiceSessionMode,
        hands_free: bool,
        anchor: OverlayAnchor,
        prefs: &UserPrefs,
    ) {
        let (accent, light, material) = resolve_theme_flags(prefs);
        let this_cancel = Arc::clone(self);
        let on_cancel: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            this_cancel.on_cancel();
        });
        let this_confirm = Arc::clone(self);
        let core_confirm = Arc::clone(core);
        let on_confirm: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            this_confirm.on_key_up(&core_confirm, true);
        });

        let (badge, on_badge): (Option<String>, Option<Arc<dyn Fn() + Send + Sync>>) = match mode {
            VoiceSessionMode::Translate { target_lang } => {
                let label = format!("语音翻译 · {} ▾", llm::target_lang_label(target_lang));
                let this_b = Arc::clone(self);
                let core_b = Arc::clone(core);
                let cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                    this_b.cycle_translate_target(&core_b);
                });
                (Some(label), Some(cb))
            }
            VoiceSessionMode::Rewrite { selected } => {
                let n = selected.chars().count();
                (Some(format!("选区改写 · 已选 {n} 字")), None)
            }
            VoiceSessionMode::Dictate => (None, None),
        };

        overlay::show(OverlayShowReq {
            kind: OverlayKind::Listening {
                meter,
                hold_mode: !hands_free,
                badge,
                on_badge,
                on_cancel,
                on_confirm,
            },
            anchor,
            accent,
            light,
            material,
        });
    }

    fn cycle_translate_target(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let next_state = {
            let mut guard = self.stage.lock().unwrap();
            match &mut *guard {
                VoiceStage::Recording {
                    session,
                    mode: VoiceSessionMode::Translate { target_lang },
                    hands_free,
                    anchor,
                    ..
                } => {
                    let pos = TRANSLATE_LANG_CYCLE
                        .iter()
                        .position(|&c| c == target_lang.as_str())
                        .unwrap_or(0);
                    let next = TRANSLATE_LANG_CYCLE[(pos + 1) % TRANSLATE_LANG_CYCLE.len()];
                    *target_lang = next.to_string();
                    Some((
                        session.meter(),
                        VoiceSessionMode::Translate {
                            target_lang: target_lang.clone(),
                        },
                        *hands_free,
                        *anchor,
                    ))
                }
                _ => None,
            }
        };
        if let Some((meter, mode, hf, anchor)) = next_state {
            self.show_listening_overlay(core, meter, &mode, hf, anchor, &prefs);
        }
    }

    fn start_recording_with_mode(
        self: &Arc<Self>,
        core: &Arc<ServiceCore>,
        mode: VoiceSessionMode,
        hands_free: bool,
        from_hotkey: bool,
    ) {
        let prefs = core.snapshot_prefs();
        if !prefs.voice_enabled {
            return;
        }
        if from_hotkey && is_right_alt_conflict(&prefs) {
            self.on_conflict(core);
            return;
        }

        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let (tsf_sid, caret_anchor, suppress_tsf) = inspect_foreground_tsf(core, fg_hwnd);
        if suppress_tsf {
            return;
        }
        let voice_focus = match tsf_sid {
            Some(id) => {
                let slots = core.sessions.lock().unwrap();
                let Some(slot) = slots.get(&id) else { return };
                Some(slot.voice_focus.clone())
            }
            None => None,
        };
        let other_ime = tsf_sid.is_none();
        if other_ime && !prefs.voice_other_ime_enabled {
            return;
        }

        let (accent, light, material) = resolve_theme_flags(&prefs);
        let active_local = self.resolve_active_local_dir(&prefs.voice_local_model);
        let local_ready = active_local.is_some();
        let local_multilingual = active_local
            .as_ref()
            .is_some_and(|(tier, _)| tier == "large");
        let cloud_ready = self.has_usable_cloud(&prefs);
        let route_check = select_voice_route(
            &prefs.voice_engine,
            0,
            &prefs.voice_language,
            local_ready,
            local_multilingual,
            cloud_ready,
            prefs.voice_cloud_fallback_local,
        );
        if route_check == VoiceRoute::Unavailable {
            let (text, sub) = match prefs.voice_engine.as_str() {
                "cloud" => (
                    "未配置云端语音 AI".into(),
                    Some("请在「设置 → AI → 语音 AI」填写 API Key，或切回本地离线".into()),
                ),
                "auto" => (
                    "尚未准备语音识别引擎".into(),
                    Some("请在「设置 → 语音输入」下载离线模型，或在「AI → 语音 AI」配置云端接口".into()),
                ),
                _ => (
                    "未安装本地语音模型".into(),
                    Some("请在「设置 → 语音输入」下载离线模型，或切换云端识别".into()),
                ),
            };
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text,
                    sub,
                    tone: NoticeTone::Warn,
                    auto_hide_ms: 3200,
                },
                anchor: caret_anchor,
                accent,
                light,
                material,
            });
            return;
        }

        let app_exe = crate::foreground_process_exe();
        let app_name = app_exe
            .as_deref()
            .map(crate::friendly_app_name)
            .unwrap_or_default();

        let mut guard = self.stage.lock().unwrap();
        if !matches!(*guard, VoiceStage::Idle) {
            return;
        }

        let generation = self.generation.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        let notify_hwnd = self.notify_hwnd;
        let auto_stop_cb = Arc::new(move || unsafe {
            if notify_hwnd != 0 {
                let _ = PostMessageW(notify_hwnd as HWND, hook::WM_APP_VOICE_AUTO_STOP, generation, 0);
            }
        });
        // 若正在设置页测麦，正式录音前自动释放测麦独占
        self.stop_mic_test();
        let mic_id = (!prefs.voice_mic_id.trim().is_empty() && prefs.voice_mic_id != "default")
            .then(|| prefs.voice_mic_id.clone());
        let duck_guard = Some(ducking::AudioDuckGuard::engage());
        let session = CaptureSession::start_with_device(mic_id, auto_stop_cb);
        session.set_hands_free(hands_free);
        let meter = session.meter();
        let live_buf = session.live_buffer();
        let preview_stop = Arc::new(AtomicBool::new(false));
        let mode_clone = mode.clone();

        *guard = VoiceStage::Recording {
            session,
            duck_guard,
            preview_stop: Arc::clone(&preview_stop),
            started_at: Instant::now(),
            target_hwnd: fg_hwnd,
            tsf_session_id: tsf_sid,
            voice_focus,
            other_ime,
            anchor: caret_anchor,
            mode,
            hands_free,
            app_exe,
            app_name,
        };
        drop(guard);
        hook::set_recording_flag(true);
        self.prepare_recording_async(&prefs);

        let preview_strategy = if prefs.voice_live_preview {
            let active_tier = self
                .resolve_active_local_dir(&prefs.voice_local_model)
                .map(|(t, _)| t);
            let x_present = Self::tier_files_present("standard", &self.x_asr_dir_for_tier("standard"));
            choose_preview_strategy(&prefs.voice_engine, active_tier.as_deref(), x_present)
        } else {
            PreviewStrategy::Disabled
        };

        if preview_strategy != PreviewStrategy::Disabled {
            let this_prev = Arc::clone(self);
            let stop_prev = Arc::clone(&preview_stop);
            let prefs_prev = prefs.clone();
            let traditional = prefs.traditional_mode;
            let _ = thread::Builder::new()
                .name("tj-voice-preview".into())
                .spawn(move || {
                    for _ in 0..9 {
                        if stop_prev.load(Ordering::Acquire) {
                            return;
                        }
                        thread::sleep(Duration::from_millis(40));
                    }
                    let mut last_raw_len: usize = 0;
                    let mut last_text = String::new();
                    while !stop_prev.load(Ordering::Acquire) {
                        let maybe_pcm = capture::snapshot_live_pcm_16k(&live_buf, 14, last_raw_len);
                        if let Some((raw_len, pcm_16k)) = maybe_pcm {
                            last_raw_len = raw_len;
                            let enh_prev = enhance::enhance_speech_16k(&pcm_16k);
                            if enh_prev.likely_noise_only {
                                continue;
                            }
                            if let Some(preview_pcm) =
                                this_prev.filter_speech_with_vad(&enh_prev.pcm)
                            {
                                if stop_prev.load(Ordering::Acquire) {
                                    return;
                                }
                                let padded = enhance::pad_speech_edges_16k(&preview_pcm, 80);
                                let transcribe_res = match preview_strategy {
                                    PreviewStrategy::ReuseMain => this_prev
                                        .ready_recognizer()
                                        .and_then(|model| {
                                            model
                                                .transcribe(
                                                    &padded,
                                                    prefs_prev.voice_punctuate,
                                                    &prefs_prev.voice_language,
                                                    &[],
                                                )
                                                .ok()
                                        }),
                                    PreviewStrategy::DedicatedXAsr => this_prev
                                        .ready_preview_x_asr()
                                        .and_then(|model| {
                                            model
                                                .transcribe(&padded, prefs_prev.voice_punctuate)
                                                .ok()
                                        }),
                                    PreviewStrategy::Disabled => None,
                                };
                                if let Some(raw_text) = transcribe_res {
                                    if stop_prev.load(Ordering::Acquire) {
                                        return;
                                    }
                                    let cleaned = raw_text.trim().to_string();
                                    if !cleaned.is_empty()
                                        && !enhance::is_likely_hallucination(
                                            &cleaned,
                                            enh_prev.snr_ratio < 2.0,
                                        )
                                    {
                                        let shown = if traditional {
                                            tj_filter::s2t::global().convert(&cleaned)
                                        } else {
                                            cleaned
                                        };
                                        if shown != last_text {
                                            last_text = shown.clone();
                                            overlay::update_preview_text(shown);
                                        }
                                    }
                                }
                            }
                        }
                        for _ in 0..9 {
                            if stop_prev.load(Ordering::Acquire) {
                                return;
                            }
                            thread::sleep(Duration::from_millis(40));
                        }
                    }
                });
        }

        self.show_listening_overlay(core, meter, &mode_clone, hands_free, caret_anchor, &prefs);
    }

    /// 收到右 Alt 按下事件：开始录音；若已配置 AI 且开启选区改写，后台极速探测是否有选中文字。
    pub fn on_auto_stop(self: &Arc<Self>, core: &Arc<ServiceCore>, generation: usize) {
        if self.generation.load(Ordering::Acquire) == generation {
            self.on_key_up(core, true);
        }
    }

    fn spawn_selection_rewrite_probe(
        self: &Arc<Self>,
        core: &Arc<ServiceCore>,
        prefs: &UserPrefs,
        generation: usize,
    ) {
        // 只要用户开启「选区语音改写」就独立探测选区（不再强绑「口述润色」开关）；未开启时零开销不发 Ctrl+C。
        if prefs.voice_selection_rewrite {
            let this = Arc::clone(self);
            let core_c = Arc::clone(core);
            let _ = thread::Builder::new()
                .name("tj-voice-sel-probe".into())
                .spawn(move || {
                    if let Some(selected) = capture_selected_text_safely() {
                        let prefs_now = core_c.snapshot_prefs();
                        let llm_configured = this.is_llm_configured(&prefs_now);
                        let llm_ready = !this.ai_in_cooldown() && llm_configured;
                        if !llm_ready {
                            // 未配置文字 AI（例如纯本地离线语音）时拦截改写并明确提示，避免口述指令覆写选中原文。
                            let cancelled_anchor = {
                                let mut guard = this.stage.lock().unwrap();
                                match std::mem::replace(&mut *guard, VoiceStage::Idle) {
                                    VoiceStage::Recording {
                                        session,
                                        duck_guard,
                                        preview_stop,
                                        anchor,
                                        mode,
                                        ..
                                    } if this.generation.load(Ordering::Acquire) == generation
                                        && matches!(mode, VoiceSessionMode::Dictate) =>
                                    {
                                        preview_stop.store(true, Ordering::SeqCst);
                                        this.generation.fetch_add(1, Ordering::AcqRel);
                                        session.request_stop();
                                        drop(session);
                                        hook::set_recording_flag(false);
                                        drop(duck_guard);
                                        Some(anchor)
                                    }
                                    other => {
                                        *guard = other;
                                        None
                                    }
                                }
                            };
                            if let Some(anchor) = cancelled_anchor {
                                let (accent, light, material) = resolve_theme_flags(&prefs_now);
                                let (text, sub) = if !llm_configured {
                                    (
                                        "选区改写需先配置文字 AI".into(),
                                        Some("本地语音仅支持转写，请在「设置 → AI → 文字 AI」配置 API 或本地 Ollama".into()),
                                    )
                                } else {
                                    (
                                        "文字 AI 暂不可用，已取消选区改写".into(),
                                        Some("已保留选中原文，请稍后重试或在「设置 → AI → 文字 AI」测试连接".into()),
                                    )
                                };
                                overlay::show(OverlayShowReq {
                                    kind: OverlayKind::Notice {
                                        text,
                                        sub,
                                        tone: NoticeTone::Warn,
                                        auto_hide_ms: 3400,
                                    },
                                    anchor,
                                    accent,
                                    light,
                                    material,
                                });
                            }
                            return;
                        }
                        let updated = {
                            let mut guard = this.stage.lock().unwrap();
                            match &mut *guard {
                                VoiceStage::Recording {
                                    session,
                                    mode,
                                    hands_free,
                                    anchor,
                                    ..
                                } if this.generation.load(Ordering::Acquire) == generation
                                    && matches!(*mode, VoiceSessionMode::Dictate) =>
                                {
                                    *mode = VoiceSessionMode::Rewrite { selected };
                                    Some((session.meter(), mode.clone(), *hands_free, *anchor))
                                }
                                _ => None,
                            }
                        };
                        if let Some((meter, mode, hf, anchor)) = updated {
                            this.show_listening_overlay(
                                &core_c,
                                meter_clone(&meter),
                                &mode,
                                hf,
                                anchor,
                                &prefs_now,
                            );
                        }
                    }
                });
        }
    }

    pub fn on_key_down(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        if !prefs.voice_enabled {
            return;
        }
        // 以 UI 线程收到的按键顺序为准，避免快速双击时钩子线程尚未看到录音标志。
        if matches!(*self.stage.lock().unwrap(), VoiceStage::Recording { hands_free: true, .. }) {
            self.on_key_up(core, true);
            return;
        }
        let before = self.generation.load(Ordering::Acquire);
        self.start_recording_with_mode(core, VoiceSessionMode::Dictate, false, true);
        let generation = self.generation.load(Ordering::Acquire);
        if generation == before {
            return;
        }

        self.spawn_selection_rewrite_probe(core, &prefs, generation);
    }

    /// 收到 `右 Alt + 空格`：进入/切换「语音翻译」免按住模式。
    pub fn on_translate_combo(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        if !prefs.voice_enabled {
            return;
        }
        if !prefs.voice_other_ime_enabled && matches!(*self.stage.lock().unwrap(), VoiceStage::Idle) {
            return;
        }
        if !self.has_usable_llm(&prefs) {
            self.on_cancel();
            let (accent, light, material) = resolve_theme_flags(&prefs);
            let fg_hwnd = unsafe { GetForegroundWindow() as isize };
            let (_, anchor, _) = inspect_foreground_tsf(core, fg_hwnd);
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "语音翻译需先配置文字 AI".into(),
                    sub: Some("本地语音仅支持转写，请在「设置 → AI → 文字 AI」配置 API 或本地 Ollama".into()),
                    tone: NoticeTone::Warn,
                    auto_hide_ms: 3000,
                },
                anchor,
                accent,
                light,
                material,
            });
            return;
        }

        // 若刚因右 Alt 按下已开启录音，原地切换为语音翻译 + 免按住，零丢字
        let switched = {
            let mut guard = self.stage.lock().unwrap();
            match &mut *guard {
                VoiceStage::Recording {
                    session,
                    mode,
                    hands_free,
                    anchor,
                    ..
                } => {
                    *hands_free = true;
                    session.set_hands_free(true);
                    *mode = VoiceSessionMode::Translate {
                        target_lang: prefs.voice_translate_target.clone(),
                    };
                    Some((session.meter(), mode.clone(), *anchor))
                }
                _ => None,
            }
        };
        if let Some((meter, mode, anchor)) = switched {
            self.show_listening_overlay(core, meter, &mode, true, anchor, &prefs);
        } else {
            self.start_recording_with_mode(
                core,
                VoiceSessionMode::Translate {
                    target_lang: prefs.voice_translate_target.clone(),
                },
                true,
                true,
            );
        }
    }

    /// 收到 `右 Alt + 回车`：划词翻译（无损读选区 → 弹出不抢焦点的白瓷译文卡片）。
    pub fn on_lookup_combo(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        if !prefs.voice_enabled || !prefs.voice_lookup_enabled {
            return;
        }
        // 取消刚因按下右 Alt 开启的录音
        self.cancel_recording_silently();

        let (accent, light, material) = resolve_theme_flags(&prefs);
        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let (sid, anchor, suppressed) = inspect_foreground_tsf(core, fg_hwnd);
        if suppressed || (sid.is_none() && !prefs.voice_other_ime_enabled) {
            return;
        }

        if !self.has_usable_llm(&prefs) {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "划词翻译需先配置文字 AI".into(),
                    sub: Some("请在「设置 → AI → 文字 AI」配置 API 或本地 Ollama".into()),
                    tone: NoticeTone::Warn,
                    auto_hide_ms: 3000,
                },
                anchor,
                accent,
                light,
                material,
            });
            return;
        }

        let this = Arc::clone(self);
        let core_c = Arc::clone(core);
        let _ = thread::Builder::new()
            .name("tj-voice-lookup".into())
            .spawn(move || {
                // 等待用户松开回车/右Alt 避免干扰 Ctrl+C
                thread::sleep(Duration::from_millis(60));
                let Some(selected) = capture_selected_text_safely() else {
                    overlay::show(OverlayShowReq {
                        kind: OverlayKind::Notice {
                            text: "请先选中要翻译的文字".into(),
                            sub: None,
                            tone: NoticeTone::Info,
                            auto_hide_ms: 1300,
                        },
                        anchor,
                        accent,
                        light,
                        material,
                    });
                    return;
                };
                let app_name = crate::foreground_process_exe()
                    .as_deref()
                    .map(crate::friendly_app_name)
                    .unwrap_or_default();
                let preferred = prefs.voice_lookup_target.clone();
                let init_label = format!("译为{}", llm::target_lang_label(&preferred));
                let st = LookupCardState {
                    source_text: selected,
                    target_code: preferred,
                    lang_label: init_label,
                    translated: String::new(),
                    loading: true,
                    pinned: false,
                    copied: false,
                    anchor,
                };
                if let Ok(mut g) = this.lookup_state.lock() {
                    *g = Some(st);
                }
                this.render_lookup_card(&core_c);
                this.run_lookup_translation(&core_c, app_name);
            });
    }

    fn render_lookup_card(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let snap = self.lookup_state.lock().ok().and_then(|g| g.clone());
        let Some(st) = snap else { return };

        let this_copy = Arc::clone(self);
        let core_copy = Arc::clone(core);
        let on_copy: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let text_to_copy = {
                let Ok(mut g) = this_copy.lookup_state.lock() else {
                    return;
                };
                if let Some(s) = g.as_mut() {
                    if !s.translated.is_empty() {
                        s.copied = true;
                        Some(s.translated.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(txt) = text_to_copy {
                unsafe {
                    let _ = crate::write_clipboard_text_raw(&txt);
                }
                this_copy.render_lookup_card(&core_copy);
            }
        });

        let this_lang = Arc::clone(self);
        let core_lang = Arc::clone(core);
        let on_cycle_lang: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let changed = {
                let Ok(mut g) = this_lang.lookup_state.lock() else {
                    return;
                };
                if let Some(s) = g.as_mut() {
                    let pos = LOOKUP_LANG_CYCLE
                        .iter()
                        .position(|&c| c == s.target_code.as_str())
                        .unwrap_or(0);
                    let next = LOOKUP_LANG_CYCLE[(pos + 1) % LOOKUP_LANG_CYCLE.len()];
                    s.target_code = next.to_string();
                    s.lang_label = format!("译为{}", llm::target_lang_label(next));
                    s.loading = true;
                    s.copied = false;
                    true
                } else {
                    false
                }
            };
            if changed {
                this_lang.render_lookup_card(&core_lang);
                let t2 = Arc::clone(&this_lang);
                let c2 = Arc::clone(&core_lang);
                let _ = thread::Builder::new()
                    .name("tj-voice-lookup-re".into())
                    .spawn(move || {
                        t2.run_lookup_translation(&c2, String::new());
                    });
            }
        });

        let this_pin = Arc::clone(self);
        let core_pin = Arc::clone(core);
        let on_toggle_pin: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if let Ok(mut g) = this_pin.lookup_state.lock() {
                if let Some(s) = g.as_mut() {
                    s.pinned = !s.pinned;
                }
            }
            this_pin.render_lookup_card(&core_pin);
        });

        overlay::show(OverlayShowReq {
            kind: OverlayKind::TranslateCard {
                lang_label: st.lang_label,
                text: st.translated,
                loading: st.loading,
                pinned: st.pinned,
                copied: st.copied,
                on_copy,
                on_cycle_lang,
                on_toggle_pin,
            },
            anchor: st.anchor,
            accent,
            light,
            material,
        });
    }

    fn run_lookup_translation(self: &Arc<Self>, core: &Arc<ServiceCore>, app_name: String) {
        let prefs = core.snapshot_prefs();
        let cfg = self.build_llm_config(&prefs);
        let req = self
            .lookup_state
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| (s.source_text.clone(), s.target_code.clone())));
        let Some((src, target)) = req else { return };
        let t0 = Instant::now();
        match llm::lookup_translate(&cfg, &src, &target) {
            Ok((translated, actual_lang)) => {
                let ms = t0.elapsed().as_millis().min(u32::MAX as u128) as u32;
                if let Ok(mut g) = self.lookup_state.lock() {
                    if let Some(s) = g.as_mut() {
                        s.lang_label = format!("译为{actual_lang}");
                        s.translated = translated.clone();
                        s.loading = false;
                        s.copied = false;
                    }
                }
                self.history.record(
                    "lookup",
                    src,
                    translated,
                    app_name,
                    prefs.voice_ai_model.clone(),
                    ms,
                );
                self.render_lookup_card(core);
            }
            Err(err) => {
                if let Ok(mut g) = self.lookup_state.lock() {
                    if let Some(s) = g.as_mut() {
                        s.translated = err;
                        s.loading = false;
                    }
                }
                self.render_lookup_card(core);
            }
        }
    }

    /// 收到 `右 Alt + V`：一键重贴最近一条语音结果（防止光标丢失白说一遍）。
    pub fn on_repaste_combo(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        if !prefs.voice_enabled {
            return;
        }
        self.cancel_recording_silently();

        let (accent, light, material) = resolve_theme_flags(&prefs);
        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let (tsf_sid, anchor, suppressed) = inspect_foreground_tsf(core, fg_hwnd);
        if suppressed || (tsf_sid.is_none() && !prefs.voice_other_ime_enabled) {
            return;
        }

        let Some(item) = self.history.latest_result() else {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "暂无可重贴的语音记录".into(),
                    sub: None,
                    tone: NoticeTone::Info,
                    auto_hide_ms: 1100,
                },
                anchor,
                accent,
                light,
                material,
            });
            return;
        };
        commit_voice_text(core, tsf_sid, fg_hwnd, item.final_text, None);
        overlay::show(OverlayShowReq {
            kind: OverlayKind::Notice {
                text: "已重贴上次语音结果".into(),
                sub: None,
                tone: NoticeTone::Success,
                auto_hide_ms: 1100,
            },
            anchor,
            accent,
            light,
            material,
        });
    }

    fn cancel_recording_silently(&self) {
        let mut guard = self.stage.lock().unwrap();
        if let VoiceStage::Recording {
            session,
            preview_stop,
            ..
        } = std::mem::replace(&mut *guard, VoiceStage::Idle)
        {
            preview_stop.store(true, Ordering::SeqCst);
            session.request_stop();
            drop(session);
            hook::set_recording_flag(false);
        }
    }

    /// 收到右 Alt 松开、二次点按或 60 秒自动停止：按触发模式决定锁定长口述还是结束上屏。
    pub fn on_key_up(self: &Arc<Self>, core: &Arc<ServiceCore>, is_auto_stop: bool) {
        let prefs = core.snapshot_prefs();
        let trigger_mode = prefs.voice_trigger_mode.as_str();

        // 智能模式 / 点按模式：短按松开时不结束，自动锁定为免按住长口述
        if !is_auto_stop {
            let locked_info = {
                let mut guard = self.stage.lock().unwrap();
                match &mut *guard {
                    VoiceStage::Recording {
                        session,
                        started_at,
                        mode,
                        hands_free,
                        anchor,
                        ..
                    } => {
                        let held = started_at.elapsed().as_millis();
                        let should_lock = !*hands_free
                            && (trigger_mode == "toggle"
                                || (trigger_mode == "smart" && held < SMART_TAP_LOCK_MS));
                        if should_lock {
                            *hands_free = true;
                            session.set_hands_free(true);
                            Some((session.meter(), mode.clone(), *anchor))
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            };
            if let Some((meter, mode, anchor)) = locked_info {
                self.show_listening_overlay(core, meter, &mode, true, anchor, &prefs);
                return;
            }
        }

        let taken = {
            let mut guard = self.stage.lock().unwrap();
            match std::mem::replace(&mut *guard, VoiceStage::Idle) {
                VoiceStage::Recording {
                    session,
                    duck_guard,
                    preview_stop,
                    started_at,
                    target_hwnd,
                    tsf_session_id,
                    voice_focus,
                    other_ime,
                    anchor,
                    mode,
                    hands_free,
                    app_exe,
                    app_name,
                } => {
                    preview_stop.store(true, Ordering::SeqCst);
                    let held = started_at.elapsed().as_millis();
                    if !is_auto_stop && !hands_free && held < MIN_HOLD_MS {
                        session.request_stop();
                        drop(session);
                        drop(duck_guard);
                        hook::set_recording_flag(false);
                        overlay::hide();
                        return;
                    }
                    // 若是自动停止则立即结束，手动松手则由后台短延录 160ms 防吞尾字；状态已归位 Idle 不阻挡下次按键
                    if is_auto_stop {
                        session.request_stop();
                    }
                    Some((
                        session,
                        duck_guard,
                        target_hwnd,
                        tsf_session_id,
                        voice_focus,
                        other_ime,
                        anchor,
                        mode,
                        app_exe,
                        app_name,
                        held.min(u32::MAX as u128) as u32,
                    ))
                }
                other => {
                    *guard = other;
                    None
                }
            }
        };

        let Some((
            session,
            duck_guard,
            target_hwnd,
            tsf_session_id,
            voice_focus,
            _other_ime,
            anchor,
            mode,
            app_exe,
            app_name,
            duration_ms,
        )) = taken
        else {
            return;
        };
        let recording = finish_capture(session, duck_guard, if is_auto_stop { 0 } else { 160 });
        hook::set_recording_flag(false);

        let (accent, light, material) = resolve_theme_flags(&prefs);
        let rec_badge = match &mode {
            VoiceSessionMode::Translate { target_lang } => {
                Some(format!("正在译为{}…", llm::target_lang_label(target_lang)))
            }
            VoiceSessionMode::Rewrite { .. } => Some("正在按指令改写选区…".into()),
            VoiceSessionMode::Dictate => {
                if prefs.voice_ai_polish && self.has_usable_llm(&prefs) {
                    Some("AI 整理中…".into())
                } else {
                    None
                }
            }
        };

        overlay::show(OverlayShowReq {
            kind: OverlayKind::Recognizing { badge: rec_badge },
            anchor,
            accent,
            light,
            material: material.clone(),
        });

        let this = Arc::clone(self);
        let core_c = Arc::clone(core);
        let generation = self.generation.load(Ordering::Acquire);
        let error_theme = material.clone();
        let queued = self.jobs.submit(move || {
                let pcm_res = recording.recv().unwrap_or_else(|_| Err("录音收尾失败".into()));
                let (vocab_entries, vocab_terms) = this.collect_vocab_terms(&core_c);
                let cloud_prompt = enhance::build_cloud_hotword_prompt(&vocab_terms);
                let mut low_snr = false;
                let mut cached_clip_id: Option<u64> = None;
                let asr_outcome = match pcm_res {
                    Err(e) => Err(e),
                    Ok(pcm) => {
                        if pcm.len() < 3200 {
                            Err("未听到清晰声音".into())
                        } else {
                            let enhanced = enhance::enhance_speech_16k(&pcm);
                            low_snr = enhanced.snr_ratio < 2.1;
                            if enhanced.likely_noise_only {
                                Err("未听到清晰声音".into())
                            } else if let Some(speech_pcm) =
                                this.filter_speech_with_vad(&enhanced.pcm)
                            {
                                let padded = enhance::pad_speech_edges_16k(&speech_pcm, 100);
                                cached_clip_id = Some(this.cache_recent_audio(
                                    padded.clone(),
                                    app_exe.clone(),
                                    app_name.clone(),
                                    prefs.voice_local_model.clone(),
                                ));
                                this.transcribe_with_prefs(
                                    &prefs,
                                    &padded,
                                    cloud_prompt.as_deref(),
                                    &vocab_terms,
                                )
                            } else {
                                Err("未听到清晰声音".into())
                            }
                        }
                    }
                };

                let final_outcome: Result<(String, String, String, Option<String>), String> =
                    match asr_outcome {
                        Err(e) => Err(e),
                        Ok((raw_asr, used_cloud, mut note)) => {
                            if enhance::is_likely_hallucination(&raw_asr, low_snr) {
                                Err("未听到清晰声音".into())
                            } else {
                                let vocab_applied =
                                    llm::apply_vocab_replacements(raw_asr.trim(), &vocab_entries);
                                let raw_clean = enhance::polish_local_fast(
                                    &vocab_applied,
                                    prefs.auto_space,
                                );
                                if raw_clean.is_empty() {
                                    Ok((String::new(), String::new(), String::new(), note))
                                } else {
                                let base_engine = if used_cloud {
                                    prefs.voice_cloud_model.clone()
                                } else if prefs.voice_local_model == "large"
                                    && qwen3_asr_files_present(&this.x_asr_dir_for_tier("large"))
                                {
                                    "Qwen3-ASR-0.6B".to_string()
                                } else {
                                    "X-ASR-zh-en".to_string()
                                };
                                let llm_ready = this.has_usable_llm(&prefs);
                                let llm_cfg = this.build_llm_config(&prefs);

                                match &mode {
                                    VoiceSessionMode::Translate { target_lang } => {
                                        match llm::translate_speech(
                                            &llm_cfg,
                                            &raw_clean,
                                            target_lang,
                                            &vocab_terms,
                                        ) {
                                            Ok(t) if !t.is_empty() => Ok((
                                                raw_clean,
                                                t,
                                                format!(
                                                    "{base_engine} + {}",
                                                    prefs.voice_ai_model.trim()
                                                ),
                                                note,
                                            )),
                                            Ok(_) => Ok((raw_clean.clone(), raw_clean, base_engine, note)),
                                            Err(e) => Err(format!("语音翻译失败：{e}")),
                                        }
                                    }
                                    VoiceSessionMode::Rewrite { selected } => {
                                        match llm::rewrite_selection(
                                            &llm_cfg,
                                            selected,
                                            &raw_clean,
                                            &vocab_terms,
                                        ) {
                                            Ok(rewritten) if !rewritten.is_empty() => Ok((
                                                format!("指令：{raw_clean}"),
                                                rewritten,
                                                format!(
                                                    "{base_engine} + {}",
                                                    prefs.voice_ai_model.trim()
                                                ),
                                                note,
                                            )),
                                            Ok(_) => Err("AI 未返回改写结果".into()),
                                            Err(e) => Err(format!("选区改写失败：{e}")),
                                        }
                                    }
                                    VoiceSessionMode::Dictate => {
                                        // 优先命中「语音快捷短语 / 常用语口令」：整句展开并跳过 AI 整理，防止邮箱/地址/模板被误改
                                        let snippet_hit = if prefs.voice_quick_phrases {
                                            let snippets = core_c.snapshot_snippets();
                                            let clip_now = crate::read_clipboard_text();
                                            phrases::match_and_expand(
                                                &raw_clean,
                                                &snippets,
                                                Some(&core_c.dict),
                                                clip_now.as_deref(),
                                            )
                                        } else {
                                            None
                                        };
                                        if let Some(expanded) = snippet_hit {
                                            Ok((raw_clean, expanded, format!("{base_engine} · 快捷短语"), note))
                                        } else if let Some(cmd) = llm::detect_voice_command(&raw_clean) {
                                            match cmd {
                                                llm::VoiceCommandIntent::Translate { target_code, body } => {
                                                    if llm_ready {
                                                        match llm::translate_speech(&llm_cfg, &body, target_code, &vocab_terms) {
                                                            Ok(t) if !t.trim().is_empty() => Ok((
                                                                raw_clean,
                                                                t.trim().to_string(),
                                                                format!("{base_engine} · 口令翻译"),
                                                                note,
                                                            )),
                                                            _ => Ok((raw_clean.clone(), raw_clean, base_engine, note)),
                                                        }
                                                    } else if let Some(off) = this.translate_offline_sync(&body, target_code) {
                                                        Ok((raw_clean, off, format!("{base_engine} · 离线口令翻译"), note))
                                                    } else {
                                                        Ok((raw_clean.clone(), raw_clean, base_engine, note))
                                                    }
                                                }
                                                llm::VoiceCommandIntent::Email { ref body }
                                                | llm::VoiceCommandIntent::Reply { ref body } => {
                                                    let key = if matches!(cmd, llm::VoiceCommandIntent::Email { .. }) {
                                                        "email"
                                                    } else {
                                                        "reply"
                                                    };
                                                    if llm_ready {
                                                        match llm::run_text_ai_action(&llm_cfg, body, key, None, &vocab_terms) {
                                                            Ok(out) if !out.trim().is_empty() => Ok((
                                                                raw_clean,
                                                                out.trim().to_string(),
                                                                format!("{base_engine} · 语音口令"),
                                                                note,
                                                            )),
                                                            _ => Ok((raw_clean.clone(), raw_clean, base_engine, note)),
                                                        }
                                                    } else {
                                                        Ok((raw_clean.clone(), raw_clean, base_engine, note))
                                                    }
                                                }
                                                llm::VoiceCommandIntent::Todos { body } => {
                                                    if llm_ready {
                                                        match llm::run_text_ai_action(&llm_cfg, &body, "todos", None, &vocab_terms) {
                                                            Ok(out) if !out.trim().is_empty() => Ok((
                                                                raw_clean,
                                                                out.trim().to_string(),
                                                                format!("{base_engine} · 待办口令"),
                                                                note,
                                                            )),
                                                            _ => Ok((raw_clean.clone(), raw_clean, base_engine, note)),
                                                        }
                                                    } else {
                                                        let items: Vec<String> = body
                                                            .split(|c| matches!(c, '、' | '，' | ',' | '；' | ';' | '\n'))
                                                            .map(str::trim)
                                                            .filter(|s| !s.is_empty())
                                                            .map(|s| format!("- [ ] {s}"))
                                                            .collect();
                                                        let out = if items.is_empty() {
                                                            raw_clean.clone()
                                                        } else {
                                                            items.join("\n")
                                                        };
                                                        Ok((raw_clean, out, format!("{base_engine} · 本地待办"), note))
                                                    }
                                                }
                                            }
                                        } else if prefs.voice_ai_polish && llm_ready {
                                            let matched_pack =
                                                this.styles.match_for_app(app_exe.as_deref());
                                            let pack_ref = matched_pack
                                                .as_ref()
                                                .map(|p| (p.name.as_str(), p.prompt.as_str()));
                                            match llm::polish_dictation_with_pack(
                                                &llm_cfg,
                                                &raw_clean,
                                                &prefs.voice_ai_style,
                                                app_exe.as_deref(),
                                                &vocab_terms,
                                                pack_ref,
                                            ) {
                                                Ok(polished) if !polished.is_empty() => {
                                                    let fixed = llm::apply_vocab_replacements(
                                                        &polished,
                                                        &vocab_entries,
                                                    );
                                                    Ok((
                                                        raw_clean,
                                                        fixed,
                                                        format!(
                                                            "{base_engine} + {}",
                                                            prefs.voice_ai_model.trim()
                                                        ),
                                                        note,
                                                    ))
                                                }
                                                Ok(_) => Ok((
                                                    raw_clean.clone(),
                                                    raw_clean,
                                                    base_engine,
                                                    note,
                                                )),
                                                Err(_) => {
                                                    this.mark_ai_failed();
                                                    note = Some("AI 整理暂不可用，已直接输出原转写".into());
                                                    Ok((
                                                        raw_clean.clone(),
                                                        raw_clean,
                                                        base_engine,
                                                        note,
                                                    ))
                                                }
                                            }
                                        } else {
                                            if prefs.voice_ai_polish
                                                && !this.is_llm_configured(&prefs)
                                                && note.is_none()
                                                && this.should_emit_unconfigured_ai_hint()
                                            {
                                                note = Some("未配置文字 AI，当前仅完成语音转写（设置 → AI → 文字 AI）".into());
                                            }
                                            Ok((raw_clean.clone(), raw_clean, base_engine, note))
                                        }
                                    }
                                }
                            }
                            }
                        }
                    };

                match final_outcome {
                    Ok((raw_text, out_text, engine_label, fallback_note)) => {
                        let cleaned = out_text.trim().to_string();
                        if cleaned.is_empty() {
                            let _stage = this.stage.lock().unwrap();
                            if this.generation.load(Ordering::Acquire) != generation { return; }
                            overlay::show(OverlayShowReq {
                                kind: OverlayKind::Notice {
                                    text: "未识别到语音内容".into(),
                                    sub: None,
                                    tone: NoticeTone::Info,
                                    auto_hide_ms: 1100,
                                },
                                anchor,
                                accent,
                                light,
                                material: material.clone(),
                            });
                            return;
                        }
                        let final_text = if prefs.traditional_mode
                            && !matches!(mode, VoiceSessionMode::Translate { .. })
                        {
                            tj_filter::s2t::global().convert(&cleaned)
                        } else {
                            cleaned
                        };
                        let mode_key = match mode {
                            VoiceSessionMode::Dictate => "dictate",
                            VoiceSessionMode::Translate { .. } => "translate",
                            VoiceSessionMode::Rewrite { .. } => "rewrite",
                        };
                        let rec = this.history.record(
                            mode_key,
                            raw_text,
                            final_text.clone(),
                            app_name.clone(),
                            engine_label.clone(),
                            duration_ms,
                        );
                        if let Some(cid) = cached_clip_id {
                            this.attach_history_to_clip(cid, rec.id, &engine_label);
                        }
                        core_c.typing_stats.record_voice_commit(
                            &final_text,
                            (!app_name.is_empty()).then_some(app_name.as_str()),
                        );
                        // 排队期间用户可能已切到另一个应用。此时保留记录，不抢回焦点。
                        let same_target = target_hwnd != 0 && unsafe { GetForegroundWindow() as isize } == target_hwnd
                            && match tsf_session_id {
                                Some(id) => matches!(inspect_foreground_tsf(&core_c, target_hwnd),
                                    (Some(current), _, false) if current == id),
                                None => prefs.voice_other_ime_enabled,
                            };
                        let same_target = same_target && commit_voice_text(
                            &core_c, tsf_session_id, target_hwnd, final_text, voice_focus.as_ref(),
                        );
                        let _stage = this.stage.lock().unwrap();
                        if this.generation.load(Ordering::Acquire) != generation { return; }
                        if !same_target {
                            overlay::show(OverlayShowReq {
                                kind: OverlayKind::Notice {
                                    text: "输入焦点已变化，口述已保存".into(),
                                    sub: Some("回到输入框后按右 Alt + V 重贴".into()),
                                    tone: NoticeTone::Info,
                                    auto_hide_ms: 3000,
                                },
                                anchor, accent, light, material: material.clone(),
                            });
                        } else if let Some(note) = fallback_note {
                            overlay::show(OverlayShowReq {
                                kind: OverlayKind::Notice {
                                    text: note,
                                    sub: None,
                                    tone: NoticeTone::Info,
                                    auto_hide_ms: 1800,
                                },
                                anchor,
                                accent,
                                light,
                                material: material.clone(),
                            });
                        } else {
                            overlay::hide();
                        }
                    }
                    Err(err_msg) => {
                        let _stage = this.stage.lock().unwrap();
                        if this.generation.load(Ordering::Acquire) != generation { return; }
                        let is_quiet = err_msg.contains("未听到");
                        let tone = if is_quiet {
                            NoticeTone::Info
                        } else {
                            NoticeTone::Error
                        };
                        let auto_hide_ms = if is_quiet { 1100 } else { 2400 };
                        overlay::show(OverlayShowReq {
                            kind: OverlayKind::Notice {
                                text: err_msg,
                                sub: None,
                                tone,
                                auto_hide_ms,
                            },
                            anchor,
                            accent,
                            light,
                            material: material.clone(),
                        });
                    }
                }
            });
        if queued.is_err() {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "上一段仍在处理，请稍后重说".into(),
                    sub: None, tone: NoticeTone::Warn, auto_hide_ms: 2300,
                },
                anchor, accent, light, material: error_theme,
            });
        }
    }

    /// 取消当前录音或关闭划词翻译卡（按了 Esc 或组合键）。
    pub fn on_cancel(&self) {
        self.cancel_recording_silently();
        if let Ok(mut g) = self.lookup_state.lock() {
            *g = None;
        }
        overlay::hide();
    }

    /// 检测到右 Alt 与「免切换延迟转换」冲突：弹出带「一键改为 Shift + 空格」按钮的提醒卡片。
    pub fn on_conflict(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let (_, anchor, _) = inspect_foreground_tsf(core, fg_hwnd);

        let core_fix = Arc::clone(core);
        let this_fix = Arc::clone(self);
        let on_fix: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let mut next = core_fix.snapshot_prefs();
            next.deferred_trigger_key = DeferredTriggerKey::ShiftSpace;
            core_fix.apply_prefs(next.clone());
            this_fix.sync_hook_from_prefs(&next);
            let (a2, l2, m2) = resolve_theme_flags(&next);
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "已将延迟转换触发键改为 Shift + 空格".into(),
                    sub: Some("现在可以按住右 Alt 使用桐家语音输入".into()),
                    tone: NoticeTone::Success,
                    auto_hide_ms: 2400,
                },
                anchor,
                accent: a2,
                light: l2,
                material: m2,
            });
        });

        let core_open = Arc::clone(core);
        let on_open_settings: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            crate::settings_ui::open_settings_window_tab(Arc::clone(&core_open), Some("voice"));
        });

        overlay::show(OverlayShowReq {
            kind: OverlayKind::Conflict {
                title: "右 Alt 与「免切换延迟转换」冲突".into(),
                subtitle: "延迟转换占用了右 Alt，可一键改为 Shift + 空格 以启用语音".into(),
                fix_label: "改为 Shift + 空格".into(),
                on_fix,
                on_open_settings,
            },
            anchor,
            accent,
            light,
            material,
        });
    }

    /// 在录音期间异步准备模型，首次启动输入法零冷启动等待；云端模式也预热 VAD 消除裁剪卡顿。
    fn prepare_recording_async(self: &Arc<Self>, prefs: &UserPrefs) {
        let active_tier = self
            .resolve_active_local_dir(&prefs.voice_local_model)
            .map(|(t, _)| t);
        let x_present = Self::tier_files_present("standard", &self.x_asr_dir_for_tier("standard"));
        let need_dedicated_preview = prefs.voice_live_preview
            && choose_preview_strategy(&prefs.voice_engine, active_tier.as_deref(), x_present)
                == PreviewStrategy::DedicatedXAsr;
        let need_local = prefs.voice_engine != "cloud" && active_tier.is_some();
        let vad_ready = self.vad.try_cached().is_some();
        let rec_ready = !need_local || self.ready_recognizer().is_some();
        let prev_ready = !need_dedicated_preview || self.ready_preview_x_asr().is_some();
        if vad_ready && rec_ready && prev_ready {
            return;
        }
        let tier = prefs.voice_local_model.clone();
        let this = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("tj-voice-prepare".into())
            .spawn(move || {
                let _ = this.get_or_load_vad();
                if need_dedicated_preview {
                    let _ = this.get_or_load_preview_x_asr();
                }
                if need_local {
                    let _ = this.get_or_load_recognizer_for(&tier);
                }
            });
    }

    fn get_or_load_vad(&self) -> Option<Arc<SileroVad>> {
        self.vad.access(|cached| {
            if let Some(vad) = cached.as_ref() {
                return Some(Arc::clone(vad));
            }
            let path = self.vad_model_path();
            if !vad_model_present(&path) {
                return None;
            }
            let vad = Arc::new(SileroVad::open(&path, &self.ort_hint_dir()).ok()?);
            *cached = Some(Arc::clone(&vad));
            Some(vad)
        })
    }

    fn filter_speech_with_vad(&self, pcm_16k: &[f32]) -> Option<Vec<f32>> {
        if let Some(vad) = self.get_or_load_vad() {
            if let Ok(out) = vad.detect_and_trim(pcm_16k) {
                return if out.has_speech && !out.trimmed.is_empty() {
                    Some(out.trimmed)
                } else {
                    None
                };
            }
        }
        if tj_asr::is_silent(pcm_16k) {
            None
        } else {
            Some(pcm_16k.to_vec())
        }
    }

    fn local_model_for(&self, tier: &str) -> Result<(String, PathBuf), String> {
        self.resolve_active_local_dir(tier)
            .ok_or_else(|| "未安装本地语音模型".into())
    }

    fn ready_recognizer(&self) -> Option<Arc<LocalAsr>> {
        self.recognizer.try_cached()
    }

    fn ready_preview_x_asr(&self) -> Option<Arc<XAsr>> {
        self.preview_recognizer.try_cached()
    }

    fn get_or_load_preview_x_asr(&self) -> Result<Arc<XAsr>, String> {
        let dir = self.x_asr_dir_for_tier("standard");
        if !Self::tier_files_present("standard", &dir) {
            return Err("未安装 X-ASR-zh-en 轻量模型".into());
        }
        self.preview_recognizer.access(|cached| {
            if let Some(model) = cached.as_ref() {
                if model.model_dir() == dir {
                    return Ok(Arc::clone(model));
                }
            }
            let ort = self.ort_hint_dir();
            let model = Arc::new(XAsr::open(&dir, &ort, 2).map_err(|e| e.to_string())?);
            *cached = Some(Arc::clone(&model));
            Ok(model)
        })
    }

    fn get_or_load_recognizer_for(&self, tier: &str) -> Result<Arc<LocalAsr>, String> {
        let (resolved_tier, dir) = self.local_model_for(tier)?;
        self.recognizer.access(|cached| {
            if let Some(model) = cached.as_ref() {
                if model.model_dir() == dir {
                    return Ok(Arc::clone(model));
                }
            }
            let ort = self.ort_hint_dir();
            let loaded = if resolved_tier == "large" {
                LocalAsr::Qwen3(Qwen3Asr::open(&dir, &ort, 4).map_err(|e| e.to_string())?)
            } else {
                LocalAsr::XAsr(XAsr::open(&dir, &ort, 4).map_err(|e| e.to_string())?)
            };
            let model = Arc::new(loaded);
            *cached = Some(Arc::clone(&model));
            Ok(model)
        })
    }

    #[cfg(test)]
    fn transcribe_local(&self, prefs: &UserPrefs, pcm_16k: &[f32]) -> Result<String, String> {
        self.transcribe_local_with_hotwords(prefs, pcm_16k, &[])
    }

    fn transcribe_local_with_hotwords(
        &self,
        prefs: &UserPrefs,
        pcm_16k: &[f32],
        hotwords: &[String],
    ) -> Result<String, String> {
        let model = self.get_or_load_recognizer_for(&prefs.voice_local_model)?;
        let result = model
            .transcribe(pcm_16k, prefs.voice_punctuate, &prefs.voice_language, hotwords)
            .map_err(|e| e.to_string());
        // 从识别结束开始计算可复用时长。
        let _ = self.recognizer.try_cached();
        result
    }

    fn transcribe_with_prefs(
        &self,
        prefs: &UserPrefs,
        pcm_16k: &[f32],
        cloud_prompt: Option<&str>,
        hotwords: &[String],
    ) -> Result<(String, bool, Option<String>), String> {
        let audio_ms = (pcm_16k.len() as u64) / 16;
        let active_local = self.resolve_active_local_dir(&prefs.voice_local_model);
        let local_ready = active_local.is_some();
        let local_multilingual = active_local
            .as_ref()
            .is_some_and(|(tier, _)| tier == "large");
        let cloud_ready = self.has_usable_cloud(prefs);
        match select_voice_route(
            &prefs.voice_engine,
            audio_ms,
            &prefs.voice_language,
            local_ready,
            local_multilingual,
            cloud_ready,
            prefs.voice_cloud_fallback_local,
        ) {
            VoiceRoute::Cloud { fallback_local } => {
                let api_key = cloud::load_encrypted_api_key(&self.api_key_path);
                let cfg = CloudConfig {
                    base_url: prefs.voice_cloud_base_url.clone(),
                    api_key,
                    model: prefs.voice_cloud_model.clone(),
                    language: prefs.voice_language.clone(),
                };
                let started = std::time::Instant::now();
                match cloud::transcribe_cloud_with_prompt(&cfg, pcm_16k, cloud_prompt) {
                    Ok(text) => {
                        crate::record_voice_ai_usage(
                            true,
                            audio_ms,
                            started.elapsed().as_millis() as u64,
                        );
                        Ok((text, true, None))
                    }
                    Err(cloud_err) => {
                        if fallback_local && local_ready {
                            let local_started = std::time::Instant::now();
                            let text = self
                                .transcribe_local_with_hotwords(prefs, pcm_16k, hotwords)
                                .map_err(|e| format!("云端失败且本地识别失败：{e}"))?;
                            crate::record_voice_ai_usage(
                                false,
                                audio_ms,
                                local_started.elapsed().as_millis() as u64,
                            );
                            return Ok((
                                text,
                                false,
                                Some("云端不可用，已自动改用本地离线识别".into()),
                            ));
                        }
                        Err(cloud_err)
                    }
                }
            }
            VoiceRoute::Local => {
                let started = std::time::Instant::now();
                let text = self.transcribe_local_with_hotwords(prefs, pcm_16k, hotwords)?;
                crate::record_voice_ai_usage(false, audio_ms, started.elapsed().as_millis() as u64);
                Ok((text, false, None))
            }
            VoiceRoute::Unavailable => Err("尚未准备可用的语音识别引擎".into()),
        }
    }

    /* ==================== AI 录音笔控制与归档 ==================== */

    fn recorder_transcribe_pcm(
        &self,
        prefs: &UserPrefs,
        pcm_16k: &[f32],
        engine_override: Option<&str>,
    ) -> Result<(String, String, String), String> {
        if pcm_16k.len() < 3_200 {
            return Ok((String::new(), String::new(), String::new()));
        }
        let enhanced = enhance::enhance_speech_16k(pcm_16k);
        if enhanced.likely_noise_only {
            return Ok((String::new(), String::new(), String::new()));
        }
        let speech = match self.filter_speech_with_vad(&enhanced.pcm) {
            Some(trimmed) if trimmed.len() >= 2_400 => trimmed,
            _ => return Ok((String::new(), String::new(), String::new())),
        };
        let padded = enhance::pad_speech_edges_16k(&speech, 90);
        let vocab_entries = llm::parse_vocab_lines(&self.read_vocab_raw());
        let hotwords: Vec<String> = vocab_entries.iter().map(|e| e.term.clone()).collect();
        let cloud_prompt = enhance::build_cloud_hotword_prompt(&hotwords);
        let audio_ms = (padded.len() as u64) / 16;

        let (raw, engine_label) = match engine_override.map(str::trim).filter(|s| !s.is_empty() && *s != "auto") {
            Some("local:standard") => {
                let model = self.get_or_load_recognizer_for("standard")?;
                let started = Instant::now();
                let txt = model
                    .transcribe(&padded, prefs.voice_punctuate, &prefs.voice_language, &hotwords)
                    .map_err(|e| e.to_string())?;
                crate::record_voice_ai_usage(false, audio_ms, started.elapsed().as_millis() as u64);
                (txt, "本地 X-ASR".to_string())
            }
            Some("local:large") => {
                let model = self.get_or_load_recognizer_for("large")?;
                let started = Instant::now();
                let txt = model
                    .transcribe(&padded, prefs.voice_punctuate, &prefs.voice_language, &hotwords)
                    .map_err(|e| e.to_string())?;
                crate::record_voice_ai_usage(false, audio_ms, started.elapsed().as_millis() as u64);
                (txt, "本地 Qwen3-ASR".to_string())
            }
            Some("cloud") => {
                if !self.has_usable_cloud(prefs) {
                    return Err("尚未配置云端语音接口".into());
                }
                let api_key = cloud::load_encrypted_api_key(&self.api_key_path);
                let cfg = CloudConfig {
                    base_url: prefs.voice_cloud_base_url.clone(),
                    api_key,
                    model: prefs.voice_cloud_model.clone(),
                    language: prefs.voice_language.clone(),
                };
                let started = Instant::now();
                let txt = cloud::transcribe_cloud_with_prompt(&cfg, &padded, cloud_prompt.as_deref())?;
                crate::record_voice_ai_usage(true, audio_ms, started.elapsed().as_millis() as u64);
                (txt, "云端语音".to_string())
            }
            _ => {
                let (txt, used_cloud, _) = self.transcribe_with_prefs(
                    prefs,
                    &padded,
                    cloud_prompt.as_deref(),
                    &hotwords,
                )?;
                let lbl = if used_cloud {
                    "云端语音".to_string()
                } else if self
                    .resolve_active_local_dir(&prefs.voice_local_model)
                    .is_some_and(|(t, _)| t == "large")
                {
                    "本地 Qwen3-ASR".to_string()
                } else {
                    "本地 X-ASR".to_string()
                };
                (txt, lbl)
            }
        };

        let raw_clean = raw.trim().to_string();
        if raw_clean.is_empty() || enhance::is_likely_hallucination(&raw_clean, enhanced.snr_ratio < 2.1) {
            return Ok((String::new(), String::new(), engine_label));
        }
        let with_vocab = llm::apply_vocab_replacements(&raw_clean, &vocab_entries);
        let polished = enhance::polish_local_fast(&with_vocab, prefs.auto_space);
        Ok((raw_clean, polished, engine_label))
    }

    pub fn recorder_is_active(&self) -> bool {
        self.active_recorder
            .lock()
            .ok()
            .is_some_and(|g| g.is_some())
    }

    pub fn recorder_start(
        self: &Arc<Self>,
        core: &Arc<ServiceCore>,
        source_str: &str,
        custom_title: Option<&str>,
    ) -> Result<recorder::RecorderStatusDto, String> {
        let prefs = core.snapshot_prefs();
        let active_local = self.resolve_active_local_dir(&prefs.voice_local_model);
        let local_ready = active_local.is_some();
        let local_multilingual = active_local.as_ref().is_some_and(|(t, _)| t == "large");
        let cloud_ready = self.has_usable_cloud(&prefs);
        let route_check = select_voice_route(
            &prefs.voice_engine,
            0,
            &prefs.voice_language,
            local_ready,
            local_multilingual,
            cloud_ready,
            prefs.voice_cloud_fallback_local,
        );
        if route_check == VoiceRoute::Unavailable {
            return Err("尚未准备可用的语音识别引擎，请先下载离线语音模型或配置云端语音 API".into());
        }

        let mut guard = self.active_recorder.lock().unwrap();
        if guard.is_some() {
            drop(guard);
            return Ok(self.recorder_status());
        }
        // 避免与测麦独占冲突
        self.stop_mic_test();

        let source = recorder::RecorderSource::from_str_lossy(source_str);
        let id = recorder::RecorderStore::new_id();
        let prefix = if source == recorder::RecorderSource::Both {
            "会议录音"
        } else {
            "录音"
        };
        let title = custom_title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(60).collect::<String>())
            .unwrap_or_else(|| recorder::default_recording_title(prefix));
        let now_ms = recorder::now_epoch_ms();
        let audio_file = format!("{id}.wav");
        let audio_path = self.recorder_store.audio_path(&id);
        let writer = recorder::StreamingWavWriter::create(&audio_path)?;
        let wav_writer = Arc::new(Mutex::new(Some(writer)));

        let doc = recorder::RecordingDoc {
            meta: recorder::RecordingMeta {
                id: id.clone(),
                title,
                created_at_ms: now_ms,
                duration_ms: 0,
                source: source.as_str().into(),
                audio_file,
                segment_count: 0,
                starred_count: 0,
                summary_ready: false,
                summary_kind: String::new(),
                engine_label: String::new(),
                preview: String::new(),
            },
            segments: Vec::new(),
            markers: Vec::new(),
            summary_md: String::new(),
            summary_kind: String::new(),
            qa_history: Vec::new(),
        };
        let _ = self.recorder_store.save_doc(&doc);

        let shared_state: recorder::SharedRecorderState =
            Arc::new(Mutex::new(recorder::ActiveRecorderState {
                doc,
                source,
                paused: false,
                finalizing: false,
                pending_chunks: 0,
                next_seg_id: 1,
                last_error: String::new(),
                accumulated_ms: 0,
                resumed_at_epoch_ms: now_ms,
            }));

        let paused = Arc::new(AtomicBool::new(false));
        let meter = Arc::new(capture::LiveMeter::default());
        let mic_speaker = if source == recorder::RecorderSource::Both {
            "我"
        } else {
            ""
        };
        let sys_speaker = if source == recorder::RecorderSource::Both {
            "对方"
        } else {
            ""
        };
        let mic_splitter = Arc::new(Mutex::new(recorder::SegmentSplitter::new(mic_speaker)));
        let sys_splitter = Arc::new(Mutex::new(recorder::SegmentSplitter::new(sys_speaker)));

        let (chunk_tx, chunk_rx) = std::sync::mpsc::channel::<recorder::PendingSpeechChunk>();

        // 后台串行转写线程：按切片到来顺序逐段转写并实时落盘
        let vc_c = Arc::clone(self);
        let core_c = Arc::clone(core);
        let state_w = Arc::clone(&shared_state);
        let store_w = Arc::clone(&self.recorder_store);
        let worker = thread::Builder::new()
            .name("tj-recorder-asr".into())
            .spawn(move || {
                for chunk in chunk_rx {
                    let prefs_now = core_c.snapshot_prefs();
                    let res = vc_c.recorder_transcribe_pcm(&prefs_now, &chunk.pcm_16k, None);
                    if let Ok(mut st) = state_w.lock() {
                        st.pending_chunks = st.pending_chunks.saturating_sub(1);
                        match res {
                            Ok((raw, polished, engine_lbl)) => {
                                if !engine_lbl.is_empty() {
                                    st.doc.meta.engine_label = engine_lbl;
                                }
                                if !polished.is_empty() {
                                    let seg_id = st.next_seg_id;
                                    st.next_seg_id += 1;
                                    let hit_marker = st.doc.markers.iter().any(|&m| {
                                        m + 1500 >= chunk.start_ms && m <= chunk.end_ms + 1500
                                    });
                                    st.doc.segments.push(recorder::TranscriptSegment {
                                        id: seg_id,
                                        start_ms: chunk.start_ms,
                                        end_ms: chunk.end_ms,
                                        speaker: chunk.speaker,
                                        text: polished,
                                        raw_text: raw,
                                        starred: hit_marker,
                                    });
                                    st.doc.meta.duration_ms = st.elapsed_ms();
                                    recorder::refresh_meta_stats(&mut st.doc);
                                    let snap = st.doc.clone();
                                    drop(st);
                                    let _ = store_w.save_doc(&snap);
                                }
                            }
                            Err(e) => {
                                st.last_error = e;
                            }
                        }
                    }
                }
            })
            .ok();

        let mic_id = (!prefs.voice_mic_id.trim().is_empty() && prefs.voice_mic_id != "default")
            .then(|| prefs.voice_mic_id.clone());

        let mic_capture = if matches!(
            source,
            recorder::RecorderSource::Mic | recorder::RecorderSource::Both
        ) {
            let st_c = Arc::clone(&shared_state);
            let sp_c = Arc::clone(&mic_splitter);
            let wav_c = Arc::clone(&wav_writer);
            let tx_c = chunk_tx.clone();
            Some(capture::StreamCaptureHandle::start(
                capture::AudioStreamSource::Mic,
                mic_id,
                Arc::clone(&paused),
                Some(Arc::clone(&meter)),
                move |pcm_16k, rms| {
                    if let Ok(mut w) = wav_c.lock() {
                        if let Some(writer) = w.as_mut() {
                            let _ = writer.append_f32(pcm_16k);
                        }
                    }
                    let now_rel = st_c.lock().map(|s| s.elapsed_ms()).unwrap_or(0);
                    let cut = sp_c
                        .lock()
                        .ok()
                        .and_then(|mut sp| sp.push(pcm_16k, rms, now_rel));
                    if let Some(chunk) = cut {
                        if let Ok(mut s) = st_c.lock() {
                            s.pending_chunks += 1;
                        }
                        let _ = tx_c.send(chunk);
                    }
                },
            ))
        } else {
            None
        };

        let sys_capture = if matches!(
            source,
            recorder::RecorderSource::System | recorder::RecorderSource::Both
        ) {
            let st_c = Arc::clone(&shared_state);
            let sp_c = Arc::clone(&sys_splitter);
            let wav_c = Arc::clone(&wav_writer);
            let write_wav = source == recorder::RecorderSource::System;
            let tx_c = chunk_tx.clone();
            Some(capture::StreamCaptureHandle::start(
                capture::AudioStreamSource::SystemLoopback,
                None,
                Arc::clone(&paused),
                Some(Arc::clone(&meter)),
                move |pcm_16k, rms| {
                    if write_wav {
                        if let Ok(mut w) = wav_c.lock() {
                            if let Some(writer) = w.as_mut() {
                                let _ = writer.append_f32(pcm_16k);
                            }
                        }
                    }
                    let now_rel = st_c.lock().map(|s| s.elapsed_ms()).unwrap_or(0);
                    let cut = sp_c
                        .lock()
                        .ok()
                        .and_then(|mut sp| sp.push(pcm_16k, rms, now_rel));
                    if let Some(chunk) = cut {
                        if let Ok(mut s) = st_c.lock() {
                            s.pending_chunks += 1;
                        }
                        let _ = tx_c.send(chunk);
                    }
                },
            ))
        } else {
            None
        };

        *guard = Some(ActiveRecorderHandle {
            state: shared_state,
            paused,
            meter,
            mic_capture,
            sys_capture,
            mic_splitter,
            sys_splitter,
            wav_writer,
            chunk_tx: Some(chunk_tx),
            worker,
        });
        drop(guard);
        self.prepare_recording_async(&prefs);
        Ok(self.recorder_status())
    }

    pub fn recorder_toggle_pause(&self) -> Result<recorder::RecorderStatusDto, String> {
        let guard = self.active_recorder.lock().unwrap();
        let Some(handle) = guard.as_ref() else {
            return Err("当前没有正在进行的录音".into());
        };
        let now = recorder::now_epoch_ms();
        if let Ok(mut st) = handle.state.lock() {
            if !st.paused {
                st.accumulated_ms = st.elapsed_ms();
                st.paused = true;
                handle.paused.store(true, Ordering::SeqCst);
            } else {
                st.resumed_at_epoch_ms = now;
                st.paused = false;
                handle.paused.store(false, Ordering::SeqCst);
            }
        }
        drop(guard);
        Ok(self.recorder_status())
    }

    pub fn recorder_add_marker(&self) -> Result<recorder::RecorderStatusDto, String> {
        let guard = self.active_recorder.lock().unwrap();
        let Some(handle) = guard.as_ref() else {
            return Err("当前没有正在进行的录音".into());
        };
        if let Ok(mut st) = handle.state.lock() {
            let ms = st.elapsed_ms();
            st.doc.markers.push(ms);
            if let Some(last) = st.doc.segments.last_mut() {
                if ms.saturating_sub(last.end_ms) <= 5_000 {
                    last.starred = true;
                }
            }
            recorder::refresh_meta_stats(&mut st.doc);
            let snap = st.doc.clone();
            drop(st);
            let _ = self.recorder_store.save_doc(&snap);
        }
        drop(guard);
        Ok(self.recorder_status())
    }

    pub fn recorder_stop(&self) -> Result<recorder::RecordingDoc, String> {
        let mut handle = {
            let mut guard = self.active_recorder.lock().unwrap();
            let Some(h) = guard.take() else {
                return Err("当前没有正在进行的录音".into());
            };
            h
        };

        let final_elapsed = if let Ok(mut st) = handle.state.lock() {
            let ms = st.elapsed_ms();
            st.accumulated_ms = ms;
            st.finalizing = true;
            ms
        } else {
            0
        };

        if let Some(mut cap) = handle.mic_capture.take() {
            cap.stop_and_join();
        }
        if let Some(mut cap) = handle.sys_capture.take() {
            cap.stop_and_join();
        }

        // 冲刷尾段送入最后一次转写
        if let Some(tx) = handle.chunk_tx.as_ref() {
            if let Some(c) = handle
                .mic_splitter
                .lock()
                .ok()
                .and_then(|mut s| s.flush(final_elapsed))
            {
                if let Ok(mut st) = handle.state.lock() {
                    st.pending_chunks += 1;
                }
                let _ = tx.send(c);
            }
            if let Some(c) = handle
                .sys_splitter
                .lock()
                .ok()
                .and_then(|mut s| s.flush(final_elapsed))
            {
                if let Ok(mut st) = handle.state.lock() {
                    st.pending_chunks += 1;
                }
                let _ = tx.send(c);
            }
        }
        // 关闭发送端并等待队列尾段转写全部落盘
        drop(handle.chunk_tx.take());
        if let Some(w) = handle.worker.take() {
            let _ = w.join();
        }

        let wav_dur = handle
            .wav_writer
            .lock()
            .ok()
            .and_then(|mut g| g.as_mut().and_then(|wr| wr.finalize().ok()))
            .unwrap_or(0);

        let mut doc = handle.state.lock().unwrap().doc.clone();
        doc.meta.duration_ms = final_elapsed.max(wav_dur);
        doc.segments.sort_by_key(|s| (s.start_ms, s.id));
        recorder::refresh_meta_stats(&mut doc);
        self.recorder_store.save_doc(&doc)?;
        Ok(doc)
    }

    /// 全局快捷键 `Alt + N` 一键开始/停止 AI 录音笔，并以极简浮层轻提示反馈，不打断当前焦点。
    pub fn recorder_toggle_hotkey(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let anchor = OverlayAnchor {
            caret_x: 0,
            caret_y: 0,
            caret_h: 0,
            has_caret: false,
        };
        if self.recorder_is_active() {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "正在收尾 AI 录音笔…".into(),
                    sub: Some("尾段转写完成后自动保存至「AI → 录音笔」".into()),
                    tone: NoticeTone::Info,
                    auto_hide_ms: 2000,
                },
                anchor,
                accent,
                light,
                material: material.clone(),
            });
            let vc = Arc::clone(self);
            let _ = thread::Builder::new()
                .name("tj-recorder-stop-hk".into())
                .spawn(move || match vc.recorder_stop() {
                    Ok(doc) => {
                        overlay::show(OverlayShowReq {
                            kind: OverlayKind::Notice {
                                text: format!("录音已保存：{}", doc.meta.title),
                                sub: Some(format!(
                                    "共 {} 段 · {}，可在设置页「AI → 录音笔」一键生成纪要",
                                    doc.segments.len(),
                                    recorder::format_timestamp_ms(doc.meta.duration_ms)
                                )),
                                tone: NoticeTone::Success,
                                auto_hide_ms: 3600,
                            },
                            anchor: OverlayAnchor {
                                caret_x: 0,
                                caret_y: 0,
                                caret_h: 0,
                                has_caret: false,
                            },
                            accent,
                            light,
                            material,
                        });
                    }
                    Err(e) => {
                        overlay::show(OverlayShowReq {
                            kind: OverlayKind::Notice {
                                text: "停止录音失败".into(),
                                sub: Some(e),
                                tone: NoticeTone::Error,
                                auto_hide_ms: 3000,
                            },
                            anchor: OverlayAnchor {
                                caret_x: 0,
                                caret_y: 0,
                                caret_h: 0,
                                has_caret: false,
                            },
                            accent,
                            light,
                            material,
                        });
                    }
                });
        } else {
            match self.recorder_start(core, "both", None) {
                Ok(st) => {
                    overlay::show(OverlayShowReq {
                        kind: OverlayKind::Notice {
                            text: format!("AI 录音笔已开始（{}）", st.title),
                            sub: Some("双路收音（我 + 对方）· 再按 Alt+N 结束并保存".into()),
                            tone: NoticeTone::Success,
                            auto_hide_ms: 2800,
                        },
                        anchor,
                        accent,
                        light,
                        material,
                    });
                }
                Err(e) => {
                    overlay::show(OverlayShowReq {
                        kind: OverlayKind::Notice {
                            text: "无法启动 AI 录音笔".into(),
                            sub: Some(e),
                            tone: NoticeTone::Warn,
                            auto_hide_ms: 3200,
                        },
                        anchor,
                        accent,
                        light,
                        material,
                    });
                }
            }
        }
    }

    pub fn recorder_status(&self) -> recorder::RecorderStatusDto {
        let guard = self.active_recorder.lock().unwrap();
        let Some(handle) = guard.as_ref() else {
            return recorder::RecorderStatusDto::default();
        };
        let level = handle.meter.level_permille.load(Ordering::Relaxed);
        let mut bands = [0u32; 5];
        for i in 0..5 {
            bands[i] = handle.meter.bands[i].load(Ordering::Relaxed);
        }
        let mic_err = handle
            .mic_capture
            .as_ref()
            .and_then(|c| c.last_error())
            .unwrap_or_default();
        let sys_err = handle
            .sys_capture
            .as_ref()
            .and_then(|c| c.last_error())
            .unwrap_or_default();
        if let Ok(st) = handle.state.lock() {
            let err = if !st.last_error.is_empty() {
                st.last_error.clone()
            } else if !mic_err.is_empty() {
                mic_err
            } else {
                sys_err
            };
            let tail_start = st.doc.segments.len().saturating_sub(12);
            return recorder::RecorderStatusDto {
                active: true,
                paused: st.paused,
                finalizing: st.finalizing,
                session_id: st.doc.meta.id.clone(),
                title: st.doc.meta.title.clone(),
                source: st.source.as_str().into(),
                elapsed_ms: st.elapsed_ms(),
                level,
                bands,
                segment_count: st.doc.segments.len(),
                pending_chunks: st.pending_chunks,
                markers: st.doc.markers.clone(),
                recent_segments: st.doc.segments[tail_start..].to_vec(),
                last_error: err,
            };
        }
        recorder::RecorderStatusDto::default()
    }

    pub fn recorder_list(&self, query: &str) -> Vec<recorder::RecordingMeta> {
        self.recorder_store.list(query)
    }

    pub fn recorder_get(&self, id: &str) -> Option<recorder::RecordingDoc> {
        self.recorder_store.load_doc(id)
    }

    pub fn recorder_rename(&self, id: &str, title: &str) -> Result<recorder::RecordingDoc, String> {
        self.recorder_store.rename(id, title)
    }

    pub fn recorder_toggle_star(
        &self,
        id: &str,
        seg_id: u64,
    ) -> Result<recorder::RecordingDoc, String> {
        self.recorder_store.toggle_segment_star(id, seg_id)
    }

    pub fn recorder_delete(&self, id: &str) -> bool {
        self.recorder_store.delete(id)
    }

    pub fn recorder_read_audio_base64(&self, id: &str) -> Result<String, String> {
        let path = self.recorder_store.audio_path(id);
        let bytes = std::fs::read(&path).map_err(|_| "未找到该录音的音频文件".to_string())?;
        if bytes.len() > 80 * 1024 * 1024 {
            return Err("音频文件超过 80 MB，暂不支持页内直接预览播放".into());
        }
        Ok(recorder::base64_encode(&bytes))
    }

    /// 外部音视频导入转写（接收由 WebView2 原生解码重采样后的 16kHz Int16 LE PCM Base64）
    pub fn recorder_import_pcm_base64(
        &self,
        core: &Arc<ServiceCore>,
        title: &str,
        pcm_i16_b64: &str,
        engine: &str,
    ) -> Result<recorder::RecordingDoc, String> {
        let raw_bytes = recorder::base64_decode(pcm_i16_b64)?;
        if raw_bytes.len() < 6_400 {
            return Err("音频过短，无法转写".into());
        }
        let mut pcm_16k = Vec::with_capacity(raw_bytes.len() / 2);
        for pair in raw_bytes.chunks_exact(2) {
            let v = i16::from_le_bytes([pair[0], pair[1]]);
            pcm_16k.push(v as f32 / 32768.0);
        }

        let id = recorder::RecorderStore::new_id();
        let clean_title = {
            let t = title.trim();
            if t.is_empty() {
                recorder::default_recording_title("导入音频")
            } else {
                t.chars().take(60).collect()
            }
        };
        let audio_path = self.recorder_store.audio_path(&id);
        let dur_ms = recorder::write_wav_16k_mono(&audio_path, &pcm_16k)?;

        let prefs = core.snapshot_prefs();
        let chunks = recorder::split_pcm_for_offline(&pcm_16k, "");
        let mut segments = Vec::with_capacity(chunks.len());
        let mut engine_lbl = String::new();
        let mut next_id = 1u64;
        for ch in chunks {
            let (raw, polished, lbl) =
                self.recorder_transcribe_pcm(&prefs, &ch.pcm_16k, Some(engine))?;
            if !lbl.is_empty() {
                engine_lbl = lbl;
            }
            if !polished.is_empty() {
                segments.push(recorder::TranscriptSegment {
                    id: next_id,
                    start_ms: ch.start_ms,
                    end_ms: ch.end_ms,
                    speaker: ch.speaker,
                    text: polished,
                    raw_text: raw,
                    starred: false,
                });
                next_id += 1;
            }
        }
        let mut doc = recorder::RecordingDoc {
            meta: recorder::RecordingMeta {
                id: id.clone(),
                title: clean_title,
                created_at_ms: recorder::now_epoch_ms(),
                duration_ms: dur_ms,
                source: "import".into(),
                audio_file: format!("{id}.wav"),
                segment_count: 0,
                starred_count: 0,
                summary_ready: false,
                summary_kind: String::new(),
                engine_label: engine_lbl,
                preview: String::new(),
            },
            segments,
            markers: Vec::new(),
            summary_md: String::new(),
            summary_kind: String::new(),
            qa_history: Vec::new(),
        };
        recorder::refresh_meta_stats(&mut doc);
        self.recorder_store.save_doc(&doc)?;
        Ok(doc)
    }

    /// 换引擎重转已保存录音（从落盘 WAV 重新切片并按指定引擎转写）
    pub fn recorder_retranscribe(
        &self,
        core: &Arc<ServiceCore>,
        id: &str,
        engine: &str,
    ) -> Result<recorder::RecordingDoc, String> {
        let mut doc = self
            .recorder_store
            .load_doc(id)
            .ok_or_else(|| "未找到该录音记录".to_string())?;
        let pcm_16k = recorder::read_wav_16k_mono(&self.recorder_store.audio_path(id))?;
        let prefs = core.snapshot_prefs();
        let chunks = recorder::split_pcm_for_offline(&pcm_16k, "");
        let mut segments = Vec::with_capacity(chunks.len());
        let mut engine_lbl = String::new();
        let mut next_id = 1u64;
        for ch in chunks {
            let (raw, polished, lbl) =
                self.recorder_transcribe_pcm(&prefs, &ch.pcm_16k, Some(engine))?;
            if !lbl.is_empty() {
                engine_lbl = lbl;
            }
            if !polished.is_empty() {
                let hit_marker = doc
                    .markers
                    .iter()
                    .any(|&m| m + 1500 >= ch.start_ms && m <= ch.end_ms + 1500);
                segments.push(recorder::TranscriptSegment {
                    id: next_id,
                    start_ms: ch.start_ms,
                    end_ms: ch.end_ms,
                    speaker: ch.speaker,
                    text: polished,
                    raw_text: raw,
                    starred: hit_marker,
                });
                next_id += 1;
            }
        }
        doc.segments = segments;
        if !engine_lbl.is_empty() {
            doc.meta.engine_label = engine_lbl;
        }
        recorder::refresh_meta_stats(&mut doc);
        self.recorder_store.save_doc(&doc)?;
        Ok(doc)
    }

    /// 一键生成结构化 AI 纪要（会议纪要 / 行动待办 / 按主题归类 / 极简摘要）
    pub fn recorder_generate_summary(
        &self,
        core: &Arc<ServiceCore>,
        id: &str,
        kind: &str,
    ) -> Result<recorder::RecordingDoc, String> {
        let mut doc = self
            .recorder_store
            .load_doc(id)
            .ok_or_else(|| "未找到该录音记录".to_string())?;
        let prefs = core.snapshot_prefs();
        let cfg = self.build_llm_config(&prefs);
        if cfg.api_key.trim().is_empty() && !is_local_http_endpoint(&cfg.base_url) {
            return Err("请先在「AI → 文字 AI」配置模型 API Key".into());
        }
        let transcript = recorder::render_transcript_plain(&doc);
        let (suggested_title, summary_md) = llm::summarize_recording(&cfg, kind, &transcript)?;
        if let Some(new_title) = suggested_title {
            if doc.meta.title.starts_with("录音 ")
                || doc.meta.title.starts_with("会议录音 ")
                || doc.meta.title.starts_with("导入音频 ")
            {
                doc.meta.title = new_title;
            }
        }
        doc.summary_md = summary_md;
        doc.summary_kind = kind.to_string();
        recorder::refresh_meta_stats(&mut doc);
        self.recorder_store.save_doc(&doc)?;
        Ok(doc)
    }

    /// 针对录音逐字稿自由追问并沉淀到当前录音的问答记录中
    pub fn recorder_ask_question(
        &self,
        core: &Arc<ServiceCore>,
        id: &str,
        question: &str,
    ) -> Result<recorder::RecordingDoc, String> {
        let mut doc = self
            .recorder_store
            .load_doc(id)
            .ok_or_else(|| "未找到该录音记录".to_string())?;
        let prefs = core.snapshot_prefs();
        let cfg = self.build_llm_config(&prefs);
        if cfg.api_key.trim().is_empty() && !is_local_http_endpoint(&cfg.base_url) {
            return Err("请先在「AI → 文字 AI」配置模型 API Key".into());
        }
        let transcript = recorder::render_transcript_plain(&doc);
        let answer = llm::answer_recording_question(&cfg, &transcript, question)?;
        doc.qa_history.push(recorder::RecorderQaTurn {
            question: question.trim().to_string(),
            answer,
            ts_ms: recorder::now_epoch_ms(),
        });
        self.recorder_store.save_doc(&doc)?;
        Ok(doc)
    }

    /// 导出单条录音为精美单页 HTML 纪要报告 / Markdown / 纯文本，直接写入用户桌面并返回路径
    pub fn recorder_export_file(&self, id: &str, format: &str) -> Result<(String, String), String> {
        let doc = self
            .recorder_store
            .load_doc(id)
            .ok_or_else(|| "未找到该录音记录".to_string())?;
        let (ext, content) = match format.trim() {
            "html" => ("html", recorder::render_recording_html(&doc)),
            "txt" => ("txt", recorder::render_transcript_plain(&doc)),
            _ => ("md", recorder::render_recording_markdown(&doc)),
        };
        let safe_name: String = doc
            .meta
            .title
            .chars()
            .map(|c| match c {
                '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                _ => c,
            })
            .take(40)
            .collect();
        let base_dir = std::env::var_os("USERPROFILE")
            .map(|p| PathBuf::from(p).join("Desktop"))
            .filter(|p| p.exists())
            .unwrap_or_else(|| self.recorder_store.root_dir().to_path_buf());
        let file_path = base_dir.join(format!(
            "{}-{}.{ext}",
            if safe_name.is_empty() { "桐家录音纪要" } else { &safe_name },
            &doc.meta.id.chars().rev().take(6).collect::<String>()
        ));
        std::fs::write(&file_path, &content).map_err(|e| format!("导出文件失败：{e}"))?;
        Ok((file_path.to_string_lossy().to_string(), content))
    }

    /* ==================== 离线翻译桥接 & 实时双语字幕条 ==================== */

    fn translate_offline_sync(&self, text: &str, target_code: &str) -> Option<String> {
        use crate::translate::TranslateBackend;
        if !self.offline_nmt.is_available() {
            return None;
        }
        self.offline_nmt
            .translate(text, target_code)
            .ok()
            .map(|(t, _)| t)
            .filter(|t| !t.trim().is_empty())
    }

    pub fn subtitle_is_active(&self) -> bool {
        self.active_subtitle
            .lock()
            .ok()
            .is_some_and(|g| g.is_some())
    }

    pub fn subtitle_stop(&self) {
        let taken = self.active_subtitle.lock().ok().and_then(|mut g| g.take());
        if let Some(mut handle) = taken {
            if let Some(mut cap) = handle.capture.take() {
                cap.stop_and_join();
            }
            drop(handle.chunk_tx.take());
            if let Some(w) = handle.worker.take() {
                let _ = w.join();
            }
            overlay::hide();
        }
    }

    pub fn subtitle_toggle(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        if self.subtitle_is_active() {
            self.subtitle_stop();
            let prefs = core.snapshot_prefs();
            let (accent, light, material) = resolve_theme_flags(&prefs);
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "实时双语字幕已关闭".into(),
                    sub: None,
                    tone: NoticeTone::Info,
                    auto_hide_ms: 1400,
                },
                anchor: OverlayAnchor {
                    caret_x: 0,
                    caret_y: 0,
                    caret_h: 0,
                    has_caret: false,
                },
                accent,
                light,
                material,
            });
            return;
        }
        let _ = self.subtitle_start(core, false, "auto");
    }

    pub fn subtitle_start(
        self: &Arc<Self>,
        core: &Arc<ServiceCore>,
        source_is_mic: bool,
        target_lang: &str,
    ) -> Result<(), String> {
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let active_local = self.resolve_active_local_dir(&prefs.voice_local_model);
        let local_ready = active_local.is_some();
        let local_multilingual = active_local.as_ref().is_some_and(|(t, _)| t == "large");
        let cloud_ready = self.has_usable_cloud(&prefs);
        let route_check = select_voice_route(
            &prefs.voice_engine,
            0,
            &prefs.voice_language,
            local_ready,
            local_multilingual,
            cloud_ready,
            prefs.voice_cloud_fallback_local,
        );
        if route_check == VoiceRoute::Unavailable {
            overlay::show(OverlayShowReq {
                kind: OverlayKind::Notice {
                    text: "实时字幕需要语音识别引擎".into(),
                    sub: Some("请先在「设置 → 语音输入」下载离线模型或配置云端语音".into()),
                    tone: NoticeTone::Warn,
                    auto_hide_ms: 3000,
                },
                anchor: OverlayAnchor {
                    caret_x: 0,
                    caret_y: 0,
                    caret_h: 0,
                    has_caret: false,
                },
                accent,
                light,
                material,
            });
            return Err("未安装语音识别引擎".into());
        }

        // 先平滑停掉旧字幕会话（切换音源时复用）
        let old = self.active_subtitle.lock().ok().and_then(|mut g| g.take());
        if let Some(mut h) = old {
            if let Some(mut c) = h.capture.take() {
                c.stop_and_join();
            }
            drop(h.chunk_tx.take());
            if let Some(w) = h.worker.take() {
                let _ = w.join();
            }
        }

        let paused = Arc::new(AtomicBool::new(false));
        let splitter = Arc::new(Mutex::new(recorder::SegmentSplitter::new_subtitle("")));
        let started_ms = recorder::now_epoch_ms();
        let (tx, rx) = std::sync::mpsc::channel::<recorder::PendingSpeechChunk>();

        let src_kind = if source_is_mic {
            capture::AudioStreamSource::Mic
        } else {
            capture::AudioStreamSource::SystemLoopback
        };
        let mic_id = if source_is_mic
            && !prefs.voice_mic_id.trim().is_empty()
            && prefs.voice_mic_id != "default"
        {
            Some(prefs.voice_mic_id.clone())
        } else {
            None
        };

        let sp_c = Arc::clone(&splitter);
        let tx_c = tx.clone();
        let cap = capture::StreamCaptureHandle::start(
            src_kind,
            mic_id,
            paused,
            None,
            move |pcm_16k, rms| {
                let rel = recorder::now_epoch_ms().saturating_sub(started_ms);
                let cut = sp_c
                    .lock()
                    .ok()
                    .and_then(|mut s| s.push(pcm_16k, rms, rel));
                if let Some(chunk) = cut {
                    let _ = tx_c.send(chunk);
                }
            },
        );

        let vc_w = Arc::clone(self);
        let core_w = Arc::clone(core);
        let worker = thread::Builder::new()
            .name("tj-subtitle-asr".into())
            .spawn(move || {
                for chunk in rx {
                    let prefs_now = core_w.snapshot_prefs();
                    let Ok((_, text, _)) = vc_w.recorder_transcribe_pcm(&prefs_now, &chunk.pcm_16k, None) else {
                        continue;
                    };
                    let orig = text.trim().to_string();
                    if orig.is_empty() {
                        continue;
                    }
                    let lang_now = vc_w
                        .active_subtitle
                        .lock()
                        .ok()
                        .and_then(|g| g.as_ref().map(|h| h.target_lang.clone()))
                        .unwrap_or_else(|| "auto".into());
                    let translated = if vc_w.has_usable_llm(&prefs_now) {
                        let cfg = vc_w.build_llm_config(&prefs_now);
                        llm::inline_translate(&cfg, &orig, &lang_now)
                            .map(|(t, _)| t)
                            .ok()
                            .or_else(|| vc_w.translate_offline_sync(&orig, &lang_now))
                            .unwrap_or_default()
                    } else {
                        vc_w.translate_offline_sync(&orig, &lang_now)
                            .unwrap_or_default()
                    };
                    if let Ok(mut g) = vc_w.active_subtitle.lock() {
                        if let Some(h) = g.as_mut() {
                            h.original = orig;
                            h.translated = translated;
                        } else {
                            break;
                        }
                    }
                    // 若用户正在按住右 Alt 短口述，不打断短口述浮岛
                    if !hook::is_recording_flag() {
                        vc_w.subtitle_render(&core_w);
                    }
                }
            })
            .ok();

        if let Ok(mut g) = self.active_subtitle.lock() {
            *g = Some(ActiveSubtitleHandle {
                source_is_mic,
                target_lang: target_lang.to_string(),
                original: String::new(),
                translated: String::new(),
                capture: Some(cap),
                chunk_tx: Some(tx),
                worker,
            });
        }
        self.prepare_recording_async(&prefs);
        self.subtitle_render(core);
        Ok(())
    }

    fn subtitle_render(self: &Arc<Self>, core: &Arc<ServiceCore>) {
        let snap = self.active_subtitle.lock().ok().and_then(|g| {
            g.as_ref().map(|h| {
                (
                    h.source_is_mic,
                    h.target_lang.clone(),
                    h.original.clone(),
                    h.translated.clone(),
                )
            })
        });
        let Some((source_is_mic, target_lang, original, translated)) = snap else {
            return;
        };
        let prefs = core.snapshot_prefs();
        let (accent, light, material) = resolve_theme_flags(&prefs);
        let source_label = if source_is_mic {
            "麦克风".to_string()
        } else {
            "系统声音".to_string()
        };
        let lang_label = format!("译:{}", llm::short_lang_label(&target_lang));

        let vc_src = Arc::clone(self);
        let core_src = Arc::clone(core);
        let on_cycle_source: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let next_mic = !source_is_mic;
            let lang = target_lang.clone();
            let v = Arc::clone(&vc_src);
            let c = Arc::clone(&core_src);
            let _ = thread::Builder::new().name("tj-sub-src".into()).spawn(move || {
                let _ = v.subtitle_start(&c, next_mic, &lang);
            });
        });

        let vc_lang = Arc::clone(self);
        let core_lang = Arc::clone(core);
        let on_cycle_lang: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            const SUB_LANGS: &[&str] = &["auto", "zh", "en", "ja", "ko"];
            if let Ok(mut g) = vc_lang.active_subtitle.lock() {
                if let Some(h) = g.as_mut() {
                    let idx = SUB_LANGS
                        .iter()
                        .position(|&c| c == h.target_lang)
                        .unwrap_or(0);
                    h.target_lang = SUB_LANGS[(idx + 1) % SUB_LANGS.len()].to_string();
                }
            }
            vc_lang.subtitle_render(&core_lang);
        });

        let vc_close = Arc::clone(self);
        let on_close: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let v = Arc::clone(&vc_close);
            let _ = thread::Builder::new().name("tj-sub-close".into()).spawn(move || {
                v.subtitle_stop();
            });
        });

        overlay::show(OverlayShowReq {
            kind: OverlayKind::SubtitleBar {
                source_label,
                lang_label,
                original,
                translated,
                on_cycle_source,
                on_cycle_lang,
                on_close,
            },
            anchor: OverlayAnchor {
                caret_x: 0,
                caret_y: 0,
                caret_h: 0,
                has_caret: false,
            },
            accent,
            light,
            material,
        });
    }
}

#[inline]
fn meter_clone(m: &Arc<capture::LiveMeter>) -> Arc<capture::LiveMeter> {
    Arc::clone(m)
}

/// 无损读取当前前台窗口选中的文字：
/// 1. 抑制桐家剪贴板历史捕获并备份原文本剪贴板；
/// 2. 注入 `Ctrl+C` 并检测剪贴板序列号变化；
/// 3. 读出新文本（最多 4000 字）并立即恢复原剪贴板。
fn capture_selected_text_safely() -> Option<String> {
    let old_clip = crate::read_clipboard_text();
    let seq_before = unsafe { GetClipboardSequenceNumber() };
    crate::SUPPRESS_CLIP_CAPTURE.store(true, Ordering::SeqCst);

    let key_input = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let seq = [
        key_input(VK_RMENU, true),
        key_input(VK_CONTROL, false),
        key_input(0x43, false), // 'C'
        key_input(0x43, true),
        key_input(VK_CONTROL, true),
    ];
    unsafe {
        SendInput(
            seq.len() as u32,
            seq.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }

    let mut copied: Option<String> = None;
    for _ in 0..12 {
        thread::sleep(Duration::from_millis(16));
        let seq_now = unsafe { GetClipboardSequenceNumber() };
        if seq_now != seq_before {
            if let Some(txt) = crate::read_clipboard_text() {
                let t = txt.trim();
                if !t.is_empty() {
                    let capped: String = t.chars().take(4000).collect();
                    copied = Some(capped);
                }
            }
            break;
        }
    }

    if copied.is_some() {
        if let Some(old) = old_clip {
            unsafe {
                let _ = clipboard::write_transient_clipboard_text(&old);
            }
            thread::sleep(Duration::from_millis(18));
        }
    }
    crate::SUPPRESS_CLIP_CAPTURE.store(false, Ordering::SeqCst);
    copied
}

pub fn is_right_alt_conflict(prefs: &UserPrefs) -> bool {
    prefs.voice_enabled
        && prefs.deferred_mode
        && prefs.deferred_trigger_key == DeferredTriggerKey::RightAlt
}

fn resolve_dock_mode(_prefs: &UserPrefs) -> overlay::DockMode {
    // 取消底部常驻悬浮语音条：平时保持桌面纯净，仅在按键触发语音输入/识别/提示时丝滑浮现
    overlay::DockMode::Off
}

fn resolve_theme_flags(prefs: &UserPrefs) -> (u8, bool, String) {
    let light = crate::resolve_light_theme(&prefs.theme_mode);
    (prefs.accent_theme, light, prefs.candidate_material.clone())
}

fn commit_voice_text(
    core: &ServiceCore,
    tsf_session_id: Option<u64>,
    target_hwnd: isize,
    text: String,
    expected_focus: Option<&Arc<()>>,
) -> bool {
    if let Some(sid) = tsf_session_id {
        let host_hwnd = {
            let mut sessions = core.sessions.lock().unwrap();
            if let Some(slot) = sessions.get_mut(&sid) {
                if slot.host_hwnd == 0 || expected_focus.is_some_and(|token| !Arc::ptr_eq(token, &slot.voice_focus)) {
                    return false;
                }
                slot.pending_sync.push(PendingAsyncSync::Commit(text));
                slot.host_hwnd
            } else {
                0
            }
        };
        if host_hwnd != 0 {
            post_tsf_sync(host_hwnd);
        }
        return host_hwnd != 0;
    }

    let dst = if target_hwnd != 0 {
        target_hwnd
    } else {
        unsafe { GetForegroundWindow() as isize }
    };
    clipboard::inject_voice_text(dst, text);
    true
}
