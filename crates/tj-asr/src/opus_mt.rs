//! 离线神经机器翻译引擎（兼容 HuggingFace / Xenova 导出的 Helsinki-NLP OPUS-MT INT8 ONNX）。
//!
//! - 复用 `tj-lm` 进程级 ONNX Runtime 环境，零新增外部依赖；
//! - 纯 Rust 实现 SentencePiece Unigram（Viterbi）分词与 Metaspace 解码；
//! - 支持 `encoder_model_quantized.onnx` + `decoder_model_merged_quantized.onnx`（KV-Cache 增量解码）；
//! - 双向模型按需加载（`zh-en` 与 `en-zh` 独立子目录）。

use crate::AsrError;
use ort::session::SessionInputValue;
use ort::value::{Tensor, TensorRef};
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tj_lm::ModelSession as Session;

pub const ENCODER_FILE: &str = "encoder_model_quantized.onnx";
pub const DECODER_FILE: &str = "decoder_model_merged_quantized.onnx";
pub const TOKENIZER_FILE: &str = "tokenizer.json";
pub const CONFIG_FILE: &str = "config.json";

const METASPACE: char = '\u{2581}';
const UNK_PENALTY: f64 = -1000.0;

/// 判断单个方向（如 `zh-en` 或 `en-zh`）的 OPUS-MT 模型文件是否齐全。
pub fn opus_mt_dir_present(dir: &Path) -> bool {
    dir.join(ENCODER_FILE).is_file()
        && dir.join(DECODER_FILE).is_file()
        && dir.join(TOKENIZER_FILE).is_file()
        && dir.join(CONFIG_FILE).is_file()
}

/// 判断中英双向离线翻译目录是否齐全（`root/zh-en` 与 `root/en-zh`）。
pub fn opus_mt_bilingual_present(root: &Path) -> bool {
    opus_mt_dir_present(&root.join("zh-en")) && opus_mt_dir_present(&root.join("en-zh"))
}

struct OpusConfig {
    decoder_start_token_id: i64,
    eos_token_id: i64,
    pad_token_id: i64,
}

impl OpusConfig {
    fn load(path: &Path) -> Result<Self, AsrError> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| AsrError::Model(format!("read {}: {e}", path.display())))?;
        let val: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|e| AsrError::Model(format!("parse {}: {e}", path.display())))?;
        let pad_token_id = val["pad_token_id"].as_i64().unwrap_or(65000);
        let decoder_start_token_id = val["decoder_start_token_id"]
            .as_i64()
            .unwrap_or(pad_token_id);
        let eos_token_id = val["eos_token_id"].as_i64().unwrap_or(0);
        Ok(Self {
            decoder_start_token_id,
            eos_token_id,
            pad_token_id,
        })
    }
}

/// 纯 Rust SentencePiece Unigram 分词器（解析 HuggingFace `tokenizer.json`）。
pub struct UnigramTokenizer {
    id_to_piece: Vec<String>,
    piece_to_id_score: FxHashMap<String, (i64, f64)>,
    max_piece_bytes: usize,
    eos_id: i64,
    unk_id: i64,
    pad_id: i64,
    special_ids: Vec<i64>,
}

impl UnigramTokenizer {
    pub fn load(path: &Path) -> Result<Self, AsrError> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| AsrError::Model(format!("read {}: {e}", path.display())))?;
        Self::from_json_str(&raw)
    }

    pub fn from_json_str(raw: &str) -> Result<Self, AsrError> {
        let val: serde_json::Value = serde_json::from_str(raw)
            .map_err(|e| AsrError::Model(format!("parse tokenizer.json: {e}")))?;

        let vocab_arr = val["model"]["vocab"]
            .as_array()
            .ok_or_else(|| AsrError::Model("tokenizer.json missing model.vocab".into()))?;

        let mut id_to_piece = Vec::with_capacity(vocab_arr.len());
        let mut piece_to_id_score =
            FxHashMap::with_capacity_and_hasher(vocab_arr.len(), Default::default());
        let mut max_piece_bytes = 0usize;

        for (idx, item) in vocab_arr.iter().enumerate() {
            let pair = item
                .as_array()
                .ok_or_else(|| AsrError::Model(format!("invalid vocab entry at {idx}")))?;
            let piece = pair
                .first()
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let score = pair.get(1).and_then(|v| v.as_f64()).unwrap_or(-100.0);
            if !piece.is_empty() && !matches!(piece.as_str(), "</s>" | "<unk>" | "<pad>") {
                max_piece_bytes = max_piece_bytes.max(piece.len());
                // 若存在重复词条，保留较高分或首次定义
                piece_to_id_score
                    .entry(piece.clone())
                    .or_insert((idx as i64, score));
            }
            id_to_piece.push(piece);
        }

        let mut eos_id = 0i64;
        let mut unk_id = 1i64;
        let mut pad_id = id_to_piece.len().saturating_sub(1) as i64;
        let mut special_ids = Vec::new();

        if let Some(added) = val["added_tokens"].as_array() {
            for tok in added {
                let Some(id) = tok["id"].as_i64() else {
                    continue;
                };
                let content = tok["content"].as_str().unwrap_or("");
                if tok["special"].as_bool().unwrap_or(false) {
                    special_ids.push(id);
                }
                match content {
                    "</s>" => eos_id = id,
                    "<unk>" => unk_id = id,
                    "<pad>" => pad_id = id,
                    _ => {}
                }
            }
        }
        if !special_ids.contains(&eos_id) {
            special_ids.push(eos_id);
        }
        if !special_ids.contains(&unk_id) {
            special_ids.push(unk_id);
        }
        if !special_ids.contains(&pad_id) {
            special_ids.push(pad_id);
        }

        Ok(Self {
            id_to_piece,
            piece_to_id_score,
            max_piece_bytes,
            eos_id,
            unk_id,
            pad_id,
            special_ids,
        })
    }

    /// 按 WhitespaceSplit + Metaspace(`▁`) + Unigram Viterbi 编码并附加 `</s>`。
    pub fn encode(&self, text: &str) -> Vec<i64> {
        let mut ids = Vec::with_capacity(text.len() + 2);
        for word in text.split_whitespace() {
            let mut pref = String::with_capacity(word.len() + METASPACE.len_utf8());
            pref.push(METASPACE);
            pref.push_str(word);
            self.encode_viterbi(&pref, &mut ids);
        }
        ids.push(self.eos_id);
        ids
    }

    fn encode_viterbi(&self, s: &str, out: &mut Vec<i64>) {
        let n = s.len();
        if n == 0 {
            return;
        }
        let mut best_score = vec![f64::NEG_INFINITY; n + 1];
        let mut prev_pos = vec![0usize; n + 1];
        let mut chosen_id = vec![self.unk_id; n + 1];
        best_score[0] = 0.0;

        for (i, ch) in s.char_indices() {
            let base = best_score[i];
            if !base.is_finite() {
                continue;
            }
            let ch_len = ch.len_utf8();
            let mut matched_any = false;
            let mut limit = (i + self.max_piece_bytes).min(n);
            while limit > i && !s.is_char_boundary(limit) {
                limit -= 1;
            }

            // 沿字符边界向后扫描所有命中的 Unigram 词条
            let rest = &s[i..limit];
            for (rel_end, _) in rest
                .char_indices()
                .skip(1)
                .chain(std::iter::once((rest.len(), '\0')))
            {
                let sub = &rest[..rel_end];
                if let Some(&(id, score)) = self.piece_to_id_score.get(sub) {
                    let cand = base + score;
                    let end = i + rel_end;
                    if cand > best_score[end] {
                        best_score[end] = cand;
                        prev_pos[end] = i;
                        chosen_id[end] = id;
                    }
                    matched_any = true;
                }
            }

            // 未命中的单字符以极低分回退为 `<unk>`
            if !matched_any {
                let end = i + ch_len;
                let cand = base + UNK_PENALTY;
                if cand > best_score[end] {
                    best_score[end] = cand;
                    prev_pos[end] = i;
                    chosen_id[end] = self.unk_id;
                }
            }
        }

        // 回溯最优路径，合并连续 `<unk>`
        let mut rev = Vec::new();
        let mut pos = n;
        while pos > 0 {
            rev.push(chosen_id[pos]);
            pos = prev_pos[pos];
        }
        rev.reverse();
        let mut last_was_unk = false;
        for id in rev {
            if id == self.unk_id {
                if !last_was_unk {
                    out.push(id);
                }
                last_was_unk = true;
            } else {
                out.push(id);
                last_was_unk = false;
            }
        }
    }

    /// 将解码出的 token ID 序列还原为自然文本。
    pub fn decode(&self, ids: &[i64], target_is_zh: bool) -> String {
        let mut raw = String::new();
        for &id in ids {
            if self.special_ids.contains(&id) || id == self.pad_id {
                continue;
            }
            if let Ok(u) = usize::try_from(id) {
                if let Some(piece) = self.id_to_piece.get(u) {
                    raw.push_str(piece);
                }
            }
        }
        let replaced = raw.replace(METASPACE, " ");
        let trimmed = replaced.trim();
        if target_is_zh {
            clean_zh_spaces(trimmed)
        } else {
            clean_en_spaces(trimmed)
        }
    }
}

/// 清理中文译文中汉字与全角标点之间多余的 Metaspace 空格，同时保留英文词间空格。
fn clean_zh_spaces(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == ' ' {
            let prev = out.chars().last();
            let next = chars.get(i + 1).copied();
            let keep = matches!((prev, next), (Some(a), Some(b)) if a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric());
            if keep {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn clean_en_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

struct KvTensor {
    shape: [usize; 4],
    data: Vec<f32>,
}

struct OpusSessions {
    encoder: Session,
    decoder: Session,
}

struct DecoderLayout {
    num_layers: usize,
    num_heads: usize,
    head_dim: usize,
    has_use_cache_branch: bool,
    past_names: Vec<String>,
    present_names: Vec<String>,
}

/// 单方向 OPUS-MT 离线翻译会话（如 `zh-en` 或 `en-zh`）。
pub struct OpusMtModel {
    sessions: Mutex<OpusSessions>,
    tokenizer: UnigramTokenizer,
    config: OpusConfig,
    layout: DecoderLayout,
    target_is_zh: bool,
    model_dir: PathBuf,
}

impl OpusMtModel {
    pub fn open(
        model_dir: &Path,
        ort_hint_dir: &Path,
        target_is_zh: bool,
        threads: usize,
    ) -> Result<Self, AsrError> {
        if !opus_mt_dir_present(model_dir) {
            return Err(AsrError::ModelMissing(model_dir.display().to_string()));
        }
        let config = OpusConfig::load(&model_dir.join(CONFIG_FILE))?;
        let tokenizer = UnigramTokenizer::load(&model_dir.join(TOKENIZER_FILE))?;
        let env =
            tj_lm::ensure_ort_env(ort_hint_dir).map_err(|e| AsrError::Runtime(e.to_string()))?;

        let enc_builder = crate::speech_session(&env, threads)?;
        let encoder = crate::open_graph(enc_builder, &model_dir.join(ENCODER_FILE))?;
        let dec_builder = crate::speech_session(&env, threads)?;
        let decoder = crate::open_graph(dec_builder, &model_dir.join(DECODER_FILE))?;

        let layout = inspect_decoder_layout(&decoder)?;

        Ok(Self {
            sessions: Mutex::new(OpusSessions { encoder, decoder }),
            tokenizer,
            config,
            layout,
            target_is_zh,
            model_dir: model_dir.to_path_buf(),
        })
    }

    pub fn model_dir(&self) -> &Path {
        &self.model_dir
    }

    /// 翻译单段文本（纯本地贪心解码 + KV-Cache 增量复用 + 轻度重复检测）。
    pub fn translate(&self, text: &str) -> Result<String, AsrError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        let input_ids = self.tokenizer.encode(trimmed);
        let src_len = input_ids.len().min(256);
        let mut src_ids = input_ids[..src_len].to_vec();
        if src_ids.last() != Some(&self.config.eos_token_id) {
            *src_ids.last_mut().unwrap() = self.config.eos_token_id;
        }
        let attention_mask = vec![1i64; src_len];

        let mut guard = self
            .sessions
            .lock()
            .map_err(|_| AsrError::Runtime("opus-mt session lock poisoned".into()))?;

        // 1. Encoder 前向
        let enc_ids_val = TensorRef::from_array_view(([1usize, src_len], src_ids.as_slice()))
            .map_err(|e| AsrError::Runtime(e.to_string()))?;
        let enc_mask_val =
            TensorRef::from_array_view(([1usize, src_len], attention_mask.as_slice()))
                .map_err(|e| AsrError::Runtime(e.to_string()))?;

        let (enc_shape, enc_hidden): ([usize; 3], Vec<f32>) = {
            let outputs = guard
                .encoder
                .run(ort::inputs![
                    "input_ids" => enc_ids_val,
                    "attention_mask" => enc_mask_val,
                ])
                .map_err(|e| AsrError::Runtime(format!("opus-mt encoder: {e}")))?;
            let (shape, data) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| AsrError::Runtime(format!("opus-mt encoder output: {e}")))?;
            if shape.len() != 3 {
                return Err(AsrError::Model(format!(
                    "unexpected encoder output rank {}",
                    shape.len()
                )));
            }
            (
                [shape[0] as usize, shape[1] as usize, shape[2] as usize],
                data.to_vec(),
            )
        };

        // 2. 初始化空的 past_key_values（4 * num_layers 个张量）
        let n_kv = self.layout.num_layers * 4;
        let empty_shape = [1usize, self.layout.num_heads, 0usize, self.layout.head_dim];
        let mut past_kv: Vec<KvTensor> = (0..n_kv)
            .map(|_| KvTensor {
                shape: empty_shape,
                data: Vec::new(),
            })
            .collect();

        let max_new_tokens = (src_len * 3 + 24).clamp(32, 160);
        let mut current_id = self.config.decoder_start_token_id;
        let mut generated: Vec<i64> = Vec::with_capacity(max_new_tokens);

        for step in 0..max_new_tokens {
            let use_cache = step > 0;
            let dec_id_arr = [current_id];
            let use_cache_arr = [use_cache];

            let mut inputs: Vec<(Cow<'_, str>, SessionInputValue<'_>)> =
                Vec::with_capacity(n_kv + 4);
            inputs.push((
                Cow::Borrowed("encoder_attention_mask"),
                SessionInputValue::from(
                    TensorRef::from_array_view(([1usize, src_len], attention_mask.as_slice()))
                        .map_err(|e| AsrError::Runtime(e.to_string()))?,
                ),
            ));
            inputs.push((
                Cow::Borrowed("input_ids"),
                SessionInputValue::from(
                    TensorRef::from_array_view(([1usize, 1usize], dec_id_arr.as_slice()))
                        .map_err(|e| AsrError::Runtime(e.to_string()))?,
                ),
            ));
            inputs.push((
                Cow::Borrowed("encoder_hidden_states"),
                SessionInputValue::from(
                    TensorRef::from_array_view((enc_shape, enc_hidden.as_slice()))
                        .map_err(|e| AsrError::Runtime(e.to_string()))?,
                ),
            ));
            for (idx, name) in self.layout.past_names.iter().enumerate() {
                let kv = &past_kv[idx];
                let t = Tensor::from_array((kv.shape, kv.data.clone()))
                    .map_err(|e| AsrError::Runtime(format!("kv input {name}: {e}")))?;
                inputs.push((Cow::Borrowed(name.as_str()), SessionInputValue::from(t)));
            }
            if self.layout.has_use_cache_branch {
                inputs.push((
                    Cow::Borrowed("use_cache_branch"),
                    SessionInputValue::from(
                        TensorRef::from_array_view(([1usize], use_cache_arr.as_slice()))
                            .map_err(|e| AsrError::Runtime(e.to_string()))?,
                    ),
                ));
            }

            let (next_token, next_past) = {
                let outputs = guard
                    .decoder
                    .run(inputs)
                    .map_err(|e| AsrError::Runtime(format!("opus-mt decoder step {step}: {e}")))?;

                let (logits_shape, logits) = outputs["logits"]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| AsrError::Runtime(format!("opus-mt logits: {e}")))?;
                let vocab = *logits_shape.last().unwrap_or(&0) as usize;
                if vocab == 0 || logits.len() < vocab {
                    return Err(AsrError::Model("empty opus-mt logits".into()));
                }
                let row = &logits[logits.len() - vocab..];
                let next_token = argmax_filtered(row, self.config.pad_token_id, &generated);

                let mut updated = Vec::with_capacity(n_kv);
                for (idx, pres_name) in self.layout.present_names.iter().enumerate() {
                    let is_encoder_kv = (idx % 4) >= 2;
                    if use_cache && is_encoder_kv {
                        // merged 模型在 use_cache_branch=true 时 encoder KV 不重算，直接沿用第 0 步缓存
                        updated.push(None);
                    } else {
                        let (s, d) = outputs[pres_name.as_str()]
                            .try_extract_tensor::<f32>()
                            .map_err(|e| {
                                AsrError::Runtime(format!("opus-mt present {pres_name}: {e}"))
                            })?;
                        updated.push(Some(KvTensor {
                            shape: [s[0] as usize, s[1] as usize, s[2] as usize, s[3] as usize],
                            data: d.to_vec(),
                        }));
                    }
                }
                (next_token, updated)
            };

            for (slot, maybe_new) in past_kv.iter_mut().zip(next_past.into_iter()) {
                if let Some(new_kv) = maybe_new {
                    *slot = new_kv;
                }
            }

            if next_token == self.config.eos_token_id {
                break;
            }
            generated.push(next_token);
            if has_degenerate_loop(&generated) {
                trim_degenerate_tail(&mut generated);
                break;
            }
            current_id = next_token;
        }

        Ok(self.tokenizer.decode(&generated, self.target_is_zh))
    }
}

fn inspect_decoder_layout(decoder: &Session) -> Result<DecoderLayout, AsrError> {
    let mut past_names = Vec::new();
    let mut has_use_cache_branch = false;
    let mut num_heads = 8usize;
    let mut head_dim = 64usize;

    for inp in decoder.inputs() {
        let name = inp.name();
        if name == "use_cache_branch" {
            has_use_cache_branch = true;
        } else if name.starts_with("past_key_values.") {
            if past_names.is_empty() {
                if let Some(shape) = inp.dtype().tensor_shape() {
                    if shape.len() == 4 {
                        if shape[1] > 0 {
                            num_heads = shape[1] as usize;
                        }
                        if shape[3] > 0 {
                            head_dim = shape[3] as usize;
                        }
                    }
                }
            }
            past_names.push(name.to_string());
        }
    }

    if past_names.is_empty() || past_names.len() % 4 != 0 {
        return Err(AsrError::Model(format!(
            "unexpected opus-mt past_key_values count: {}",
            past_names.len()
        )));
    }
    let num_layers = past_names.len() / 4;
    // 确保按层号和 decoder.key/value、encoder.key/value 固定顺序排列
    let mut ordered_past = Vec::with_capacity(past_names.len());
    let mut ordered_present = Vec::with_capacity(past_names.len());
    for layer in 0..num_layers {
        for suffix in [
            "decoder.key",
            "decoder.value",
            "encoder.key",
            "encoder.value",
        ] {
            ordered_past.push(format!("past_key_values.{layer}.{suffix}"));
            ordered_present.push(format!("present.{layer}.{suffix}"));
        }
    }

    Ok(DecoderLayout {
        num_layers,
        num_heads,
        head_dim,
        has_use_cache_branch,
        past_names: ordered_past,
        present_names: ordered_present,
    })
}

fn argmax_filtered(logits: &[f32], pad_id: i64, generated: &[i64]) -> i64 {
    // 禁止输出 `<pad>`；若连续 3 次同一个 token 也禁止再选它，防止死循环
    let ban_repeat = if generated.len() >= 3
        && generated[generated.len() - 1] == generated[generated.len() - 2]
        && generated[generated.len() - 2] == generated[generated.len() - 3]
    {
        Some(generated[generated.len() - 1])
    } else {
        None
    };

    let mut best_id = 0i64;
    let mut best_val = f32::NEG_INFINITY;
    for (idx, &v) in logits.iter().enumerate() {
        let id = idx as i64;
        if id == pad_id || ban_repeat == Some(id) {
            continue;
        }
        if v > best_val {
            best_val = v;
            best_id = id;
        }
    }
    best_id
}

fn has_degenerate_loop(tokens: &[i64]) -> bool {
    let n = tokens.len();
    for period in 1..=6 {
        let need = period * 4;
        if n >= need {
            let tail = &tokens[n - need..];
            let pat = &tail[..period];
            if tail.chunks_exact(period).all(|c| c == pat) {
                return true;
            }
        }
    }
    false
}

fn trim_degenerate_tail(tokens: &mut Vec<i64>) {
    let n = tokens.len();
    for period in 1..=6 {
        let need = period * 4;
        if n >= need {
            let tail = &tokens[n - need..];
            let pat = &tail[..period];
            if tail.chunks_exact(period).all(|c| c == pat) {
                tokens.truncate(n - period * 3);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unigram_viterbi_encodes_and_decodes_cleanly() {
        let json = r#"{
            "added_tokens": [
                {"id": 0, "special": true, "content": "</s>"},
                {"id": 1, "special": true, "content": "<unk>"},
                {"id": 8, "special": true, "content": "<pad>"}
            ],
            "model": {
                "type": "Unigram",
                "unk_id": 2,
                "vocab": [
                    ["</s>", 0.0],
                    ["<unk>", 0.0],
                    ["▁hello", -2.0],
                    ["▁world", -2.1],
                    ["▁", -4.0],
                    ["今天", -1.5],
                    ["天气", -1.6],
                    ["好", -2.0],
                    ["<pad>", 0.0]
                ]
            }
        }"#;
        let tok = UnigramTokenizer::from_json_str(json).unwrap();
        let ids = tok.encode("hello world");
        assert_eq!(ids, vec![2, 3, 0]);
        assert_eq!(tok.decode(&ids, false), "hello world");

        let zh_ids = tok.encode("今天天气好");
        assert_eq!(zh_ids, vec![4, 5, 6, 7, 0]);
        assert_eq!(tok.decode(&zh_ids, true), "今天天气好");
    }

    #[test]
    fn clean_zh_spaces_keeps_english_word_gap_and_strips_cjk_gaps() {
        assert_eq!(clean_zh_spaces("今 天 天 气 真 好 。"), "今天天气真好。");
        assert_eq!(
            clean_zh_spaces("我 喜 欢 Rust 语 言 和 Visual Studio Code"),
            "我喜欢Rust语言和Visual Studio Code"
        );
    }

    #[test]
    #[ignore = "requires downloaded data/translate/zh-en and en-zh ONNX models"]
    fn opus_mt_live_bilingual_translation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let ort = root.join("neural");
        let zh_en = OpusMtModel::open(&root.join("translate/zh-en"), &ort, false, 4).unwrap();
        let en_zh = OpusMtModel::open(&root.join("translate/en-zh"), &ort, true, 4).unwrap();

        let t0 = std::time::Instant::now();
        let e1 = zh_en.translate("今天天气真不错，我们下午去喝咖啡吧。").unwrap();
        let d1 = t0.elapsed();
        let t1 = std::time::Instant::now();
        let e2 = zh_en.translate("请问会议室在几楼？").unwrap();
        let d2 = t1.elapsed();
        let t2 = std::time::Instant::now();
        let z1 = en_zh
            .translate("The weather is really nice today, let's get coffee this afternoon.")
            .unwrap();
        let d3 = t2.elapsed();
        let t3 = std::time::Instant::now();
        let z2 = en_zh.translate("Please review this pull request when you have time.").unwrap();
        let d4 = t3.elapsed();

        eprintln!("zh->en #1 ({d1:?}): {e1}");
        eprintln!("zh->en #2 ({d2:?}): {e2}");
        eprintln!("en->zh #1 ({d3:?}): {z1}");
        eprintln!("en->zh #2 ({d4:?}): {z2}");

        assert!(!e1.trim().is_empty());
        assert!(!e2.trim().is_empty());
        assert!(!z1.trim().is_empty());
        assert!(!z2.trim().is_empty());
    }
}
