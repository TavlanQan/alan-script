//! Реестр аланской письменности: чтение и валидация `mapping/*.csv`.

use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

/// Одна строка `mapping/alphabet.csv`.
#[derive(Debug, Deserialize)]
pub struct Record {
    pub id: String,
    pub cp: String,
    pub name: String,
    pub kind: String,
    pub reading: String,
    pub written_at: String,
    pub status: String,
    pub notes: String,
}

/// Ошибки чтения реестра.
#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("не удалось прочитать файл: {0}")]
    Io(#[from] std::io::Error),
    #[error("ошибка CSV: {0}")]
    Csv(#[from] csv::Error),
}

/// Прочитать `mapping/alphabet.csv` из каталога `dir`.
pub fn read_alphabet(dir: &Path) -> Result<Vec<Record>, RegistryError> {
    let mut rdr = csv::Reader::from_path(dir.join("alphabet.csv"))?;
    let records = rdr.deserialize::<Record>().collect::<Result<Vec<_>, _>>()?;
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn mapping_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mapping")
    }

    #[test]
    fn read_alphabet_v03() {
        let records = read_alphabet(&mapping_dir()).expect("read_alphabet must succeed");
        assert_eq!(records.len(), 56, "в v0.3 ровно 56 строк");
        assert_eq!(records[0].id, "A001");
        assert_eq!(records[0].name, "BE");
        assert_eq!(records[0].reading, "Б");
    }
}
