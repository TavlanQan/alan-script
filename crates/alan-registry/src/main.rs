//! CLI-обёртка над `alan_registry`.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

use alan_registry::{validate, Severity};

#[derive(Parser)]
#[command(
    name = "alan-registry",
    version,
    about = "Реестр аланской письменности: чтение и валидация"
)]
struct Cli {
    /// Каталог с CSV-файлами реестра (mapping/).
    #[arg(long, default_value = "mapping")]
    mapping_dir: PathBuf,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Проверить согласованность CSV-файлов реестра.
    Check,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Check => check(&cli.mapping_dir)?,
    }
    Ok(())
}

fn check(mapping_dir: &Path) -> anyhow::Result<()> {
    let issues = validate(mapping_dir)?;

    let mut errors = 0usize;
    let mut warnings = 0usize;

    for issue in &issues {
        let prefix = match issue.severity {
            Severity::Error => {
                errors += 1;
                "error"
            }
            Severity::Warning => {
                warnings += 1;
                "warning"
            }
        };
        match issue.line {
            Some(n) => eprintln!("{}: {}:{}: {}", prefix, issue.file, n, issue.message),
            None => eprintln!("{}: {}: {}", prefix, issue.file, issue.message),
        }
    }

    if errors > 0 {
        eprintln!("\n{} ошибок, {} предупреждений", errors, warnings);
        std::process::exit(1);
    } else if warnings > 0 {
        println!("OK ({} предупреждений, ошибок нет)", warnings);
    } else {
        println!("OK");
    }
    Ok(())
}
