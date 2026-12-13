use std::path::{Path, PathBuf};

/// MinGW 的 windres 无法打开包含非 ASCII 字符的路径（例如中文项目目录）。
/// 在这种情况下，把图标复制到一个纯 ASCII 的临时路径再交给 tauri-build。
fn ascii_icon_copy(icon: &Path) -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from),
        Some(std::env::temp_dir()),
        Some(PathBuf::from(r"C:\ProgramData")),
    ];
    for base in candidates.into_iter().flatten() {
        if !base.to_string_lossy().is_ascii() {
            continue;
        }
        let dir = base.join("snapflow-build");
        if std::fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let dst = dir.join("icon.ico");
        if std::fs::copy(icon, &dst).is_ok() && dst.to_string_lossy().is_ascii() {
            return Some(dst);
        }
    }
    None
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon = manifest_dir.join("icons").join("icon.ico");

    let mut windows = tauri_build::WindowsAttributes::new();
    if !icon.to_string_lossy().is_ascii() {
        if let Some(ascii) = ascii_icon_copy(&icon) {
            windows = windows.window_icon_path(ascii);
        }
    }

    let attrs = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(attrs).expect("failed to run tauri-build");
}
