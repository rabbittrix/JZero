use clap::Parser;
use jzero_jsp_migrator::{MigratorError, extract_business_logic, report_to_json};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "jzero-jsp",
    author = "Roberto de Souza <rabbittrix@hotmail.com>",
    about = "JZero compiler — JSP business-logic extraction (stub)"
)]
struct Cli {
    path: PathBuf,
    /// Emit JSON instead of debug formatting
    #[arg(long)]
    json: bool,
}

fn main() -> Result<(), MigratorError> {
    let cli = Cli::parse();
    let src = fs::read_to_string(&cli.path).map_err(|e| MigratorError::Read(e.to_string()))?;
    let report = extract_business_logic(&src);
    if cli.json {
        println!(
            "{}",
            report_to_json(&report).map_err(|e| MigratorError::Parse(e.to_string()))?
        );
    } else {
        println!("{report:#?}");
    }
    Ok(())
}
