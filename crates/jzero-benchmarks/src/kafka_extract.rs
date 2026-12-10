//! Phase D.3 — 10 MiB Kafka `extractOrderId` scan (original workload).

use bumpalo::Bump;
use jzero_arena::ARRAY_HEADER_BYTES;

pub const PAYLOAD_BYTES: usize = 10_000_000;
pub const EXTRACT_OPS: u64 = ((PAYLOAD_BYTES - 3) / 4) as u64;
pub const JVM_BOUNDS_CHECKS_PER_OP: u64 = 4;

pub fn fill_payload(buf: &mut [u8]) {
    for (i, b) in buf.iter_mut().enumerate() {
        *b = (i & 0xFF) as u8;
    }
}

#[inline(never)]
pub fn extract_order_id_jvm_style(payload: &[u8], offset: usize) -> i32 {
    let b0 = i32::from(payload[offset]) & 0xFF;
    let b1 = i32::from(payload[offset + 1]) & 0xFF;
    let b2 = i32::from(payload[offset + 2]) & 0xFF;
    let b3 = i32::from(payload[offset + 3]) & 0xFF;
    (b0 << 24) | (b1 << 16) | (b2 << 8) | b3
}

#[inline(never)]
pub fn extract_order_id_notrap(payload: &[u8], offset: usize) -> i32 {
    debug_assert!(offset + 4 <= payload.len());
    unsafe {
        let p = payload.as_ptr().add(offset);
        let b0 = i32::from(*p) & 0xFF;
        let b1 = i32::from(*p.add(1)) & 0xFF;
        let b2 = i32::from(*p.add(2)) & 0xFF;
        let b3 = i32::from(*p.add(3)) & 0xFF;
        (b0 << 24) | (b1 << 16) | (b2 << 8) | b3
    }
}

#[inline(never)]
pub fn scan_jvm_style(payload: &[u8]) -> i64 {
    let mut sum = 0i64;
    let mut i = 0usize;
    while i + 3 < payload.len() {
        sum += i64::from(extract_order_id_jvm_style(payload, i));
        i += 4;
    }
    sum
}

#[inline(never)]
pub fn scan_jzero_notrap(payload: &[u8]) -> i64 {
    let mut sum = 0i64;
    let mut i = 0usize;
    while i + 3 < payload.len() {
        sum += i64::from(extract_order_id_notrap(payload, i));
        i += 4;
    }
    sum
}

pub fn alloc_payload_in_arena(arena: &Bump) -> &[u8] {
    let total = ARRAY_HEADER_BYTES + PAYLOAD_BYTES;
    let slab = arena.alloc_slice_fill_default(total);
    let len_i64 = PAYLOAD_BYTES as i64;
    slab[..ARRAY_HEADER_BYTES].copy_from_slice(&len_i64.to_le_bytes());
    let payload = &mut slab[ARRAY_HEADER_BYTES..];
    fill_payload(payload);
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jvm_and_notrap_agree_on_sample() {
        let mut buf = vec![0u8; 64];
        fill_payload(&mut buf);
        for off in (0..buf.len() - 3).step_by(4) {
            assert_eq!(
                extract_order_id_jvm_style(&buf, off),
                extract_order_id_notrap(&buf, off)
            );
        }
    }
}
