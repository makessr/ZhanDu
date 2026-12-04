//! `zdshell_backup.dll`：把 [`zd_backup_core`] 的载荷加解密包成稳定的 C ABI。
//!
//! 约定（见 `include/zdshell_backup.h`）：
//! - 所有输入都是「指针 + 长度」，密钥固定 32 字节，随机数固定 24 字节；
//! - 输出用 [`ZdBuffer`] 返回，调用方必须用 `zdshell_backup_free` 释放；
//! - 返回 0 表示成功，其余为错误码，映射关系与主程序的错误文案一一对应。

use std::panic::{catch_unwind, AssertUnwindSafe};

pub const ABI_VERSION: u32 = 1;

pub const OK: i32 = 0;
pub const ERR_INVALID_ARGUMENT: i32 = 1;
pub const ERR_KEY_LENGTH: i32 = 2;
pub const ERR_ENCRYPT: i32 = 3;
pub const ERR_DECRYPT: i32 = 4;
pub const ERR_NONCE_LENGTH: i32 = 5;
pub const ERR_PANIC: i32 = 6;

/// 由 DLL 分配、由 `zdshell_backup_free` 释放的字节缓冲。
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZdBuffer {
    pub ptr: *mut u8,
    pub len: usize,
}

impl ZdBuffer {
    const EMPTY: ZdBuffer = ZdBuffer {
        ptr: std::ptr::null_mut(),
        len: 0,
    };

    fn from_vec(bytes: Vec<u8>) -> ZdBuffer {
        if bytes.is_empty() {
            return ZdBuffer::EMPTY;
        }
        let boxed = bytes.into_boxed_slice();
        let len = boxed.len();
        let ptr = Box::into_raw(boxed) as *mut u8;
        ZdBuffer { ptr, len }
    }
}

fn write_out(out: *mut ZdBuffer, value: ZdBuffer) {
    if !out.is_null() {
        // SAFETY: 调用方按头文件约定传入可写的 ZdBuffer 指针。
        unsafe { out.write(value) };
    }
}

fn error_code(message: &str) -> i32 {
    if message.contains("加密云备份失败") {
        ERR_ENCRYPT
    } else if message.contains("解密") {
        ERR_DECRYPT
    } else if message.contains("随机数长度") {
        ERR_NONCE_LENGTH
    } else {
        ERR_INVALID_ARGUMENT
    }
}

/// 返回 ABI 版本，主程序用它拒绝加载过期插件。
#[no_mangle]
pub extern "C" fn zdshell_backup_abi_version() -> u32 {
    ABI_VERSION
}

/// 加密载荷。成功时写入 24 字节 `nonce_out` 与密文缓冲。
///
/// # Safety
/// 调用方必须保证：`key` 至少 `key_len` 字节、`plain` 至少 `plain_len` 字节、
/// `nonce_out` 至少 24 字节、`out` 非空且可写。
#[no_mangle]
pub unsafe extern "C" fn zdshell_backup_encrypt(
    key: *const u8,
    key_len: usize,
    plain: *const u8,
    plain_len: usize,
    nonce_out: *mut u8,
    out: *mut ZdBuffer,
) -> i32 {
    if out.is_null() {
        return ERR_INVALID_ARGUMENT;
    }
    write_out(out, ZdBuffer::EMPTY);
    if key.is_null() || nonce_out.is_null() || (plain.is_null() && plain_len != 0) {
        return ERR_INVALID_ARGUMENT;
    }
    if key_len != zd_backup_core::MASTER_KEY_LEN {
        return ERR_KEY_LENGTH;
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let key_slice = std::slice::from_raw_parts(key, key_len);
        let plain_slice = std::slice::from_raw_parts(plain, plain_len);
        let key_array: &[u8; zd_backup_core::MASTER_KEY_LEN] = key_slice.try_into().unwrap();
        zd_backup_core::encrypt_payload_bytes(key_array, plain_slice)
    }));
    match result {
        Ok(Ok((nonce, ciphertext))) => {
            std::ptr::copy_nonoverlapping(nonce.as_ptr(), nonce_out, zd_backup_core::NONCE_LEN);
            write_out(out, ZdBuffer::from_vec(ciphertext));
            OK
        }
        Ok(Err(message)) => error_code(&message),
        Err(_) => ERR_PANIC,
    }
}

/// 解密载荷。成功时把明文写入 `out`。
///
/// # Safety
/// 调用方必须保证各指针至少指向对应长度，`out` 非空且可写。
#[no_mangle]
pub unsafe extern "C" fn zdshell_backup_decrypt(
    key: *const u8,
    key_len: usize,
    nonce: *const u8,
    nonce_len: usize,
    ciphertext: *const u8,
    ciphertext_len: usize,
    out: *mut ZdBuffer,
) -> i32 {
    if out.is_null() {
        return ERR_INVALID_ARGUMENT;
    }
    write_out(out, ZdBuffer::EMPTY);
    if key.is_null() || nonce.is_null() || (ciphertext.is_null() && ciphertext_len != 0) {
        return ERR_INVALID_ARGUMENT;
    }
    if key_len != zd_backup_core::MASTER_KEY_LEN {
        return ERR_KEY_LENGTH;
    }
    if nonce_len != zd_backup_core::NONCE_LEN {
        return ERR_NONCE_LENGTH;
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let key_slice = std::slice::from_raw_parts(key, key_len);
        let nonce_slice = std::slice::from_raw_parts(nonce, nonce_len);
        let ciphertext_slice = std::slice::from_raw_parts(ciphertext, ciphertext_len);
        let key_array: &[u8; zd_backup_core::MASTER_KEY_LEN] = key_slice.try_into().unwrap();
        zd_backup_core::decrypt_payload_bytes(key_array, nonce_slice, ciphertext_slice)
    }));
    match result {
        Ok(Ok(plaintext)) => {
            write_out(out, ZdBuffer::from_vec(plaintext));
            OK
        }
        Ok(Err(message)) => error_code(&message),
        Err(_) => ERR_PANIC,
    }
}

/// 释放 [`ZdBuffer`]。传空缓冲是安全的空操作。
///
/// # Safety
/// `buffer` 必须来自本 DLL 的 `zdshell_backup_encrypt`/`zdshell_backup_decrypt`，
/// 且只能释放一次。
#[no_mangle]
pub unsafe extern "C" fn zdshell_backup_free(buffer: ZdBuffer) {
    if buffer.ptr.is_null() || buffer.len == 0 {
        return;
    }
    let slice = std::ptr::slice_from_raw_parts_mut(buffer.ptr, buffer.len);
    drop(Box::from_raw(slice));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_and_decrypt_round_trip_through_the_c_abi() {
        let key = [7_u8; 32];
        let mut nonce = [0_u8; 24];
        let mut encrypted = ZdBuffer::EMPTY;
        let status = unsafe {
            zdshell_backup_encrypt(
                key.as_ptr(),
                key.len(),
                b"snapshot".as_ptr(),
                b"snapshot".len(),
                nonce.as_mut_ptr(),
                &mut encrypted,
            )
        };
        assert_eq!(status, OK);
        assert_eq!(encrypted.len, b"snapshot".len() + 16);

        let mut decrypted = ZdBuffer::EMPTY;
        let status = unsafe {
            zdshell_backup_decrypt(
                key.as_ptr(),
                key.len(),
                nonce.as_ptr(),
                nonce.len(),
                encrypted.ptr,
                encrypted.len,
                &mut decrypted,
            )
        };
        assert_eq!(status, OK);
        let plaintext = unsafe { std::slice::from_raw_parts(decrypted.ptr, decrypted.len) };
        assert_eq!(plaintext, b"snapshot");
        unsafe {
            zdshell_backup_free(encrypted);
            zdshell_backup_free(decrypted);
        }
    }

    #[test]
    fn rejects_wrong_key_and_nonce_length() {
        let key = [1_u8; 32];
        let mut nonce = [0_u8; 24];
        let mut encrypted = ZdBuffer::EMPTY;
        unsafe {
            zdshell_backup_encrypt(
                key.as_ptr(),
                key.len(),
                b"x".as_ptr(),
                1,
                nonce.as_mut_ptr(),
                &mut encrypted,
            );
        }
        let mut decrypted = ZdBuffer::EMPTY;
        let mut wrong_key = [2_u8; 32];
        let status = unsafe {
            zdshell_backup_decrypt(
                wrong_key.as_mut_ptr(),
                wrong_key.len(),
                nonce.as_ptr(),
                nonce.len(),
                encrypted.ptr,
                encrypted.len,
                &mut decrypted,
            )
        };
        assert_eq!(status, ERR_DECRYPT);
        let status = unsafe {
            zdshell_backup_decrypt(
                key.as_ptr(),
                key.len(),
                nonce.as_ptr(),
                12,
                encrypted.ptr,
                encrypted.len,
                &mut decrypted,
            )
        };
        assert_eq!(status, ERR_NONCE_LENGTH);
        unsafe { zdshell_backup_free(encrypted) };
    }

    #[test]
    fn reports_abi_version() {
        assert_eq!(zdshell_backup_abi_version(), ABI_VERSION);
    }
}
