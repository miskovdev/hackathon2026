mod agent;
mod config;
mod content;
mod db;
mod engine;
mod error;
mod model;
mod routes;
mod youtube;

use axum::Router;
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

pub async fn build_app(cfg: &config::Config) -> anyhow::Result<Router> {
    let pool = db::connect(&cfg.database_url).await?;
    db::migrate(&pool).await?;
    db::seed(&pool).await?;
    db::runs_clear_stale(&pool).await?;
    let state = routes::AppState { db: pool, agent: agent::Agent::new(cfg.ai.clone()), yt: youtube::YouTube::new(), enricher: content::Enricher::new(cfg.content.clone()) };
    let mut app = Router::new().nest("/api", routes::router(state));
    if let Some(dir) = &cfg.static_dir {
        // serve the built Vue app; unknown paths fall back to index.html (SPA)
        app = app.fallback_service(ServeDir::new(dir).not_found_service(ServeFile::new(format!("{dir}/index.html"))));
    }
    if let Some(origin) = &cfg.cors_origin {
        let layer = CorsLayer::new().allow_methods(Any).allow_headers(Any);
        app = app.layer(match origin.parse::<axum::http::HeaderValue>() { Ok(o) => layer.allow_origin(o), Err(_) => layer });
    }
    Ok(app.layer(TraceLayer::new_for_http()))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv(); // finds .env in this or a parent directory; real environment variables win
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into())).init();
    let cfg = config::Config::from_env();
    // Safe to log: the key is redacted by AiConfig's Debug impl.
    tracing::info!("AI: {:?}", cfg.ai);
    if !cfg.ai.configured() { tracing::warn!("AI_API_KEY is not set — the agent will answer with its rule-based fallback"); }
    let app = build_app(&cfg).await?;
    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    tracing::info!("Waypoint API listening on http://{}", cfg.bind_addr);
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod api_tests {
    use super::*;
    use axum::{body::Body, http::{Request, StatusCode}};
    use serde_json::{json, Value};
    use tower::ServiceExt;

    async fn app() -> Router {
        let mut cfg = config::Config::from_env();
        cfg.database_url = "sqlite::memory:".into();
        cfg.static_dir = None;
        cfg.ai.api_key = None;
        build_app(&cfg).await.unwrap()
    }
    async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(uri);
        let body = match body { Some(b) => { req = req.header("content-type", "application/json"); Body::from(b.to_string()) } None => Body::empty() };
        let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 10_000_000).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn seeded_demo_flows_through_the_api() {
        let app = app().await;
        let (s, h) = call(&app, "GET", "/api/health", None).await;
        assert_eq!(s, 200); assert_eq!(h["ai"]["configured"], false);
        assert!(!h.to_string().contains("sk-"));

        let (_, users) = call(&app, "GET", "/api/users", None).await;
        assert_eq!(users.as_array().unwrap().len(), 3);
        let (_, maya) = call(&app, "GET", "/api/users/u-maya", None).await;
        assert_eq!(maya["goal"]["title"], "AI Engineer");
        assert_eq!(maya["stats"]["doneCount"], 8);

        // plan → toggle next step → profile level goes up and the path moves on
        let (_, plan) = call(&app, "GET", "/api/users/u-maya/plan", None).await;
        let next = plan["nextId"].as_str().unwrap().to_string();
        let (s, t) = call(&app, "POST", &format!("/api/users/u-maya/steps/{next}/toggle"), None).await;
        assert_eq!(s, 200);
        assert_eq!(t["user"]["stats"]["doneCount"], 9);

        // what-if preview does not persist, apply does
        let (_, plan2) = call(&app, "GET", "/api/users/u-maya/plan", None).await;
        let before = plan2["remaining"].as_i64().unwrap();
        let (s, w) = call(&app, "POST", "/api/users/u-maya/whatif", Some(json!({"action": "pace", "pace": 20}))).await;
        assert_eq!(s, 200); assert!(w["diff"]["weeksDelta"].as_i64().unwrap() < 0);
        let (_, a) = call(&app, "POST", "/api/users/u-maya/whatif/apply", Some(json!({"action": "pace", "pace": 20}))).await;
        assert_eq!(a["user"]["goal"]["pace"], 20);
        assert_eq!(a["user"]["changes"][0]["label"], "Pace → 20 h/week");
        let (_, plan3) = call(&app, "GET", "/api/users/u-maya/plan", None).await;
        assert_eq!(plan3["remaining"].as_i64().unwrap(), before);

        // validation
        assert_eq!(call(&app, "PUT", "/api/users/u-maya/goal/targets/7", Some(json!({"level": 9}))).await.0, 400);
        assert_eq!(call(&app, "GET", "/api/users/nope", None).await.0, 404);
        assert_eq!(call(&app, "POST", "/api/users", Some(json!({"name": "  "}))).await.0, 400);
    }

    /// The numbers below were produced by the original JS demo engine: the Rust port must agree exactly.
    #[tokio::test]
    async fn rust_engine_matches_the_js_demo_numbers() {
        let app = app().await;
        for (id, remaining, done, todo, pct, weeks, next) in [("u-maya", 152, 8, 23, 18, 19, "1319:1"), ("u-daniel", 102, 4, 18, 15, 17, "1183:1"), ("u-sofia", 41, 2, 5, 23, 11, "71:3")] {
            let (_, p) = call(&app, "GET", &format!("/api/users/{id}/plan"), None).await;
            assert_eq!((p["remaining"].as_i64().unwrap(), p["doneCount"].as_i64().unwrap(), p["todoCount"].as_i64().unwrap(), p["pct"].as_i64().unwrap(), p["weeks"].as_i64().unwrap(), p["nextId"].as_str().unwrap()),
                (remaining, done, todo, pct, weeks, next), "{id}");
        }
    }

    #[tokio::test]
    async fn fresh_content_endpoints_degrade_cleanly_without_an_ai_key() {
        let app = app().await;
        let (s, st) = call(&app, "GET", "/api/content/status", None).await;
        assert_eq!(s, 200); assert_eq!(st["aiConfigured"], false); assert_eq!(st["goalCount"], 22); assert_eq!(st["totals"]["videos"], 0);
        // refreshing needs a key: clear 400, nothing started
        let (s, e) = call(&app, "POST", "/api/content/enrich", Some(json!({"all": true}))).await;
        assert_eq!(s, 400); assert!(e["error"].as_str().unwrap().contains("AI_API_KEY"));
        // recommendations still work from the built-in library, report why content isn't refreshed, and carry publish-year fields
        let (s, rec) = call(&app, "GET", "/api/users/u-daniel/recommendations", None).await;
        assert_eq!(s, 200);
        assert_eq!(rec["enrichment"]["status"], "off");
        assert_eq!(rec["freshness"]["maxAgeYears"], 3);
        assert!(!rec["videos"].as_array().unwrap().is_empty());
        let people = rec["influencers"].as_array().unwrap();
        assert!((3..=5).contains(&people.len()), "3-5 people to follow, got {}", people.len());
        assert!(people.iter().all(|p| p["url"].as_str().unwrap().starts_with("https://") && !p["why"].as_str().unwrap().is_empty()));
        assert!(rec["music"]["searchUrl"].as_str().unwrap().starts_with("https://open.spotify.com/search/"));
        // a coach message about a career outside tech is routed to the career planner, never refused
        let (_, r) = call(&app, "POST", "/api/agent/chat", Some(json!({"userId": "u-daniel", "text": "I would like to be a nurse"}))).await;
        assert_eq!(r["data"]["payload"]["title"], "Nurse");
        assert_eq!(r["data"]["payload"]["origin"], "generic");
    }

    #[tokio::test]
    async fn custom_goal_cook_end_to_end_with_curated_videos_and_theme_music() {
        let app = app().await;
        let (_, r) = call(&app, "POST", "/api/agent/interpret-goal", Some(json!({"userId": "u-daniel", "text": "I want to become a cook"}))).await;
        assert_eq!(r["source"], "fallback");
        let plan = &r["data"]["custom"];
        assert_eq!(plan["theme"], "cook");
        let mut targets = serde_json::Map::new();
        for s in plan["skills"].as_array().unwrap() {
            let (_, sk) = call(&app, "POST", "/api/skills/custom", Some(json!({"name": s["name"]}))).await;
            targets.insert(sk["id"].to_string(), s["level"].clone());
        }
        let (s, u) = call(&app, "PUT", "/api/users/u-daniel/goal", Some(json!({"title": plan["title"], "kind": "custom", "direction": "custom", "targets": targets, "pace": 5, "capstone": plan["capstone"], "theme": plan["theme"], "content": plan["content"]}))).await;
        assert_eq!(s, 200); assert_eq!(u["user"]["goal"]["theme"], "cook");

        let (s, rec) = call(&app, "GET", "/api/users/u-daniel/recommendations", None).await;
        assert_eq!(s, 200);
        assert_eq!(rec["music"]["theme"], "cook");
        let vids = rec["videos"].as_array().unwrap();
        assert!(!vids.is_empty() && vids.iter().all(|v| v["watchUrl"].as_str().unwrap().starts_with("https://www.youtube.com/watch?v=") && v["embedUrl"].as_str().unwrap().contains("youtube-nocookie.com/embed/")));
        assert!(rec["music"]["playlists"].as_array().unwrap().iter().any(|p| p["name"] == "Dinner Jazz"));
    }

    #[tokio::test]
    async fn tech_recommendations_are_ranked_for_the_goal_and_music_matches_the_theme() {
        let app = app().await;
        let (_, rec) = call(&app, "GET", "/api/users/u-maya/recommendations", None).await;
        assert_eq!(rec["music"]["theme"], "ai");
        assert!(!rec["videos"].as_array().unwrap().is_empty());
        assert!(rec["videos"].as_array().unwrap().iter().all(|v| v["youtubeId"].as_str().map_or(false, crate::youtube::valid_id)));
        let (_, one) = call(&app, "GET", "/api/users/u-maya/recommendations?skillId=559", None).await;
        assert!(one["movies"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn agent_simulated_outage_falls_back_and_says_so() {
        let app = app().await;
        let (_, r) = call(&app, "POST", "/api/agent/chat", Some(json!({"userId": "u-maya", "text": "What should I do next?", "simulateOutage": true}))).await;
        assert_eq!(r["source"], "fallback");
        assert!(r["error"].as_str().unwrap().contains("simulated outage"));
        assert!(r["data"]["text"].as_str().unwrap().contains("next"));
        assert!(r["data"]["actions"].as_array().unwrap().iter().any(|a| a["type"] == "done"));
    }

    #[tokio::test]
    async fn user_management_roundtrip_and_reset() {
        let app = app().await;
        let (s, u) = call(&app, "POST", "/api/users", Some(json!({"name": "Lena Berg", "roleId": "backend-eng", "years": 4, "seedSkills": true}))).await;
        assert_eq!(s, 200);
        let id = u["user"]["id"].as_str().unwrap().to_string();
        assert!(u["user"]["stats"]["skillCount"].as_i64().unwrap() > 0);
        let (_, o) = call(&app, "GET", &format!("/api/users/{id}/goal-options?direction=vertical"), None).await;
        assert!(!o.as_array().unwrap().is_empty());
        assert_eq!(call(&app, "DELETE", &format!("/api/users/{id}"), None).await.0, 200);
        assert_eq!(call(&app, "GET", &format!("/api/users/{id}"), None).await.0, 404);
        call(&app, "POST", "/api/users/u-maya/steps/cap/toggle", None).await;
        assert_eq!(call(&app, "POST", "/api/admin/reset", None).await.0, 200);
        let (_, maya) = call(&app, "GET", "/api/users/u-maya", None).await;
        assert_eq!(maya["stats"]["doneCount"], 8);
    }
}
