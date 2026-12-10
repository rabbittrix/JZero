//! Branch-heavy classification loop (tests predictable vs unpredictable branches).

use rand::prelude::*;
use rand::rngs::StdRng;

use crate::harness::SEED;

pub const PAYLOAD_LEN: usize = 1_024 * 1_024;

pub fn make_payload() -> Vec<u8> {
    let mut rng = StdRng::seed_from_u64(SEED ^ 0x8BAD_F00D);
    let mut buf = vec![0u8; PAYLOAD_LEN];
    rng.fill(&mut buf[..]);
    buf
}

#[inline(never)]
fn classify_byte(b: u8) -> i32 {
    if b < 64 {
        1
    } else if b < 128 {
        2
    } else if b < 192 {
        3
    } else {
        4
    }
}

#[inline(never)]
pub fn branch_scan_checked(data: &[u8]) -> i64 {
    let mut acc = 0i64;
    for &b in data {
        acc += i64::from(classify_byte(b));
    }
    acc
}

#[inline(never)]
pub fn branch_scan_notrap(data: &[u8]) -> i64 {
    let mut acc = 0i64;
    let mut i = 0usize;
    while i < data.len() {
        // extent proof once per buffer; inner loop uses direct pointer steps
        unsafe {
            let p = data.as_ptr().add(i);
            acc += i64::from(classify_byte(*p));
        }
        i += 1;
    }
    acc
}
