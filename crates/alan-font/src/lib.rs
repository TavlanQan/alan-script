//! Сборка шрифта аланской письменности из SVG-скелетов.
//!
//! Конвейер: SVG → контуры (svgtypes + roxmltree) → UFO (norad) → TTF (fontc).

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use alan_registry::{read_alphabet, read_ligatures, Record};
use anyhow::{anyhow, bail, Context, Result};
use norad::fontinfo::{IntegerOrFloat, NonNegativeIntegerOrFloat};
use norad::{Codepoints, Contour, ContourPoint, Font, Glyph, PointType};
use roxmltree::Document;
use svgtypes::{PathParser, PathSegment};

pub const UNITS_PER_EM: u32 = 1000;
pub const ASCENDER: f64 = 800.0;
pub const DESCENDER: i32 = -200;
pub const CAP_HEIGHT: i32 = 700;
pub const X_HEIGHT: i32 = 500;
pub const DEFAULT_WIDTH: f64 = 600.0;
pub const FONT_FAMILY: &str = "Alan Script";
pub const FONT_STYLE: &str = "Regular";

/// SVG viewBox — 0..1000, y вниз. UFO — y вверх, 0 = baseline.
fn ufo_y(svg_y: f64) -> f64 {
    ASCENDER - svg_y
}

// ===== SVG =====

fn parse_svg_paths(svg_path: &Path) -> Result<Vec<Vec<PathSegment>>> {
    let content =
        fs::read_to_string(svg_path).with_context(|| format!("read {}", svg_path.display()))?;
    let doc =
        Document::parse(&content).with_context(|| format!("parse xml {}", svg_path.display()))?;
    let mut paths = Vec::new();
    for node in doc.descendants().filter(|n| n.has_tag_name("path")) {
        let Some(d) = node.attribute("d") else {
            continue;
        };
        let mut segments = Vec::new();
        for seg in PathParser::from(d) {
            let seg =
                seg.map_err(|e| anyhow!("parse d='{}' in {}: {}", d, svg_path.display(), e))?;
            segments.push(seg);
        }
        paths.push(segments);
    }
    Ok(paths)
}

/// Подпуть SVG → `Contour`. Только абсолютные `M`/`L`/`Z`.
///
/// В UFO закрытый контур **не начинается** с `Move`: все точки `Line`/`Curve`.
/// Если в SVG есть `Z` — контур закрытый; если нет — открытый, первая точка `Move`.
fn segments_to_contour(segments: &[PathSegment]) -> Result<Contour> {
    let mut points: Vec<ContourPoint> = Vec::new();
    let mut closed = false;
    for seg in segments {
        match *seg {
            PathSegment::MoveTo { abs: true, x, y } | PathSegment::LineTo { abs: true, x, y } => {
                points.push(ContourPoint::new(
                    x,
                    ufo_y(y),
                    PointType::Line,
                    false,
                    None,
                    None,
                ));
            }
            PathSegment::MoveTo { abs: false, .. } | PathSegment::LineTo { abs: false, .. } => {
                bail!("относительные команды не поддержаны: {:?}", seg);
            }
            PathSegment::ClosePath { .. } => {
                closed = true;
            }
            other => {
                bail!(
                    "в скелетах v0 поддержаны только M/L/Z, встретилось: {:?}",
                    other
                );
            }
        }
    }
    if points.is_empty() {
        bail!("подпуть без точек");
    }
    if !closed {
        points[0].typ = PointType::Move;
    }
    Ok(Contour::new(points, None))
}

// ===== UFO =====

pub fn build_ufo(svg_dir: &Path, mapping_dir: &Path, out_ufo: &Path) -> Result<()> {
    let records = read_alphabet(mapping_dir)?;
    let ligatures = read_ligatures(mapping_dir)?;

    let by_id: HashMap<&str, &Record> = records.iter().map(|r| (r.id.as_str(), r)).collect();

    let mut font = Font::new();
    font.font_info.family_name = Some(FONT_FAMILY.to_string());
    font.font_info.style_name = Some(FONT_STYLE.to_string());
    font.font_info.units_per_em = Some(NonNegativeIntegerOrFloat::from(UNITS_PER_EM));
    font.font_info.ascender = Some(ASCENDER);
    font.font_info.descender = Some(IntegerOrFloat::from(DESCENDER));
    font.font_info.cap_height = Some(IntegerOrFloat::from(CAP_HEIGHT));
    font.font_info.x_height = Some(IntegerOrFloat::from(X_HEIGHT));

    // Пробел
    let mut space = Glyph::new("space");
    space.width = 250.0;
    space.codepoints = Codepoints::new([' ']);
    font.default_layer_mut().insert_glyph(space);

    let mut imported_names: Vec<String> = Vec::new();
    for entry in fs::read_dir(svg_dir).with_context(|| format!("read_dir {}", svg_dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("svg") {
            continue;
        }
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .with_context(|| format!("non-utf8 stem: {}", path.display()))?;
        let record = by_id.get(id).with_context(|| {
            format!(
                "SVG {}: id '{}' не найден в alphabet.csv",
                path.display(),
                id
            )
        })?;

        let glyph_name = format!("alan.{}", record.name.to_lowercase());
        let cp = u32::from_str_radix(&record.cp, 16)
            .with_context(|| format!("cp '{}' не hex", record.cp))?;
        let ch = char::from_u32(cp).with_context(|| format!("cp {} вне диапазона", cp))?;

        let paths = parse_svg_paths(&path)?;
        if paths.is_empty() {
            bail!("SVG {}: нет ни одного <path>", path.display());
        }

        let mut glyph = Glyph::new(&glyph_name);
        glyph.codepoints = Codepoints::new([ch]);
        glyph.width = DEFAULT_WIDTH;
        for segs in &paths {
            glyph.contours.push(segments_to_contour(segs)?);
        }
        font.default_layer_mut().insert_glyph(glyph);
        imported_names.push(glyph_name);
    }

    // features.fea — только для правил, у которых все части и результат есть в UFO.
    let available: std::collections::HashSet<&str> =
        imported_names.iter().map(|s| s.as_str()).collect();
    let mut fea = String::from("languagesystem DFLT dflt;\n\nfeature liga {\n");
    let mut used_rules = 0usize;
    let mut skipped_rules = 0usize;
    for lig in &ligatures {
        let glyph_name = format!("alan.{}", lig.glyph.to_lowercase());
        let parts: Vec<String> = lig
            .input
            .split('+')
            .map(|p| format!("alan.{}", p.to_lowercase()))
            .collect();
        let all_present = available.contains(glyph_name.as_str())
            && parts.iter().all(|p| available.contains(p.as_str()));
        if !all_present {
            skipped_rules += 1;
            continue;
        }
        fea.push_str(&format!("    sub {} by {};\n", parts.join(" "), glyph_name));
        used_rules += 1;
    }
    fea.push_str("} liga;\n");

    if out_ufo.exists() {
        fs::remove_dir_all(out_ufo).with_context(|| format!("rm {}", out_ufo.display()))?;
    }
    font.save(out_ufo)
        .with_context(|| format!("save ufo {}", out_ufo.display()))?;
    fs::write(out_ufo.join("features.fea"), fea).context("write features.fea")?;

    println!("    глифов импортировано: {}", imported_names.len());
    println!(
        "    правил liga: {} применено, {} пропущено (нет нужных глифов)",
        used_rules, skipped_rules
    );
    Ok(())
}

// ===== fontc =====

pub fn run_fontc(ufo_dir: &Path, out_ttf: &Path) -> Result<()> {
    if let Some(parent) = out_ttf.parent() {
        fs::create_dir_all(parent)?;
    }
    // fontc 2.x: позиционный INPUT_SOURCE + -o OUTPUT_FILE
    let output = Command::new("fontc")
        .arg(ufo_dir)
        .arg("-o")
        .arg(out_ttf)
        .output()
        .context("не удалось запустить fontc (он в PATH? см. 4b-A)")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        bail!(
            "fontc failed (exit {}):\n--- stdout ---\n{}\n--- stderr ---\n{}",
            output.status.code().unwrap_or(-1),
            stdout,
            stderr
        );
    }
    Ok(())
}

// ===== Оркестратор =====

pub fn build(svg_dir: &Path, mapping_dir: &Path, out_dir: &Path) -> Result<()> {
    let ufo_dir = out_dir.join("AlanScript.ufo");
    let ttf_path = out_dir.join("AlanScript.ttf");

    println!("[1/3] SVG → UFO: {}", ufo_dir.display());
    build_ufo(svg_dir, mapping_dir, &ufo_dir)?;

    println!(
        "[2/3] fontc: {} → {}",
        ufo_dir.display(),
        ttf_path.display()
    );
    run_fontc(&ufo_dir, &ttf_path)?;

    println!("[3/3] готово: {}", ttf_path.display());
    Ok(())
}

pub fn check(svg_dir: &Path, mapping_dir: &Path) -> Result<()> {
    let records = read_alphabet(mapping_dir)?;
    let mut found = 0usize;
    let mut entries: Vec<_> = fs::read_dir(svg_dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("svg") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");
        match records.iter().find(|r| r.id == stem) {
            Some(rec) => {
                println!("  {} → {} ({})", stem, rec.name, rec.cp);
                found += 1;
            }
            None => println!("  {} → НЕТ в alphabet.csv", stem),
        }
    }
    println!("итого: {} SVG", found);
    Ok(())
}

// ===== Тесты =====

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ufo_y_inverts() {
        assert_eq!(ufo_y(0.0), ASCENDER);
        assert_eq!(ufo_y(1000.0), DESCENDER as f64);
        assert_eq!(ufo_y(800.0), 0.0);
    }

    #[test]
    fn parse_simple_svg_path() {
        let segs: Vec<PathSegment> = PathParser::from("M 0 0 L 100 0 L 100 100 Z")
            .map(|s| s.unwrap())
            .collect();
        let contour = segments_to_contour(&segs).unwrap();
        assert_eq!(contour.points.len(), 3);
        // Z есть → контур закрытый → первая точка не Move
        assert!(contour.is_closed());
    }

    #[test]
    fn open_contour_first_point_is_move() {
        let segs: Vec<PathSegment> = PathParser::from("M 0 0 L 100 0")
            .map(|s| s.unwrap())
            .collect();
        let contour = segments_to_contour(&segs).unwrap();
        assert_eq!(contour.points[0].typ, PointType::Move);
        assert!(!contour.is_closed());
    }

    #[test]
    fn absolute_only_enforced() {
        let segs: Vec<PathSegment> = PathParser::from("m 10 10").map(|s| s.unwrap()).collect();
        let err = segments_to_contour(&segs).unwrap_err();
        assert!(err.to_string().contains("относительные"));
    }
}
