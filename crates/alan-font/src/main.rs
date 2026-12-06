//! CLI-обёртка `alan-font`.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "alan-font",
    version,
    about = "Сборка шрифта аланской письменности"
)]
struct Cli {
    #[arg(long, default_value = "svg")]
    svg_dir: PathBuf,
    #[arg(long, default_value = "mapping")]
    mapping_dir: PathBuf,
    #[arg(long, default_value = "font")]
    out_dir: PathBuf,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Собрать AlanScript.ttf из SVG-скелетов.
    Build,
    /// Показать, какие SVG в svg/ есть в реестре.
    Check,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Build => alan_font::build(&cli.svg_dir, &cli.mapping_dir, &cli.out_dir),
        Cmd::Check => alan_font::check(&cli.svg_dir, &cli.mapping_dir),
    }
}
