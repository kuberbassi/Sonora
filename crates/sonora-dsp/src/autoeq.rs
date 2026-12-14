//! Shared AutoEq index and ParametricEQ.txt parser for headphone frequency response correction.

use serde::{Deserialize, Serialize};

use crate::eq::ParametricBand;
use crate::filters::FilterKind;

pub const AUTOEQ_RAW_BASE: &str =
    "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results";
pub const AUTOEQ_INDEX_MAX_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoEqEntry {
    pub name: String,
    pub source: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoEqProfile {
    pub name: String,
    pub source: String,
    pub preamp_db: f32,
    pub bands: Vec<ParametricBand>,
}

/// Parses `- [Model Name](./source/rig/Model%20Name) by Measurer on Rig` rows from AutoEq `INDEX.md`.
pub fn parse_autoeq_index(text: &str) -> Vec<AutoEqEntry> {
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if !line.starts_with("- [") {
            continue;
        }
        let Some(rest) = line.strip_prefix("- [") else {
            continue;
        };
        let Some((by_idx, source_tail)) = rsplit_by_marker(rest) else {
            continue;
        };
        let head = &rest[..by_idx];
        let Some(split_pos) = head.rfind("](") else {
            continue;
        };
        let name = &head[..split_pos];
        let path = &head[split_pos + 2..];
        if name.trim().is_empty() || !path.starts_with("./") {
            continue;
        }
        let source = source_tail
            .split(" on ")
            .next()
            .unwrap_or(source_tail)
            .trim()
            .to_string();
        out.push(AutoEqEntry {
            name: name.to_string(),
            source,
            path: path.to_string(),
        });
    }
    out
}

fn rsplit_by_marker(s: &str) -> Option<(usize, &str)> {
    let idx = s.rfind(") by ")?;
    Some((idx, &s[idx + 5..]))
}

/// Finds models containing every whitespace-separated token in `query`, shortest names first.
pub fn search_autoeq_index<'a>(
    entries: &'a [AutoEqEntry],
    query: &str,
    limit: usize,
) -> Vec<&'a AutoEqEntry> {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut matches: Vec<&'a AutoEqEntry> = entries
        .iter()
        .filter(|e| {
            let low = e.name.to_ascii_lowercase();
            words.iter().all(|w| low.contains(w))
        })
        .collect();
    matches.sort_by_key(|e| e.name.len());
    matches.truncate(limit);
    matches
}

/// Builds the raw GitHub URL for an AutoEq entry's `ParametricEQ.txt`.
pub fn autoeq_profile_url(entry: &AutoEqEntry) -> String {
    let trimmed = entry.path.strip_prefix("./").unwrap_or(&entry.path);
    let segments: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();
    let tail = segments.last().copied().unwrap_or("");
    let encoded_path = segments.join("/");
    let encoded_tail = if tail.is_empty() {
        "ParametricEQ.txt".to_string()
    } else {
        format!("{tail}%20ParametricEQ.txt")
    };
    format!("{AUTOEQ_RAW_BASE}/{encoded_path}/{encoded_tail}")
}

/// Parses an AutoEq `ParametricEQ.txt` body into a normalized `AutoEqProfile`.
pub fn parse_autoeq_parametric(
    text: &str,
    name: &str,
    source: &str,
) -> Result<AutoEqProfile, String> {
    let mut preamp_db: Option<f32> = None;
    let mut bands = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("Preamp:") {
            let num_str = rest.trim().strip_suffix("dB").unwrap_or(rest).trim();
            if let Ok(v) = num_str.parse::<f32>() {
                preamp_db = Some(v);
            }
            continue;
        }
        if !line.starts_with("Filter ") {
            continue;
        }
        if let Some(band) = parse_filter_line(line) {
            bands.push(band);
        }
    }

    let preamp = preamp_db.ok_or_else(|| "No preamp in the AutoEq profile".to_string())?;
    if bands.is_empty() {
        return Err("No active filters in the AutoEq profile".to_string());
    }
    Ok(AutoEqProfile {
        name: name.to_string(),
        source: source.to_string(),
        preamp_db: preamp,
        bands,
    })
}

fn parse_filter_line(line: &str) -> Option<ParametricBand> {
    let (_, spec) = line.split_once(':')?;
    let tokens: Vec<&str> = spec.split_whitespace().collect();
    if tokens.first().copied() != Some("ON") {
        return None;
    }
    let kind = match tokens.get(1).copied()? {
        "PK" => FilterKind::Peaking,
        "LSC" | "LS" => FilterKind::LowShelf,
        "HSC" | "HS" => FilterKind::HighShelf,
        _ => return None,
    };
    let mut fc = None;
    let mut gain = None;
    let mut q = None;
    let mut idx = 2usize;
    while idx + 1 < tokens.len() {
        match tokens[idx] {
            "Fc" => fc = tokens[idx + 1].parse::<f64>().ok(),
            "Gain" => gain = tokens[idx + 1].parse::<f64>().ok(),
            "Q" => q = tokens[idx + 1].parse::<f64>().ok(),
            _ => {}
        }
        idx += 1;
    }
    Some(ParametricBand {
        freq_hz: fc?.clamp(15.0, 22_000.0),
        gain_db: gain?.clamp(-24.0, 24.0),
        q: q?.clamp(0.1, 20.0),
        kind,
        enabled: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_autoeq_index_handles_parentheses_in_model_names() {
        let index = "\
- [Sony WH-1000XM5 (ANC Off)](./oratory1990/Harman%20over-ear%202018/Sony%20WH-1000XM5%20(ANC%20Off)) by oratory1990 on GRAS 45BC-10\n\
- [Moondrop Chu II](./crinacle/Harman%20in-ear%202019v2/Moondrop%20Chu%20II) by crinacle on B&K 4620\n";
        let entries = parse_autoeq_index(index);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Sony WH-1000XM5 (ANC Off)");
        assert_eq!(entries[0].source, "oratory1990");
        assert!(autoeq_profile_url(&entries[1]).ends_with("Moondrop%20Chu%20II/Moondrop%20Chu%20II%20ParametricEQ.txt"));

        let hits = search_autoeq_index(&entries, "chu ii", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "Moondrop Chu II");
    }

    #[test]
    fn parses_parametric_eq_txt_bands_and_preamp() {
        let body = "\
Preamp: -6.4 dB
Filter 1: ON LSC Fc 105.0 Hz Gain 5.8 dB Q 0.70
Filter 2: OFF PK Fc 250.0 Hz Gain -3.0 dB Q 1.20
Filter 3: ON PK Fc 2400 Hz Gain -4.1 dB Q 2.15
Filter 4: ON HSC Fc 10000 Hz Gain 2.3 dB Q 0.71
";
        let prof = parse_autoeq_parametric(body, "Test Phone", "oratory1990").unwrap();
        assert!((prof.preamp_db + 6.4).abs() < 1e-4);
        assert_eq!(prof.bands.len(), 3);
        assert_eq!(prof.bands[0].kind, FilterKind::LowShelf);
        assert_eq!(prof.bands[1].kind, FilterKind::Peaking);
        assert_eq!(prof.bands[2].kind, FilterKind::HighShelf);
    }
}
