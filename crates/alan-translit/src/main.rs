//! CLI-обёртка `alan-translit`.

use std::path::PathBuf;

use alan_translit::Transliterator;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "alan-translit",
    version,
    about = "Транслитератор кириллицы в аланское письмо"
)]
struct Cli {
    #[arg(long, default_value = "mapping")]
    mapping_dir: PathBuf,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Транслитерировать одно слово.
    Word {
        /// Формат вывода: names | hex | chars.
        #[arg(long, default_value = "names")]
        format: String,
        /// Слово в кириллице.
        word: String,
    },
    /// Прогнать samples/spelling.csv и сравнить с ожидаемым.
    Test,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let tr = Transliterator::load(&cli.mapping_dir)?;
    match cli.cmd {
        Cmd::Word { format, word } => {
            let sounds = tr.transliterate(&word)?;
            match format.as_str() {
                "names" => println!("{}", tr.to_names(&sounds)),
                "hex" => println!("{}", tr.to_hex(&sounds)?),
                "chars" => println!("{}", tr.to_chars(&sounds)?),
                other => anyhow::bail!("format: names|hex|chars, получено '{}'", other),
            }
        }
        Cmd::Test => {
            let samples = alan_registry::read_spelling(&cli.mapping_dir)?;
            let mut pass = 0usize;
            let mut fail = 0usize;
            for s in &samples {
                let sounds = tr.transliterate(&s.word)?;
                let actual = tr.to_names(&sounds);
                if actual == s.glyphs_in_reading_order {
                    pass += 1;
                    println!("PASS {} → {}", s.word, actual);
                } else {
                    fail += 1;
                    println!(
                        "FAIL {}: expected '{}', got '{}'",
                        s.word, s.glyphs_in_reading_order, actual
                    );
                }
            }
            println!("\nИтого: {} PASS, {} FAIL", pass, fail);
            if fail > 0 {
                std::process::exit(1);
            }
        }
    }
    Ok(())
}
