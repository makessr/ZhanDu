// 同步服务的环境变量读取：优先新前缀 ZDSHELL_SYNC_，回退旧前缀 FINESHELL_SYNC_。
// 生产机的 /etc/fineshell-sync/sync.env 仍是旧前缀，改名期间两种写法都要能启动服务。
export function syncEnv(name, env = process.env) {
  return env[`ZDSHELL_SYNC_${name}`] ?? env[`FINESHELL_SYNC_${name}`];
}
