use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use url::form_urlencoded;

/// Pure-Rust YouTube signature cipher operations (zero JS engine required).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum CipherOp {
    Reverse,
    Slice { count: usize },
    Swap { index: usize },
}

pub fn apply_cipher_ops(signature: &str, ops: &[CipherOp]) -> String {
    let mut chars: Vec<char> = signature.chars().collect();
    for op in ops {
        match *op {
            CipherOp::Reverse => chars.reverse(),
            CipherOp::Slice { count } => {
                if count >= chars.len() {
                    chars.clear();
                } else {
                    chars.drain(0..count);
                }
            }
            CipherOp::Swap { index } => {
                if !chars.is_empty() {
                    let pos = index % chars.len();
                    chars.swap(0, pos);
                }
            }
        }
    }
    chars.into_iter().collect()
}

/// Decodes a `signatureCipher` query string (`s=...&sp=sig&url=...`) and applies cipher ops.
pub fn decipher_stream_url(signature_cipher: &str, ops: &[CipherOp]) -> Option<String> {
    let mut sig = None;
    let mut sig_param = "signature".to_string();
    let mut base_url = None;

    for (k, v) in form_urlencoded::parse(signature_cipher.as_bytes()) {
        match k.as_ref() {
            "s" => sig = Some(v.into_owned()),
            "sp" if !v.is_empty() => sig_param = v.into_owned(),
            "url" => base_url = Some(v.into_owned()),
            _ => {}
        }
    }

    let raw_sig = sig?;
    let mut url = url::Url::parse(&base_url?).ok()?;
    let deciphered = apply_cipher_ops(&raw_sig, ops);
    url.query_pairs_mut().append_pair(&sig_param, &deciphered);
    Some(url.to_string())
}

/// Extracts `reverse`, `splice`, and `swap` operations directly from YouTube player JS
/// without requiring an embedded JS runtime.
pub fn extract_cipher_ops(player_js: &str) -> Option<Vec<CipherOp>> {
    // 1. Locate decipher function body containing `a=a.split("")` and `return a.join("")`
    let split_marker = ".split(\"\")";
    let mut search_from = 0usize;
    let (body, helper_name) = loop {
        let rel = player_js[search_from..].find(split_marker)?;
        let split_pos = search_from + rel;
        let after_split = split_pos + split_marker.len();
        let end_rel = player_js[after_split..].find(".join(\"\")")?;
        let raw_body = &player_js[after_split..after_split + end_rel];
        // Heuristic: decipher body is compact and calls `OBJ.fn(a,N)` statements.
        if raw_body.len() < 1200 {
            if let Some(obj) = first_helper_object_name(raw_body) {
                break (raw_body, obj);
            }
        }
        search_from = after_split;
    };

    // 2. Locate helper object definition: `var|let|const OBJ={...};` or `,OBJ={...}` / `;OBJ={...}`
    let obj_start = find_helper_object_start(player_js, &helper_name)?;
    let obj_end_rel = player_js[obj_start..].find("};")?;
    let obj_body = &player_js[obj_start..obj_start + obj_end_rel];

    // 3. Classify each method in the helper object.
    let mut method_kinds: HashMap<String, CipherOpKind> = HashMap::new();
    for entry in obj_body.split("},") {
        let Some((name_raw, fn_body)) = entry.split_once(':') else {
            continue;
        };
        let name = name_raw.trim().trim_matches('"').trim_matches('\'');
        if name.is_empty() {
            continue;
        }
        let kind = if fn_body.contains(".reverse()") {
            CipherOpKind::Reverse
        } else if fn_body.contains(".splice(") {
            CipherOpKind::Slice
        } else if fn_body.contains('%') || fn_body.contains(".length") {
            CipherOpKind::Swap
        } else {
            continue;
        };
        method_kinds.insert(name.to_string(), kind);
    }

    // 4. Parse ordered statements `helper.METHOD(arg, num)`.
    let call_prefix = format!("{helper_name}.");
    let mut ops = Vec::new();
    for stmt in body.split(';') {
        let s = stmt.trim();
        let Some(rest) = s.strip_prefix(&call_prefix) else {
            continue;
        };
        let Some((method_raw, args_raw)) = rest.split_once('(') else {
            continue;
        };
        let method = method_raw.trim();
        let Some(kind) = method_kinds.get(method) else {
            continue;
        };
        let num = args_raw
            .trim_end_matches(')')
            .split(',')
            .nth(1)
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        ops.push(match kind {
            CipherOpKind::Reverse => CipherOp::Reverse,
            CipherOpKind::Slice => CipherOp::Slice { count: num },
            CipherOpKind::Swap => CipherOp::Swap { index: num },
        });
    }

    (!ops.is_empty()).then_some(ops)
}

#[derive(Debug, Clone, Copy)]
enum CipherOpKind {
    Reverse,
    Slice,
    Swap,
}

fn find_helper_object_start(player_js: &str, helper_name: &str) -> Option<usize> {
    let patterns = [
        format!("var {helper_name}={{"),
        format!("let {helper_name}={{"),
        format!("const {helper_name}={{"),
        format!(";{helper_name}={{"),
        format!(",{helper_name}={{"),
    ];
    for pat in patterns {
        if let Some(pos) = player_js.find(&pat) {
            return Some(pos + pat.len());
        }
    }
    None
}

fn first_helper_object_name(body: &str) -> Option<String> {
    for stmt in body.split(';') {
        let s = stmt.trim();
        if s.is_empty() || s.starts_with("return") {
            continue;
        }
        if let Some((obj, rest)) = s.split_once('.') {
            if !obj.is_empty()
                && obj.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
                && rest.contains('(')
            {
                return Some(obj.to_string());
            }
        }
    }
    None
}

/// Simple in-memory cache mapping player JS version/hash to parsed cipher ops.
#[derive(Debug, Default)]
pub struct CipherOpsCache {
    entries: HashMap<String, Vec<CipherOp>>,
}

impl CipherOpsCache {
    pub fn get(&self, player_key: &str) -> Option<&[CipherOp]> {
        self.entries.get(player_key).map(Vec::as_slice)
    }

    pub fn get_or_extract(&mut self, player_key: &str, player_js: &str) -> Option<&[CipherOp]> {
        if !self.entries.contains_key(player_key) {
            let ops = extract_cipher_ops(player_js)?;
            self.entries.insert(player_key.to_string(), ops);
        }
        self.entries.get(player_key).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_reverse_slice_swap_and_builds_deciphered_url() {
        let ops = [
            CipherOp::Swap { index: 2 },
            CipherOp::Reverse,
            CipherOp::Slice { count: 1 },
        ];
        // "abcdef" -> swap(2) "cbadef" -> reverse "fedabc" -> slice(1) "edabc"
        assert_eq!(apply_cipher_ops("abcdef", &ops), "edabc");

        let cipher = "s=abcdef&sp=sig&url=https%3A%2F%2Faudio.example.com%2Fvideoplayback%3Fitag%3D251";
        let out = decipher_stream_url(cipher, &ops).unwrap();
        assert!(out.starts_with("https://audio.example.com/videoplayback?"));
        assert!(out.contains("itag=251"));
        assert!(out.contains("sig=edabc"));
    }

    #[test]
    fn empty_or_oversized_slice_and_swap_never_panic() {
        assert_eq!(apply_cipher_ops("", &[CipherOp::Swap { index: 7 }, CipherOp::Reverse]), "");
        assert_eq!(apply_cipher_ops("abc", &[CipherOp::Slice { count: 99 }]), "");
    }

    #[test]
    fn extracts_and_caches_ops_from_minified_player_js() {
        let js = r#"
            var Qp={ab:function(a){a.reverse()},cd:function(a,b){a.splice(0,b)},ef:function(a,b){var c=a[0];a[0]=a[b%a.length];a[b%a.length]=c}};
            var dec=function(a){a=a.split("");Qp.ef(a,2);Qp.ab(a,17);Qp.cd(a,1);return a.join("")};
        "#;
        let ops = extract_cipher_ops(js).unwrap();
        assert_eq!(
            ops,
            vec![
                CipherOp::Swap { index: 2 },
                CipherOp::Reverse,
                CipherOp::Slice { count: 1 },
            ]
        );
        assert_eq!(apply_cipher_ops("abcdef", &ops), "edabc");

        let mut cache = CipherOpsCache::default();
        assert_eq!(cache.get_or_extract("base_v1", js).unwrap().len(), 3);
        assert_eq!(cache.get_or_extract("base_v1", "").unwrap().len(), 3);

        let js_const = r#"
            const Zz={r:function(a){a.reverse()},s:function(a,b){a.splice(0,b)}};
            function f(a){a=a.split("");Zz.r(a,0);Zz.s(a,2);return a.join("")}
        "#;
        assert_eq!(
            extract_cipher_ops(js_const).unwrap(),
            vec![CipherOp::Reverse, CipherOp::Slice { count: 2 }]
        );
    }
}
