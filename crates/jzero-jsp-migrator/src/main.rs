use anyhow::Result;
use clap::Parser;
use jzero_jsp_migrator::extract_business_logic;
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
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let src = fs::read_to_string(&cli.path)?;
    let report = extract_business_logic(&src);
    println!("{report:#?}");
    Ok(())
}