use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(path) = env::var("PATH") {
        for dir in env::split_paths(&path) {
            let cand = dir.join("rc.exe");
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    let sdk_roots = [
        PathBuf::from(r"E:\Windows Kits\10\bin"),
        PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin"),
        PathBuf::from(r"D:\Windows Kits\10\bin"),
    ];
    for root in sdk_roots {
        if let Ok(entries) = std::fs::read_dir(&root) {
            let mut versions: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| p.is_dir())
                .collect();
            versions.sort();
            for ver in versions.into_iter().rev() {
                let cand = ver.join("x64").join("rc.exe");
                if cand.exists() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn emit_build_version() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".to_string());
    println!("cargo:rustc-env=TJ_BUILD_VERSION=v{pkg_ver}");
}

#[path = "../windows_version.rs"]
mod windows_version;

/// 轻量安全精简 CSS：移除块注释与每行首尾空白，保留所有选择器、字符串与 calc() 运算符空格。
fn minify_css_safely(css: &str) -> String {
    let mut no_comments = String::with_capacity(css.len());
    let bytes = css.as_bytes();
    let mut i = 0;
    let mut in_quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            no_comments.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                i += 1;
                no_comments.push(bytes[i] as char);
            } else if b == q {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            in_quote = Some(b);
            no_comments.push(b as char);
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        // 安全按 UTF-8 字符推进
        let ch = css[i..].chars().next().unwrap();
        no_comments.push(ch);
        i += ch.len_utf8();
    }
    let mut out = String::with_capacity(no_comments.len());
    for line in no_comments.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    out
}

fn assemble_settings_ui(manifest_dir: &Path, out_dir: &Path) {
    let ui_dir = manifest_dir.join("ui");
    let template_path = ui_dir.join("template.html");
    println!("cargo:rerun-if-changed=ui/template.html");
    println!("cargo:rerun-if-changed=ui/styles");
    println!("cargo:rerun-if-changed=ui/scripts");

    let read_sorted_dir = |subdir: &str, ext: &str| -> String {
        let dir = ui_dir.join(subdir);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", dir.display()))
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some(ext))
            .collect();
        files.sort();
        let mut combined = String::new();
        for f in files {
            let rel = f.strip_prefix(manifest_dir).unwrap_or(&f);
            println!("cargo:rerun-if-changed={}", rel.display().to_string().replace('\\', "/"));
            let text = std::fs::read_to_string(&f)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", f.display()));
            combined.push_str(&text);
            if !combined.ends_with('\n') {
                combined.push('\n');
            }
        }
        combined
    };

    let template = std::fs::read_to_string(&template_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", template_path.display()));
    let styles = minify_css_safely(&read_sorted_dir("styles", "css"));
    let scripts = read_sorted_dir("scripts", "js");
    let html = template
        .replacen("/* __INLINE_STYLES__ */\n", &styles, 1)
        .replacen("/* __INLINE_STYLES__ */\r\n", &styles, 1)
        .replacen("/* __INLINE_SCRIPTS__ */\n", &scripts, 1)
        .replacen("/* __INLINE_SCRIPTS__ */\r\n", &scripts, 1);
    assert!(
        !html.contains("__INLINE_STYLES__") && !html.contains("__INLINE_SCRIPTS__"),
        "ui/template.html inline markers were not replaced"
    );
    std::fs::write(out_dir.join("index.html"), html)
        .expect("failed to write assembled settings index.html");
}

fn main() {
    emit_build_version();
    println!("cargo:rerun-if-changed=res/tj_settings.rc");
    println!("cargo:rerun-if-changed=../tj-win-svc/res/tongjia_logo.ico");

    let rc = find_rc_exe().expect("cannot find Windows SDK rc.exe to embed app icon");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    assemble_settings_ui(&manifest_dir, &out_dir);
    let res_path = out_dir.join("tj_settings.res");
    let rc_file = manifest_dir.join("res").join("tj_settings.rc");

    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/c65001")
        .arg("/fo")
        .arg(&res_path)
        .arg(windows_version::render(&rc_file, &out_dir))
        .current_dir(Path::new(&manifest_dir).join("res"))
        .status()
        .expect("failed to execute rc.exe");
    assert!(status.success(), "rc.exe failed with {:?}", status);
    println!("cargo:rustc-link-arg={}", res_path.display());
}
