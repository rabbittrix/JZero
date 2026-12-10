//! Fixed-layout 50-field `Order` record (200 bytes, 50 × i32 LE).

use rand::prelude::*;
use rand::rngs::StdRng;

use crate::harness::SEED;

pub const ORDER_BYTES: usize = 50 * 4;
pub const FIELD_COUNT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order50 {
    pub fields: [i32; FIELD_COUNT],
}

pub fn make_order_bytes() -> Vec<u8> {
    let mut rng = StdRng::seed_from_u64(SEED ^ 0x5052_4F44);
    let mut buf = vec![0u8; ORDER_BYTES];
    for chunk in buf.chunks_exact_mut(4) {
        let v: i32 = rng.r#gen();
        chunk.copy_from_slice(&v.to_le_bytes());
    }
    buf
}

#[inline(never)]
pub fn parse_checked(bytes: &[u8]) -> Order50 {
    let mut fields = [0i32; FIELD_COUNT];
    for (i, chunk) in bytes.chunks_exact(4).enumerate().take(FIELD_COUNT) {
        fields[i] = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Order50 { fields }
}

#[inline(never)]
pub fn parse_notrap(bytes: &[u8]) -> Order50 {
    debug_assert!(bytes.len() >= ORDER_BYTES);
    let mut fields = [0i32; FIELD_COUNT];
    unsafe {
        let ptr = bytes.as_ptr() as *const i32;
        for (i, slot) in fields.iter_mut().enumerate().take(FIELD_COUNT) {
            *slot = std::ptr::read_unaligned(ptr.add(i));
        }
    }
    Order50 { fields }
}

#[inline(never)]
pub fn checksum_order(o: &Order50) -> i64 {
    let mut s = 0i64;
    for f in o.fields {
        s = s.wrapping_add(i64::from(f));
    }
    s
}

pub fn deser_loop_checked(bytes: &[u8], iterations: u32) -> i64 {
    let mut acc = 0i64;
    for _ in 0..iterations {
        let o = parse_checked(bytes);
        acc ^= checksum_order(&o);
    }
    acc
}

pub fn deser_loop_notrap(bytes: &[u8], iterations: u32) -> i64 {
    let mut acc = 0i64;
    for _ in 0..iterations {
        let o = parse_notrap(bytes);
        acc ^= checksum_order(&o);
    }
    acc
}

pub const DESER_ITERS: u32 = 50_000;
