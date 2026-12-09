use anyhow::{Context, Result};
use ariadne::{Color, Label, Report, ReportKind, Source};
use clap::{Parser, Subcommand};
use jzero_codegen::{compile_and_link, compile_program_and_link};
use jzero_ir::lower;
use jzero_types::main_println_literal;
use jzero_jsp_migrator::{extract_business_logic, report_to_json, scan_jsp_directory};
use jzero_lexer::lex;
use jzero_optimizer::OptPipeline;
use jzero_parser::parse_source;
use jzero_parser::ParseError;
use jzero_types::type_check;
use std::path::{Path, PathBuf};
use std::time::Instant;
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
    },
    /// Parse and type-check without codegen
    Check {
        path: PathBuf,
    },
    /// Extract business logic from legacy JSP (stub)
    Jsp {
        path: PathBuf,
        /// Scan directory for `.jsp` files
        #[arg(long)]
        scan: bool,
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Compile { path, output, object } => {
            compile_file(&path, &output, object.as_deref())
        }
        Commands::Check { path } => check_file(&path),
        Commands::Jsp { path, scan, json } => jsp_command(&path, scan, json),
    };

    if let Err(err) = result {
        tracing::error!("{err:#}");
        std::process::exit(1);
    }
    Ok(())
}

fn compile_file(path: &Path, output: &Path, object: Option<&Path>) -> Result<()> {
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
        .map(|c| c.name.as_str())
        .unwrap_or("<unknown>");
    tracing::debug!(class = %class_name, "parsed program");
    let checked = type_check(program).map_err(|e| anyhow::anyhow!(e.to_string()))?;

    let use_ir_bootstrap = main_println_literal(&checked.program).is_some()
        && checked.program.classes.first().is_some_and(|c| {
            c.methods
                .iter()
                .find(|m| m.name == "main")
                .is_some_and(|m| m.body.stmts.len() == 1)
        });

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
            jzero_codegen::CodeGenerator::new()?
                .compile_program(&checked.program, tmp.path())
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
        compile_and_link(&ir, output).context("codegen and link")?;
        eprintln!(
            "compiled {} -> {} ({:.2?})",
            path.display(),
            output.display(),
            start.elapsed()
        );
    } else {
        compile_program_and_link(&checked.program, output).context("codegen and link")?;
        eprintln!(
            "compiled {} -> {} ({:.2?})",
            path.display(),
            output.display(),
            start.elapsed()
        );
    }
    Ok(())
}

fn check_file(path: &Path) -> Result<()> {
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
    Ok(())
}

const JSP_EXAMPLE: &str = "examples/jsp-migration-demo/welcome.jsp";

fn jsp_command(path: &Path, scan: bool, json: bool) -> Result<()> {
    if scan {
        if json {
            anyhow::bail!("--json with --scan is not implemented yet; run without --json");
        }
        if !path.is_dir() {
            anyhow::bail!(
                "not a directory: {}\nTry: jzero jsp examples/jsp-migration-demo --scan",
                path.display()
            );
        }
        let reports = scan_jsp_directory(path);
        if reports.is_empty() {
            anyhow::bail!("no .jsp files under {}", path.display());
        }
        for (file, report) in reports {
            println!("{file:?}: {report:#?}");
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
    let report = extract_business_logic(&src);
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