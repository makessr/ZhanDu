//! 云备份信封密码学的应用侧入口。
//!
//! 实际算法在 `zd-backup-core`：非 Windows 平台直接静态链接，Windows 上通过
//! `zdshell_backup.dll` 的 C ABI 调用（见 `crates/zd-backup-dll`）。单元测试走
//! 静态链接版本，避免测试进程依赖 DLL。

use super::types::WrappedMasterKey;
use zd_backup_core as core;

pub(crate) use core::SYNC_PASSWORD_KDF;

fn to_app(wrapped: core::WrappedMasterKey) -> WrappedMasterKey {
    WrappedMasterKey {
        algorithm: wrapped.algorithm,
        kdf: wrapped.kdf,
        salt: wrapped.salt,
        nonce: wrapped.nonce,
        ciphertext: wrapped.ciphertext,
    }
}

fn to_core(wrapped: &WrappedMasterKey) -> core::WrappedMasterKey {
    core::WrappedMasterKey {
        algorithm: wrapped.algorithm.clone(),
        kdf: wrapped.kdf.clone(),
        salt: wrapped.salt.clone(),
        nonce: wrapped.nonce.clone(),
        ciphertext: wrapped.ciphertext.clone(),
    }
}

pub(crate) fn random_master_key() -> [u8; core::MASTER_KEY_LEN] {
    core::random_master_key()
}

pub(crate) fn generate_recovery_key() -> String {
    core::generate_recovery_key()
}

pub(crate) fn wrap_master_key(
    master_key: &[u8; core::MASTER_KEY_LEN],
    secret: &str,
    recovery_key: bool,
) -> Result<WrappedMasterKey, String> {
    core::wrap_master_key(master_key, secret, recovery_key).map(to_app)
}

pub(crate) fn unwrap_master_key(
    wrapped: &WrappedMasterKey,
    secret: &str,
    recovery_key: bool,
) -> Result<[u8; core::MASTER_KEY_LEN], String> {
    core::unwrap_master_key(&to_core(wrapped), secret, recovery_key)
}

pub(crate) fn wrap_sync_password(
    master_key: &[u8; core::MASTER_KEY_LEN],
    password: &str,
) -> Result<WrappedMasterKey, String> {
    core::wrap_sync_password(master_key, password).map(to_app)
}

pub(crate) fn unwrap_sync_password(
    wrapped: &WrappedMasterKey,
    password: &str,
) -> Result<[u8; core::MASTER_KEY_LEN], String> {
    core::unwrap_sync_password(&to_core(wrapped), password)
}

/// Windows 上由 `zdshell_backup.dll` 提供的 C ABI。
#[cfg(all(windows, not(test), not(feature = "portable-backup-static")))]
mod plugin {
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct ZdBuffer {
        pub ptr: *mut u8,
        pub len: usize,
    }

    const ABI_VERSION: u32 = 1;

    const ERR_INVALID_ARGUMENT: i32 = 1;
    const ERR_KEY_LENGTH: i32 = 2;
    const ERR_ENCRYPT: i32 = 3;
    const ERR_DECRYPT: i32 = 4;
    const ERR_NONCE_LENGTH: i32 = 5;
    const ERR_PANIC: i32 = 6;

    #[link(name = "zdshell_backup", kind = "raw-dylib")]
    unsafe extern "C" {
        fn zdshell_backup_abi_version() -> u32;
        fn zdshell_backup_encrypt(
            key: *const u8,
            key_len: usize,
            plain: *const u8,
            plain_len: usize,
            nonce_out: *mut u8,
            out: *mut ZdBuffer,
        ) -> i32;
        fn zdshell_backup_decrypt(
            key: *const u8,
            key_len: usize,
            nonce: *const u8,
            nonce_len: usize,
            ciphertext: *const u8,
            ciphertext_len: usize,
            out: *mut ZdBuffer,
        ) -> i32;
        fn zdshell_backup_free(buffer: ZdBuffer);
    }

    fn check_abi() -> Result<(), String> {
        // SAFETY: 纯函数调用，无指针参数。
        let version = unsafe { zdshell_backup_abi_version() };
        if version != ABI_VERSION {
            return Err(format!(
                "备份加密插件版本不匹配（需要 {ABI_VERSION}，实际 {version}），请重新安装应用"
            ));
        }
        Ok(())
    }

    fn map_error(code: i32) -> String {
        match code {
            ERR_KEY_LENGTH => "云备份加密引擎的密钥长度无效".to_string(),
            ERR_ENCRYPT => "加密云备份失败".to_string(),
            ERR_DECRYPT => "云备份解密失败，请重新解锁仓库".to_string(),
            ERR_NONCE_LENGTH => "备份随机数长度无效".to_string(),
            ERR_PANIC => "云备份加密引擎内部错误".to_string(),
            ERR_INVALID_ARGUMENT => "云备份加密引擎参数无效".to_string(),
            _ => format!("云备份加密引擎调用失败（错误码 {code}）"),
        }
    }

    pub fn encrypt(
        master_key: &[u8; zd_backup_core::MASTER_KEY_LEN],
        plaintext: &[u8],
    ) -> Result<(String, String), String> {
        check_abi()?;
        let mut nonce = [0_u8; zd_backup_core::NONCE_LEN];
        let mut out = ZdBuffer {
            ptr: std::ptr::null_mut(),
            len: 0,
        };
        // SAFETY: 指针来自 Rust 切片，长度与容量一致；out 是栈上可写结构。
        let status = unsafe {
            zdshell_backup_encrypt(
                master_key.as_ptr(),
                master_key.len(),
                plaintext.as_ptr(),
                plaintext.len(),
                nonce.as_mut_ptr(),
                &mut out,
            )
        };
        if status != 0 {
            return Err(map_error(status));
        }
        // SAFETY: 成功时 DLL 保证 out 指向其分配的 len 字节。
        let ciphertext = unsafe { std::slice::from_raw_parts(out.ptr, out.len) }.to_vec();
        // SAFETY: 缓冲区来自 DLL，交给 DLL 释放。
        unsafe { zdshell_backup_free(out) };
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        Ok((STANDARD.encode(nonce), STANDARD.encode(ciphertext)))
    }

    pub fn decrypt(
        master_key: &[u8; zd_backup_core::MASTER_KEY_LEN],
        nonce: &str,
        ciphertext: &str,
    ) -> Result<Vec<u8>, String> {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        let nonce = STANDARD
            .decode(nonce)
            .map_err(|_| "备份随机数无效".to_string())?;
        let ciphertext = STANDARD
            .decode(ciphertext)
            .map_err(|_| "备份密文无效".to_string())?;
        check_abi()?;
        let mut out = ZdBuffer {
            ptr: std::ptr::null_mut(),
            len: 0,
        };
        // SAFETY: 指针来自 Rust 切片，长度与容量一致；out 是栈上可写结构。
        let status = unsafe {
            zdshell_backup_decrypt(
                master_key.as_ptr(),
                master_key.len(),
                nonce.as_ptr(),
                nonce.len(),
                ciphertext.as_ptr(),
                ciphertext.len(),
                &mut out,
            )
        };
        if status != 0 {
            return Err(map_error(status));
        }
        // SAFETY: 成功时 DLL 保证 out 指向其分配的 len 字节。
        let plaintext = unsafe { std::slice::from_raw_parts(out.ptr, out.len) }.to_vec();
        // SAFETY: 缓冲区来自 DLL，交给 DLL 释放。
        unsafe { zdshell_backup_free(out) };
        Ok(plaintext)
    }
}

pub(crate) fn encrypt_payload(
    master_key: &[u8; core::MASTER_KEY_LEN],
    plaintext: &[u8],
) -> Result<(String, String), String> {
    #[cfg(all(windows, not(test), not(feature = "portable-backup-static")))]
    {
        plugin::encrypt(master_key, plaintext)
    }
    #[cfg(any(not(windows), test, feature = "portable-backup-static"))]
    {
        core::encrypt_payload(master_key, plaintext)
    }
}

pub(crate) fn decrypt_payload(
    master_key: &[u8; core::MASTER_KEY_LEN],
    nonce: &str,
    ciphertext: &str,
) -> Result<Vec<u8>, String> {
    #[cfg(all(windows, not(test), not(feature = "portable-backup-static")))]
    {
        plugin::decrypt(master_key, nonce, ciphertext)
    }
    #[cfg(any(not(windows), test, feature = "portable-backup-static"))]
    {
        core::decrypt_payload(master_key, nonce, ciphertext)
    }
}
