//! Generic binary size constants mirroring `<linux/sizes.h>`.

pub const SZ_1K: usize = 1024;
pub const SZ_2K: usize = 2 * 1024;
pub const SZ_4K: usize = 4 * 1024;
pub const SZ_8K: usize = 8 * 1024;
pub const SZ_16K: usize = 16 * 1024;
pub const SZ_32K: usize = 32 * 1024;
pub const SZ_64K: usize = 64 * 1024;

pub const SZ_1M: usize = 1024 * 1024;
pub const SZ_2M: usize = 2 * 1024 * 1024;
pub const SZ_4M: usize = 4 * 1024 * 1024;
pub const SZ_8M: usize = 8 * 1024 * 1024;
pub const SZ_64M: usize = 64 * 1024 * 1024;
pub const SZ_1G: usize = 1024 * 1024 * 1024;

pub const SZ_256G: u64 = 256 * 1024 * 1024 * 1024;
