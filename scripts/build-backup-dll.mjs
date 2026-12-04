// 构建 zdshell_backup.dll 并放到 Tauri 打包会读取的位置。
// 只在 Windows 上真正构建，其他平台直接跳过，让 `tauri build` 保持跨平台可用。

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";

if (process.platform !== "win32") {
  console.log("跳过 zdshell_backup.dll：非 Windows 平台直接静态链接备份加密实现。");
  process.exit(0);
}

const triple = process.arch === "arm64" ? "aarch64-pc-windows-msvc" : "x86_64-pc-windows-msvc";
const root = process.cwd();

execFileSync(
  "cargo",
  [
    "build",
    "--manifest-path",
    join("src-tauri", "Cargo.toml"),
    "-p",
    "zdshell-backup-dll",
    "--release",
    "--target",
    triple,
  ],
  { stdio: "inherit", cwd: root },
);

const built = join(root, "src-tauri", "target", triple, "release", "zdshell_backup.dll");
if (!existsSync(built)) {
  console.error(`没有找到构建产物：${built}`);
  process.exit(1);
}

const binariesDir = join(root, "src-tauri", "binaries");
mkdirSync(binariesDir, { recursive: true });
copyFileSync(built, join(binariesDir, "zdshell_backup.dll"));

// `tauri dev` 直接从 target/debug 启动 exe，也放一份，方便本地调试。
const debugDir = join(root, "src-tauri", "target", "debug");
if (existsSync(debugDir)) {
  copyFileSync(built, join(debugDir, "zdshell_backup.dll"));
}

console.log("zdshell_backup.dll 已就绪：src-tauri/binaries/zdshell_backup.dll");
