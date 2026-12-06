//! Транслитератор «кириллица → аланское письмо».
//!
//! Порядок из handoff (раздел 4.4):
//! 1. разбить слово на звуки;
//! 2. найти лигатуры, длинные первыми (лигатуры сохраняют гласную);
//! 3. к оставшимся гласным применить правила позиции (раздел 3.4);
//! 4. вывести знаки в порядке чтения.

use std::collections::HashMap;
use std::path::Path;

use alan_registry::{read_alphabet, read_ligatures, Record};
use anyhow::{anyhow, bail, Result};

const SOFT_VOWELS: &[&str] = &["I", "E", "YO_YU"]; // И, Э, Ё/Ю

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Consonant,
    Vowel,
    Ligature,
}

#[derive(Debug, Clone)]
pub struct Sound {
    pub name: String,
    pub kind: Kind,
}

impl Sound {
    fn consonant(n: &str) -> Self {
        Self {
            name: n.into(),
            kind: Kind::Consonant,
        }
    }
    fn vowel(n: &str) -> Self {
        Self {
            name: n.into(),
            kind: Kind::Vowel,
        }
    }
    fn ligature(n: &str) -> Self {
        Self {
            name: n.into(),
            kind: Kind::Ligature,
        }
    }
}

#[derive(Debug, Clone)]
struct LigatureRule {
    inputs: Vec<String>,
    glyph: String,
}

pub struct Transliterator {
    by_name: HashMap<String, Record>,
    ligature_rules: Vec<LigatureRule>,
}

impl Transliterator {
    pub fn load(mapping_dir: &Path) -> Result<Self> {
        let alphabet = read_alphabet(mapping_dir)?;
        let ligatures = read_ligatures(mapping_dir)?;
        let by_name = alphabet.into_iter().map(|r| (r.name.clone(), r)).collect();
        let mut ligature_rules: Vec<LigatureRule> = ligatures
            .into_iter()
            .map(|l| LigatureRule {
                inputs: l.input.split('+').map(String::from).collect(),
                glyph: l.glyph,
            })
            .collect();
        ligature_rules.sort_by_key(|r| std::cmp::Reverse(r.inputs.len()));
        Ok(Self {
            by_name,
            ligature_rules,
        })
    }

    pub fn transliterate(&self, word: &str) -> Result<Vec<Sound>> {
        let sounds = self.split_sounds(word)?;
        let sounds = self.apply_softness(sounds);
        let sounds = self.apply_ligatures(sounds);
        let sounds = self.apply_vowel_rules(sounds);
        Ok(sounds)
    }

    pub fn to_names(&self, sounds: &[Sound]) -> String {
        sounds
            .iter()
            .map(|s| s.name.clone())
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn to_hex(&self, sounds: &[Sound]) -> Result<String> {
        let mut out = Vec::new();
        for s in sounds {
            let r = self
                .by_name
                .get(&s.name)
                .ok_or_else(|| anyhow!("знак '{}' не найден в реестре", s.name))?;
            out.push(r.cp.clone());
        }
        Ok(out.join(" "))
    }

    pub fn to_chars(&self, sounds: &[Sound]) -> Result<String> {
        let mut out = String::new();
        for s in sounds {
            let r = self
                .by_name
                .get(&s.name)
                .ok_or_else(|| anyhow!("знак '{}' не найден в реестре", s.name))?;
            let cp = u32::from_str_radix(&r.cp, 16)
                .map_err(|e| anyhow!("cp '{}' не hex: {}", r.cp, e))?;
            let ch = char::from_u32(cp).ok_or_else(|| anyhow!("cp {} невалиден", r.cp))?;
            out.push(ch);
        }
        Ok(out)
    }

    fn split_sounds(&self, word: &str) -> Result<Vec<Sound>> {
        let upper: String = word.chars().flat_map(|c| c.to_uppercase()).collect();
        let chars: Vec<char> = upper.chars().collect();
        let mut result: Vec<Sound> = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];

            // Диграфы — до одиночных букв
            if c == 'Д' && chars.get(i + 1) == Some(&'Ж') {
                result.push(Sound::consonant("DZHE"));
                i += 2;
                continue;
            }
            if c == 'Н' && chars.get(i + 1) == Some(&'Г') {
                result.push(Sound::consonant("ENG"));
                i += 2;
                continue;
            }

            // Твёрдый и мягкий знак не пишутся
            if c == 'Ъ' || c == 'Ь' {
                i += 1;
                continue;
            }

            // Явный апостроф — пометить предыдущий согласный как мягкий
            if c == '\'' || c == '\u{2019}' {
                if let Some(last) = result.last_mut() {
                    if last.kind == Kind::Consonant && !last.name.ends_with("_APOS") {
                        last.name.push_str("_APOS");
                    }
                }
                i += 1;
                continue;
            }

            let vowel_name = match c {
                'А' => Some("A"),
                'Ы' => Some("Y"),
                'О' | 'У' => Some("O_U"),
                'Ё' | 'Ю' => Some("YO_YU"),
                'Е' | 'Э' => Some("E"),
                'И' => Some("I"),
                _ => None,
            };
            if let Some(name) = vowel_name {
                result.push(Sound::vowel(name));
                i += 1;
                continue;
            }

            let consonant_name = match c {
                'Б' => Some("BE"),
                'Г' => Some("GHE"),
                'Д' => Some("DE"),
                'З' => Some("ZE"),
                'К' => Some("KA"),
                'Л' => Some("EL"),
                'М' => Some("EM"),
                'Н' => Some("EN"),
                'П' => Some("PE"),
                'Р' => Some("ER"),
                'С' => Some("ES"),
                'Т' => Some("TE"),
                'Ч' => Some("CHE"),
                'Х' => Some("KHA"),
                'Ш' => Some("SHA"),
                'Й' => Some("SHORT_I"),
                'Ў' => Some("SHORT_U"),
                'Ж' => Some("ZHE"),
                _ => None,
            };
            if let Some(name) = consonant_name {
                result.push(Sound::consonant(name));
                i += 1;
                continue;
            }

            bail!("неизвестная буква '{}' в слове '{}'", c, word);
        }
        Ok(result)
    }

    fn apply_softness(&self, mut sounds: Vec<Sound>) -> Vec<Sound> {
        for i in 0..sounds.len() {
            if sounds[i].kind != Kind::Consonant {
                continue;
            }
            if sounds[i].name.ends_with("_APOS") {
                continue;
            }
            if let Some(soft) = nearest_vowel_soft(&sounds, i) {
                if soft {
                    let candidate = format!("{}_APOS", sounds[i].name);
                    if self.by_name.contains_key(&candidate) {
                        sounds[i].name = candidate;
                    }
                }
            }
        }
        sounds
    }

    fn apply_ligatures(&self, sounds: Vec<Sound>) -> Vec<Sound> {
        let mut result = Vec::new();
        let mut i = 0;
        while i < sounds.len() {
            let mut matched = false;
            for rule in &self.ligature_rules {
                if i + rule.inputs.len() > sounds.len() {
                    continue;
                }
                let window: Vec<&str> = sounds[i..i + rule.inputs.len()]
                    .iter()
                    .map(|s| s.name.as_str())
                    .collect();
                let expected: Vec<&str> = rule.inputs.iter().map(|s| s.as_str()).collect();
                if window == expected {
                    result.push(Sound::ligature(&rule.glyph));
                    i += rule.inputs.len();
                    matched = true;
                    break;
                }
            }
            if !matched {
                result.push(sounds[i].clone());
                i += 1;
            }
        }
        result
    }

    fn apply_vowel_rules(&self, sounds: Vec<Sound>) -> Vec<Sound> {
        let n = sounds.len();
        let mut result = Vec::new();
        for (i, s) in sounds.into_iter().enumerate() {
            let keep = match s.kind {
                Kind::Ligature | Kind::Consonant => true,
                Kind::Vowel => match s.name.as_str() {
                    "A" | "E" => i + 1 == n,
                    "O_U" | "YO_YU" => i == 0 || i + 1 == n,
                    "Y" | "I" => true,
                    _ => true,
                },
            };
            if keep {
                result.push(s);
            }
        }
        result
    }
}

fn nearest_vowel_soft(sounds: &[Sound], i: usize) -> Option<bool> {
    for s in &sounds[i + 1..] {
        match s.kind {
            Kind::Vowel => return Some(SOFT_VOWELS.contains(&s.name.as_str())),
            Kind::Consonant => continue,
            Kind::Ligature => return None,
        }
    }
    for s in sounds[..i].iter().rev() {
        match s.kind {
            Kind::Vowel => return Some(SOFT_VOWELS.contains(&s.name.as_str())),
            Kind::Consonant => continue,
            Kind::Ligature => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn t() -> Transliterator {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mapping");
        Transliterator::load(&dir).unwrap()
    }

    #[test]
    fn samples_all_pass() {
        let tr = t();
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mapping");
        let samples = alan_registry::read_spelling(&dir).unwrap();
        assert!(!samples.is_empty(), "samples пуст");
        for s in samples {
            let sounds = tr
                .transliterate(&s.word)
                .unwrap_or_else(|e| panic!("word {}: {}", s.word, e));
            let actual = tr.to_names(&sounds);
            assert_eq!(actual, s.glyphs_in_reading_order, "word {}", s.word);
        }
    }

    #[test]
    fn hex_dzhash() {
        let tr = t();
        let sounds = tr.transliterate("ДЖАШ").unwrap();
        assert_eq!(tr.to_hex(&sounds).unwrap(), "E006 E019");
    }

    #[test]
    fn unknown_letter_errors() {
        let tr = t();
        assert!(tr.transliterate("ВА").is_err());
    }
}
