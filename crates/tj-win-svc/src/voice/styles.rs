//! 自定义 AI 风格包与按应用进程自动绑定（存于 `%APPDATA%\Tongjia\ai_styles.json`，零上传）。
//!
//! - 每套风格包包含 `id`、`name`、`prompt` 以及可选的绑定应用列表 `apps`（如 `["WeChat.exe", "Code.exe"]`）；
//! - 口述润色时优先按当前前台进程名匹配绑定风格包；
//! - `Alt + Q` 选区文字 AI 快捷指令条也会把用户自定义风格包作为可选快捷动作展示。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_STYLE_PACKS: usize = 24;
const MAX_PROMPT_CHARS: usize = 800;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiStylePack {
    pub id: String,
    pub name: String,
    pub prompt: String,
    #[serde(default)]
    pub apps: Vec<String>,
}

pub struct AiStyleStore {
    path: PathBuf,
    items: Mutex<Vec<AiStylePack>>,
}

impl AiStyleStore {
    pub fn open(path: PathBuf) -> Self {
        let items = load_from_disk(&path);
        Self {
            path,
            items: Mutex::new(items),
        }
    }

    pub fn list(&self) -> Vec<AiStylePack> {
        self.items.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn save_all(&self, raw_items: Vec<AiStylePack>) -> Result<Vec<AiStylePack>, String> {
        let cleaned = sanitize_packs(raw_items);
        save_to_disk(&self.path, &cleaned)?;
        if let Ok(mut g) = self.items.lock() {
            *g = cleaned.clone();
        }
        Ok(cleaned)
    }

    /// 按前台进程名匹配第一条绑定的自定义风格包（忽略大小写与 `.exe` 后缀差异）。
    pub fn match_for_app(&self, exe_name: Option<&str>) -> Option<AiStylePack> {
        let target = normalize_exe_stem(exe_name?)?;
        let guard = self.items.lock().ok()?;
        guard.iter().find(|pack| {
            pack.apps
                .iter()
                .filter_map(|a| normalize_exe_stem(a))
                .any(|stem| stem == target)
        }).cloned()
    }
}

pub fn normalize_exe_stem(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let file_part = trimmed
        .rsplit(|c| c == '\\' || c == '/')
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_ascii_lowercase();
    let stem = file_part.strip_suffix(".exe").unwrap_or(&file_part).trim();
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

pub fn sanitize_packs(raw_items: Vec<AiStylePack>) -> Vec<AiStylePack> {
    let mut out = Vec::new();
    for (idx, item) in raw_items.into_iter().enumerate() {
        if out.len() >= MAX_STYLE_PACKS {
            break;
        }
        let name: String = item.name.trim().chars().take(24).collect();
        let prompt: String = item.prompt.trim().chars().take(MAX_PROMPT_CHARS).collect();
        if name.is_empty() || prompt.is_empty() {
            continue;
        }
        let id = if item.id.trim().is_empty() {
            format!("style-{}", idx + 1)
        } else {
            item.id
                .trim()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                .take(40)
                .collect()
        };
        let id = if id.is_empty() {
            format!("style-{}", idx + 1)
        } else {
            id
        };
        let mut apps = Vec::new();
        for app in item.apps {
            let clean = app.trim();
            if !clean.is_empty()
                && !apps
                    .iter()
                    .any(|x: &String| x.eq_ignore_ascii_case(clean))
            {
                apps.push(clean.chars().take(48).collect());
            }
            if apps.len() >= 12 {
                break;
            }
        }
        out.push(AiStylePack {
            id,
            name,
            prompt,
            apps,
        });
    }
    out
}

fn load_from_disk(path: &Path) -> Vec<AiStylePack> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<AiStylePack>>(&raw)
        .map(sanitize_packs)
        .unwrap_or_default()
}

fn save_to_disk(path: &Path, items: &[AiStylePack]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败：{e}"))?;
    }
    let body = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("写入风格包失败：{e}"))?;
    let _ = std::fs::remove_file(path);
    std::fs::rename(&tmp, path).map_err(|e| format!("保存风格包失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_pack_matches_exe_case_insensitively_with_or_without_suffix() {
        let dir = std::env::temp_dir().join(format!("tj-styles-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = AiStyleStore::open(dir.join("ai_styles.json"));
        let saved = store
            .save_all(vec![
                AiStylePack {
                    id: "dev".into(),
                    name: "英文 PR".into(),
                    prompt: "改写为地道简洁的 GitHub PR 英文评论".into(),
                    apps: vec!["Code.exe".into(), "cursor".into()],
                },
                AiStylePack {
                    id: "chat".into(),
                    name: "微信朋友".into(),
                    prompt: "自然口语，短句不加句号".into(),
                    apps: vec!["WeChat".into()],
                },
            ])
            .unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(
            store.match_for_app(Some("code.exe")).unwrap().id,
            "dev"
        );
        assert_eq!(
            store.match_for_app(Some("C:\\Users\\a\\Cursor.EXE")).unwrap().id,
            "dev"
        );
        assert_eq!(
            store.match_for_app(Some("WeChat.exe")).unwrap().id,
            "chat"
        );
        assert!(store.match_for_app(Some("notepad.exe")).is_none());

        // Reload persistence check
        let reloaded = AiStyleStore::open(dir.join("ai_styles.json"));
        assert_eq!(reloaded.list().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
