//! Generate `docs/BENCHMARK_RESULTS.md` (Phase D.3 / D.3.1).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use bumpalo::Bump;
use jzero_benchmarks::workloads::branch_heavy::{
    branch_scan_checked, branch_scan_notrap, make_payload as branch_payload,
};
use jzero_benchmarks::workloads::crc32_payload::{
    crc32_checked, crc32_notrap_view, make_payload as crc_payload,
};
use jzero_benchmarks::workloads::hash_lookup::{
    LOOKUP_OPS, build_map_jvm_style, lookup_keys, run_lookups_checked, run_lookups_notrap,
};
use jzero_benchmarks::workloads::order50::{
    DESER_ITERS, deser_loop_checked, deser_loop_notrap, make_order_bytes,
};
use jzero_benchmarks::{
    BenchResult, alloc_payload_in_arena, bench_full, scan_jvm_style, scan_jzero_notrap,
};

#[derive(Debug, Clone)]
struct Row {
    workload: String,
    hotspot_ms: Option<f64>,
    rust_checked_ms: f64,
    jzero_ms: f64,
    rust_p99_us: u64,
    jzero_p99_us: u64,
    hotspot_p99_ns: Option<u64>,
    rust_peak_kb: u64,
    jzero_peak_kb: u64,
    notes: String,
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn ratio(hotspot: Option<f64>, jzero: f64) -> String {
    match hotspot {
        Some(h) if h > 0.0 => format!("{:.2}×", h / jzero),
        _ => "—".into(),
    }
}

fn run_java_suite(root: &Path) -> HashMap<String, (f64, Option<u64>)> {
    let java_dir = root.join("benches/java_baseline");
    let java_home = std::env::var("JAVA_HOME").ok();
    let javac = java_home
        .as_ref()
        .map(|h| Path::new(h).join("bin/javac"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("javac"));
    let java = java_home
        .as_ref()
        .map(|h| Path::new(h).join("bin/java"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("java"));

    let status = Command::new(&javac)
        .args(["--release", "11", "KafkaProcessor.java", "D31Suite.java"])
        .current_dir(&java_dir)
        .status();
    let Ok(status) = status else {
        return HashMap::new();
    };
    if !status.success() {
        eprintln!("javac failed for Java baselines");
        return HashMap::new();
    }

    let mut out_map = HashMap::new();
    for (class, extra) in [("KafkaProcessor", None), ("D31Suite", Some("suite"))] {
        let output = Command::new(&java)
            .arg("-cp")
            .arg(".")
            .arg(class)
            .current_dir(&java_dir)
            .output();
        let Ok(output) = output else { continue };
        if !output.status.success() {
            eprintln!(
                "{} failed: {}",
                class,
                String::from_utf8_lossy(&output.stderr)
            );
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if class == "KafkaProcessor" {
                if let Some(rest) = line.strip_prefix("JVM_TIME_MS=") {
                    if let Ok(ms) = rest.trim().parse::<f64>() {
                        out_map.insert("kafka_extract".into(), (ms, None));
                    }
                }
            }
            if let Some(rest) = line.strip_prefix("BENCH=") {
                let mut parts = rest.split_whitespace();
                let Some(name) = parts.next() else {
                    continue;
                };
                let mut ms = 0.0f64;
                let mut p99 = None;
                for tok in parts {
                    if let Some(v) = tok.strip_prefix("JVM_MEDIAN_MS=") {
                        ms = v.parse().unwrap_or(ms);
                    }
                    if let Some(v) = tok.strip_prefix("JVM_P99_NS=") {
                        p99 = v.parse().ok();
                    }
                }
                out_map.insert(name.to_string(), (ms, p99));
            }
        }
        let _ = extra;
    }
    out_map
}

fn row(
    workload: &str,
    java: &HashMap<String, (f64, Option<u64>)>,
    checked: &BenchResult,
    jzero: &BenchResult,
    notes: &str,
) -> Row {
    let java_key = match workload {
        "kafka_extract" => "kafka_extract",
        "crc32_1mb" => "crc32_checked",
        "crc32_notrap_cmp" => "crc32_bulk",
        "order50" => "order50_checked",
        "order50_view" => "order50_buffer",
        "branch_heavy" => "branch_heavy",
        "hash_lookup" => "hash_lookup",
        _ => workload,
    };
    let (hs, p99) = java.get(java_key).copied().unwrap_or((f64::NAN, None));
    Row {
        workload: workload.to_string(),
        hotspot_ms: hs.is_finite().then_some(hs),
        rust_checked_ms: checked.median_ms,
        jzero_ms: jzero.median_ms,
        rust_p99_us: checked.latency.p99_us,
        jzero_p99_us: jzero.latency.p99_us,
        hotspot_p99_ns: p99,
        rust_peak_kb: checked.peak_rss_kb,
        jzero_peak_kb: jzero.peak_rss_kb,
        notes: notes.to_string(),
    }
}

fn format_row(r: &Row) -> String {
    let hs = r
        .hotspot_ms
        .map(|v| format!("{v:.3}"))
        .unwrap_or_else(|| "n/a".into());
    let hp99 = r
        .hotspot_p99_ns
        .map(|n| format!("{:.1}", n as f64 / 1000.0))
        .unwrap_or_else(|| "n/a".into());
    format!(
        "| {} | {} | {:.3} | {:.3} | {} | {:.1} | {:.1} | {} | {} | {} | {} |",
        r.workload,
        hs,
        r.rust_checked_ms,
        r.jzero_ms,
        ratio(r.hotspot_ms, r.jzero_ms),
        r.rust_p99_us,
        r.jzero_p99_us,
        hp99,
        r.rust_peak_kb,
        r.jzero_peak_kb,
        r.notes
    )
}

fn host_banner() -> String {
    format!(
        "{} / {} / {} CPUs / profile {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    )
}

fn main() {
    let root = workspace_root();
    let java = run_java_suite(&root);
    let mut rows = Vec::new();

    // 1. Kafka extract (10 MiB)
    let arena = Bump::new();
    let kafka_buf = alloc_payload_in_arena(&arena);
    let k_chk = bench_full(|| scan_jvm_style(kafka_buf));
    let k_jz = bench_full(|| scan_jzero_notrap(kafka_buf));
    assert_eq!(k_chk.checksum, k_jz.checksum);
    rows.push(row(
        "kafka_extract",
        &java,
        &k_chk,
        &k_jz,
        "Original D.3 stride-4 scan",
    ));

    // 2. CRC32 1 MiB
    let crc_buf = crc_payload();
    let c_chk = bench_full(|| i64::from(crc32_checked(&crc_buf)));
    let c_jz = bench_full(|| i64::from(crc32_notrap_view(&crc_buf)));
    assert_eq!(c_chk.checksum, c_jz.checksum);
    rows.push(row(
        "crc32_1mb",
        &java,
        &c_chk,
        &c_jz,
        "Checked byte loop vs bulk slice view",
    ));

    // 3. Order50 deserialize
    let order_buf = make_order_bytes();
    let o_chk = bench_full(|| deser_loop_checked(&order_buf, DESER_ITERS));
    let o_jz = bench_full(|| deser_loop_notrap(&order_buf, DESER_ITERS));
    rows.push(row(
        "order50",
        &java,
        &o_chk,
        &o_jz,
        "50×i32 LE; Java buffer path ≈ JZero view",
    ));

    // 4. Branch-heavy 1 MiB
    let br_buf = branch_payload();
    let b_chk = bench_full(|| branch_scan_checked(&br_buf));
    let b_jz = bench_full(|| branch_scan_notrap(&br_buf));
    assert_eq!(b_chk.checksum, b_jz.checksum);
    rows.push(row(
        "branch_heavy",
        &java,
        &b_chk,
        &b_jz,
        "JZero loses when branches dominate (similar to JVM)",
    ));

    // 5. HashMap 10k entries, 100k lookups per sample
    let map = build_map_jvm_style();
    let keys = lookup_keys(100);
    let h_chk = bench_full(|| run_lookups_checked(&map, &keys));
    let h_jz = bench_full(|| run_lookups_notrap(&map, &keys));
    rows.push(row(
        "hash_lookup",
        &java,
        &h_chk,
        &h_jz,
        "Depends on JDK/rustc; not zero-copy shaped",
    ));

    let table: String = rows.iter().map(format_row).collect::<Vec<_>>().join("\n");

    let doc = format!(
        r#"# JZero vs JVM — benchmark results (Phase D.3 / D.3.1)

**Environment:** {host}  
**Harness:** seed `0x4A5A3031`, warmup {warmup}, samples {samples} per median  
**Paths:** *Rust checked* ≈ HotSpot-style bounds; *JZero* ≈ AOT + `@ZeroCopy` / notrap / arena (representative native harness until in-process AOT load lands)

## Summary table

| Workload | HotSpot (ms) | Rust checked (ms) | JZero (ms) | HotSpot/JZero | P99 Rust (µs) | P99 JZero (µs) | P99 HotSpot (µs) | Peak RSS Rust (KiB) | Peak RSS JZero (KiB) | Notes |
|----------|--------------|-------------------|------------|---------------|---------------|----------------|------------------|---------------------|----------------------|-------|
{table}

## Latency (hdrhistogram)

Iteration-level histograms (P50/P95/P99/P99.9) are recorded for every **full-scan** workload in the harness. Per-op lookup latency for `hash_lookup` is aggregated over `{lookup_ops}` lookups per sample.

## Where JZero does **not** win (honest)

- **Hash maps:** JDK `HashMap` + C2 is extremely mature; JZero's contract shines on **zero-copy bytes**, not generic collections.
- **Branch-heavy logic:** When the bottleneck is unpredictable control flow, JVM and native code converge; AOT does not remove branch mispredicts.
- **Bulk CRC intrinsics:** HotSpot's `CRC32.update(byte[])` may use SIMD inside the JDK; our *checked byte loop* baseline is slower by design.
- **Micro P99 on Windows:** Timer resolution canquantize sub-µs samples; treat tail latency as directional.

## Reproduce

```bash
cargo run -p jzero-benchmarks --release --bin benchmark_report
```

Java baseline (PowerShell): `Set-Location benches\\java_baseline`; `javac --release 11 *.java`; `java D31Suite`

See also: [`docs/PROOF_OF_ZERO_COPY.md`](PROOF_OF_ZERO_COPY.md).
"#,
        host = host_banner(),
        warmup = jzero_benchmarks::WARMUP,
        samples = jzero_benchmarks::SAMPLES,
        lookup_ops = LOOKUP_OPS,
        table = table,
    );

    let path = root.join("docs/BENCHMARK_RESULTS.md");
    std::fs::write(&path, doc).expect("write report");
    println!("Wrote {}", path.display());
    for r in &rows {
        println!(
            "{}: hotspot={:?} checked={:.3} jzero={:.3}",
            r.workload, r.hotspot_ms, r.rust_checked_ms, r.jzero_ms
        );
    }
}
