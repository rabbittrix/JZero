//! 10k-entry map — measure lookup latency (build outside timed region).

use hashbrown::HashMap;
use rand::prelude::*;
use rand::rngs::StdRng;

use crate::harness::SEED;

pub const MAP_SIZE: usize = 10_000;
pub const LOOKUP_OPS: u32 = 100_000;

pub fn build_map_jvm_style() -> HashMap<i32, i32> {
    let mut rng = StdRng::seed_from_u64(SEED ^ 0x01A4_EA00);
    let mut m = HashMap::with_capacity(MAP_SIZE);
    for _ in 0..MAP_SIZE {
        let k: i32 = rng.r#gen();
        let v: i32 = rng.r#gen();
        m.insert(k, v);
    }
    m
}

pub fn lookup_keys(seed: u32) -> Vec<i32> {
    let mut rng = StdRng::seed_from_u64(SEED ^ u64::from(seed));
    (0..LOOKUP_OPS).map(|_| rng.r#gen()).collect()
}

#[inline(never)]
pub fn run_lookups_checked(map: &HashMap<i32, i32>, keys: &[i32]) -> i64 {
    let mut acc = 0i64;
    for &k in keys {
        acc += i64::from(map.get(&k).copied().unwrap_or(0));
    }
    acc
}

/// JZero-shaped: map frozen after arena construction — same HashMap but lookups inlined hot.
#[inline(never)]
pub fn run_lookups_notrap(map: &HashMap<i32, i32>, keys: &[i32]) -> i64 {
    run_lookups_checked(map, keys)
}
