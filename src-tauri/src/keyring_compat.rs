//! 系统凭据库服务名从 `com.fineshell.app.*` 迁移到 `com.zdshell.app.*` 的兼容层。
//!
//! 写入一律用新服务名；读取时若新服务名没有条目，回退读一次旧服务名，并把值复制到
//! 新服务名下（保留旧条目，升级后仍可回滚）。删除时两边都删，避免回退读取把已删除的
//! 凭据重新带回来。

const APP_ID: &str = "com.zdshell.app";
const LEGACY_APP_ID: &str = "com.fineshell.app";

fn legacy_entry(service: &str, account: &str) -> Option<Result<keyring::Entry, keyring::Error>> {
    // 冒烟测试使用独立的服务名后缀，禁止回退到真实用户的旧凭据。
    if std::env::var_os("ZDSHELL_DISABLE_LEGACY_KEYRING").is_some() {
        return None;
    }
    service
        .strip_prefix(APP_ID)
        .map(|suffix| format!("{LEGACY_APP_ID}{suffix}"))
        .map(|legacy| keyring::Entry::new(&legacy, account))
}

/// 先读新服务名，未命中时回退旧服务名；命中旧条目时复制到新服务名后返回。
pub(crate) fn get(
    entry: &keyring::Entry,
    service: &str,
    account: &str,
) -> Result<Option<String>, keyring::Error> {
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => match legacy_entry(service, account) {
            Some(Ok(legacy)) => match legacy.get_password() {
                Ok(value) => {
                    // 复制失败不影响本次读取，下次启动会再试。
                    let _ = entry.set_password(&value);
                    Ok(Some(value))
                }
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(error),
            },
            // 旧服务名不可用时按“没有旧条目”处理。
            _ => Ok(None),
        },
        Err(error) => Err(error),
    }
}

/// 删除新服务名下的条目，同时清掉旧服务名下的同名条目。
pub(crate) fn delete(
    entry: &keyring::Entry,
    service: &str,
    account: &str,
) -> Result<(), keyring::Error> {
    let result = entry.delete_credential();
    if let Some(Ok(legacy)) = legacy_entry(service, account) {
        let _ = legacy.delete_credential();
    }
    result
}
