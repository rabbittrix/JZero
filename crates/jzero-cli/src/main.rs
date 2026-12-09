use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use jzero_codegen::compile_and_link;
use jzero_ir::lower;
use jzero_optimizer::OptPipeline;
use jzero_parser::parse_source;
use jzero_types::type_check;
use std::path::{Path, PathBuf};
use std::time::Instant;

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
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Compile { path, output, object } => {
            compile_file(&path, &output, object.as_deref())
        }
        Commands::Check { path } => check_file(&path),
    }
}

fn compile_file(path: &Path, output: &Path, object: Option<&Path>) -> Result<()> {
    let start = Instant::now();
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("read {}", path.display()))?;
    let unit = parse_source(&source).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let typed = type_check(unit).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let ir = lower(typed).map_err(|e| anyhow::anyhow!(e.to_string()))?;

    if let Some(obj) = object {
        let ir = OptPipeline::phase1().run(ir);
        jzero_codegen::compile_to_object(
            &ir,
            obj,
            &jzero_codegen::CodegenOptions::default(),
        )
        .context("codegen object")?;
    } else {
        compile_and_link(&ir, output).context("codegen and link")?;
    }

    eprintln!(
        "compiled {} -> {} ({:.2?})",
        path.display(),
        output.display(),
        start.elapsed()
    );
    Ok(())
}

fn check_file(path: &Path) -> Result<()> {
    let source = std::fs::read_to_string(path).context("read source")?;
    let unit = parse_source(&source).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let typed = type_check(unit).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    println!("OK: {}", typed.println_message);
    Ok(())
}