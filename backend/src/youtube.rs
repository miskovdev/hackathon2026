//! Best-effort YouTube resolver: turn a search query into a real, embeddable video id.
//!
//! 1. fetch the public results page and read candidate `"videoId":"…"` values,
//! 2. validate each candidate with the oEmbed endpoint (exists, public, embeddable) — this also gives title + channel,
//! 3. cache the outcome (including misses) in SQLite so we never hammer YouTube.
//! If anything fails the caller falls back to a plain search link, so the UI never shows a dead preview.
use crate::db::{self, Db};
use regex::Regex;
use serde::Serialize;
use std::{sync::OnceLock, time::Duration};

#[derive(Clone, Debug, Serialize)]
pub struct Resolved { pub id: String, pub title: String, pub channel: String }

#[derive(Clone)]
pub struct YouTube { http: reqwest::Client }

fn id_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#""videoId":"([A-Za-z0-9_-]{11})""#).unwrap())
}

/// Unique candidate ids in page order.
pub fn parse_video_ids(html: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in id_re().captures_iter(html) {
        let id = c[1].to_string();
        if !out.contains(&id) { out.push(id); }
    }
    out
}

pub fn valid_id(id: &str) -> bool { id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') }

impl YouTube {
    pub fn new() -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(5)).user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36").build().expect("http client");
        YouTube { http }
    }

    async fn candidates(&self, query: &str) -> Vec<String> {
        let res = self.http.get("https://www.youtube.com/results").query(&[("search_query", query)])
            .header("Accept-Language", "en").header("Cookie", "CONSENT=YES+1").send().await;
        match res {
            Ok(r) if r.status().is_success() => parse_video_ids(&r.text().await.unwrap_or_default()).into_iter().take(4).collect(),
            Ok(r) => { tracing::debug!("youtube search status {}", r.status()); vec![] }
            Err(e) => { tracing::debug!("youtube search failed: {e}"); vec![] }
        }
    }

    /// (title, channel) when the video exists and may be embedded.
    pub async fn oembed(&self, id: &str) -> Option<(String, String)> {
        if !valid_id(id) { return None; }
        let r = self.http.get("https://www.youtube.com/oembed").query(&[("url", format!("https://www.youtube.com/watch?v={id}")), ("format", "json".into())]).send().await.ok()?;
        if !r.status().is_success() { return None; }
        let v: serde_json::Value = r.json().await.ok()?;
        Some((v["title"].as_str()?.to_string(), v["author_name"].as_str().unwrap_or("").to_string()))
    }

    /// Resolve a search query to a validated video, using the DB cache (misses are remembered for a day).
    pub async fn resolve(&self, pool: &Db, query: &str) -> Option<Resolved> {
        let key = format!("q:{}", query.trim().to_lowercase());
        if let Ok(Some((id, title, channel))) = db::cache_get(pool, &key).await {
            match id {
                Some(id) => return Some(Resolved { id, title, channel }),
                None => if db::cache_age_ms(pool, &key).await.ok().flatten().map_or(false, |a| a < 86_400_000) { return None; }
            }
        }
        for id in self.candidates(query).await {
            if let Some((title, channel)) = self.oembed(&id).await {
                let _ = db::cache_put(pool, &key, Some(&id), &title, &channel).await;
                return Some(Resolved { id, title, channel });
            }
        }
        let _ = db::cache_put(pool, &key, None, "", "").await;
        None
    }

    /// Title/channel for a known id (used to fill blanks in curated data). Cached.
    pub async fn meta(&self, pool: &Db, id: &str) -> Option<(String, String)> {
        let key = format!("id:{id}");
        if let Ok(Some((Some(_), title, channel))) = db::cache_get(pool, &key).await { return Some((title, channel)); }
        let (title, channel) = self.oembed(id).await?;
        let _ = db::cache_put(pool, &key, Some(id), &title, &channel).await;
        Some((title, channel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unique_ids_in_order() {
        let html = r#"..."videoId":"dQw4w9WgXcQ","thumbnail":{}...{"videoId":"abcdefghijk"} ..."videoId":"dQw4w9WgXcQ" "videoId":"short""#;
        assert_eq!(parse_video_ids(html), vec!["dQw4w9WgXcQ", "abcdefghijk"]);
    }

    #[test]
    fn rejects_malformed_ids() {
        assert!(valid_id("dQw4w9WgXcQ"));
        assert!(!valid_id("dQw4w9WgXc"));
        assert!(!valid_id("dQw4w9WgXc!"));
        assert!(!valid_id("../../etc/p"));
    }
}
