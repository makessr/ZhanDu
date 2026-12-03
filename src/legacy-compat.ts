/**
 * 旧版 FineShell 写入用户机器的字面值：IndexedDB 名、导出格式标记、localStorage 键、
 * 终端 OSC 命名空间。这些值已经在用户数据里，改名会让升级后的用户读不到自己的配置，
 * 除非同时写迁移逻辑，所以保持原样；新代码不要引用。
 */
export const LEGACY_APP_ID = "com.fineshell.app";
export const LEGACY_CONFIG_FORMAT = "fineshell-config";
export const LEGACY_DB_CONFIG = "fineshell.config";
export const LEGACY_DB_AI = "fineshell.ai";
export const LEGACY_DB_SECURITY = "fineshell.security";
export const LEGACY_OSC_NAMESPACE = "FineShell";
export const LEGACY_OSC_ID = 633;
export const LEGACY_STORAGE_PREFIX = "fineshell.";
export const LEGACY_BACKUP_PREFIX = "FineShell";
/** index.html 在模块加载前直接读取该键，键名必须与内联脚本保持一致。 */
export const LEGACY_APPEARANCE_STORAGE_KEY = "fineshell.appearance-mode";

/* 以下键由旧版写入浏览器，改名会让升级用户丢失已保存的界面状态或工作区。 */
export const LEGACY_SERVER_MONITOR_COLLAPSED_KEY = "fineshell:server-monitor-collapsed";
export const LEGACY_APPLICATION_UPDATE_NOTICE_KEY = "fineshell:application-update";
export const LEGACY_APPLICATION_UPDATE_RELAUNCH_FOCUS_KEY =
  "fineshell:application-update-relaunch-focus";
export const LEGACY_TERMINAL_WORKSPACES_KEY = "fineshell.terminal.workspaces";
export const LEGACY_TERMINAL_SPLIT_DIRECTION_KEY = "fineshell.terminal.splitDirection";
