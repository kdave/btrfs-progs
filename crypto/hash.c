/*
 * This program is free software; you can redistribute it and/or
 * modify it under the terms of the GNU General Public
 * License v2 as published by the Free Software Foundation.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * General Public License for more details.
 *
 * You should have received a copy of the GNU General Public
 * License along with this program; if not, write to the
 * Free Software Foundation, Inc., 59 Temple Place - Suite 330,
 * Boston, MA 021110-1307, USA.
 */

#include "kerncompat.h"
#include "crypto/hash.h"
#include "crypto/crc32c.h"
#include "crypto/xxhash.h"
#include "crypto/sha.h"
#include "crypto/blake2.h"

void hash_init_crc32c(void)
{
	crc32c_init_accel();
}

/*
 * Default builtin implementations
 */
int hash_crc32c(const u8* buf, size_t length, u8 *out)
{
	u32 crc = ~0;

	crc = crc32c(~0, buf, length);
	put_unaligned_le32(~crc, out);

	return 0;
}

int hash_xxhash(const u8 *buf, size_t length, u8 *out)
{
	XXH64_hash_t hash;

	hash = XXH64(buf, length, 0);
	put_unaligned_le64(hash, out);

	return 0;
}

/*
 * Implementations of cryptographic primitives
 */
#if CRYPTOPROVIDER_BUILTIN == 1

void hash_init_accel(void)
{
	crc32c_init_accel();
	blake2_init_accel();
	sha256_init_accel();
}

int hash_sha256(const u8 *buf, size_t len, u8 *out)
{
	SHA256Context context;

	SHA256Reset(&context);
	SHA256Input(&context, buf, len);
	SHA256Result(&context, out);

	return 0;
}

int hash_blake2b(const u8 *buf, size_t len, u8 *out)
{
	blake2b_state S;

	blake2b_init(&S, CRYPTO_HASH_SIZE_MAX);
	blake2b_update(&S, buf, len);
	blake2b_final(&S, out, CRYPTO_HASH_SIZE_MAX);

	return 0;
}

void hash_destroy(void)
{
}

#endif

#if CRYPTOPROVIDER_LIBGCRYPT == 1

#include <gcrypt.h>

void hash_init_accel(void)
{
	crc32c_init_accel();
}

int hash_sha256(const u8 *buf, size_t len, u8 *out)
{
	gcry_md_hash_buffer(GCRY_MD_SHA256, out, buf, len);
	return 0;
}

int hash_blake2b(const u8 *buf, size_t len, u8 *out)
{
	gcry_md_hash_buffer(GCRY_MD_BLAKE2B_256, out, buf, len);
	return 0;
}

void hash_destroy(void)
{
}

#endif

#if CRYPTOPROVIDER_LIBSODIUM == 1

#include <sodium/crypto_hash_sha256.h>
#include <sodium/crypto_generichash_blake2b.h>

void hash_init_accel(void)
{
	crc32c_init_accel();
}

int hash_sha256(const u8 *buf, size_t len, u8 *out)
{
	return crypto_hash_sha256(out, buf, len);
}

int hash_blake2b(const u8 *buf, size_t len, u8 *out)
{
	return crypto_generichash_blake2b(out, CRYPTO_HASH_SIZE_MAX, buf, len,
			NULL, 0);
}

void hash_destroy(void)
{
}

#endif

#if CRYPTOPROVIDER_LIBKCAPI == 1 || CRYPTOPROVIDER_BOTAN == 1 || \
	CRYPTOPROVIDER_OPENSSL == 1

#include <pthread.h>

/*
 * The providers below keep a handle per algorithm, opened by
 * hash_init_accel().  A handle that fails to open is reported only when it
 * is used, so a provider without one of the algorithms still serves the
 * other checksums and the commands that compute none.
 *
 * The handles are shared by all threads, a checksum holds hash_lock while it
 * uses one: btrfs rescue chunk-recover checks tree blocks from a thread per
 * device.
 */
static bool hash_handles_opened;
static pthread_mutex_t hash_lock = PTHREAD_MUTEX_INITIALIZER;

static void hash_handle_missing(const char *alg, int error)
{
	if (!hash_handles_opened)
		fprintf(stderr, "HASH: %s used before hash_init_accel()\n",
			alg);
	else
		fprintf(stderr, "HASH: cannot instantiate %s, error %d\n", alg,
			error);
	exit(1);
}

#endif

#if CRYPTOPROVIDER_LIBKCAPI == 1

#include <kcapi.h>

static struct kcapi_handle *kcapi_sha256;
static struct kcapi_handle *kcapi_blake2b;
static int kcapi_sha256_error;
static int kcapi_blake2b_error;

void hash_init_accel(void)
{
	crc32c_init_accel();

	if (hash_handles_opened)
		return;

	kcapi_sha256_error = kcapi_md_init(&kcapi_sha256, "sha256", 0);
	if (kcapi_sha256_error < 0)
		kcapi_sha256 = NULL;
	kcapi_blake2b_error = kcapi_md_init(&kcapi_blake2b, "blake2b-256", 0);
	if (kcapi_blake2b_error < 0)
		kcapi_blake2b = NULL;
	hash_handles_opened = true;
	atexit(hash_destroy);
}

void hash_destroy(void)
{
	if (kcapi_sha256)
		kcapi_md_destroy(kcapi_sha256);
	if (kcapi_blake2b)
		kcapi_md_destroy(kcapi_blake2b);
	kcapi_sha256 = NULL;
	kcapi_blake2b = NULL;
	hash_handles_opened = false;
}

int hash_sha256(const u8 *buf, size_t len, u8 *out)
{
	int ret;

	if (!kcapi_sha256)
		hash_handle_missing("sha256", kcapi_sha256_error);
	pthread_mutex_lock(&hash_lock);
	ret = kcapi_md_digest(kcapi_sha256, buf, len, out,
			CRYPTO_HASH_SIZE_MAX);
	pthread_mutex_unlock(&hash_lock);

	return ret;
}

int hash_blake2b(const u8 *buf, size_t len, u8 *out)
{
	int ret;

	if (!kcapi_blake2b)
		hash_handle_missing("blake2b-256", kcapi_blake2b_error);
	pthread_mutex_lock(&hash_lock);
	ret = kcapi_md_digest(kcapi_blake2b, buf, len, out,
			CRYPTO_HASH_SIZE_MAX);
	pthread_mutex_unlock(&hash_lock);

	return ret;
}

#endif

#if CRYPTOPROVIDER_BOTAN == 1

#include <botan/ffi.h>

static botan_hash_t botan_sha256;
static botan_hash_t botan_blake2b;
static int botan_sha256_error;
static int botan_blake2b_error;

void hash_init_accel(void)
{
	crc32c_init_accel();

	if (hash_handles_opened)
		return;

	botan_sha256_error = botan_hash_init(&botan_sha256, "SHA-256", 0);
	if (botan_sha256_error < 0)
		botan_sha256 = NULL;
	botan_blake2b_error = botan_hash_init(&botan_blake2b, "BLAKE2b(256)",
					      0);
	if (botan_blake2b_error < 0)
		botan_blake2b = NULL;
	hash_handles_opened = true;
	atexit(hash_destroy);
}

void hash_destroy(void)
{
	if (botan_sha256)
		botan_hash_destroy(botan_sha256);
	if (botan_blake2b)
		botan_hash_destroy(botan_blake2b);
	botan_sha256 = NULL;
	botan_blake2b = NULL;
	hash_handles_opened = false;
}

int hash_sha256(const u8 *buf, size_t len, u8 *out)
{
	if (!botan_sha256)
		hash_handle_missing("SHA-256", botan_sha256_error);
	pthread_mutex_lock(&hash_lock);
	botan_hash_clear(botan_sha256);
	botan_hash_update(botan_sha256, buf, len);
	botan_hash_final(botan_sha256, out);
	pthread_mutex_unlock(&hash_lock);

	return 0;
}

int hash_blake2b(const u8 *buf, size_t len, u8 *out)
{
	if (!botan_blake2b)
		hash_handle_missing("BLAKE2b(256)", botan_blake2b_error);
	pthread_mutex_lock(&hash_lock);
	botan_hash_clear(botan_blake2b);
	botan_hash_update(botan_blake2b, buf, len);
	botan_hash_final(botan_blake2b, out);
	pthread_mutex_unlock(&hash_lock);

	return 0;
}

#endif

#if CRYPTOPROVIDER_OPENSSL == 1

#include <openssl/params.h>
#include <openssl/evp.h>

static EVP_MD_CTX *openssl_sha256_ctx;
static EVP_MD_CTX *openssl_blake2b_ctx;

void hash_init_accel(void)
{
	crc32c_init_accel();

	if (hash_handles_opened)
		return;

	openssl_sha256_ctx = EVP_MD_CTX_new();
	openssl_blake2b_ctx = EVP_MD_CTX_new();
	hash_handles_opened = true;
	atexit(hash_destroy);
}

void hash_destroy(void)
{
	EVP_MD_CTX_free(openssl_sha256_ctx);
	EVP_MD_CTX_free(openssl_blake2b_ctx);
	openssl_sha256_ctx = NULL;
	openssl_blake2b_ctx = NULL;
	hash_handles_opened = false;
}

int hash_sha256(const u8 *buf, size_t len, u8 *out)
{
	if (!openssl_sha256_ctx)
		hash_handle_missing("sha256", -ENOMEM);
	pthread_mutex_lock(&hash_lock);
	EVP_DigestInit(openssl_sha256_ctx, EVP_sha256());
	EVP_DigestUpdate(openssl_sha256_ctx, buf, len);
	EVP_DigestFinal(openssl_sha256_ctx, out, NULL);
	pthread_mutex_unlock(&hash_lock);

	return 0;
}

int hash_blake2b(const u8 *buf, size_t len, u8 *out)
{
	size_t digest_size = 256 / 8;
	const OSSL_PARAM params[] = {
		OSSL_PARAM_size_t("size", &digest_size),
		OSSL_PARAM_END
	};

	if (!openssl_blake2b_ctx)
		hash_handle_missing("blake2b-256", -ENOMEM);
	pthread_mutex_lock(&hash_lock);
	EVP_DigestInit_ex2(openssl_blake2b_ctx, EVP_blake2b512(), params);
	EVP_DigestUpdate(openssl_blake2b_ctx, buf, len);
	EVP_DigestFinal(openssl_blake2b_ctx, out, NULL);
	pthread_mutex_unlock(&hash_lock);

	return 0;
}

#endif
