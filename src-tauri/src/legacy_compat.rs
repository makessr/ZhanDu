//! 旧版 FineShell 时期写入用户机器的字面值。
//!
//! 这些字符串已经落到用户磁盘、系统凭据库、云备份与同步数据里，只能读、不能改：
//! 改名会让 0.11.1 及更早版本的用户升级后读不到自己的配置、密钥或备份。
//!
//! 除兼容读取外，新代码不得引用这里的常量，也不应在仓库其他位置再出现这些旧名。

/// 旧应用标识，决定旧数据目录与 WebView 配置目录（`com.fineshell.app`）。
pub(crate) const LEGACY_APP_ID: &str = "com.fineshell.app";

/// 云备份仓库与快照的格式标记。
pub(crate) const LEGACY_REPOSITORY_FORMAT: &str = "fineshell-cloud-backup-repository";
pub(crate) const LEGACY_SNAPSHOT_FORMAT: &str = "fineshell-cloud-backup-snapshot";

/// 主机同步载荷格式标记，v1→v3 只能按版本逐个接受。
pub(crate) const LEGACY_HOST_SYNC_V1: &str = "fineshell-host-sync-v1";
pub(crate) const LEGACY_HOST_SYNC_V2: &str = "fineshell-host-sync-v2";
pub(crate) const LEGACY_HOST_SYNC_V3: &str = "fineshell-host-sync-v3";
pub(crate) const LEGACY_HOST_SYNC_CONFLICT: &str = "fineshell-host-sync-conflict-v1";
pub(crate) const LEGACY_SYNC_REGISTRATION: &str = "fineshell-sync-registration-v1";
