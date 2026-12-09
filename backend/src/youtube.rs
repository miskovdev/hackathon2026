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
pub struct Resolved { pub id: String, pub title: String, pub channel: String, pub published: Option<String> }

#[derive(Clone)]
pub struct YouTube { http: reqwest::Client, base: String }

fn id_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#""videoId":"([A-Za-z0-9_-]{11})""#).unwrap())
}

fn date_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"(?:"(?:publishDate|uploadDate|datePublished)"\s*:\s*"|itemprop="datePublished"\s+content=")(\d{4}-\d{2}-\d{2})"#).unwrap())
}

/// "YYYY-MM-DD" from a watch page (JSON-LD / player microformat / meta tag).
pub fn parse_published(html: &str) -> Option<String> { date_re().captures(html).map(|c| c[1].to_string()) }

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
        // YOUTUBE_BASE_URL exists so tests can point the resolver at a fake server; leave it unset in real use
        let base = std::env::var("YOUTUBE_BASE_URL").ok().filter(|b| !b.trim().is_empty()).unwrap_or_else(|| "https://www.youtube.com".into()).trim_end_matches('/').to_string();
        YouTube { http, base }
    }

    /// `recent` adds YouTube's own "uploaded this year · videos only" filter.
    async fn candidates(&self, query: &str, recent: bool) -> Vec<String> {
        let mut params = vec![("search_query", query)];
        if recent { params.push(("sp", "EgQIBRAB")); }
        let res = self.http.get(format!("{}/results", self.base)).query(&params)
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
        let r = self.http.get(format!("{}/oembed", self.base)).query(&[("url", format!("https://www.youtube.com/watch?v={id}")), ("format", "json".into())]).send().await.ok()?;
        if !r.status().is_success() { return None; }
        let v: serde_json::Value = r.json().await.ok()?;
        Some((v["title"].as_str()?.to_string(), v["author_name"].as_str().unwrap_or("").to_string()))
    }

    /// Publish date (YYYY-MM-DD) of a video, read from its watch page. Cached; misses are retried after a day.
    pub async fn published(&self, pool: &Db, id: &str) -> Option<String> {
        if !valid_id(id) { return None; }
        if let Ok(Some((d, at))) = db::date_get(pool, id).await {
            if d.is_some() || db::now_ms() - at < 86_400_000 { return d; }
        }
        let html = match self.http.get(format!("{}/watch", self.base)).query(&[("v", id)]).header("Accept-Language", "en").header("Cookie", "CONSENT=YES+1").send().await {
            Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
            _ => { let _ = db::date_put_retry_soon(pool, id).await; return None; } // network trouble: retry in ~10 min, not a day
        };
        let d = parse_published(&html);
        let _ = db::date_put(pool, id, d.as_deref()).await;
        d
    }

    /// Resolve a search query to a validated video, using the DB cache (misses are remembered for a day).
    /// With `cutoff` ("YYYY-MM-DD") only videos published on/after it are accepted: first from YouTube's own
    /// "this year" results (recent by construction), then from normal results whose real publish date is checked.
    pub async fn resolve(&self, pool: &Db, query: &str, cutoff: Option<&str>) -> Option<Resolved> {
        let key = format!("q:{}:{}", cutoff.map_or("any", |c| &c[..7.min(c.len())]), query.trim().to_lowercase());
        if let Ok(Some((id, title, channel))) = db::cache_get(pool, &key).await {
            match id {
                Some(id) => { let published = self.published(pool, &id).await; return Some(Resolved { id, title, channel, published }); }
                None => if db::cache_age_ms(pool, &key).await.ok().flatten().map_or(false, |a| a < 86_400_000) { return None; }
            }
        }
        let passes: &[bool] = if cutoff.is_some() { &[true, false] } else { &[false] };
        for &recent in passes {
            for id in self.candidates(query, recent).await {
                let Some((title, channel)) = self.oembed(&id).await else { continue };
                let published = self.published(pool, &id).await;
                if let Some(c) = cutoff {
                    match &published { Some(d) if d.as_str() < c => continue, None if !recent => continue, _ => {} }
                }
                let _ = db::cache_put(pool, &key, Some(&id), &title, &channel).await;
                return Some(Resolved { id, title, channel, published });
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
    fn reads_publish_date_from_watch_page_markup() {
        assert_eq!(parse_published(r#"..."publishDate":"2024-05-01T08:00:00-07:00","x":1"#).as_deref(), Some("2024-05-01"));
        assert_eq!(parse_published(r#"<meta itemprop="datePublished" content="2025-11-30T10:00:00-08:00">"#).as_deref(), Some("2025-11-30"));
        assert_eq!(parse_published(r#""uploadDate": "2022-01-09""#).as_deref(), Some("2022-01-09"));
        assert_eq!(parse_published("<html>consent</html>"), None);
    }

    #[test]
    fn rejects_malformed_ids() {
        assert!(valid_id("dQw4w9WgXcQ"));
        assert!(!valid_id("dQw4w9WgXc"));
        assert!(!valid_id("dQw4w9WgXc!"));
        assert!(!valid_id("../../etc/p"));
    }
}
