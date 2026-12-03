//! 应用数据目录从旧标识 `com.fineshell.app` 迁移到 `com.zdshell.app`。
//!
//! 在 `tauri::Builder` 创建之前调用：此时本进程还没有打开 WebView 数据目录，
//! 复制不会遇到 EBWebView 的锁文件。新版目录已存在或旧目录不存在时直接跳过，
//! 因此只会执行一次；迁移结果通过返回值交给调用方写日志。

use std::path::{Path, PathBuf};

const NEW_ID: &str = "com.zdshell.app";
const OLD_ID: &str = crate::legacy_compat::LEGACY_APP_ID;

/// 迁移旧目录，返回需要记录到日志的提示信息（失败不阻断启动）。
pub(crate) fn migrate_legacy_app_data() -> Vec<String> {
    let mut messages = Vec::new();
    let Some(data_dir) = dirs::data_dir() else {
        return messages;
    };
    let Some(local_data_dir) = dirs::data_local_dir() else {
        return messages;
    };
    migrate_dir(
        &data_dir.join(OLD_ID),
        &data_dir.join(NEW_ID),
        "应用数据",
        &mut messages,
    );
    migrate_dir(
        &local_data_dir.join(OLD_ID),
        &local_data_dir.join(NEW_ID),
        "本地数据（含登录状态与本地配置）",
        &mut messages,
    );
    if let Some(cache_dir) = dirs::cache_dir() {
        migrate_dir(
            &cache_dir.join(OLD_ID),
            &cache_dir.join(NEW_ID),
            "缓存",
            &mut messages,
        );
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = dirs::home_dir() {
        migrate_dir(
            &home.join("Library/Logs").join(OLD_ID),
            &home.join("Library/Logs").join(NEW_ID),
            "日志",
            &mut messages,
        );
    }
    messages
}

fn migrate_dir(old: &Path, new: &Path, label: &str, messages: &mut Vec<String>) {
    if new.exists() || !old.exists() {
        return;
    }
    // 先复制到临时目录再改名，避免中途失败留下半截的新目录，导致下次启动误判“已迁移”。
    let staging = staging_path(new);
    let _ = std::fs::remove_dir_all(&staging);
    if let Some(parent) = new.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            messages.push(format!("迁移{label}目录失败：无法创建父目录：{error}"));
            return;
        }
    }
    let result = copy_tree(old, &staging).and_then(|()| std::fs::rename(&staging, new));
    match result {
        Ok(()) => messages.push(format!(
            "已从旧版本迁移{label}目录：{} -> {}",
            old.display(),
            new.display()
        )),
        Err(error) => {
            let _ = std::fs::remove_dir_all(&staging);
            messages.push(format!(
                "迁移{label}目录失败（将使用全新目录，旧数据保留在 {}）：{error}",
                old.display()
            ));
        }
    }
}

fn staging_path(new: &Path) -> PathBuf {
    let mut name = new.as_os_str().to_owned();
    name.push(".migrating");
    PathBuf::from(name)
}

fn copy_tree(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target_path = target.join(entry.file_name());
        if file_type.is_dir() {
            copy_tree(&entry.path(), &target_path)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &target_path)?;
        }
        // 符号链接与其它特殊文件跳过：WebView 数据目录里不存在需要保留的符号链接。
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_nested_tree() {
        let root = std::env::temp_dir().join(format!(
            "zdshell-legacy-data-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let old = root.join("old");
        let new = root.join("new");
        std::fs::create_dir_all(old.join("nested")).unwrap();
        std::fs::write(old.join("a.txt"), b"a").unwrap();
        std::fs::write(old.join("nested/b.txt"), b"b").unwrap();

        let mut messages = Vec::new();
        migrate_dir(&old, &new, "测试", &mut messages);

        assert_eq!(std::fs::read(new.join("a.txt")).unwrap(), b"a");
        assert_eq!(std::fs::read(new.join("nested/b.txt")).unwrap(), b"b");
        assert!(!staging_path(&new).exists());
        assert!(messages
            .iter()
            .any(|message| message.contains("已从旧版本迁移")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn skips_when_new_directory_exists() {
        let root = std::env::temp_dir().join(format!(
            "zdshell-legacy-skip-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let old = root.join("old");
        let new = root.join("new");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("a.txt"), b"a").unwrap();

        let mut messages = Vec::new();
        migrate_dir(&old, &new, "测试", &mut messages);

        assert!(!new.join("a.txt").exists());
        assert!(messages.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
