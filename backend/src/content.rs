//! Fresh-content pipeline: the LLM *proposes*, the backend *verifies*, the database *stores*.
//!
//! * videos   – the model supplies search queries; each is resolved to a real, embeddable video whose publish date
//!              (read from YouTube) is inside the freshness window. Model-invented video ids are never used.
//! * articles – URLs are fetched (https only, public hosts only); unreachable ones become labelled search links.
//! * movies   – titles/years/why-lines as proposed (sanity-checked).
//! * playlists – Spotify ids are validated through Spotify's public oEmbed endpoint; invalid ones are dropped.
//! Anything that fails verification is dropped, never shown. A failed run leaves the previous content untouched.
use crate::{
    agent::{extract_json, urlencode, Agent},
    db::{self, now_ms, Db},
    model::Goal,
    youtube::YouTube,
};
use futures::future::join_all;
use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    net::IpAddr,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Semaphore;

#[derive(Clone, Debug)]
pub struct Settings {
    pub auto_enrich: bool,
    pub max_age_years: i64,
    pub ttl_days: i64,
    pub timeout_secs: u64,
}
impl Default for Settings { fn default() -> Self { Settings { auto_enrich: true, max_age_years: 3, ttl_days: 30, timeout_secs: 60 } } }

/// What the model needs to know about a goal.
#[derive(Clone, Debug)]
pub struct Brief { pub key: String, pub title: String, pub kind: String, pub track: Option<String>, pub skills: Vec<String>, pub custom: bool }

pub fn slug(title: &str) -> String {
    let s: String = title.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(48).collect()
}
/// Content key of a goal: the template id, or `custom:<slug>` for generated careers.
pub fn key_for_goal(g: &Goal) -> String { g.template_id.clone().unwrap_or_else(|| format!("custom:{}", slug(&g.title))) }

/* ───────── proposal parsing (pure, unit-tested) ───────── */
#[derive(Debug, Default, PartialEq)]
pub struct Proposal {
    pub videos: Vec<(String, String, String, String)>,   // title, channel, kind, query
    pub articles: Vec<(String, String, String, String)>, // title, source, url, why
    pub movies: Vec<(String, Option<i64>, String, String)>, // title, year, kind, why
    pub playlists: Vec<(String, String, String, String)>,   // spotify id, name, mood, blurb
    pub influencers: Vec<(String, String, String, String)>, // name, platform, url, why
}

fn s(v: &Value, k: &str, max: usize) -> String { v[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect() }

pub fn spotify_id(raw: &str) -> Option<String> {
    let re = Regex::new(r"(?:^|[/:])([A-Za-z0-9]{22})(?:[?/].*)?$").ok()?;
    let id = re.captures(raw.trim())?[1].to_string();
    Some(id)
}

pub fn parse_proposal(v: &Value, this_year: i64) -> Proposal {
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let mut p = Proposal::default();
    for x in list("videos").iter().take(12) {
        let (title, query) = (s(x, "title", 140), s(x, "query", 140));
        let query = if query.is_empty() { format!("{title} {}", s(x, "channel", 60)).trim().to_string() } else { query };
        if !title.is_empty() && !query.is_empty() { p.videos.push((title, s(x, "channel", 80), { let k = s(x, "kind", 30); if k.is_empty() { "Tutorial".into() } else { k } }, query)); }
    }
    for x in list("articles").iter().take(10) {
        let (title, url) = (s(x, "title", 160), s(x, "url", 400));
        if !title.is_empty() { p.articles.push((title, s(x, "source", 80), url, s(x, "why", 200))); }
    }
    for x in list("movies").iter().take(8) {
        let title = s(x, "title", 120);
        let year = x["year"].as_i64().filter(|y| (1900..=this_year + 1).contains(y));
        if !title.is_empty() && !p.movies.iter().any(|m| m.0.eq_ignore_ascii_case(&title)) {
            p.movies.push((title, year, { let k = s(x, "kind", 30); if k.is_empty() { "Film".into() } else { k } }, s(x, "why", 220)));
        }
    }
    for x in list("playlists").iter().take(8) {
        let raw = x["spotifyId"].as_str().or_else(|| x["id"].as_str()).or_else(|| x["url"].as_str()).unwrap_or("");
        if let Some(id) = spotify_id(raw) {
            let mood = s(x, "mood", 12).to_lowercase();
            let mood = if ["learn", "build", "practice", "review"].contains(&mood.as_str()) { mood } else { "learn".into() };
            if !p.playlists.iter().any(|q| q.0 == id) { p.playlists.push((id, s(x, "name", 80), mood, s(x, "blurb", 160))); }
        }
    }
    for x in list("influencers").iter().take(8) {
        let name = s(x, "name", 80);
        if name.is_empty() || p.influencers.iter().any(|i| i.0.eq_ignore_ascii_case(&name)) { continue; }
        p.influencers.push((name, s(x, "platform", 24), s(x, "url", 300), s(x, "why", 200)));
    }
    p
}

/// Year mentioned in a title ("RailsConf 2013"), used only when YouTube's real publish date is unknown.
pub fn title_year(title: &str) -> Option<i64> {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(19[89]\d|20[0-3]\d)\b").unwrap()).find_iter(title).last().and_then(|m| m.as_str().parse().ok())
}
/// Outdated = real publish date before the cutoff, or (no date known) a year in the title before the cutoff's year.
pub fn is_stale(published: Option<&str>, title: &str, cutoff: &str) -> bool {
    match published {
        Some(d) => d < cutoff,
        None => title_year(title).map_or(false, |y| y < cutoff.get(..4).and_then(|y| y.parse::<i64>().ok()).unwrap_or(0)),
    }
}

/* ───────── link safety ───────── */
/// https URL whose host is a public DNS name (no IP literals, localhost, or internal suffixes).
pub fn public_https_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?.split(':').next()?.to_lowercase();
    if host.is_empty() || !host.contains('.') || host.parse::<IpAddr>().is_ok() { return None; }
    if ["localhost", ".local", ".internal", ".lan", ".home", ".corp", ".localdomain"].iter().any(|b| host == b.trim_start_matches('.') || host.ends_with(b)) { return None; }
    if !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') { return None; }
    Some(host)
}
fn private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.octets()[0] == 0 || (a.octets()[0] == 100 && (64..128).contains(&a.octets()[1])),
        IpAddr::V6(a) => a.is_loopback() || a.is_unspecified() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80,
    }
}
async fn resolves_publicly(host: &str) -> bool {
    match tokio::net::lookup_host((host, 443)).await {
        Ok(addrs) => { let a: Vec<_> = addrs.collect(); !a.is_empty() && a.iter().all(|x| !private_ip(x.ip())) }
        Err(_) => false,
    }
}

pub fn google_search(q: &str) -> String { format!("https://www.google.com/search?q={}", urlencode(q)) }

/* ───────── enricher ───────── */
struct Inner { running: Mutex<HashSet<String>>, sem: Semaphore, http: reqwest::Client, settings: Settings }

#[derive(Clone)]
pub struct Enricher { inner: Arc<Inner> }

impl Enricher {
    pub fn new(settings: Settings) -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(6)).redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() >= 3 { return a.error("too many redirects"); }
            if public_https_host(a.url().as_str()).is_some() { a.follow() } else { a.stop() }
        })).user_agent("Mozilla/5.0 (X11; Linux x86_64) Waypoint/1.0 link-check").build().expect("http client");
        Enricher { inner: Arc::new(Inner { running: Mutex::new(HashSet::new()), sem: Semaphore::new(2), http, settings }) }
    }
    pub fn settings(&self) -> &Settings { &self.inner.settings }
    pub fn is_running(&self, key: &str) -> bool { self.inner.running.lock().map_or(false, |r| r.contains(key)) }

    /// Starts a background run unless one is already active for that goal. Returns whether it started.
    pub fn start(&self, pool: Db, agent: Agent, yt: YouTube, brief: Brief, themes: Vec<String>) -> bool {
        if !agent.cfg.configured() { return false; }
        { let Ok(mut r) = self.inner.running.lock() else { return false }; if !r.insert(brief.key.clone()) { return false; } }
        let me = self.clone();
        tokio::spawn(async move {
            let _permit = me.inner.sem.acquire().await.ok();
            let now = now_ms();
            let _ = db::run_start(&pool, &brief.key, &brief.title, &agent.cfg.model, now).await;
            let res = me.enrich(&pool, &agent, &yt, &brief, &themes, now).await;
            match &res {
                Ok(counts) => { let _ = db::run_finish(&pool, &brief.key, None, counts, now_ms()).await; tracing::info!("content for {} refreshed: {counts}", brief.key); }
                Err(e) => { let _ = db::run_finish(&pool, &brief.key, Some(e), &json!({}), now_ms()).await; tracing::warn!("content refresh for {} failed: {e}", brief.key); }
            }
            if let Ok(mut r) = me.inner.running.lock() { r.remove(&brief.key); }
        });
        true
    }

    async fn ask(&self, agent: &Agent, brief: &Brief, themes: &[String], now: i64, cutoff: &str, known: &[String]) -> Result<Value, String> {
        let (system, user) = build_prompt(brief, db::iso_date(now), cutoff, themes, known);
        let t = Duration::from_secs(self.inner.settings.timeout_secs);
        let mut last = String::new();
        for _ in 0..2 {
            match agent.complete_t(&system, &user, true, Some(t)).await {
                Ok(text) => match extract_json(&text) { Some(v) => return Ok(v), None => last = "model did not return JSON".into() },
                Err(e) => { let retry = e.contains("timed out") || e.contains("request failed"); last = e; if !retry { break; } }
            }
        }
        Err(last)
    }

    pub async fn enrich(&self, pool: &Db, agent: &Agent, yt: &YouTube, brief: &Brief, themes: &[String], now: i64) -> Result<Value, String> {
        let cutoff = db::cutoff_date(now, self.inner.settings.max_age_years);
        let this_year: i64 = db::iso_date(now)[..4].parse().unwrap_or(2026);
        let known: Vec<String> = db::goal_content(pool, &brief.key, "video").await.map_err(|e| e.to_string())?.iter().filter_map(|(v, _)| v["title"].as_str().map(String::from)).take(12).collect();
        let raw = self.ask(agent, brief, themes, now, &cutoff, &known).await?;
        let p = parse_proposal(&raw, this_year);
        if p.videos.is_empty() && p.articles.is_empty() && p.movies.is_empty() && p.playlists.is_empty() && p.influencers.is_empty() { return Err("model proposed no usable content".into()); }

        // videos: resolve queries → real ids with a verified publish date inside the window
        let resolved: Vec<Option<crate::youtube::Resolved>> = join_all(p.videos.iter().take(8).map(|(_, _, _, q)| yt.resolve(pool, q, Some(&cutoff)))).await;
        let mut videos: Vec<(String, Value, Option<String>)> = vec![];
        for ((_, _, kind, query), r) in p.videos.iter().zip(resolved.iter()) {
            if let Some(r) = r {
                if videos.iter().any(|v| v.0 == r.id) { continue; }
                videos.push((r.id.clone(), json!({"youtubeId": r.id, "title": r.title, "channel": r.channel, "kind": kind, "query": query, "published": r.published}), r.published.clone()));
            }
        }
        if videos.is_empty() {
            // YouTube unreachable from here: keep honest "search this year's uploads" cards instead of nothing
            for (title, channel, kind, query) in p.videos.iter().take(4) {
                videos.push((format!("q:{}", query.to_lowercase()), json!({"youtubeId": null, "title": title, "channel": channel, "kind": kind, "query": query}), None));
            }
        }

        // articles: keep only links that really load; everything else becomes a labelled search link
        let checked: Vec<bool> = join_all(p.articles.iter().take(8).map(|(_, _, url, _)| self.check_url(url))).await;
        let mut articles: Vec<(String, Value, Option<String>)> = vec![];
        for ((title, source, url, why), ok) in p.articles.iter().zip(checked) {
            if ok {
                let host = public_https_host(url).unwrap_or_default();
                articles.push((url.clone(), json!({"title": title, "source": if source.is_empty() { host.trim_start_matches("www.").to_string() } else { source.clone() }, "url": url, "why": why, "verified": true}), None));
            } else {
                let q = format!("{title} {source}");
                articles.push((format!("s:{}", q.to_lowercase()), json!({"title": title, "source": "google.com", "url": google_search(q.trim()), "why": why, "verified": false}), None));
            }
            if articles.len() >= 6 { break; }
        }

        let movies: Vec<(String, Value, Option<String>)> = p.movies.iter().take(5).map(|(t, y, k, w)| (format!("{}|{}", t.to_lowercase(), y.unwrap_or(0)), json!({"title": t, "year": y, "kind": k, "why": w}), None)).collect();

        // playlists: validated against Spotify's public oEmbed
        let pl: Vec<Option<String>> = join_all(p.playlists.iter().take(5).map(|(id, ..)| self.check_spotify(id))).await;
        let mut playlists: Vec<(String, Value, Option<String>)> = vec![];
        for ((id, name, mood, blurb), t) in p.playlists.iter().zip(pl) {
            if let Some(real) = t { playlists.push((id.clone(), json!({"id": id, "name": if real.is_empty() { name.clone() } else { real }, "blurb": blurb, "mood": mood}), None)); }
        }

        // people to follow: keep the profile link only if it loads; otherwise a platform/Google search for that person
        let known = ["youtube", "newsletter", "podcast", "blog", "x", "linkedin", "instagram", "github", "tiktok", "substack", "community", "courses", "website"];
        let checked: Vec<bool> = join_all(p.influencers.iter().take(6).map(|(_, _, url, _)| self.check_url(url))).await;
        let mut influencers: Vec<(String, Value, Option<String>)> = vec![];
        for ((name, platform, url, why), ok) in p.influencers.iter().zip(checked) {
            let host = public_https_host(url).unwrap_or_default();
            let plat = { let l = platform.to_lowercase(); if known.contains(&l.as_str()) { platform.clone() } else if host.contains("youtube") { "YouTube".into() } else if host.contains("github") { "GitHub".into() } else if host.contains("linkedin") { "LinkedIn".into() } else if host.contains("x.com") || host.contains("twitter") { "X".into() } else { "Website".into() } };
            let (link, verified) = if ok { (url.clone(), true) } else { (google_search(&format!("{name} {plat}")), false) };
            if influencers.iter().any(|i| i.0 == link) { continue; }
            influencers.push((link.clone(), json!({"name": name, "platform": plat, "url": link, "why": why, "verified": verified}), None));
            if influencers.len() >= 5 { break; }
        }

        let counts = json!({"influencers": influencers.len(),"videos": videos.iter().filter(|v| !v.1["youtubeId"].is_null()).count(), "videoSearches": videos.iter().filter(|v| v.1["youtubeId"].is_null()).count(),
            "articles": articles.len(), "articlesVerified": articles.iter().filter(|a| a.1["verified"] == true).count(), "movies": movies.len(), "playlists": playlists.len()});
        for (kind, items) in [("video", &videos), ("article", &articles), ("movie", &movies), ("playlist", &playlists), ("influencer", &influencers)] {
            db::replace_goal_content(pool, &brief.key, kind, items, now).await.map_err(|e| e.to_string())?;
        }
        Ok(counts)
    }

    /// True when the page answers 2xx over https on a public host.
    async fn check_url(&self, url: &str) -> bool {
        let Some(host) = public_https_host(url) else { return false };
        if !resolves_publicly(&host).await { return false; }
        matches!(self.inner.http.get(url).header("Accept-Language", "en").send().await, Ok(r) if r.status().is_success())
    }
    /// Ask Spotify's public oEmbed endpoint whether a playlist exists.
    pub async fn spotify(&self, id: &str) -> Spotify {
        let base = std::env::var("SPOTIFY_OEMBED_URL").ok().filter(|b| !b.is_empty()).unwrap_or_else(|| "https://open.spotify.com/oembed".into());
        let r = match self.inner.http.get(base).query(&[("url", format!("https://open.spotify.com/playlist/{id}"))]).send().await { Ok(r) => r, Err(_) => return Spotify::Unreachable };
        if r.status().is_success() {
            let title = r.json::<Value>().await.ok().and_then(|v| v["title"].as_str().map(|t| t.chars().take(80).collect::<String>())).unwrap_or_default();
            Spotify::Found(title)
        } else if r.status().is_client_error() { Spotify::Missing } else { Spotify::Unreachable }
    }
    async fn check_spotify(&self, id: &str) -> Option<String> { match self.spotify(id).await { Spotify::Found(t) => Some(t), _ => None } }

    /// Drops playlists Spotify says don't exist (cached: valid for a week, missing for a day). Unreachable → keep, don't cache.
    pub async fn healthy_playlists<T: Send + 'static>(&self, pool: &Db, items: Vec<T>, id_of: impl Fn(&T) -> &str) -> Vec<T> {
        let now = now_ms();
        let mut verdicts: Vec<Option<bool>> = Vec::with_capacity(items.len());
        let mut todo = vec![];
        for (i, it) in items.iter().enumerate() {
            let known = db::playlist_status_get(pool, id_of(it)).await.ok().flatten().filter(|(ok, at)| now - at < if *ok { 7 * 86_400_000 } else { 86_400_000 });
            verdicts.push(known.map(|(ok, _)| ok));
            if known.is_none() { todo.push(i); }
        }
        let checks = join_all(todo.iter().map(|&i| self.spotify(id_of(&items[i])))).await;
        for (&i, c) in todo.iter().zip(checks) {
            match c {
                Spotify::Found(_) => { let _ = db::playlist_status_put(pool, id_of(&items[i]), true).await; verdicts[i] = Some(true); }
                Spotify::Missing => { let _ = db::playlist_status_put(pool, id_of(&items[i]), false).await; verdicts[i] = Some(false); }
                Spotify::Unreachable => verdicts[i] = Some(true),
            }
        }
        items.into_iter().zip(verdicts).filter(|(_, v)| *v != Some(false)).map(|(it, _)| it).collect()
    }
}

pub enum Spotify { Found(String), Missing, Unreachable }

pub fn build_prompt(b: &Brief, today: String, cutoff: &str, themes: &[String], known: &[String]) -> (String, String) {
    let system = format!("You are the content curator of Waypoint, a career-learning app. Today is {today}. Reply with ONE JSON object and nothing else. \
        Recommend learning content for the given goal, which may be ANY profession — technical or not (cook, nurse, electrician, teacher...). Never refuse and never say the goal is out of scope. \
        FRESHNESS: videos must have been published on or after {cutoff}; prefer the last 12 months. Do not recommend anything you believe is older, unless the topic is timeless craft with no newer equivalent (then still prefer newer). \
        HONESTY: you cannot browse. For videos give a precise YouTube SEARCH QUERY (topic + level + current year or channel name) — never a video id or url; the backend finds the real video and checks its date. \
        For articles give only URLs you are confident exist (official documentation, well-known publishers, professional bodies); omit rather than guess. \
        For playlists give a 22-character Spotify playlist id only if you are certain it is a real public playlist; otherwise omit it. Fewer, correct items beat many uncertain ones.");
    let user = json!({
        "goal": {"title": b.title, "kind": b.kind, "track": b.track, "custom": b.custom, "skills": b.skills},
        "alreadyHave": known, "themes": themes,
        "answerFormat": {
            "videos": "6-8 × {title, channel (best guess or empty), kind: Tutorial|Explainer|Course|Talk|Documentary|Day-in-the-life, query}; cover the 4-5 most important skills, mix beginner and practical; at least half from the last 12 months",
            "articles": "4-6 × {title, source, url, why}",
            "movies": "4-5 × {title, year, kind: Film|Series|Documentary, why}; include at least two released after 2019 when a good match exists",
            "playlists": "3-4 × {name, spotifyId, mood: learn|build|practice|review, blurb} matching the atmosphere of this work (not necessarily tech music)",
            "influencers": "3-5 × {name, platform: YouTube|Newsletter|Podcast|Blog|X|LinkedIn|Instagram|GitHub, url, why}: real, currently active creators or practitioners who teach or write about THIS exact field (for non-tech goals pick people from that trade/profession). url = their main public profile/channel/site only if you are certain of it, else omit the url"
        }
    }).to_string();
    (system, user)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staleness_uses_real_dates_then_title_years() {
        assert!(is_stale(Some("2013-05-05"), "x", "2023-12-09"));
        assert!(!is_stale(Some("2024-01-01"), "RailsConf 2013", "2023-12-09")); // a real date beats the title
        assert!(is_stale(None, "The Magic Tricks of Testing (RailsConf 2013)", "2023-12-09"));
        assert!(!is_stale(None, "React in 2026", "2023-12-09"));
        assert!(!is_stale(None, "Docker in 100 Seconds", "2023-12-09"));
        assert_eq!(title_year("Top 10 in 2024 vs 2025"), Some(2025));
    }

    #[test]
    fn slugs_and_keys() {
        assert_eq!(slug("Professional Cook!"), "professional-cook");
        assert_eq!(slug("  Électricien  / Plumber"), "électricien-plumber");
    }

    #[test]
    fn proposal_is_validated_and_trimmed() {
        let v = json!({
            "videos": [{"title": "Knife skills 2025", "query": "knife skills for beginners 2025"}, {"title": "", "query": "x"}, {"title": "No query", "channel": "Chef"}],
            "articles": [{"title": "A", "url": "https://example.com/a"}, {"title": ""}],
            "movies": [{"title": "Chef", "year": 2014}, {"title": "chef", "year": 2014}, {"title": "Future", "year": 2999}],
            "influencers": [{"name": "Chef A", "platform": "YouTube", "url": "https://www.youtube.com/@a"}, {"name": "chef a"}, {"name": ""}],
            "playlists": [{"spotifyId": "37i9dQZF1DWWKeNBqaIy5U", "mood": "BUILD"}, {"spotifyId": "short"}, {"url": "https://open.spotify.com/playlist/37i9dQZF1DX4sWSpwq3LiO?si=abc", "mood": "weird"}]
        });
        let p = parse_proposal(&v, 2026);
        assert_eq!(p.videos.len(), 2);
        assert_eq!(p.videos[1].3, "No query Chef");
        assert_eq!(p.articles.len(), 1);
        assert_eq!(p.influencers.len(), 1);
        assert_eq!(p.movies.len(), 2);
        assert_eq!(p.movies[1].1, None);
        assert_eq!(p.playlists.iter().map(|x| (x.0.as_str(), x.2.as_str())).collect::<Vec<_>>(), vec![("37i9dQZF1DWWKeNBqaIy5U", "build"), ("37i9dQZF1DX4sWSpwq3LiO", "learn")]);
    }

    #[test]
    fn only_public_https_hosts_are_fetched() {
        assert_eq!(public_https_host("https://docs.docker.com/get-started/").as_deref(), Some("docs.docker.com"));
        for bad in ["http://example.com", "https://localhost/x", "https://127.0.0.1/", "https://10.0.0.5/a", "https://[::1]/", "https://intranet/x", "https://svc.internal/x", "ftp://example.com", "https://exa mple.com/", "https://user@evil.com@127.0.0.1/"] {
            assert!(public_https_host(bad).is_none(), "{bad}");
        }
        assert!(private_ip("192.168.1.1".parse().unwrap()) && private_ip("169.254.169.254".parse().unwrap()) && private_ip("::1".parse().unwrap()) && !private_ip("8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn prompt_states_date_cutoff_and_never_refuses() {
        let b = Brief { key: "custom:cook".into(), title: "Professional Cook".into(), kind: "custom".into(), track: None, skills: vec!["Knife skills".into()], custom: true };
        let (sys, user) = build_prompt(&b, "2026-12-09".into(), "2023-12-09", &["dinner".into()], &[]);
        assert!(sys.contains("2026-12-09") && sys.contains("2023-12-09") && sys.contains("Never refuse"));
        assert!(user.contains("Knife skills"));
    }
}
