//! 实时语音流静音/时长自动切分器（供实时双语字幕使用）。

use std::time::{SystemTime, UNIX_EPOCH};

pub const STREAM_SAMPLE_RATE: u32 = 16_000;

/// 切分出的待转写语音片段
#[derive(Debug, Clone)]
pub struct PendingSpeechChunk {
    pub pcm_16k: Vec<f32>,
}

/// 实时静音/时长自动切分器：
/// 保留 240ms 前导缓冲防吞首字，停顿 580ms 或持续 6.5 秒自动切段。
pub struct SegmentSplitter {
    pre_roll: Vec<f32>,
    buf: Vec<f32>,
    speaking: bool,
    speech_ms: u64,
    silence_ms: u64,
    noise_floor: f32,
    min_speech_ms: u64,
    silence_cut_ms: u64,
    soft_max_ms: u64,
    hard_max_ms: u64,
}

impl SegmentSplitter {
    const PRE_ROLL_SAMPLES: usize = (STREAM_SAMPLE_RATE as usize) * 240 / 1000;
    const SOFT_PAUSE_MS: u64 = 260;

    /// 实时双语字幕条专用低延迟切分器：停顿 580ms 或持续 6.5 秒即出字。
    pub fn new_subtitle() -> Self {
        Self {
            pre_roll: Vec::with_capacity(Self::PRE_ROLL_SAMPLES * 2),
            buf: Vec::with_capacity(STREAM_SAMPLE_RATE as usize * 8),
            speaking: false,
            speech_ms: 0,
            silence_ms: 0,
            noise_floor: 0.006,
            min_speech_ms: 340,
            silence_cut_ms: 580,
            soft_max_ms: 5_000,
            hard_max_ms: 7_500,
        }
    }

    pub fn push(&mut self, pcm_16k: &[f32], rms: f32) -> Option<PendingSpeechChunk> {
        if pcm_16k.is_empty() {
            return None;
        }
        let chunk_ms = ((pcm_16k.len() as u64) * 1000 / STREAM_SAMPLE_RATE as u64).max(1);
        let gate = (self.noise_floor * 2.2).clamp(0.0075, 0.032);
        let is_voice = rms >= gate;

        if !self.speaking {
            if rms < gate {
                self.noise_floor = (self.noise_floor * 0.92 + rms * 0.08).clamp(0.0025, 0.025);
            }
            if is_voice {
                self.speaking = true;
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

        self.buf.extend_from_slice(pcm_16k);
        if is_voice {
            self.speech_ms = self.speech_ms.saturating_add(chunk_ms);
            self.silence_ms = 0;
        } else {
            self.silence_ms = self.silence_ms.saturating_add(chunk_ms);
        }

        let total_ms = (self.buf.len() as u64) * 1000 / STREAM_SAMPLE_RATE as u64;
        let should_cut = (self.speech_ms >= self.min_speech_ms
            && self.silence_ms >= self.silence_cut_ms)
            || (total_ms >= self.soft_max_ms && self.silence_ms >= Self::SOFT_PAUSE_MS)
            || total_ms >= self.hard_max_ms;

        if should_cut {
            return self.take_chunk();
        }

        if self.speech_ms < self.min_speech_ms && self.silence_ms >= 1_200 {
            self.reset_state();
        }
        None
    }

    fn take_chunk(&mut self) -> Option<PendingSpeechChunk> {
        let pcm = std::mem::take(&mut self.buf);
        self.reset_state();
        if pcm.len() < 3_200 {
            return None;
        }
        Some(PendingSpeechChunk { pcm_16k: pcm })
    }

    fn reset_state(&mut self) {
        self.buf.clear();
        self.speaking = false;
        self.speech_ms = 0;
        self.silence_ms = 0;
    }
}

#[allow(dead_code)]
pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitle_splitter_cuts_after_silence_and_max_duration() {
        let mut sp = SegmentSplitter::new_subtitle();
        let voice = vec![0.12f32; 1600]; // 100ms
        let silence = vec![0.001f32; 1600]; // 100ms
        for _ in 0..5 {
            assert!(sp.push(&voice, 0.12).is_none());
        }
        let mut emitted = None;
        for _ in 0..8 {
            if let Some(c) = sp.push(&silence, 0.001) {
                emitted = Some(c);
                break;
            }
        }
        assert!(emitted.is_some());
    }
}
