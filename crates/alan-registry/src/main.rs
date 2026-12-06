//! CLI-обёртка над `alan_registry`. Вся логика — в lib.rs, чтобы её
//! можно было тестировать без запуска процесса.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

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
        Cmd::Check => {
            println!("mapping_dir = {}", cli.mapping_dir.display());
            println!("check: not implemented yet");
        }
    }
    Ok(())
}
