//! Reproducible timing, hdrhistogram latencies, and peak RSS sampling.

use hdrhistogram::Histogram;
use std::time::Instant;

pub const WARMUP: u32 = 3;
pub const SAMPLES: u32 = 20;
pub const SEED: u64 = 0x4A5A_3031;

#[derive(Debug, Clone)]
pub struct LatencyPercentiles {
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub p999_us: u64,
}

#[derive(Debug, Clone)]
pub struct BenchResult {
    pub median_ms: f64,
    pub checksum: i64,
    pub latency: LatencyPercentiles,
    pub peak_rss_kb: u64,
}

fn median_ms(samples: &mut [f64]) -> f64 {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    samples[samples.len() / 2]
}

fn peak_rss_kb() -> u64 {
    #[cfg(windows)]
    {
        use std::mem::MaybeUninit;
        #[link(name = "psapi")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn GetProcessMemoryInfo(
                process: *mut std::ffi::c_void,
                counters: *mut PROCESS_MEMORY_COUNTERS,
                cb: u32,
            ) -> i32;
        }
        #[repr(C)]
        struct PROCESS_MEMORY_COUNTERS {
            cb: u32,
            page_fault_count: u32,
            peak_working_set_size: usize,
            working_set_size: usize,
            quota_peak_paged_pool_usage: usize,
            quota_paged_pool_usage: usize,
            quota_peak_non_paged_pool_usage: usize,
            quota_non_paged_pool_usage: usize,
            pagefile_usage: usize,
            peak_pagefile_usage: usize,
        }
        let mut counters = MaybeUninit::<PROCESS_MEMORY_COUNTERS>::uninit();
        let ok = unsafe {
            GetProcessMemoryInfo(
                GetCurrentProcess(),
                counters.as_mut_ptr(),
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            )
        };
        if ok != 0 {
            let c = unsafe { counters.assume_init() };
            return (c.peak_working_set_size / 1024) as u64;
        }
        0
    }
    #[cfg(unix)]
    {
        let mut rss: u64 = 0;
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(v) = line.strip_prefix("VmHWM:") {
                    if let Some(kb) = v.trim().strip_suffix(" kB") {
                        rss = kb.parse().unwrap_or(0);
                    }
                }
            }
        }
        return rss;
    }
    #[cfg(not(any(windows, unix)))]
    {
        0
    }
}

/// Time repeated full workloads; record iteration latencies in a histogram (microseconds).
pub fn bench_full<F>(mut f: F) -> BenchResult
where
    F: FnMut() -> i64,
{
    let mut hist = Histogram::<u64>::new_with_bounds(1, 60_000_000, 3).expect("histogram");
    let mut peak = peak_rss_kb();

    for _ in 0..WARMUP {
        let _ = f();
    }

    let mut ms_samples = Vec::with_capacity(SAMPLES as usize);
    let mut last = 0i64;
    for _ in 0..SAMPLES {
        let t0 = Instant::now();
        last = f();
        std::hint::black_box(last);
        let elapsed_us = t0.elapsed().as_secs_f64() * 1_000_000.0;
        let us = elapsed_us.round().max(1.0) as u64;
        hist.record(us).ok();
        ms_samples.push(elapsed_us / 1000.0);
        peak = peak.max(peak_rss_kb());
    }

    BenchResult {
        median_ms: median_ms(&mut ms_samples),
        checksum: last,
        latency: LatencyPercentiles {
            p50_us: hist.value_at_quantile(0.50),
            p95_us: hist.value_at_quantile(0.95),
            p99_us: hist.value_at_quantile(0.99),
            p999_us: hist.value_at_quantile(0.999),
        },
        peak_rss_kb: peak,
    }
}

/// Time many small operations into one histogram (lookup / per-call latency).
pub fn bench_micro<F>(ops: u32, mut f: F) -> BenchResult
where
    F: FnMut(u32) -> i64,
{
    let mut hist = Histogram::<u64>::new_with_bounds(1, 10_000_000, 3).expect("histogram");
    let mut peak = peak_rss_kb();
    let mut acc = 0i64;

    for _ in 0..WARMUP {
        for i in 0..ops {
            acc ^= f(i);
        }
    }
    std::hint::black_box(acc);

    let t0 = Instant::now();
    acc = 0;
    for i in 0..ops {
        let op0 = Instant::now();
        acc ^= f(i);
        std::hint::black_box(acc);
        let us = (op0.elapsed().as_secs_f64() * 1_000_000.0).round().max(1.0) as u64;
        hist.record(us).ok();
        peak = peak.max(peak_rss_kb());
    }
    let total_ms = t0.elapsed().as_secs_f64() * 1000.0;

    BenchResult {
        median_ms: total_ms,
        checksum: acc,
        latency: LatencyPercentiles {
            p50_us: hist.value_at_quantile(0.50),
            p95_us: hist.value_at_quantile(0.95),
            p99_us: hist.value_at_quantile(0.99),
            p999_us: hist.value_at_quantile(0.999),
        },
        peak_rss_kb: peak,
    }
}
