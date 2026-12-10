//! 1 MiB Kafka-style payload — CRC32 checksum (full buffer pass).

use crc32fast::Hasher;
use rand::prelude::*;
use rand::rngs::StdRng;

use crate::harness::SEED;

pub const PAYLOAD_LEN: usize = 1024 * 1024;

pub fn make_payload() -> Vec<u8> {
    let mut rng = StdRng::seed_from_u64(SEED);
    let mut buf = vec![0u8; PAYLOAD_LEN];
    rng.fill(&mut buf[..]);
    buf
}

/// Java-like: checked indexing every byte (bounds check per access).
#[inline(never)]
pub fn crc32_checked(data: &[u8]) -> u32 {
    let mut h = Hasher::new();
    #[allow(clippy::needless_range_loop)]
    for i in 0..data.len() {
        // Intentional per-index access to model JVM bounds checks on each byte.
        h.update(std::slice::from_ref(&data[i]));
    }
    h.finalize()
}

/// JZero / @ZeroCopy view: one length proof, then slice update (no per-byte bounds trap).
#[inline(never)]
pub fn crc32_notrap_view(data: &[u8]) -> u32 {
    debug_assert!(!data.is_empty());
    let mut h = Hasher::new();
    h.update(data);
    h.finalize()
}
