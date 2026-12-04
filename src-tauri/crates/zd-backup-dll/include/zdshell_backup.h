/* zdshell_backup.dll — C ABI，版本 1
 *
 * 用法：
 *   1. 调用 zdshell_backup_abi_version()，必须等于 ZDSHELL_BACKUP_ABI_VERSION；
 *   2. zdshell_backup_encrypt / zdshell_backup_decrypt 的输出缓冲由 DLL 分配；
 *   3. 用 zdshell_backup_free 释放，不要用 free()。
 *
 * 所有函数都不抛异常；失败时返回下面的错误码。
 */
#ifndef ZDSHELL_BACKUP_H
#define ZDSHELL_BACKUP_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define ZDSHELL_BACKUP_ABI_VERSION 1u
#define ZDSHELL_BACKUP_KEY_LEN 32
#define ZDSHELL_BACKUP_NONCE_LEN 24

typedef struct ZdBuffer {
  uint8_t *ptr;
  size_t len;
} ZdBuffer;

enum {
  ZDSHELL_BACKUP_OK = 0,
  ZDSHELL_BACKUP_ERR_INVALID_ARGUMENT = 1,
  ZDSHELL_BACKUP_ERR_KEY_LENGTH = 2,
  ZDSHELL_BACKUP_ERR_ENCRYPT = 3,
  ZDSHELL_BACKUP_ERR_DECRYPT = 4,
  ZDSHELL_BACKUP_ERR_NONCE_LENGTH = 5,
  ZDSHELL_BACKUP_ERR_PANIC = 6
};

uint32_t zdshell_backup_abi_version(void);

int32_t zdshell_backup_encrypt(const uint8_t *key, size_t key_len,
                               const uint8_t *plain, size_t plain_len,
                               uint8_t *nonce_out, ZdBuffer *out);

int32_t zdshell_backup_decrypt(const uint8_t *key, size_t key_len,
                               const uint8_t *nonce, size_t nonce_len,
                               const uint8_t *ciphertext, size_t ciphertext_len,
                               ZdBuffer *out);

void zdshell_backup_free(ZdBuffer buffer);

#ifdef __cplusplus
}
#endif

#endif /* ZDSHELL_BACKUP_H */
