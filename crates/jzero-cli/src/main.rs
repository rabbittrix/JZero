use anyhow::{Context, Result};
use ariadne::{Color, Label, Report, ReportKind, Source};
use clap::{Parser, Subcommand};
use jzero_codegen::{
    compile_and_link_with, compile_program_to_shared, exported_method_symbols,
    link_shared_library_with, CodegenOptions, CodeGenerator, LinkOptions, LtoMode, OptLevel,
    PgoMode,
};
use jzero_enterprise::{
    append_audit_event, build_compile_sbom, build_enterprise_manifest, AuditEvent, AuditKind,
    EnterprisePolicy,
};
use jzero_runtime::{CompileTraceEvent, GLOBAL_METRICS, RUNTIME_ABI};
use jzero_verify::verify_checked_program;
use jzero_ir::lower;
use jzero_types::main_println_literal;
use jzero_jsp_migrator::{
    extract_business_logic_at, report_to_json, scan_jsp_directory, scan_jsp_directory_json,
    write_extracted_java,
};
use jzero_lexer::lex;
use jzero_optimizer::OptPipeline;
use jzero_parser::parse_source;
use jzero_parser::ParseError;
use jzero_types::{type_check, type_check_with_options, TypeCheckOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use tracing_subscriber::EnvFilter;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[derive(Parser)]
#[command(
    name = "jzero",
    version,
    author = "Roberto de Souza <rabbittrix@hotmail.com>",
    about = "JZero compiler — AOT Java to native binaries"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compile a Java source file to a native executable
    Compile {
        /// Input .java file
        path: PathBuf,
        /// Output executable path
        #[arg(short, long)]
        output: PathBuf,
        /// Emit object file only (skip link step)
        #[arg(long)]
        object: Option<PathBuf>,
        /// Cranelift opt level: `none` or `speed` (default, Phase 3)
        #[arg(long, default_value = "speed")]
        opt: String,
        /// Library / object-only mode (no `main` required; for Rust host AOT link)
        #[arg(long)]
        library: bool,
        /// Enable SIMD intrinsics in codegen (default on for x86_64/aarch64)
        #[arg(long, default_value_t = true)]
        simd: bool,
        /// Link-time optimization: `none`, `thin`, or `fat` (Phase 7; needs capable host linker)
        #[arg(long, default_value = "none")]
        lto: String,
        /// LLVM PGO instrumentation at link (`-fprofile-instr-generate`)
        #[arg(long)]
        pgo_instrument: bool,
        /// LLVM PGO profile to consume at link (`.profdata`)
        #[arg(long)]
        pgo_use: Option<PathBuf>,
        /// Write `jzero` verification sidecar JSON next to the executable
        #[arg(long)]
        emit_verify: bool,
        /// Link output as shared library (`.dll` / `.so`; requires `--library`)
        #[arg(long)]
        shared: bool,
        /// Write CycloneDX-style SBOM JSON next to the artifact
        #[arg(long)]
        emit_sbom: bool,
        /// Write enterprise deployment manifest JSON next to the artifact
        #[arg(long)]
        emit_manifest: bool,
        /// Append a compile audit event to this JSONL file
        #[arg(long)]
        audit_log: Option<PathBuf>,
        /// Append compile phase timings as JSONL (Phase 8 observability)
        #[arg(long)]
        trace_json: Option<PathBuf>,
    },
    /// Parse and type-check without codegen
    Check {
        path: PathBuf,
        /// Print Phase 2 `MemoryPlan` as JSON after a successful check
        #[arg(long)]
        memory: bool,
    },
    /// Extract business logic from legacy JSP (Phase 4)
    Jsp {
        path: PathBuf,
        /// Scan directory for `.jsp` / `.jspf` files
        #[arg(long)]
        scan: bool,
        #[arg(long)]
        json: bool,
        /// Write extracted `*Extracted.java` skeleton(s) into this directory
        #[arg(long)]
        emit_dir: Option<PathBuf>,
    },
    /// Emit proof-obligation report for a type-checked program (Phase 7)
    Verify {
        path: PathBuf,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        audit_log: Option<PathBuf>,
    },
    /// Poll a `.java` source and rebuild a shared library on change (Phase 8)
    Watch {
        path: PathBuf,
        /// Dylib output path (`.dll`, `.so`, `.dylib`)
        #[arg(short, long)]
        output: PathBuf,
        /// Library mode (default; no `main`)
        #[arg(long, default_value_t = true)]
        library: bool,
        #[arg(long, default_value = "500")]
        debounce_ms: u64,
        #[arg(long)]
        audit_log: Option<PathBuf>,
    },
    /// Print SBOM JSON for a type-checked program (no codegen)
    Sbom {
        path: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Dump process-wide JZero metrics snapshot as JSON
    Metrics,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Compile {
            path,
            output,
            object,
            library,
            opt,
            simd,
            lto,
            pgo_instrument,
            pgo_use,
            emit_verify,
            shared,
            emit_sbom,
            emit_manifest,
            audit_log,
            trace_json,
        } => compile_file(
            &path,
            &output,
            object.as_deref(),
            library,
            &opt,
            simd,
            &lto,
            pgo_instrument,
            pgo_use.as_deref(),
            emit_verify,
            shared,
            emit_sbom,
            emit_manifest,
            audit_log.as_deref(),
            trace_json.as_deref(),
        ),
        Commands::Check { path, memory } => check_file(&path, memory),
        Commands::Verify {
            path,
            json,
            out,
            audit_log,
        } => verify_file(&path, json, out.as_deref(), audit_log.as_deref()),
        Commands::Jsp {
            path,
            scan,
            json,
            emit_dir,
        } => jsp_command(&path, scan, json, emit_dir.as_deref()),
        Commands::Watch {
            path,
            output,
            library,
            debounce_ms,
            audit_log,
        } => watch_shared_library(
            &path,
            &output,
            library,
            debounce_ms,
            audit_log.as_deref(),
        ),
        Commands::Sbom { path, out } => sbom_file(&path, out.as_deref()),
        Commands::Metrics => {
            println!("{}", GLOBAL_METRICS.export_json());
            Ok(())
        }
    };

    if let Err(err) = result {
        tracing::error!("{err:#}");
        std::process::exit(1);
    }
    Ok(())
}

fn link_options_from_cli(
    lto: &str,
    pgo_instrument: bool,
    pgo_use: Option<&Path>,
) -> Result<LinkOptions> {
    let lto_mode = match lto {
        "none" => LtoMode::None,
        "thin" => LtoMode::Thin,
        "fat" => LtoMode::Fat,
        other => anyhow::bail!("unknown --lto {other} (use none|thin|fat)"),
    };
    let pgo = match (pgo_instrument, pgo_use) {
        (true, Some(_)) => anyhow::bail!("use only one of --pgo-instrument or --pgo-use"),
        (true, None) => PgoMode::Instrument {
            raw_profile: None,
        },
        (false, Some(path)) => PgoMode::Use {
            profdata: path.to_path_buf(),
        },
        (false, None) => PgoMode::None,
    };
    Ok(LinkOptions { lto: lto_mode, pgo })
}

fn compile_file(
    path: &Path,
    output: &Path,
    object: Option<&Path>,
    library: bool,
    opt: &str,
    simd: bool,
    lto: &str,
    pgo_instrument: bool,
    pgo_use: Option<&Path>,
    emit_verify: bool,
    shared: bool,
    emit_sbom: bool,
    emit_manifest: bool,
    audit_log: Option<&Path>,
    trace_json: Option<&Path>,
) -> Result<()> {
    let opt_level = match opt {
        "none" => OptLevel::None,
        "speed" => OptLevel::Speed,
        other => anyhow::bail!("unknown --opt {other} (use none|speed)"),
    };
    let mut codegen_opts = CodegenOptions::phase3();
    codegen_opts.opt_level = opt_level;
    codegen_opts.simd = simd;
    codegen_opts.link = link_options_from_cli(lto, pgo_instrument, pgo_use)?;
    let start = Instant::now();
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("read {}", path.display()))?;
    let file_id = path.display().to_string();
  tracing::debug!(
        tokens = lex(&source).map(|t| t.len()).unwrap_or(0),
        "lexed input"
    );
    let program = parse_source(&source).map_err(|e| {
        print_parse_error(&file_id, &source, &e);
        anyhow::anyhow!("parse failed")
    })?;
    let class_name = program
        .classes
        .first()
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "<unknown>".into());
    tracing::debug!(class = %class_name, "parsed program");
    let check_opts = TypeCheckOptions {
        require_main: !library,
    };
    let checked =
        type_check_with_options(program, check_opts).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    if shared && !library {
        anyhow::bail!("--shared requires --library (hot-reload dylibs export service symbols only)");
    }
    if library && object.is_none() && !shared {
        anyhow::bail!("--library requires --object or --shared (emit object for static host link, or --shared dylib)");
    }

    let verify_snapshot = if emit_verify && object.is_none() {
        Some(checked.clone())
    } else {
        None
    };

    let use_ir_bootstrap = main_println_literal(&checked.program).is_some()
        && checked.program.classes.first().is_some_and(|c| {
            c.methods
                .iter()
                .find(|m| m.name == "main")
                .is_some_and(|m| m.body.stmts.len() == 1)
        });

    let parse_done = Instant::now();
    append_trace_event(
        trace_json,
        CompileTraceEvent::new("parse_typecheck", parse_done.duration_since(start).as_secs_f64())
            .with_class(&class_name),
    )?;

    if shared {
        let link_opts = codegen_opts.link.clone();
        if let Some(obj) = object {
            let mut pic_opts = codegen_opts.clone();
            pic_opts.position_independent = true;
            CodeGenerator::with_options(pic_opts)?
                .compile_program(&checked, obj)
                .context("codegen object")?;
            let exports = exported_method_symbols(&checked.program);
            link_shared_library_with(obj, output, &link_opts, &exports).context("link shared")?;
        } else {
            compile_program_to_shared(&checked, output, &codegen_opts)
                .context("compile shared library")?;
        }
        eprintln!(
            "compiled {} -> {} ({:.2?})",
            path.display(),
            output.display(),
            start.elapsed()
        );
        finish_enterprise_sidecars(
            path,
            &class_name,
            output,
            emit_sbom,
            emit_manifest,
            verify_snapshot.as_ref(),
        )?;
        if let Some(ref snapshot) = verify_snapshot {
            write_verify_sidecar(snapshot, output)?;
        }
        record_compile_audit(audit_log, path, output, shared)?;
        GLOBAL_METRICS.inc("jzero_compile_total", 1);
        GLOBAL_METRICS.inc("jzero_shared_compile_total", 1);
        append_trace_event(
            trace_json,
            CompileTraceEvent::new("codegen_link_shared", start.elapsed().as_secs_f64())
                .with_class(&class_name),
        )?;
        return Ok(());
    }

    if let Some(obj) = object {
        if use_ir_bootstrap {
            let ir = lower(checked.clone()).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            let ir = OptPipeline::phase1().run(ir);
            jzero_codegen::compile_to_object(
                &ir,
                obj,
                &jzero_codegen::CodegenOptions::default(),
            )
            .context("codegen object")?;
        } else {
            let suffix = if cfg!(windows) { ".obj" } else { ".o" };
            let tmp = tempfile::Builder::new()
                .suffix(suffix)
                .tempfile_in(obj.parent().unwrap_or(Path::new(".")))?;
            CodeGenerator::with_options(codegen_opts.clone())?
                .compile_program(&checked, tmp.path())
                .context("codegen object")?;
            std::fs::copy(tmp.path(), obj).context("copy object")?;
        }
        eprintln!(
            "compiled {} -> {} ({:.2?})",
            path.display(),
            obj.display(),
            start.elapsed()
        );
    } else if use_ir_bootstrap {
        let ir = lower(checked).map_err(|e| anyhow::anyhow!(e.to_string()))?;
        compile_and_link_with(&ir, output, &codegen_opts.link).context("codegen and link")?;
        eprintln!(
            "compiled {} -> {} ({:.2?})",
            path.display(),
            output.display(),
            start.elapsed()
        );
    } else {
        jzero_codegen::compile_program_and_link_with(&checked, output, &codegen_opts)
           .context("codegen and link")?;
        eprintln!(
            "compiled {} -> {} ({:.2?})",
            path.display(),
            output.display(),
            start.elapsed()
        );
    }
    if let Some(ref snapshot) = verify_snapshot {
        write_verify_sidecar(snapshot, output)?;
    }
    finish_enterprise_sidecars(
        path,
        &class_name,
        output,
        emit_sbom,
        emit_manifest,
        verify_snapshot.as_ref(),
    )?;
    record_compile_audit(audit_log, path, output, false)?;
    GLOBAL_METRICS.inc("jzero_compile_total", 1);
    append_trace_event(
        trace_json,
        CompileTraceEvent::new("codegen_link", start.elapsed().as_secs_f64()).with_class(&class_name),
    )?;
    Ok(())
}

fn finish_enterprise_sidecars(
    source: &Path,
    class_name: &str,
    output: &Path,
    emit_sbom: bool,
    emit_manifest: bool,
    verify: Option<&jzero_types::CheckedProgram>,
) -> Result<()> {
    if !emit_sbom && !emit_manifest {
        return Ok(());
    }
    let sbom = build_compile_sbom(source, class_name, RUNTIME_ABI);
    if emit_sbom {
        let path = enterprise_sidecar_path(output, "jzero-sbom.json");
        std::fs::write(&path, serde_json::to_string_pretty(&sbom)?)
            .with_context(|| format!("write {}", path.display()))?;
        eprintln!("sbom -> {}", path.display());
    }
    if emit_manifest {
        let policy = EnterprisePolicy {
            require_verify_sidecar: verify.is_some(),
            allow_hot_reload: true,
        };
        let manifest = build_enterprise_manifest(class_name, RUNTIME_ABI, &sbom, policy);
        let path = enterprise_sidecar_path(output, "jzero-enterprise.json");
        std::fs::write(&path, serde_json::to_string_pretty(&manifest)?)
            .with_context(|| format!("write {}", path.display()))?;
        eprintln!("manifest -> {}", path.display());
    }
    Ok(())
}

fn enterprise_sidecar_path(output: &Path, leaf: &str) -> PathBuf {
    output.with_file_name(format!(
        "{}.{}",
        output.file_stem().unwrap_or_default().to_string_lossy(),
        leaf
    ))
}

fn record_compile_audit(
    audit_log: Option<&Path>,
    source: &Path,
    output: &Path,
    shared: bool,
) -> Result<()> {
    if let Some(log) = audit_log {
        let detail = if shared {
            "compiled shared library"
        } else {
            "compiled artifact"
        };
        let event = AuditEvent::new(AuditKind::Compile, detail)
            .with_source(source.display().to_string())
            .with_artifact(output.display().to_string());
        append_audit_event(log, &event).context("append audit log")?;
    }
    Ok(())
}

fn append_trace_event(path: Option<&Path>, event: CompileTraceEvent) -> Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let line = serde_json::to_string(&event)?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{line}")?;
    Ok(())
}

fn checked_program_from_path(path: &Path, require_main: bool) -> Result<jzero_types::CheckedProgram> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("read {}", path.display()))?;
    let file_id = path.display().to_string();
    let program = parse_source(&source).map_err(|e| {
        print_parse_error(&file_id, &source, &e);
        anyhow::anyhow!("parse failed")
    })?;
    type_check_with_options(
        program,
        TypeCheckOptions { require_main },
    )
    .map_err(|e| anyhow::anyhow!(e.to_string()))
}

fn sbom_file(path: &Path, out: Option<&Path>) -> Result<()> {
    let checked = checked_program_from_path(path, false)?;
    let class = checked
        .program
        .classes
        .first()
        .map(|c| c.name.as_str())
        .unwrap_or("<unknown>");
    let sbom = build_compile_sbom(path, class, RUNTIME_ABI);
    let json = serde_json::to_string_pretty(&sbom)?;
    if let Some(out) = out {
        std::fs::write(out, &json).context("write sbom")?;
        eprintln!("wrote {}", out.display());
    } else {
        println!("{json}");
    }
    Ok(())
}

fn watch_shared_library(
    path: &Path,
    output: &Path,
    library: bool,
    debounce_ms: u64,
    audit_log: Option<&Path>,
) -> Result<()> {
    if !library {
        anyhow::bail!("watch only supports --library shared rebuilds");
    }
    let debounce = Duration::from_millis(debounce_ms);
    let mut last_mtime: Option<SystemTime> = None;
    eprintln!(
        "watching {} -> {} (debounce {}ms, Ctrl+C to stop)",
        path.display(),
        output.display(),
        debounce_ms
    );
    loop {
        let meta = std::fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
        let mtime = meta.modified().ok();
        let changed = match (mtime, last_mtime) {
            (Some(cur), Some(prev)) => cur > prev,
            (Some(_), None) => true,
            _ => false,
        };
        if changed {
            std::thread::sleep(debounce);
            if let Err(err) = compile_file(
                path,
                output,
                None,
                true,
                "speed",
                true,
                "none",
                false,
                None,
                false,
                true,
                false,
                false,
                audit_log,
                None,
            ) {
                tracing::warn!("watch compile failed: {err:#}");
            } else if let Some(log) = audit_log {
                let event = AuditEvent::new(AuditKind::WatchReload, "watch rebuild ok")
                    .with_source(path.display().to_string())
                    .with_artifact(output.display().to_string());
                let _ = append_audit_event(log, &event);
                GLOBAL_METRICS.inc("jzero_hot_reload_generation", 1);
            }
            last_mtime = mtime;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn write_verify_sidecar(checked: &jzero_types::CheckedProgram, output: &Path) -> Result<()> {
    let report = verify_checked_program(checked);
    let sidecar = output.with_extension("jzero-verify.json");
    let json = serde_json::to_string_pretty(&report).context("serialize verification report")?;
    std::fs::write(&sidecar, json)
        .with_context(|| format!("write {}", sidecar.display()))?;
    eprintln!("verification -> {}", sidecar.display());
    Ok(())
}

fn verify_file(
    path: &Path,
    json: bool,
    out: Option<&Path>,
    audit_log: Option<&Path>,
) -> Result<()> {
    let checked = checked_program_from_path(path, true)?;
    let report = verify_checked_program(&checked);
  if json {
        let text = serde_json::to_string_pretty(&report)?;
        if let Some(path) = out {
            std::fs::write(path, &text).context("write verify output")?;
            eprintln!("wrote {}", path.display());
        } else {
            println!("{text}");
        }
    } else {
        println!(
            "verify OK: {} ({} static discharge, {} external)",
            report.class_name,
            report.discharged.len(),
            report
                .obligations
                .iter()
                .filter(|o| o.discharge == jzero_verify::DischargeKind::ExternalProver)
                .count()
        );
        if let Some(path) = out {
            let text = serde_json::to_string_pretty(&report)?;
            std::fs::write(path, text).context("write verify output")?;
        }
    }
    if let Some(log) = audit_log {
        let event = AuditEvent::new(AuditKind::Verify, "verification report emitted")
            .with_source(path.display().to_string());
        append_audit_event(log, &event).context("append audit log")?;
    }
    Ok(())
}

fn check_file(path: &Path, memory: bool) -> Result<()> {
    let source = std::fs::read_to_string(path).context("read source")?;
    let file_id = path.display().to_string();
    let program = parse_source(&source).map_err(|e| {
        print_parse_error(&file_id, &source, &e);
        anyhow::anyhow!("parse failed")
    })?;
    let checked = type_check(program).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let class = checked
        .program
        .classes
        .first()
        .map(|c| c.name.as_str())
        .unwrap_or("<unknown>");
    println!("OK: {class}");
    if memory {
        let json = serde_json::to_string_pretty(&checked.memory).context("serialize memory plan")?;
        println!("{json}");
    }
    Ok(())
}

const JSP_EXAMPLE: &str = "examples/jsp-migration-demo/welcome.jsp";

fn jsp_command(path: &Path, scan: bool, json: bool, emit_dir: Option<&Path>) -> Result<()> {
    if scan {
        if !path.is_dir() {
            anyhow::bail!(
                "not a directory: {}\nTry: jzero jsp examples/jsp-migration-demo --scan",
                path.display()
            );
        }
        if json {
            println!("{}", scan_jsp_directory_json(path)?);
            return Ok(());
        }
        let reports = scan_jsp_directory(path);
        if reports.is_empty() {
            anyhow::bail!("no .jsp/.jspf files under {}", path.display());
        }
        for (file, report) in reports {
            println!("{file:?}: {report:#?}");
        }
        if let Some(dir) = emit_dir {
            for (file, report) in scan_jsp_directory(path) {
                let class = report.suggested_class.clone();
                let out = write_extracted_java(dir, &class, &report)?;
                eprintln!("emitted {} from {}", out.display(), file.display());
            }
        }
        return Ok(());
    }
    if !path.is_file() {
        anyhow::bail!(
            "JSP file not found: {}\nTry: jzero jsp {JSP_EXAMPLE} --json",
            path.display()
        );
    }
    let src = std::fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    let report = extract_business_logic_at(&src, Some(path));
    if let Some(dir) = emit_dir {
        let out = write_extracted_java(dir, &report.suggested_class, &report)?;
        eprintln!("emitted {}", out.display());
    }
    if json {
        println!("{}", report_to_json(&report)?);
    } else {
        println!("{report:#?}");
    }
    Ok(())
}

fn print_parse_error(file_id: &str, source: &str, err: &ParseError) {
    let (offset, message) = match err {
        ParseError::Lexer(e) => {
            let pos = match e {
                jzero_lexer::LexerError::UnexpectedChar { position, .. }
                | jzero_lexer::LexerError::UnterminatedString { position }
                | jzero_lexer::LexerError::InvalidNumber { position } => *position,
            };
            (pos, e.to_string())
        }
        ParseError::UnexpectedToken { span, .. } => (span.start, err.to_string()),
        ParseError::Expected { span, .. } => (span.start, err.to_string()),
    };
    let len = source.len().max(1);
    let start = offset.min(len.saturating_sub(1));
    let end = (start + 1).min(len);

    let file = file_id.to_string();
    let _ = Report::build(ReportKind::Error, file.clone(), start)
        .with_code("jzero-parser")
        .with_message(message)
        .with_label(
            Label::new((file.clone(), start..end))
                .with_message("here")
                .with_color(Color::Red),
        )
        .finish()
        .eprint((file, Source::from(source)));
}

#[allow(dead_code)]
fn rayon_pool() -> &'static rayon::ThreadPool {
    use rayon::ThreadPoolBuilder;
    use std::sync::OnceLock;
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        ThreadPoolBuilder::new()
            .thread_name(|i| format!("jzero-rayon-{i}"))
            .build()
            .expect("rayon pool")
    })
}

#[allow(dead_code)]
fn _tokio_available() -> bool {
    tokio::runtime::Handle::try_current().is_ok()
}