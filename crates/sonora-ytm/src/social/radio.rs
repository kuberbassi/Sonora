use crate::{YtmClient, YtmError, YtmResult};
use serde_json::Value;
use sonora_model::RadioStation;
use std::collections::HashSet;

impl YtmClient {
    pub async fn fetch_radio_stations(&self, query: Option<&str>) -> YtmResult<Vec<RadioStation>> {
        let hosts = [
            "https://de1.api.radio-browser.info",
            "https://fr1.api.radio-browser.info",
            "https://at1.api.radio-browser.info",
        ];
        let mut last_err = None;
        let mut directory_reached = false;
        let region = self.get_country_code();
        let query = query.map(str::trim).filter(|s| !s.is_empty());
        // Search by name first, then directory state or genre if no names match.
        let mut filters: Vec<Vec<(&str, &str)>> = match query {
            Some("worldwide") => vec![vec![]],
            Some(q) if q.eq_ignore_ascii_case("Delhi") => vec![vec![("countrycode", "IN"), ("state", q)], vec![("name", q)]],
            Some(q) => vec![vec![("name", q)], vec![("state", q)], vec![("tag", q)], vec![("country", q)]],
            None if region != "ZZ" => vec![vec![("countrycode", region.as_str())], vec![]],
            None => vec![vec![]],
        };
        for filter in &mut filters {
            filter.extend([("limit", "72"), ("order", "votes"), ("reverse", "true"), ("hidebroken", "true")]);
        }
        for filter in filters {
            for host in hosts {
                let url = url::Url::parse_with_params(&format!("{host}/json/stations/search"), &filter)
                    .map_err(|e| YtmError::Parse(e.to_string()))?;
                let Ok(resp) = self.http.get(url).send().await else {
                    continue;
                };
                if !resp.status().is_success() {
                    last_err = Some(YtmError::Parse(format!("Radio API HTTP {}", resp.status())));
                    continue;
                }
                let Ok(items) = resp.json::<Value>().await else {
                    continue;
                };
                directory_reached = true;
                let mut out = Vec::new();
                let mut seen_names = HashSet::new();
                if let Some(arr) = items.as_array() {
                    for s in arr {
                        if s.get("lastcheckok").and_then(Value::as_u64) == Some(0) {
                            continue;
                        }
                        let Some(stream_url) = s
                            .get("url_resolved")
                            .or_else(|| s.get("url"))
                            .and_then(Value::as_str)
                            .filter(|u| u.starts_with("http"))
                        else {
                            continue;
                        };
                        let name = s
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Radio")
                            .trim()
                            .to_string();
                        if name.is_empty() || !seen_names.insert(name.to_lowercase()) {
                            continue;
                        }
                        out.push(RadioStation {
                            id: s
                                .get("stationuuid")
                                .and_then(Value::as_str)
                                .unwrap_or(stream_url)
                                .to_string(),
                            name,
                            country: s
                                .get("country")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            tags: s
                                .get("tags")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            stream_url: stream_url.to_string(),
                            favicon: s
                                .get("favicon")
                                .and_then(Value::as_str)
                                .filter(|u| u.starts_with("http"))
                                .map(ToString::to_string),
                            bitrate: s.get("bitrate").and_then(Value::as_u64).unwrap_or(128) as u32,
                        });
                    }
                }
                if !out.is_empty() {
                    return Ok(out);
                }
                break;
            }
        }
        if directory_reached { Ok(Vec::new()) } else {
            Err(last_err.unwrap_or_else(|| YtmError::Parse("Radio directory unavailable".into())))
        }
    }
}
