//! Реестр аланской письменности: чтение и валидация `mapping/*.csv`.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

// ===== Модели данных =====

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
    /// Пусто для твёрдых/не-согласных; имя твёрдого согласного для мягких.
    pub soft_of: String,
}

#[derive(Debug, Deserialize)]
pub struct Ligature {
    pub glyph: String,
    pub input: String,
}

#[derive(Debug, Deserialize)]
pub struct HarmonyRow {
    pub from: String,
    pub from_members: String,
    pub to: String,
    pub to_members: String,
    pub both_ways: String,
}

#[derive(Debug, Deserialize)]
pub struct SpellingRow {
    pub word: String,
    pub glyphs_in_reading_order: String,
    pub note: String,
}

// ===== Ошибки =====

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("не удалось прочитать файл: {0}")]
    Io(#[from] std::io::Error),
    #[error("ошибка CSV: {0}")]
    Csv(#[from] csv::Error),
    #[error("не удалось найти каталог samples рядом с {0}")]
    SamplesDirMissing(std::path::PathBuf),
}

// ===== Валидация =====

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug)]
pub struct ValidationIssue {
    pub file: &'static str,
    pub line: Option<usize>,
    pub severity: Severity,
    pub message: String,
}

impl ValidationIssue {
    fn error(file: &'static str, line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            file,
            line,
            severity: Severity::Error,
            message: message.into(),
        }
    }
    fn warning(file: &'static str, line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            file,
            line,
            severity: Severity::Warning,
            message: message.into(),
        }
    }
}

// ===== Чтение =====

pub fn read_alphabet(dir: &Path) -> Result<Vec<Record>, RegistryError> {
    let mut rdr = csv::Reader::from_path(dir.join("alphabet.csv"))?;
    let records = rdr.deserialize::<Record>().collect::<Result<Vec<_>, _>>()?;
    Ok(records)
}

pub fn read_ligatures(dir: &Path) -> Result<Vec<Ligature>, RegistryError> {
    let mut rdr = csv::Reader::from_path(dir.join("ligatures.csv"))?;
    let records = rdr
        .deserialize::<Ligature>()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(records)
}

pub fn read_harmony(dir: &Path) -> Result<Vec<HarmonyRow>, RegistryError> {
    let mut rdr = csv::Reader::from_path(dir.join("harmony.csv"))?;
    let records = rdr
        .deserialize::<HarmonyRow>()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(records)
}

pub fn read_spelling(mapping_dir: &Path) -> Result<Vec<SpellingRow>, RegistryError> {
    let samples_dir = mapping_dir
        .parent()
        .map(|p| p.join("samples"))
        .ok_or_else(|| RegistryError::SamplesDirMissing(mapping_dir.to_path_buf()))?;
    let mut rdr = csv::Reader::from_path(samples_dir.join("spelling.csv"))?;
    let records = rdr
        .deserialize::<SpellingRow>()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(records)
}

// ===== Главная функция =====

pub fn validate(dir: &Path) -> Result<Vec<ValidationIssue>, RegistryError> {
    let alphabet = read_alphabet(dir)?;
    let ligatures = read_ligatures(dir)?;
    let harmony = read_harmony(dir)?;
    let spelling = read_spelling(dir)?;
    Ok(validate_data(&alphabet, &ligatures, &harmony, &spelling))
}

pub fn validate_data(
    alphabet: &[Record],
    ligatures: &[Ligature],
    harmony: &[HarmonyRow],
    spelling: &[SpellingRow],
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    // --- alphabet.csv ---
    let mut seen_ids: HashMap<&str, usize> = HashMap::new();
    let mut seen_cps: HashMap<&str, usize> = HashMap::new();
    let mut seen_names: HashMap<&str, usize> = HashMap::new();
    let mut names_to_record: HashMap<&str, &Record> = HashMap::new();
    let mut all_readings: HashSet<&str> = HashSet::new();
    let mut ligature_names: HashSet<&str> = HashSet::new();
    let mut has_soft: HashSet<&str> = HashSet::new();

    for (idx, rec) in alphabet.iter().enumerate() {
        let line = Some(idx + 2);

        if !is_valid_id(&rec.id) {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("id '{}' не соответствует ^[A-Z]+[0-9]{{3}}$", rec.id),
            ));
        }
        if let Some(prev) = seen_ids.insert(rec.id.as_str(), idx + 2) {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("id '{}' дублируется (первая строка {})", rec.id, prev),
            ));
        }
        if let Some(expected) = expected_id_prefix(&rec.kind) {
            if !rec.id.starts_with(expected) {
                issues.push(ValidationIssue::error(
                    "alphabet.csv",
                    line,
                    format!(
                        "id '{}' не начинается с '{}' для kind '{}'",
                        rec.id, expected, rec.kind
                    ),
                ));
            }
        }

        if !is_valid_cp(&rec.cp) {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("cp '{}' не является 4-значным uppercase hex", rec.cp),
            ));
        } else {
            let cp_val = u32::from_str_radix(rec.cp.as_str(), 16).unwrap();
            if let Some((lo, hi)) = cp_range_for_kind(&rec.kind) {
                if !(lo..=hi).contains(&cp_val) {
                    issues.push(ValidationIssue::error(
                        "alphabet.csv",
                        line,
                        format!(
                            "cp {} вне диапазона {:04X}..{:04X} для kind '{}'",
                            rec.cp, lo, hi, rec.kind
                        ),
                    ));
                }
            }
            if let Some(prev) = seen_cps.insert(rec.cp.as_str(), idx + 2) {
                issues.push(ValidationIssue::error(
                    "alphabet.csv",
                    line,
                    format!("cp '{}' дублируется (первая строка {})", rec.cp, prev),
                ));
            }
        }

        if !is_valid_name(&rec.name) {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("name '{}' не соответствует ^[A-Z][A-Z0-9_]*$", rec.name),
            ));
        }
        if let Some(prev) = seen_names.insert(rec.name.as_str(), idx + 2) {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("name '{}' дублируется (первая строка {})", rec.name, prev),
            ));
        }
        names_to_record.insert(rec.name.as_str(), rec);

        if !matches!(
            rec.kind.as_str(),
            "consonant" | "vowel" | "ligature" | "separator" | "numeral"
        ) {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("kind '{}' не из допустимых", rec.kind),
            ));
        }
        if !matches!(rec.written_at.as_str(), "any" | "final" | "initial|final") {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("written_at '{}' не из допустимых", rec.written_at),
            ));
        }
        if !matches!(
            rec.status.as_str(),
            "planned" | "sketched" | "drawn" | "imported" | "verified"
        ) {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("status '{}' не из допустимых", rec.status),
            ));
        }

        for r in rec.reading.split('|') {
            all_readings.insert(r);
        }
        if rec.kind == "ligature" {
            ligature_names.insert(rec.name.as_str());
        }
        if !rec.soft_of.is_empty() {
            has_soft.insert(rec.soft_of.as_str());
        }
    }

    // --- softness ---
    for (idx, rec) in alphabet.iter().enumerate() {
        if rec.soft_of.is_empty() {
            continue;
        }
        let line = Some(idx + 2);
        if rec.kind != "consonant" {
            issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("soft_of задан для не-согласного '{}'", rec.name),
            ));
            continue;
        }
        match names_to_record.get(rec.soft_of.as_str()) {
            None => issues.push(ValidationIssue::error(
                "alphabet.csv",
                line,
                format!("soft_of '{}' не найден в реестре", rec.soft_of),
            )),
            Some(hard) => {
                if hard.kind != "consonant" {
                    issues.push(ValidationIssue::error(
                        "alphabet.csv",
                        line,
                        format!(
                            "soft_of '{}' имеет kind '{}', а не consonant",
                            hard.name, hard.kind
                        ),
                    ));
                }
                if !hard.soft_of.is_empty() {
                    issues.push(ValidationIssue::error(
                        "alphabet.csv",
                        line,
                        format!("soft_of '{}' сам является мягким (soft-of-soft)", hard.name),
                    ));
                }
                let soft_reading_base = rec.reading.trim_end_matches('\'');
                if soft_reading_base != hard.reading {
                    issues.push(ValidationIssue::error(
                        "alphabet.csv",
                        line,
                        format!(
                            "мягкий '{}' читается '{}', а его твёрдый '{}' читается '{}'",
                            rec.name, rec.reading, hard.name, hard.reading
                        ),
                    ));
                }
            }
        }
    }

    // --- ligatures.csv ---
    let mut seen_pairs: HashSet<(&str, &str)> = HashSet::new();
    let mut ligatures_with_rules: HashSet<&str> = HashSet::new();

    for (idx, lig) in ligatures.iter().enumerate() {
        let line = Some(idx + 2);

        match names_to_record.get(lig.glyph.as_str()) {
            Some(r) => {
                if r.kind != "ligature" {
                    issues.push(ValidationIssue::error(
                        "ligatures.csv",
                        line,
                        format!(
                            "glyph '{}' имеет kind '{}', а не ligature",
                            lig.glyph, r.kind
                        ),
                    ));
                }
                ligatures_with_rules.insert(lig.glyph.as_str());
            }
            None => {
                issues.push(ValidationIssue::error(
                    "ligatures.csv",
                    line,
                    format!("glyph '{}' не найден в реестре", lig.glyph),
                ));
            }
        }

        for part in lig.input.split('+') {
            if !names_to_record.contains_key(part) {
                issues.push(ValidationIssue::error(
                    "ligatures.csv",
                    line,
                    format!("часть input '{}' не найдена в реестре", part),
                ));
            }
        }

        // Предупреждение при смешении твёрдых и мягких частей в одном правиле
        let parts: Vec<&str> = lig.input.split('+').collect();
        let any_soft = parts.iter().any(|p| p.ends_with("_APOS"));
        let any_hard_with_soft = parts
            .iter()
            .any(|p| !p.ends_with("_APOS") && has_soft.contains(p));
        if any_soft && any_hard_with_soft {
            issues.push(ValidationIssue::warning(
                "ligatures.csv",
                line,
                format!(
                    "input '{}' смешивает твёрдые и мягкие части — возможна опечатка",
                    lig.input
                ),
            ));
        }

        if !seen_pairs.insert((lig.glyph.as_str(), lig.input.as_str())) {
            issues.push(ValidationIssue::error(
                "ligatures.csv",
                line,
                format!(
                    "пара glyph='{}' input='{}' дублируется",
                    lig.glyph, lig.input
                ),
            ));
        }
    }

    for name in &ligature_names {
        if !ligatures_with_rules.contains(name) {
            issues.push(ValidationIssue::error(
                "ligatures.csv",
                None,
                format!("лигатура '{}' не имеет ни одного правила", name),
            ));
        }
    }

    // Overlap detection
    for (i, a_rule) in ligatures.iter().enumerate() {
        for (j, b_rule) in ligatures.iter().enumerate().skip(i + 1) {
            let a: Vec<&str> = a_rule.input.split('+').collect();
            let b: Vec<&str> = b_rule.input.split('+').collect();
            if a.len() < b.len() && is_contiguous_subsequence(&b, &a) {
                issues.push(ValidationIssue::warning(
                    "ligatures.csv",
                    Some(i + 2),
                    format!(
                        "правило '{}' ({}) входит в '{}' ({}), длинное должно идти первым",
                        a_rule.input, a_rule.glyph, b_rule.input, b_rule.glyph
                    ),
                ));
            } else if b.len() < a.len() && is_contiguous_subsequence(&a, &b) {
                issues.push(ValidationIssue::warning(
                    "ligatures.csv",
                    Some(j + 2),
                    format!(
                        "правило '{}' ({}) входит в '{}' ({}), длинное должно идти первым",
                        b_rule.input, b_rule.glyph, a_rule.input, a_rule.glyph
                    ),
                ));
            }
        }
    }

    // --- harmony.csv ---
    for (idx, h) in harmony.iter().enumerate() {
        let line = Some(idx + 2);
        for m in h.from_members.split('|') {
            if !all_readings.contains(m) {
                issues.push(ValidationIssue::error(
                    "harmony.csv",
                    line,
                    format!("from_members '{}' не является reading ни одного знака", m),
                ));
            }
        }
        for m in h.to_members.split('|') {
            if !all_readings.contains(m) {
                issues.push(ValidationIssue::error(
                    "harmony.csv",
                    line,
                    format!("to_members '{}' не является reading ни одного знака", m),
                ));
            }
        }
        if !matches!(h.both_ways.as_str(), "yes" | "no") {
            issues.push(ValidationIssue::error(
                "harmony.csv",
                line,
                format!("both_ways '{}' должен быть 'yes' или 'no'", h.both_ways),
            ));
        }
    }

    // --- samples/spelling.csv ---
    for (idx, s) in spelling.iter().enumerate() {
        let line = Some(idx + 2);
        for name in s.glyphs_in_reading_order.split_whitespace() {
            if !names_to_record.contains_key(name) {
                issues.push(ValidationIssue::error(
                    "samples/spelling.csv",
                    line,
                    format!("glyph '{}' не найден в реестре (word '{}')", name, s.word),
                ));
            }
        }
    }

    issues
}

// ===== Вспомогательные =====

fn is_valid_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 4 {
        return false;
    }
    let Some(letters_end) = bytes.iter().position(|b| b.is_ascii_digit()) else {
        return false;
    };
    if letters_end == 0 || letters_end == bytes.len() {
        return false;
    }
    bytes[..letters_end].iter().all(|b| b.is_ascii_uppercase())
        && bytes[letters_end..].len() == 3
        && bytes[letters_end..].iter().all(|b| b.is_ascii_digit())
}

fn is_valid_cp(s: &str) -> bool {
    s.len() == 4 && s.chars().all(|c| matches!(c, '0'..='9' | 'A'..='F'))
}

fn is_valid_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_uppercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn expected_id_prefix(kind: &str) -> Option<&'static str> {
    match kind {
        "consonant" => Some("A"),
        "vowel" => Some("V"),
        "ligature" => Some("L"),
        "separator" => Some("PUN"),
        "numeral" => Some("N"),
        _ => None,
    }
}

fn cp_range_for_kind(kind: &str) -> Option<(u32, u32)> {
    match kind {
        "consonant" => Some((0xE000, 0xE03F)),
        "vowel" => Some((0xE040, 0xE05F)),
        "ligature" => Some((0xE060, 0xE07F)),
        "separator" => Some((0xE090, 0xE09F)),
        "numeral" => Some((0xE100, 0xE13F)),
        _ => None,
    }
}

fn is_contiguous_subsequence(haystack: &[&str], needle: &[&str]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    (0..=(haystack.len() - needle.len()))
        .any(|start| haystack[start..start + needle.len()] == *needle)
}

// ===== Тесты =====

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn mapping_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mapping")
    }

    fn consonant(id: &str, cp: &str, name: &str) -> Record {
        Record {
            id: id.into(),
            cp: cp.into(),
            name: name.into(),
            kind: "consonant".into(),
            reading: "Т".into(),
            written_at: "any".into(),
            status: "planned".into(),
            notes: String::new(),
            soft_of: String::new(),
        }
    }

    fn soft_consonant(id: &str, cp: &str, name: &str, hard: &str, reading: &str) -> Record {
        Record {
            id: id.into(),
            cp: cp.into(),
            name: name.into(),
            kind: "consonant".into(),
            reading: reading.into(),
            written_at: "any".into(),
            status: "planned".into(),
            notes: String::new(),
            soft_of: hard.into(),
        }
    }

    #[test]
    fn read_alphabet_v04() {
        let records = read_alphabet(&mapping_dir()).expect("read_alphabet must succeed");
        assert_eq!(records.len(), 56);
        assert_eq!(records[0].id, "A001");
        assert_eq!(records[0].name, "BE");
        assert_eq!(records[0].reading, "Б");
        assert_eq!(records[0].soft_of, "");
        assert_eq!(records[1].name, "BE_APOS");
        assert_eq!(records[1].soft_of, "BE");
    }

    #[test]
    fn read_alphabet_v04_has_nine_soft_consonants() {
        let records = read_alphabet(&mapping_dir()).expect("read_alphabet must succeed");
        let soft_count = records.iter().filter(|r| !r.soft_of.is_empty()).count();
        assert_eq!(soft_count, 9);
    }

    #[test]
    fn validate_current_v04_has_no_errors() {
        let issues = validate(&mapping_dir()).expect("validate must succeed");
        let errors: Vec<_> = issues
            .iter()
            .filter(|i| matches!(i.severity, Severity::Error))
            .collect();
        assert!(
            errors.is_empty(),
            "неожиданные ошибки в v0.4: {:#?}",
            errors
        );
    }

    #[test]
    fn validate_detects_invalid_id_format() {
        let alphabet = vec![consonant("X1", "E000", "TEST")];
        let issues = validate_data(&alphabet, &[], &[], &[]);
        assert!(issues
            .iter()
            .any(|i| i.message.contains("^[A-Z]+[0-9]{3}$")));
    }

    #[test]
    fn validate_detects_duplicate_cp() {
        let alphabet = vec![
            consonant("A001", "E000", "AA"),
            consonant("A002", "E000", "BB"),
        ];
        let issues = validate_data(&alphabet, &[], &[], &[]);
        assert!(issues
            .iter()
            .any(|i| i.message.contains("cp 'E000' дублируется")));
    }

    #[test]
    fn validate_detects_cp_out_of_kind_range() {
        let alphabet = vec![consonant("A001", "E040", "AA")];
        let issues = validate_data(&alphabet, &[], &[], &[]);
        assert!(issues.iter().any(|i| i.message.contains("вне диапазона")));
    }

    #[test]
    fn validate_detects_missing_ligature_input() {
        let alphabet = vec![Record {
            id: "L001".into(),
            cp: "E060".into(),
            name: "LT".into(),
            kind: "ligature".into(),
            reading: "ЛТ".into(),
            written_at: "any".into(),
            status: "planned".into(),
            notes: String::new(),
            soft_of: String::new(),
        }];
        let ligatures = vec![Ligature {
            glyph: "LT".into(),
            input: "EL+TE".into(),
        }];
        let issues = validate_data(&alphabet, &ligatures, &[], &[]);
        assert!(issues
            .iter()
            .any(|i| i.message.contains("'EL'") && i.message.contains("не найдена")));
        assert!(issues
            .iter()
            .any(|i| i.message.contains("'TE'") && i.message.contains("не найдена")));
    }

    #[test]
    fn validate_detects_ligature_without_rules() {
        let alphabet = vec![Record {
            id: "L001".into(),
            cp: "E060".into(),
            name: "LT".into(),
            kind: "ligature".into(),
            reading: "ЛТ".into(),
            written_at: "any".into(),
            status: "planned".into(),
            notes: String::new(),
            soft_of: String::new(),
        }];
        let issues = validate_data(&alphabet, &[], &[], &[]);
        assert!(issues
            .iter()
            .any(|i| i.message.contains("не имеет ни одного правила")));
    }

    #[test]
    fn validate_detects_ligature_overlap() {
        let alphabet = vec![
            Record {
                id: "L001".into(),
                cp: "E060".into(),
                name: "IM".into(),
                kind: "ligature".into(),
                reading: "ИМ".into(),
                written_at: "any".into(),
                status: "planned".into(),
                notes: String::new(),
                soft_of: String::new(),
            },
            Record {
                id: "L002".into(),
                cp: "E061".into(),
                name: "DIM".into(),
                kind: "ligature".into(),
                reading: "ДИМ".into(),
                written_at: "any".into(),
                status: "planned".into(),
                notes: String::new(),
                soft_of: String::new(),
            },
        ];
        let ligatures = vec![
            Ligature {
                glyph: "IM".into(),
                input: "I+EM".into(),
            },
            Ligature {
                glyph: "DIM".into(),
                input: "DE+I+EM".into(),
            },
        ];
        let issues = validate_data(&alphabet, &ligatures, &[], &[]);
        assert!(issues
            .iter()
            .any(|i| matches!(i.severity, Severity::Warning) && i.message.contains("входит в")));
    }

    #[test]
    fn validate_detects_harmony_unknown_member() {
        let harmony = vec![HarmonyRow {
            from: "X".into(),
            from_members: "Я|Ё".into(),
            to: "Y".into(),
            to_members: "У|Ю".into(),
            both_ways: "no".into(),
        }];
        let issues = validate_data(&[], &[], &harmony, &[]);
        assert!(issues.iter().any(|i| i.file == "harmony.csv"
            && i.message.contains("from_members 'Я'")
            && i.message.contains("не является reading")));
    }

    #[test]
    fn validate_detects_spelling_unknown_glyph() {
        let spelling = vec![SpellingRow {
            word: "ТЕСТ".into(),
            glyphs_in_reading_order: "UNKNOWN".into(),
            note: String::new(),
        }];
        let issues = validate_data(&[], &[], &[], &spelling);
        assert!(issues
            .iter()
            .any(|i| i.message.contains("'UNKNOWN'") && i.message.contains("ТЕСТ")));
    }

    #[test]
    fn validate_soft_of_missing_hard() {
        let alphabet = vec![soft_consonant(
            "A001",
            "E000",
            "BE_APOS",
            "BE_MISSING",
            "Б'",
        )];
        let issues = validate_data(&alphabet, &[], &[], &[]);
        assert!(
            issues
                .iter()
                .any(|i| i.message.contains("soft_of 'BE_MISSING'")
                    && i.message.contains("не найден"))
        );
    }

    #[test]
    fn validate_soft_of_points_to_soft() {
        // BE → твёрдый, BE_APOS → мягкий BE, BE_DOUBLE → мягкий BE_APOS
        // (soft-of-soft). Reading твёрдого совпадает с базой мягкого,
        // чтобы тест ловил только одну ошибку — soft-of-soft.
        let alphabet = vec![
            Record {
                id: "A001".into(),
                cp: "E000".into(),
                name: "BE".into(),
                kind: "consonant".into(),
                reading: "Б".into(),
                written_at: "any".into(),
                status: "planned".into(),
                notes: String::new(),
                soft_of: String::new(),
            },
            soft_consonant("A002", "E001", "BE_APOS", "BE", "Б'"),
            soft_consonant("A003", "E002", "BE_DOUBLE", "BE_APOS", "Б'"),
        ];
        let issues = validate_data(&alphabet, &[], &[], &[]);
        assert!(issues
            .iter()
            .any(|i| i.message.contains("soft-of-soft") && i.message.contains("BE_APOS")));
    }

    #[test]
    fn validate_soft_of_reading_mismatch() {
        // Твёрдый BE читается 'Б', мягкий BE_APOS — 'П'' (опечатка).
        let alphabet = vec![
            Record {
                id: "A001".into(),
                cp: "E000".into(),
                name: "BE".into(),
                kind: "consonant".into(),
                reading: "Б".into(),
                written_at: "any".into(),
                status: "planned".into(),
                notes: String::new(),
                soft_of: String::new(),
            },
            soft_consonant("A002", "E001", "BE_APOS", "BE", "П'"),
        ];
        let issues = validate_data(&alphabet, &[], &[], &[]);
        assert!(issues
            .iter()
            .any(|i| i.message.contains("читается 'П''") && i.message.contains("читается 'Б'")));
    }
}
