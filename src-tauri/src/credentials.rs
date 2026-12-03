#![allow(deprecated)] // from_message 兼容层，待内部模块改为结构化错误后移除。

use crate::keyring_compat;

const SSH_PASSWORD_SERVICE: &str = "com.zdshell.app.ssh";
const SSH_PRIVATE_KEY_PASSPHRASE_SERVICE: &str = "com.zdshell.app.ssh-key-passphrase";
const PROXY_PASSWORD_SERVICE: &str = "com.zdshell.app.proxy";
const AI_API_KEY_SERVICE: &str = "com.zdshell.app.ai-api-key";
const AI_API_KEY_ACCOUNT: &str = "default";

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CredentialProbe {
    kind: String,
    owner_id: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CredentialProbeResult {
    kind: String,
    owner_id: String,
    exists: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CopyHostCredentialsResult {
    password_copied: bool,
    passphrase_copied: bool,
}

fn password_entry(host_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SSH_PASSWORD_SERVICE, host_id)
        .map_err(|error| format!("无法访问系统凭据库：{error}"))
}

fn private_key_passphrase_entry(host_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SSH_PRIVATE_KEY_PASSPHRASE_SERVICE, host_id)
        .map_err(|error| format!("无法访问系统凭据库：{error}"))
}

fn proxy_password_entry(proxy_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(PROXY_PASSWORD_SERVICE, proxy_id)
        .map_err(|error| format!("无法访问系统凭据库：{error}"))
}

fn backup_credential_service(kind: &str) -> Result<&'static str, String> {
    match kind {
        "hostPassword" => Ok(SSH_PASSWORD_SERVICE),
        "privateKeyPassphrase" => Ok(SSH_PRIVATE_KEY_PASSPHRASE_SERVICE),
        "proxyPassword" => Ok(PROXY_PASSWORD_SERVICE),
        _ => Err("不支持的凭据类型".to_string()),
    }
}

fn backup_credential_entry(kind: &str, owner_id: &str) -> Result<keyring::Entry, String> {
    match kind {
        "hostPassword" => password_entry(owner_id),
        "privateKeyPassphrase" => private_key_passphrase_entry(owner_id),
        "proxyPassword" => proxy_password_entry(owner_id),
        _ => Err("不支持的凭据类型".to_string()),
    }
}

pub(crate) fn read_backup_credential(kind: &str, owner_id: &str) -> Result<Option<String>, String> {
    let service = backup_credential_service(kind)?;
    let entry = backup_credential_entry(kind, owner_id)?;
    keyring_compat::get(&entry, service, owner_id)
        .map_err(|error| format!("读取系统凭据失败：{error}"))
}

pub(crate) fn restore_backup_credential(
    kind: &str,
    owner_id: &str,
    value: &str,
) -> Result<(), String> {
    if owner_id.trim().is_empty() || value.is_empty() {
        return Err("凭据归属标识和值不能为空".to_string());
    }
    let entry = backup_credential_entry(kind, owner_id)?;
    changed_for_sync(
        entry
            .set_password(value)
            .map_err(|error| format!("恢复系统凭据失败：{error}")),
    )
}

pub(crate) fn delete_backup_credential(kind: &str, owner_id: &str) -> Result<(), String> {
    let service = backup_credential_service(kind)?;
    changed_for_sync(
        match keyring_compat::delete(&backup_credential_entry(kind, owner_id)?, service, owner_id) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!("删除系统凭据失败：{error}")),
        },
    )
}

fn ai_api_key_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(AI_API_KEY_SERVICE, AI_API_KEY_ACCOUNT)
        .map_err(|error| format!("无法访问系统凭据库：{error}"))
}

pub(crate) fn get_ai_api_key_optional() -> Result<Option<String>, String> {
    match keyring_compat::get(&ai_api_key_entry()?, AI_API_KEY_SERVICE, AI_API_KEY_ACCOUNT) {
        Ok(value) => Ok(value),
        Err(error) => Err(format!("读取 AI API Key 失败：{error}")),
    }
}

pub(crate) fn get_private_key_passphrase(host_id: &str) -> Result<Option<String>, String> {
    match keyring_compat::get(
        &private_key_passphrase_entry(host_id)?,
        SSH_PRIVATE_KEY_PASSPHRASE_SERVICE,
        host_id,
    ) {
        Ok(value) => Ok(value),
        Err(error) => Err(format!("读取私钥口令失败：{error}")),
    }
}

pub(crate) fn get_host_password(host_id: &str) -> Result<String, String> {
    match keyring_compat::get(&password_entry(host_id)?, SSH_PASSWORD_SERVICE, host_id) {
        Ok(Some(password)) => Ok(password),
        Ok(None) | Err(keyring::Error::NoEntry) => Err("未找到该主机的登录密码".to_string()),
        Err(error) => Err(format!("读取登录密码失败：{error}")),
    }
}

pub(crate) fn get_proxy_password(proxy_id: &str) -> Result<String, String> {
    match keyring_compat::get(
        &proxy_password_entry(proxy_id)?,
        PROXY_PASSWORD_SERVICE,
        proxy_id,
    ) {
        Ok(Some(password)) => Ok(password),
        Ok(None) | Err(keyring::Error::NoEntry) => Err("未找到该代理的认证密码".to_string()),
        Err(error) => Err(format!("读取代理密码失败：{error}")),
    }
}

fn validate_copy_ids(source_host_id: &str, target_host_id: &str) -> Result<(), String> {
    if source_host_id.trim().is_empty() || target_host_id.trim().is_empty() {
        return Err("源主机标识和目标主机标识不能为空".to_string());
    }
    if source_host_id == target_host_id {
        return Err("源主机和目标主机标识不能相同".to_string());
    }
    Ok(())
}

fn copy_optional_credential(
    source: keyring::Entry,
    source_service: &str,
    account: &str,
    target: keyring::Entry,
    credential_name: &str,
) -> Result<bool, String> {
    match keyring_compat::get(&source, source_service, account) {
        Ok(Some(value)) => target
            .set_password(&value)
            .map(|_| true)
            .map_err(|error| format!("复制{credential_name}失败：{error}")),
        Ok(None) => Ok(false),
        Err(error) => Err(format!("读取{credential_name}失败：{error}")),
    }
}

fn copy_host_credentials_inner(
    source_host_id: String,
    target_host_id: String,
) -> Result<CopyHostCredentialsResult, String> {
    validate_copy_ids(&source_host_id, &target_host_id)?;

    let password_copied = copy_optional_credential(
        password_entry(&source_host_id)?,
        SSH_PASSWORD_SERVICE,
        &source_host_id,
        password_entry(&target_host_id)?,
        "登录密码",
    )?;
    let passphrase_result = (|| {
        copy_optional_credential(
            private_key_passphrase_entry(&source_host_id)?,
            SSH_PRIVATE_KEY_PASSPHRASE_SERVICE,
            &source_host_id,
            private_key_passphrase_entry(&target_host_id)?,
            "私钥口令",
        )
    })();
    let passphrase_copied = match passphrase_result {
        Ok(copied) => copied,
        Err(error) => {
            if password_copied {
                if let Ok(entry) = password_entry(&target_host_id) {
                    let _ = entry.delete_credential();
                }
            }
            return Err(error);
        }
    };

    Ok(CopyHostCredentialsResult {
        password_copied,
        passphrase_copied,
    })
}

fn credential_exists(probe: &CredentialProbe) -> Result<bool, String> {
    if probe.owner_id.trim().is_empty() {
        return Err("凭据归属标识不能为空".to_string());
    }
    let (service, entry) = match probe.kind.as_str() {
        "hostPassword" => (SSH_PASSWORD_SERVICE, password_entry(&probe.owner_id)?),
        "privateKeyPassphrase" => (
            SSH_PRIVATE_KEY_PASSPHRASE_SERVICE,
            private_key_passphrase_entry(&probe.owner_id)?,
        ),
        "proxyPassword" => (
            PROXY_PASSWORD_SERVICE,
            proxy_password_entry(&probe.owner_id)?,
        ),
        _ => return Err("不支持的凭据类型".to_string()),
    };
    match keyring_compat::get(&entry, service, &probe.owner_id) {
        Ok(exists) => Ok(exists.is_some()),
        Err(error) => Err(format!("检查系统凭据失败：{error}")),
    }
}

fn inspect_credentials_inner(
    probes: Vec<CredentialProbe>,
) -> Result<Vec<CredentialProbeResult>, String> {
    probes
        .into_iter()
        .map(|probe| {
            let exists = credential_exists(&probe)?;
            Ok(CredentialProbeResult {
                kind: probe.kind,
                owner_id: probe.owner_id,
                exists,
            })
        })
        .collect()
}

fn store_host_password_inner(host_id: String, password: String) -> Result<(), String> {
    if host_id.trim().is_empty() || password.is_empty() {
        return Err("主机标识和密码不能为空".to_string());
    }

    password_entry(&host_id)?
        .set_password(&password)
        .map_err(|error| format!("保存登录密码失败：{error}"))
}

fn delete_host_password_inner(host_id: String) -> Result<(), String> {
    match keyring_compat::delete(&password_entry(&host_id)?, SSH_PASSWORD_SERVICE, &host_id) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("删除登录密码失败：{error}")),
    }
}

fn store_private_key_passphrase_inner(host_id: String, passphrase: String) -> Result<(), String> {
    if host_id.trim().is_empty() || passphrase.is_empty() {
        return Err("主机标识和私钥口令不能为空".to_string());
    }

    private_key_passphrase_entry(&host_id)?
        .set_password(&passphrase)
        .map_err(|error| format!("保存私钥口令失败：{error}"))
}

fn delete_private_key_passphrase_inner(host_id: String) -> Result<(), String> {
    match keyring_compat::delete(
        &private_key_passphrase_entry(&host_id)?,
        SSH_PRIVATE_KEY_PASSPHRASE_SERVICE,
        &host_id,
    ) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("删除私钥口令失败：{error}")),
    }
}

fn store_proxy_password_inner(proxy_id: String, password: String) -> Result<(), String> {
    if proxy_id.trim().is_empty() || password.is_empty() {
        return Err("代理标识和密码不能为空".to_string());
    }

    proxy_password_entry(&proxy_id)?
        .set_password(&password)
        .map_err(|error| format!("保存代理密码失败：{error}"))
}

fn delete_proxy_password_inner(proxy_id: String) -> Result<(), String> {
    match keyring_compat::delete(
        &proxy_password_entry(&proxy_id)?,
        PROXY_PASSWORD_SERVICE,
        &proxy_id,
    ) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("删除代理密码失败：{error}")),
    }
}

fn store_ai_api_key_inner(api_key: String) -> Result<(), String> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        return Err("AI API Key 不能为空".to_string());
    }
    if api_key.len() > 8_192 || api_key.chars().any(char::is_control) {
        return Err("AI API Key 格式无效".to_string());
    }
    ai_api_key_entry()?
        .set_password(api_key)
        .map_err(|error| format!("保存 AI API Key 失败：{error}"))
}

fn delete_ai_api_key_inner() -> Result<(), String> {
    match keyring_compat::delete(&ai_api_key_entry()?, AI_API_KEY_SERVICE, AI_API_KEY_ACCOUNT) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("删除 AI API Key 失败：{error}")),
    }
}

fn ai_api_key_status_inner() -> Result<bool, String> {
    match keyring_compat::get(&ai_api_key_entry()?, AI_API_KEY_SERVICE, AI_API_KEY_ACCOUNT) {
        Ok(exists) => Ok(exists.is_some()),
        Err(error) => Err(format!("检查 AI API Key 失败：{error}")),
    }
}

static SYNC_CREDENTIAL_GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub(crate) fn sync_credential_generation() -> u64 {
    SYNC_CREDENTIAL_GENERATION.load(std::sync::atomic::Ordering::SeqCst)
}

fn changed_for_sync<T>(result: Result<T, String>) -> Result<T, String> {
    SYNC_CREDENTIAL_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    result
}

fn structured<T>(
    operation: &'static str,
    result: Result<T, String>,
) -> crate::protocol::CommandResult<T> {
    result.map_err(|error| crate::protocol::CommandError::from_message(operation, error))
}

#[tauri::command]
pub(crate) fn copy_host_credentials(
    source_host_id: String,
    target_host_id: String,
) -> crate::protocol::CommandResult<CopyHostCredentialsResult> {
    structured(
        "copy_host_credentials",
        changed_for_sync(copy_host_credentials_inner(source_host_id, target_host_id)),
    )
}

#[tauri::command]
pub(crate) fn inspect_credentials(
    probes: Vec<CredentialProbe>,
) -> crate::protocol::CommandResult<Vec<CredentialProbeResult>> {
    structured("inspect_credentials", inspect_credentials_inner(probes))
}

#[tauri::command]
pub(crate) fn store_host_password(
    host_id: String,
    password: String,
) -> crate::protocol::CommandResult<()> {
    structured(
        "store_host_password",
        changed_for_sync(store_host_password_inner(host_id, password)),
    )
}

#[tauri::command]
pub(crate) fn delete_host_password(host_id: String) -> crate::protocol::CommandResult<()> {
    structured(
        "delete_host_password",
        changed_for_sync(delete_host_password_inner(host_id)),
    )
}

#[tauri::command]
pub(crate) fn store_private_key_passphrase(
    host_id: String,
    passphrase: String,
) -> crate::protocol::CommandResult<()> {
    structured(
        "store_private_key_passphrase",
        changed_for_sync(store_private_key_passphrase_inner(host_id, passphrase)),
    )
}

#[tauri::command]
pub(crate) fn delete_private_key_passphrase(host_id: String) -> crate::protocol::CommandResult<()> {
    structured(
        "delete_private_key_passphrase",
        changed_for_sync(delete_private_key_passphrase_inner(host_id)),
    )
}

#[tauri::command]
pub(crate) fn store_proxy_password(
    proxy_id: String,
    password: String,
) -> crate::protocol::CommandResult<()> {
    structured(
        "store_proxy_password",
        changed_for_sync(store_proxy_password_inner(proxy_id, password)),
    )
}

#[tauri::command]
pub(crate) fn delete_proxy_password(proxy_id: String) -> crate::protocol::CommandResult<()> {
    structured(
        "delete_proxy_password",
        changed_for_sync(delete_proxy_password_inner(proxy_id)),
    )
}

#[tauri::command]
pub(crate) fn store_ai_api_key(api_key: String) -> crate::protocol::CommandResult<()> {
    structured("store_ai_api_key", store_ai_api_key_inner(api_key))
}

#[tauri::command]
pub(crate) fn delete_ai_api_key() -> crate::protocol::CommandResult<()> {
    structured("delete_ai_api_key", delete_ai_api_key_inner())
}

#[tauri::command]
pub(crate) fn ai_api_key_status() -> crate::protocol::CommandResult<bool> {
    structured("ai_api_key_status", ai_api_key_status_inner())
}

#[cfg(test)]
mod tests {
    use super::{credential_exists, validate_copy_ids, CredentialProbe};

    #[test]
    fn validates_credential_copy_identifiers() {
        assert!(validate_copy_ids("source", "target").is_ok());
        assert!(validate_copy_ids("", "target").is_err());
        assert!(validate_copy_ids("same", "same").is_err());
    }

    #[test]
    fn rejects_unknown_credential_probe_kind_without_accessing_keychain() {
        let result = credential_exists(&CredentialProbe {
            kind: "unknown".to_string(),
            owner_id: "owner".to_string(),
        });
        assert_eq!(result.unwrap_err(), "不支持的凭据类型");
    }
}
